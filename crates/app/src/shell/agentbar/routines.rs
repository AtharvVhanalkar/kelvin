use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{SystemTime, UNIX_EPOCH};

use kelvin_ax::bots::{Bot as Profile, Schedule};
use kelvin_engine::vcs::Repo;

use super::tasks::Bot;
use super::{Home, State, jobs};

#[derive(Default)]
pub(super) struct Watch {
    next: f64,
    project: Option<PathBuf>,
    reading: Option<Receiver<Result<Vec<Due>, String>>>,
}

struct Due {
    profile: Profile,
    commit: Option<String>,
}

fn time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub(super) fn refresh(s: &mut State) {
    let watch = &mut s.agent_bar.routines;
    watch.next = 0.0;
    watch.reading = None;
}

fn head(project: &Path) -> Result<String, String> {
    let git = Repo::discover(project.parent().unwrap_or(project)).map_err(|_| "Open a project in a Git repository to run after each commit.")?;
    let id = git.current_hash(false);
    if !matches!(id.len(), 40 | 64) {
        return Err("Commit the project once to start this schedule.".into());
    }
    Ok(id)
}

fn check(home: Home, project: PathBuf) -> Result<Vec<Due>, String> {
    let library = home.library();
    let profiles = library.list().map_err(|e| e.to_string())?;
    let mut due = Vec::new();
    let now = time();
    let mut latest = None;
    for profile in profiles {
        if profile.schedule == Schedule::Manual || profile.project.as_ref() != Some(&project) || profile.account.is_none() || profile.effective_job().is_none() {
            continue;
        }
        let commit = if profile.schedule == Schedule::AfterCommit {
            Some(latest.get_or_insert_with(|| head(&project)).clone()?)
        } else { None };
        if library.due(&profile, now, commit.as_deref()).map_err(|e| e.to_string())? {
            due.push(Due { profile, commit });
        }
    }
    Ok(due)
}

fn launch(s: &mut State, due: Vec<Due>) -> Result<(), String> {
    if due.is_empty() { return Ok(()) }
    if !s.agent_bar.journal.loaded || s.agent_bar.project != super::project_of(s) {
        super::follow_project(s);
    }
    s.agent_bar.scan();
    let library = s.agent_bar.home.as_ref().ok_or("Missing account settings.")?.library();
    let mut problems = Vec::new();
    for Due { profile, commit } in due {
        let bot = Bot::from_id(&profile.id).ok_or("Invalid scheduled bot.")?;
        if profile != bot.profile(&s.agent_bar)? || profile.project != s.agent_bar.project {
            continue;
        }
        let busy = s.agent_bar.history.chats().any(|chat| chat.task.as_ref().is_some_and(|task| task.bot == bot && task.stage == jobs::Stage::InProgress));
        if busy { continue }
        let now = time();
        if !library.due(&profile, now, commit.as_deref()).map_err(|e| e.to_string())? { continue }
        let label = match commit.as_deref() {
            Some(id) => format!("Check the project after commit {}", &id[..8]),
            None => "Weekly check".to_owned(),
        };
        if let Err(error) = jobs::scheduled(s, bot, &label, profile, commit) {
            problems.push(error);
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn enabled(s: &State) -> bool {
    crate::ai_switch::on(s) && !kelvin_engine::offline::network_is_forbidden() && s.first_run.is_none() && s.engine.as_ref().is_some_and(|engine| engine.project.is_some())
}

pub(super) fn poll(s: &mut State) -> bool {
    if !enabled(s) { return false }
    let Some(project) = s.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| &project.path) else { return false };
    let bar = &mut s.agent_bar;
    let watch = &mut bar.routines;
    if watch.project.as_ref() != Some(project) {
        watch.project = Some(project.clone());
        watch.reading = None;
        watch.next = 0.0;
    }
    if let Some(receive) = &watch.reading {
        let result = match receive.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("Could not check bot schedules.".to_owned()),
            Ok(result) => result,
        };
        watch.reading = None;
        let changed = !result.as_ref().is_ok_and(|due| due.is_empty());
        if let Err(error) = result.and_then(|due| launch(s, due)) {
            s.agent_bar.problem = Some(error);
        }
        return changed;
    }
    if s.ui.now < watch.next { return false }
    watch.next = s.ui.now + 30.0;
    let (send, receive) = channel();
    watch.reading = Some(receive);
    let project = project.clone();
    let home = bar.home.get_or_insert_with(Home::of_this_computer).clone();
    let wake = s.waker.clone();
    kelvin_engine::threads::run_on_thread_or_here("kelvin-bot-schedules", move || {
        if send.send(check(home, project)).is_ok() && let Some(wake) = wake { wake(); }
    });
    false
}

pub(super) fn tick(s: &State, tx: &mut rune::Tx) {
    if enabled(s) {
        tx.wake_at(s.agent_bar.routines.next.max(s.ui.now + 0.1));
    }
}
