use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{TryRecvError, channel};

use kelvin_api::plugin::{python_environments_path, setup, setup_log_path};
use kelvin_engine::project::pcm::{held_packages, trust_package};

use super::preflight::{Installed, Probe};
use super::{Kind, Pcm, panel};
use crate::shell::State;
use crate::shell::feedback;

const TRUSTING: &str = "Saving trust…";
const LOADING: &str = "Loading plugins…";

pub enum Side {
    Probe(Probe, Option<u32>),
    Trust(Result<BTreeSet<String>, String>),
    Wx(Result<(), String>, Probe, Option<PathBuf>),
    Setup(Vec<(String, Installed)>),
}

pub fn saving(pcm: &Pcm) -> bool {
    pcm.working == Some(TRUSTING)
}

fn background(pcm: &mut Pcm, job: impl FnOnce() -> Side + Send + 'static) {
    let (tx, rx) = channel();
    pcm.side.push(rx);
    let wake = pcm.wake.clone();
    let run = move || {
        if tx.send(job()).is_ok() && let Some(wake) = wake {
            wake();
        }
    };
    if host_is_live() {
        kelvin_engine::threads::run_on_thread_or_here("kelvin-pcm-setup", run);
    } else {
        run();
    }
}

fn host_is_live() -> bool {
    !rune::is_headless() && !cfg!(test)
}

pub fn start_probe(pcm: &mut Pcm, interpreter: PathBuf) {
    if host_is_live() {
        background(pcm, move || Side::Probe(setup::probe(&interpreter), setup::java_major_version()));
    }
}

pub fn drain(s: &mut State) -> bool {
    let Some(pcm) = s.pcm.as_mut() else { return false };
    let mut changed = false;
    let mut reload = false;
    pcm.side.retain(|side| {
        let result = side.try_recv();
        if matches!(result, Err(TryRecvError::Empty)) { return true; }
        changed = true;
        match result {
            Ok(Side::Probe(probe, java)) => {
                pcm.probe = Some(probe);
                pcm.java = java;
            }
            Ok(Side::Trust(Ok(held))) => {
                pcm.installed.trust = Some(Ok(held));
                pcm.status = Some(("Plugin trusted.".into(), false));
                pcm.working = None;
                reload = host_is_live();
            }
            Ok(Side::Trust(Err(error))) => {
                pcm.working = None;
                pcm.status = Some((format!("Could not save trust. {error}"), true));
            }
            Ok(Side::Wx(result, probe, log)) => {
                pcm.working = None;
                pcm.probe = Some(probe);
                pcm.status = Some(match result {
                    Ok(()) => {
                        reload = true;
                        ("wxPython is installed.".to_owned(), false)
                    }
                    Err(why) => {
                        pcm.failed_log = log;
                        (why, true)
                    }
                });
            }
            Ok(Side::Setup(plugins)) => {
                if pcm.working == Some(LOADING) { pcm.working = None; }
                for (identifier, installed) in plugins {
                    if let Some(entry) = pcm.installed.plugins.get_mut(&identifier) {
                        *entry = installed;
                    }
                }
            }
            Err(_) => {
                pcm.working = None;
                pcm.status = Some(("Setup stopped unexpectedly. Try again.".into(), true));
            }
        }
        false
    });
    if reload {
        pcm.working = Some(LOADING);
        s.refresh_plugins();
    }
    changed
}

impl State {
    pub fn pcm_plugins_loaded(&mut self) {
        let Some(pcm) = self.pcm.as_mut() else { return };
        let root = pcm.setup.third_party.clone();
        let plugins: Vec<_> = pcm.installed.plugins.keys().cloned().collect();
        background(pcm, move || Side::Setup(plugins.into_iter().filter_map(|id| {
            setup::scan(&root, &id).map(|plugin| (id, plugin))
        }).collect()));
    }

    pub fn pcm_trust(&mut self) {
        let pcm = panel(self);
        let Some(identifier) = pcm.selected.clone() else { return };
        if pcm.working.is_some() || !pcm.installed.held(&identifier) || pcm.installed_plugin().is_none() {
            return;
        }
        pcm.working = Some(TRUSTING);
        let settings = pcm.setup.settings_dir.clone();
        background(pcm, move || Side::Trust(trust_package(&settings, &identifier)
            .and_then(|()| held_packages(&settings)).map_err(|e| e.to_string())));
        drain(self);
    }

    pub fn pcm_view_files(&mut self) {
        if let Some(installed) = panel(self).installed_plugin() {
            crate::project_manager::files::launch(&installed.folder);
        }
    }

    pub fn pcm_open_log(&mut self) {
        if let Some(log) = &panel(self).failed_log {
            crate::project_manager::files::launch(log);
        }
    }

    pub fn pcm_open_setup_log(&mut self) {
        let identifier = panel(self).installed_plugin().and_then(|installed| installed.ipc_identifier.clone());
        match identifier.zip(python_environments_path()) {
            Some((identifier, environments)) => crate::project_manager::files::launch(&setup_log_path(&environments, &identifier)),
            None => self.say(feedback::Kind::Refusal { near: None }, super::TITLE, "There is no setup log for this plugin."),
        }
    }

    pub fn pcm_repair(&mut self) {
        let pcm = panel(self);
        let Some(row) = pcm.selected_row().cloned() else { return };
        if !row.current.is_empty() {
            let version = row.current.clone();
            self.pcm_queue(&row, Kind::Update, &version);
        }
    }

    pub fn pcm_install_wx(&mut self) {
        let base = self.python_interpreter();
        let pcm = panel(self);
        if pcm.working.is_some() || !pcm.offer_wx || !host_is_live() {
            return;
        }
        pcm.working = Some("Installing wxPython…");
        let environment = kelvin_plugins::private_environment();
        let log = pcm.setup.settings_dir.join("pcm-install.log");
        background(pcm, move || {
            let program = kelvin_plugins::environment_program(&environment);
            let result = setup::install_wx(&environment, &program, &base, &log);
            let probe = setup::probe(if program.is_file() { &program } else { &base });
            Side::Wx(result, probe, log.is_file().then_some(log))
        });
    }

    pub fn pcm_retry_setup(&mut self) {
        let pcm = panel(self);
        if pcm.working.is_some() || !host_is_live() || !matches!(&pcm.installed.trust, Some(Ok(held)) if pcm.selected.as_ref().is_some_and(|id| !held.contains(id))) {
            return;
        }
        pcm.working = Some(LOADING);
        self.refresh_plugins();
    }
}
