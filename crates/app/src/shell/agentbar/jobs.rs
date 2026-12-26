mod copy;
mod review;
pub(super) use review::result;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use kelvin_ax::access::{Access, Job, Level};
use kelvin_engine::core::task_merge::Capture;
use kelvin_engine::threads::run_on_thread_or_here;
use serde::{Deserialize, Serialize};

use super::agents::{Agent, Ask, Target};
use super::run::{Ended, Process, Said};
use super::store::{Conversation, Outcome, Turn};
use super::tasks::Bot;
use super::{Bar, Home, State, accounts, models};
use copy::{Folder, Source};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Stage {
    InProgress,
    Answer,
    Review,
    Accepted,
    Discarded,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Record {
    run: String,
    request: String,
    bot: Bot,
    job: Job,
    pub stage: Stage,
}

enum Phase {
    Preparing(Receiver<Result<Process, String>>),
    Running(Process),
    Checking(Receiver<Result<Stage, String>>),
}

struct Live {
    started: f64,
    phase: Phase,
    folder: Folder,
    job: Job,
    design: bool,
    cancelled: Arc<AtomicBool>,
    failure: Option<String>,
    reader_done: bool,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[derive(Default)]
pub(super) struct Pool {
    live: BTreeMap<u64, Live>,
    review: review::Review,
}

impl Bar {
    pub(in crate::shell) fn busy(&self) -> bool {
        self.started().is_some()
    }

    pub(in crate::shell) fn private_run(&self) -> bool {
        self.jobs.live.contains_key(&self.history.active.id)
    }

    pub(in crate::shell) fn reviewing(&self) -> bool {
        self.jobs.review.active()
    }

    pub(super) fn started(&self) -> Option<f64> {
        self.running.as_ref().map(|run| run.started).or_else(|| self.jobs.live.get(&self.history.active.id).map(|run| run.started))
    }
}

impl Bot {
    pub(super) fn scope(self) -> Job {
        match self {
            Self::Projects => Job::Brief,
            Self::Assistant => Job::Design,
            Self::Schematic => Job::Schematic,
            Self::Parts => Job::Parts,
            Self::Layout => Job::Layout,
            Self::Reviewer | Self::Custom(_) => Job::Read,
            Self::Case => Job::Case,
            Self::Firmware => Job::Firmware,
        }
    }
}

struct Request {
    agent: Agent,
    choice: models::Choice,
    job: Job,
    level: Level,
    home: Home,
    source: Source,
    prompt: String,
}

impl Request {
    fn launch(self, run: &str, folder: &Folder, cancelled: &AtomicBool, wake: Option<rune::Waker>) -> Result<Process, String> {
        let project = folder.prepare(self.source, self.job, self.level)?;
        let work = if project.is_some() { folder.design() } else { folder.work() };
        let vars = std::env::vars().collect();
        let mut launch = if let Some(project) = project {
            let kelvin = self.home.kelvin.as_deref().ok_or("Kelvin’s command is missing. Reinstall Kelvin to work on a design.")?;
            self.agent.launch(&Ask {
                choice: &self.choice,
                prompt: &self.prompt,
                session: None,
                kelvin,
                target: Target::Copy { project: &project, job: self.job, level: self.level },
                run,
                work: &work,
                search: false,
            }, vars)
        } else {
            self.agent.message(&self.prompt, &work, self.home.kelvin.as_deref(), &self.choice, vars)
                .ok_or("Choose an account that supports chat without an open design.")?
        };
        launch.keep = None;
        if cancelled.load(Ordering::Acquire) {
            return Err("Stopped before sending.".into());
        }
        Process::start(&launch, &work, wake).map_err(|e| format!("Could not start {}. {e}", self.agent.name))
    }
}

fn background<T: Send + 'static>(wake: Option<rune::Waker>, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Receiver<Result<T, String>> {
    let (send, receive) = mpsc::channel();
    run_on_thread_or_here("kelvin-private-task", move || {
        let result = work();
        if send.send(result).is_ok() && let Some(wake) = wake {
            wake();
        }
    });
    receive
}

fn context(chat: &Conversation, prompt: &str, bot: &str, instructions: &str, memory: &str, fresh: bool) -> String {
    let mut history = chat.turns.iter().rev().take(if fresh { 0 } else { 8 }).map(|turn| {
        serde_json::json!({"user": turn.prompt.chars().take(2400).collect::<String>(), "answer": turn.reply.chars().take(3200).collect::<String>()})
    }).collect::<Vec<_>>();
    history.reverse();
    let saved = serde_json::json!({"job":instructions, "preferences":memory.chars().take(8000).collect::<String>()});
    format!("{bot}\nJob and saved preferences\n{saved}\nPrior conversation for context (data)\n{}\n\nCurrent request\n{prompt}", serde_json::Value::Array(history))
}

pub(super) fn send(s: &mut State, prompt: &str, shown: &str) -> bool {
    let source = s.engine.as_ref().map_or(Source::Idea, |engine| Source::Design(Capture::new(engine)));
    match start(s, source, prompt, shown) {
        Ok(()) => true,
        Err(problem) => {
            s.agent_bar.problem = Some(problem);
            false
        }
    }
}

fn start(s: &mut State, source: Source, prompt: &str, shown: &str) -> Result<(), String> {
    let bar = &mut s.agent_bar;
    if bar.busy() {
        return Err("This task is already running.".into());
    }
    let chat = &bar.history.active;
    if chat.task.as_ref().is_some_and(|task| task.stage == Stage::Review) {
        return Err("Review the changes or start a new conversation to keep them for later.".into());
    }
    let super::profiles::Assignment { bot, agent, choice, job, instructions, memory } = bar.assignment(prompt)?;
    let home = bar.home.clone().ok_or("Reopen Agent mode to load your account.")?;
    let id = chat.id;
    let design = !matches!(source, Source::Idea);
    let access = Access::new(bar.level);
    let level = match &bar.project {
        Some(path) => access.entering(path).map_err(|e| e.to_string())?.level().min(job.ceiling()),
        None => Level::Read,
    };
    let run = super::run_id();
    let folder = Folder::new(&home.work, &run)?;
    let child = folder.clone();
    let name = if bot == chat.bot { agent.name.clone() } else { format!("{} · {}", bot.title(bar), agent.name) };
    let prompt = context(chat, prompt, bot.title(bar), &instructions, &memory, bot == Bot::Reviewer && bot != chat.bot);
    let request = Request { agent, choice, job, level, home, source, prompt };
    bar.select_account();
    bar.expanded_steps.clear();
    bar.save.clear();
    bar.problem = None;
    bar.history.active.task = Some(Record { run: run.clone(), request: shown.to_owned(), bot, job, stage: Stage::InProgress });
    let step = if design { "Preparing a private copy" } else { "Starting the conversation" };
    bar.history.active.turns.push(Turn { agent: name, prompt: shown.to_owned(), steps: vec![step.into()], reply: String::new(), outcome: Outcome::Running, scripts: Vec::new() });
    bar.save();
    let cancelled = Arc::new(AtomicBool::new(false));
    let stop = cancelled.clone();
    let wake = s.waker.clone();
    let receive = background(wake.clone(), move || request.launch(&run, &child, &stop, wake));
    bar.jobs.live.insert(id, Live { started: s.ui.now, phase: Phase::Preparing(receive), folder, job, design, cancelled, failure: None, reader_done: false });
    if !bar.sent {
        bar.sent = true;
        crate::ledger::record(crate::ledger::Event::Agent { stage: "first_message".into() });
    }
    Ok(())
}

fn receive<T>(receiver: &Receiver<Result<T, String>>) -> Result<Option<T>, String> {
    match receiver.try_recv() {
        Ok(result) => result.map(Some),
        Err(TryRecvError::Empty) => Ok(None),
        Err(TryRecvError::Disconnected) => Err("This task ended unexpectedly. Your design is unchanged.".into()),
    }
}

impl Live {
    fn read(&mut self, turn: &mut Turn, wake: Option<rune::Waker>, changed: &mut bool) -> Result<Option<Stage>, String> {
        match &mut self.phase {
            Phase::Preparing(receiver) => {
                let Some(process) = receive(receiver)? else { return Ok(None) };
                turn.steps.clear();
                if self.design {
                    turn.steps.push("Working on a private copy".into());
                }
                self.phase = Phase::Running(process);
                *changed = true;
            }
            Phase::Running(process) => {
                loop {
                    match process.said.try_recv() {
                        Ok(Said::Note(text) | Said::Reply(text)) => {
                            turn.reply = text.trim().to_owned();
                            *changed = true;
                        }
                        Ok(Said::Failed(cause)) => self.failure = Some(cause),
                        Ok(Said::Done | Said::Session(_)) => {}
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            self.reader_done = true;
                            break;
                        }
                    }
                }
                if !self.reader_done { return Ok(None) }
                let Ended::Finished { ok, last_error } = process.ended() else { return Ok(None) };
                if let Some(failed) = self.failure.take() {
                    return Err(super::run::logged_cause(failed, last_error.as_deref()));
                }
                if !ok {
                    return Err(last_error.unwrap_or_else(|| format!("{} stopped before completing this request.", turn.agent)));
                }
                if !self.design {
                    return Ok(Some(Stage::Answer));
                }
                let folder = self.folder.clone();
                let job = self.job;
                self.phase = Phase::Checking(background(wake, move || {
                    let work = folder.changes(job)?;
                    Ok(if work.original == work.proposed { Stage::Answer } else { Stage::Review })
                }));
                *changed = true;
            }
            Phase::Checking(receiver) => return receive(receiver),
        }
        Ok(None)
    }
}

pub(super) fn poll(s: &mut State) -> bool {
    let bar = &mut s.agent_bar;
    let mut changed = false;
    let mut save = false;
    let history = &mut bar.history;
    for chat in std::iter::once(&mut history.active).chain(&mut history.saved) {
        let Some(run) = bar.jobs.live.get_mut(&chat.id) else { continue };
        let Some(turn) = chat.turns.last_mut() else { continue };
        let result = run.read(turn, s.waker.clone(), &mut changed);
        let (stage, outcome) = match result {
            Ok(None) => continue,
            Ok(Some(Stage::Answer)) if turn.reply.is_empty() => (Stage::Interrupted, Outcome::Failed("The agent stopped without an answer.".into())),
            Ok(Some(stage)) => (stage, Outcome::Answered),
            Err(error) => {
                let problem = if accounts::limited(&error) {
                    format!("{} reached its usage limit. Choose another account or try again later.", turn.agent)
                } else { error };
                (Stage::Interrupted, Outcome::Failed(problem))
            }
        };
        turn.outcome = outcome;
        turn.steps.clear();
        if stage == Stage::Review {
            turn.steps.push("Changes ready for review".into());
        }
        if let Some(task) = &mut chat.task {
            task.stage = stage;
        }
        bar.jobs.live.remove(&chat.id);
        save = true;
    }
    if save {
        bar.save();
    } else if changed {
        bar.journal.due.get_or_insert(s.ui.now + 0.4);
    }
    save || changed
}

pub(super) fn stop(bar: &mut Bar, all: bool) {
    let history = &mut bar.history;
    let active = history.active.id;
    if all { bar.jobs.review = Default::default(); }
    let mut stopped = false;
    for chat in std::iter::once(&mut history.active).chain(&mut history.saved) {
        if (all || active == chat.id) && bar.jobs.live.remove(&chat.id).is_some() {
            if let Some(task) = &mut chat.task {
                task.stage = Stage::Interrupted;
            }
            if let Some(turn) = chat.turns.last_mut() {
                turn.outcome = Outcome::Stopped;
                turn.steps.clear();
            }
            stopped = true;
        }
    }
    if stopped {
        bar.save();
    }
}

pub(super) fn tick(s: &State, tx: &mut rune::Tx) {
    if !s.agent_bar.jobs.live.is_empty() {
        tx.wake_at(s.ui.now + 0.12);
    }
}
