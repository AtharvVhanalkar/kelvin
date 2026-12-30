use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
use kelvin_ax::programs::{agents::Like, install};
use super::{State, programs};

#[derive(Default)]
pub(super) struct Setup {
    checked: bool,
    path: Option<String>,
    worker: Option<Worker>,
    pub(super) installing: Option<Like>,
    pub(super) installed: Option<Like>,
    pub(super) failed: Option<(Like, String)>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    result: mpsc::Receiver<Result<(Option<String>, Vec<PathBuf>), String>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() { let _ = thread.join(); }
    }
}

pub(super) fn start(s: &mut State, like: Option<Like>) {
    let setup = &mut s.bots.setup;
    if setup.worker.is_some() || kelvin_engine::offline::network_is_forbidden() { return; }
    setup.checked = true;
    let path = setup.path.clone();
    let wake = s.waker.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    let (send, result) = mpsc::channel();
    let thread = std::thread::Builder::new().name("kelvin-agent-setup".into()).spawn(move || {
        let path = if like.is_none() { install::login_path(&cancel) } else { path };
        let dirs = match like {
            Some(agent) => install::install(agent, path.as_deref(), &cancel),
            None => Ok(install::dirs(path.as_deref())),
        };
        if send.send(dirs.map(|dirs| (path, dirs))).is_ok() && let Some(wake) = wake { wake(); }
    });
    match thread {
        Ok(thread) => {
            setup.worker = Some(Worker { stop, result, thread: Some(thread) });
            setup.installing = like;
            setup.failed = None;
        }
        Err(error) => setup.failed = like.map(|like| (like, format!("Could not start the installer. {error}"))),
    }
}

pub(super) fn stop(s: &mut State) {
    if let Some(worker) = &s.bots.setup.worker { worker.stop.store(true, Ordering::Relaxed); }
}

pub(super) fn busy(s: &State) -> bool {
    s.bots.setup.worker.is_some()
}

pub(super) fn poll(s: &mut State) -> bool {
    if !s.bots.setup.checked && s.agent_bar.home.is_some() && !kelvin_engine::offline::network_is_forbidden() {
        start(s, None);
        return true;
    }
    let setup = &mut s.bots.setup;
    let Some(worker) = &setup.worker else { return false };
    let result = match worker.result.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(_) => Err("The installer closed unexpectedly.".into()),
    };
    let cancelled = worker.stop.load(Ordering::Relaxed);
    setup.worker = None;
    let like = setup.installing.take();
    if cancelled { return true; }
    match result {
        Err(error) => setup.failed = like.map(|like| (like, error)),
        Ok((path, dirs)) => {
            setup.path = path;
            if let Some(home) = &mut s.agent_bar.home {
                home.dirs.clone_from(&dirs);
                if !s.agent_bar.busy() { s.agent_bar.scan(); }
            }
            if let Some(home) = &mut s.bots.store.home {
                home.dirs = dirs;
                programs::scan(s);
            }
            if let Some(like) = like {
                s.bots.setup.installed = Some(like);
                s.bots.places.installed(like);
            }
        }
    }
    true
}
