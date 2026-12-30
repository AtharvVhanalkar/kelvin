use super::*;
use crate::shell::keymap::{self, Keymap};

pub(super) enum Next {
    Continue,
    Run(Action),
    Demo(PathBuf, Instant),
}

impl Next {
    pub(super) fn open(self, s: &mut State, again: bool) {
        match self {
            Self::Continue => {}
            Self::Run(action) => s.run(action),
            Self::Demo(path, _) if again => crate::project_manager::open(s, &path, false),
            Self::Demo(path, pressed) => crate::receipt::first_open(s, &path, pressed, None, false),
        }
    }
}

pub(super) struct Started {
    next: Next,
    keymap: Option<Keymap>,
    failures: Vec<String>,
    mode: Result<(), String>,
}

impl Started {
    pub(super) fn finish(self, s: &mut State) {
        let open = run(s);
        let (again, agent_mode, talk) = (open.reopened(), open.agent_mode, open.talk);
        if let Err(error) = self.mode {
            s.say(Kind::SaveFailed, "AI setting was not saved", error);
        } else {
            s.ui.agent_mode = agent_mode;
            s.ui.talk = talk;
        }
        if !self.failures.is_empty() {
            s.say(Kind::Refusal { near: None }, "Some files were not written", self.failures.join("\n"));
        }
        if let Some(keymap) = self.keymap {
            s.keymap = keymap;
        }
        s.load_app_settings();
        s.close_first_run();
        if !again { crate::shell::agentbar::after_setup(s); }
        self.next.open(s, again);
    }
}

impl State {
    pub fn first_run_start_fresh(&mut self) {
        self.start_fresh(Next::Continue);
    }

    pub(super) fn start_fresh(&mut self, next: Next) {
        let open = run(self);
        if open.busy() {
            return;
        }
        let (dir, environment, tables, fresh) = (open.dir.clone(), open.environment.clone(), !open.missing.is_empty(), open.needs_settings);
        let (agent_mode, talk, improve) = (open.agent_mode, open.talk, open.improve);
        if !open.ai && self.ui.ai && !crate::ai_switch::apply(self, false) {
            return;
        }
        let previous = self.keymap.preset;
        let settings = keymap::session_settings_dir();
        self.prepare_first_run(move || {
            let mode = crate::ai_switch::save_mode(None, agent_mode, talk);
            if improve != crate::usage::choices(&dir).1 {
                crate::usage::save(&dir, "improve", improve);
            }
            apply_settings_defaults(&dir);
            let failures = if tables { apply_library_defaults(&dir, &environment) } else { Vec::new() };
            let keymap = fresh.then(|| {
                let keys = Keymap::select(Preset::Kelvin, settings.as_deref(), previous);
                ledger::record(Event::Keymap { preset: "kelvin".to_owned(), custom_keys: 0 });
                keys
            });
            ledger::record(Event::StartedFresh);
            follow_system_by_default(&dir);
            Prepared::Fresh(Started { next, keymap, failures, mode })
        });
    }
}
