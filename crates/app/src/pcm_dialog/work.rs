// Port of KiCad 10.0.8 kicad/pcm/pcm_task_manager.cpp (RunQueue, DownloadAndInstall, Uninstall, InstallFromFile) and kicad/pcm/dialogs/dialog_pcm.cpp (setRepositoryData, setInstalledPackages) on a worker thread.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::Arc;

use kelvin_engine::project::archiver::Report;
use kelvin_engine::project::backup::sha256_hex;
use kelvin_engine::project::env_vars::{Environment, versioned_env_var_name};
use kelvin_engine::project::history::ManagerSettings;
use kelvin_engine::project::pcm::{ContentManager, PackageState, download, held_packages, repository_id, third_party_path, user_cache_path, write_install_log};
use kelvin_engine::project::pcm_data::PackageType;
use kelvin_engine::project::pcm_libraries::load_global_tables;
use kelvin_engine::project::user_settings_dir;

use super::{Category, Kind, Pcm, Pending, Row, Step, preflight};
use crate::shell::State;

const DOWNLOAD_LIMIT: u64 = 1 << 30;
const MIN_SHOWN_DOWNLOAD: u64 = 1024;
const REPORT_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

#[derive(Clone, Debug)]
pub struct Setup {
    pub third_party: PathBuf,
    pub settings_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub repositories: Vec<(String, String)>,
}

impl Setup {
    pub fn from_environment() -> Result<Setup, String> {
        let third_party = third_party_path(&Environment::from_process()).ok_or("Kelvin's documents folder is unknown.")?;
        let settings_dir = user_settings_dir().ok_or("Kelvin's settings folder is unknown.")?;
        let cache_dir = user_cache_path().ok_or("Kelvin's cache folder is unknown.")?;
        Ok(Setup { third_party, settings_dir, cache_dir, repositories: repository_list() })
    }

    pub fn update_library_tables(&self) {
        let mut environment = Environment::new();
        environment.set(&versioned_env_var_name("3RD_PARTY"), &self.third_party.to_string_lossy());
        let _ = load_global_tables(&self.settings_dir, &environment);
    }

    pub(super) fn sources(&self) -> Vec<(String, String, String)> {
        self.repositories.iter().map(|(name, url)| (repository_id(url), name.clone(), url.clone())).collect()
    }

    pub fn manager(&self) -> (ContentManager, Vec<Report>) {
        let (mut manager, reports) = ContentManager::new(self.third_party.clone(), self.settings_dir.clone(), self.cache_dir.clone());
        manager.set_repository_list(&self.repositories);
        (manager, reports)
    }
}

pub fn repository_list() -> Vec<(String, String)> {
    let settings = ManagerSettings::load();
    settings.settings.values.pcm_repositories.as_array().into_iter().flatten().filter_map(|r| Some((r["name"].as_str()?.to_string(), r["url"].as_str()?.to_string()))).collect()
}

pub enum Job {
    Load { repository: Option<String>, discard: bool },
    Apply(Vec<Pending>, Arc<AtomicBool>),
    InstallFile(PathBuf, Arc<AtomicBool>),
    Fetch(String),
}

pub enum Message {
    Local(Inventory),
    Loaded { repository: String, result: Result<Vec<Row>, String>, reports: Vec<Report>, icons: HashMap<String, rune::Pixels> },
    Step { index: usize, step: Step, reports: Vec<Report> },
    Bytes { downloaded: u64, total: u64 },
    Applied { queued: bool, installed: Inventory, show: Option<String>, log: Option<PathBuf> },
    Fetched { url: String, result: Result<String, String> },
}

#[derive(Default)]
pub struct Inventory {
    pub rows: Vec<Row>,
    pub icons: HashMap<String, rune::Pixels>,
    pub plugins: BTreeMap<String, preflight::Installed>,
    pub trust: Option<Result<BTreeSet<String>, String>>,
}

impl Inventory {
    fn read(setup: &Setup) -> Self {
        let (mut manager, _) = setup.manager();
        let rows = installed_rows(&mut manager);
        let icons = super::decode_icons(&manager.installed_package_icons());
        let trust = held_packages(&setup.settings_dir).map_err(|error| error.to_string());
        let plugins = rows.iter().filter(|row| preflight::is_plugin(&row.package)).filter_map(|row| {
            let id = &row.package.identifier;
            kelvin_api::plugin::setup::scan(&setup.third_party, id).map(|plugin| (id.clone(), plugin))
        }).collect();
        Self { rows, icons, plugins, trust: Some(trust) }
    }

    pub fn held(&self, id: &str) -> bool {
        matches!(&self.trust, Some(Ok(held)) if held.contains(id))
    }

    pub fn trust_error(&self) -> Option<&str> {
        match &self.trust {
            Some(Err(message)) => Some(message),
            _ => None,
        }
    }
}

pub fn installed_rows(manager: &mut ContentManager) -> Vec<Row> {
    let entries: Vec<_> = manager.installed_packages().into_iter().cloned().collect();
    entries
        .into_iter()
        .map(|entry| {
            let state = manager.package_state(&entry.repository_id, &entry.package.identifier);
            let update = (state == PackageState::UpdateAvailable).then(|| manager.package_update_version(&entry.package)).flatten();
            Row { package: entry.package, state, current: entry.current_version, update, pinned: entry.pinned, repository_id: entry.repository_id, repository_name: entry.repository_name }
        })
        .collect()
}

fn load(manager: &mut ContentManager, repository: &str, discard: bool, mut reports: Vec<Report>) -> (Result<Vec<Row>, String>, Vec<Report>) {
    if discard {
        manager.discard_repository_cache(repository);
    }
    match manager.cache_repository(repository) {
        Ok(more) => reports.extend(more),
        Err(error) => return (Err(error.to_string()), reports),
    }
    let name = manager.repositories.iter().find(|(id, ..)| id == repository).map(|(_, name, _)| name.clone()).unwrap_or_default();
    let packages: Vec<_> = manager.repository_packages(repository).to_vec();
    let rows = packages
        .into_iter()
        .filter(|package| package.kind != PackageType::Invalid)
        .map(|package| {
            let state = manager.package_state(repository, &package.identifier);
            let entry = manager.installed.get(&package.identifier);
            let (current, pinned) = entry.map(|e| (e.current_version.clone(), e.pinned)).unwrap_or_default();
            let update = (state == PackageState::UpdateAvailable).then(|| manager.package_update_version(&package)).flatten();
            Row { package, state, current, update, pinned, repository_id: repository.to_owned(), repository_name: name.clone() }
        })
        .collect();
    (Ok(rows), reports)
}

fn finish_step(manager: &ContentManager, tx: &Sender<Message>, index: usize, outcome: Result<Vec<Report>, String>, errors: &mut Vec<Report>) -> bool {
    let mut reports = outcome.unwrap_or_else(|error| vec![Report::Error(error)]);
    if let Err(error) = manager.save_installed_packages() {
        reports.push(Report::Error(format!("Could not save the list of installed packages. {error}")));
    }
    let failed = reports.iter().any(|r| matches!(r, Report::Error(_)));
    if failed { errors.extend(reports.iter().cloned()); }
    let step = if failed { Step::Failed } else { Step::Done };
    let _ = tx.send(Message::Step { index, step, reports });
    !failed
}

fn applied(setup: &Setup, tx: &Sender<Message>, queued: bool, show: Option<String>, errors: &[Report]) {
    let log = if errors.is_empty() { None } else { write_install_log(&setup.settings_dir, errors).ok() };
    let installed = Inventory::read(setup);
    let _ = tx.send(Message::Applied { queued, installed, show, log });
}

fn apply(setup: &Setup, queue: &[Pending], cancel: &AtomicBool, tx: &Sender<Message>) {
    let (mut manager, _) = setup.manager();
    let mut cached: Vec<String> = Vec::new();
    let mut errors = Vec::new();
    let mut show = None;
    for (index, action) in queue.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            for later in index..queue.len() {
                let _ = tx.send(Message::Step { index: later, step: Step::Cancelled, reports: vec![Report::Info("Cancelled by you.".to_owned())] });
            }
            break;
        }
        let _ = tx.send(Message::Step { index, step: Step::Running, reports: Vec::new() });
        let outcome: Result<Vec<Report>, String> = match action.kind {
            Kind::Uninstall => Ok(manager.uninstall(&action.package.identifier)),
            Kind::Install | Kind::Update => {
                let ready = cached.contains(&action.repository_id) || manager.cache_repository(&action.repository_id).map(|_| cached.push(action.repository_id.clone())).map_err(|e| e.to_string()).is_ok();
                if ready {
                    let mut latest = (0u64, 0u64);
                    let mut last_sent = std::time::Instant::now();
                    let outcome = manager
                        .download_and_install_with_progress(&action.repository_id, &action.package.identifier, &action.version, action.kind == Kind::Update, Some(cancel), &mut |done, total| {
                            latest = (done, total.unwrap_or(0));
                            if latest.1 > MIN_SHOWN_DOWNLOAD && last_sent.elapsed() >= REPORT_EVERY {
                                last_sent = std::time::Instant::now();
                                let _ = tx.send(Message::Bytes { downloaded: done, total: latest.1 });
                            }
                        });
                    if matches!(outcome, Err(kelvin_engine::project::pcm::PcmError::Cancelled)) {
                        let _ = tx.send(Message::Step { index, step: Step::Cancelled, reports: Vec::new() });
                        continue;
                    }
                    if outcome.is_ok() && latest.1 > MIN_SHOWN_DOWNLOAD {
                        let _ = tx.send(Message::Bytes { downloaded: latest.1, total: latest.1 });
                    }
                    outcome.map_err(|e| e.to_string())
                } else {
                    Err(format!("Unable to read the repository '{}'.", action.repository_name))
                }
            }
        };
        if finish_step(&manager, tx, index, outcome, &mut errors) && queue.len() == 1 && action.kind != Kind::Uninstall && preflight::is_plugin(&action.package) {
            show = Some(action.package.identifier.clone());
        }
    }
    setup.update_library_tables();
    applied(setup, tx, true, show, &errors);
}

fn install_file(setup: &Setup, path: &Path, cancel: &AtomicBool, tx: &Sender<Message>) {
    let bytes = std::fs::read(path);
    if cancel.load(Ordering::Relaxed) {
        let _ = tx.send(Message::Step { index: 0, step: Step::Cancelled, reports: vec![Report::Info("Cancelled by you.".to_owned())] });
        applied(setup, tx, false, None, &[]);
        return;
    }
    let (mut manager, _) = setup.manager();
    let _ = tx.send(Message::Step { index: 0, step: Step::Running, reports: Vec::new() });
    let outcome = bytes.map_err(|error| format!("The package archive could not be opened: {error}. Download it again.")).and_then(|bytes| manager.install_from_file(&bytes).map_err(|e| e.to_string()));
    let mut show = None;
    let mut errors = Vec::new();
    let result = outcome.map(|(package, _, reports)| {
        if preflight::is_plugin(&package) { show = Some(package.identifier); }
        reports
    });
    if !finish_step(&manager, tx, 0, result, &mut errors) { show = None; }
    setup.update_library_tables();
    applied(setup, tx, false, show, &errors);
}

pub fn spawn(pcm: &mut Pcm, job: Job) {
    let (tx, rx): (Sender<Message>, Receiver<Message>) = channel();
    pcm.inbox = Some(rx);
    let setup = pcm.setup.clone();
    let local = pcm.installed.trust.is_none() || matches!(job, Job::Load { discard: true, .. });
    let wake = pcm.wake.clone();
    let dispatch = move || match job {
        Job::Load { repository, discard } => {
            if local {
                let _ = tx.send(Message::Local(Inventory::read(&setup)));
            }
            let Some(repository) = repository else { return };
            let (mut manager, messages) = setup.manager();
            let (result, reports) = load(&mut manager, &repository, discard, messages);
            let icons = if result.is_ok() { super::decode_icons(&manager.repository_package_icons(&repository)) } else { HashMap::new() };
            let _ = tx.send(Message::Loaded { repository, result, reports, icons });
        }
        Job::Apply(queue, cancel) => apply(&setup, &queue, &cancel, &tx),
        Job::InstallFile(path, cancel) => install_file(&setup, &path, &cancel, &tx),
        Job::Fetch(url) => {
            let result = ContentManager::fetch_repository(&url).map(|repository| repository.name).map_err(|e| e.to_string());
            let _ = tx.send(Message::Fetched { url, result });
        }
    };
    if rune::is_headless() || cfg!(test) {
        dispatch();
    } else {
        kelvin_engine::threads::run_on_thread_or_here("kelvin-pcm", move || {
            dispatch();
            if let Some(wake) = wake { wake(); }
        });
    }
}

pub fn download_to(url: &str, hash: Option<&str>, path: &Path) -> Result<(), String> {
    let bytes = download(url, DOWNLOAD_LIMIT).map_err(|e| e.to_string())?;
    if hash.is_some_and(|expected| expected != sha256_hex(&bytes)) {
        return Err("Integrity of the downloaded package could not be verified, the hash does not match. The file is not kept.".to_owned());
    }
    std::fs::write(path, bytes).map_err(|error| format!("'{}' could not be written: {error}. Check the folder permissions.", path.display()))
}

pub fn poll(s: &mut State) -> bool {
    let side = super::recovery::drain(s);
    if s.pcm.as_ref().is_none_or(|pcm| pcm.inbox.is_none()) {
        return side;
    }
    drain(s) | side
}

pub fn drain(s: &mut State) -> bool {
    let mut changed = false;
    let mut reload = false;
    loop {
        let Some(pcm) = s.pcm.as_mut() else { return changed };
        let Some(inbox) = pcm.inbox.as_ref() else { break };
        let message = match inbox.try_recv() {
            Ok(message) => message,
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                pcm.inbox = None;
                break;
            }
        };
        changed = true;
        match message {
            Message::Local(installed) => {
                pcm.installed = installed;
                if pcm.category == Category::Installed && pcm.selected.is_none() {
                    pcm.select_first();
                }
            }
            Message::Loaded { repository, result, reports, icons } => {
                if pcm.repositories.get(pcm.selected_repository).is_some_and(|(id, ..)| *id == repository) {
                    pcm.loading = false;
                    match result {
                        Ok(rows) => {
                            pcm.repository_rows = rows;
                            pcm.repository_icons = icons;
                            pcm.status = reports.iter().find_map(|r| match r {
                                Report::Error(text) => Some((text.clone(), true)),
                                Report::Info(_) => None,
                            });
                            let known = pcm.selected.as_deref().is_some_and(|id| pcm.rows().iter().any(|row| row.package.identifier == id));
                            if !known {
                                pcm.select_first();
                            }
                        }
                        Err(message) => {
                            pcm.repository_rows.clear();
                            pcm.status = Some((message, true));
                        }
                    }
                }
            }
            Message::Bytes { downloaded, total } => {
                if let Some(progress) = pcm.progress.as_mut() {
                    progress.download_total = total;
                    progress.downloaded = downloaded.min(total);
                }
            }
            Message::Step { index, step, reports } => {
                if let Some(progress) = pcm.progress.as_mut() {
                    if step == Step::Running {
                        progress.downloaded = 0;
                        progress.download_total = 0;
                    }
                    if let Some(entry) = progress.steps.get_mut(index) {
                        entry.1 = step;
                    }
                    progress.reports.extend(reports);
                }
            }
            Message::Applied { queued, installed, show, log } => {
                pcm.installed = installed;
                if let Some(progress) = pcm.progress.as_mut() {
                    if queued {
                        let mut steps = progress.steps.iter();
                        pcm.pending.retain(|_| steps.next().is_some_and(|(_, step)| matches!(step, Step::Cancelled | Step::Failed)));
                    }
                    progress.finished = true;
                    pcm.failed_log = log;
                }
                if let Some(identifier) = show {
                    pcm.progress = None;
                    pcm.filter = rune::TextEdit::new("");
                    pcm.category = Category::Installed;
                    pcm.select(&identifier);
                } else if pcm.selected_row().is_none() {
                    pcm.select_first();
                }
                reload = true;
            }
            Message::Fetched { url, result } => super::manage::fetched(pcm, &url, result),
        }
    }
    if reload && s.pcm.is_some() {
        s.pcm_load(false);
    }
    changed
}

pub fn queue_fetch(pcm: &mut Pcm, url: String) {
    spawn(pcm, Job::Fetch(url));
}
