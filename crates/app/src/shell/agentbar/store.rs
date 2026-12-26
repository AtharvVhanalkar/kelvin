use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::agents::session_id_ok;
use super::super::model::AgentMode;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Running,
    Answered,
    Stopped,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub agent: String,
    pub prompt: String,
    pub steps: Vec<String>,
    pub reply: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub(in crate::shell) bot: super::tasks::Bot,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub draft: String,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub sessions: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, super::models::Choice>,
    #[serde(default)]
    pub turns: Vec<Turn>,
    #[serde(default)]
    pub mode: AgentMode,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct History {
    pub project: String,
    #[serde(flatten)]
    pub active: Conversation,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved: Vec<Conversation>,
    #[serde(skip)]
    blocked: Option<String>,
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

pub fn key_of(project: &Path) -> String {
    let canonical = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let stem = project.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{stem}-{:016x}", fnv(&canonical.to_string_lossy()))
}

pub fn file_for(store: &Path, project: &Path) -> PathBuf {
    store.join(format!("{}.json", key_of(project)))
}

pub fn carry(store: &Path, from: &Path, to: &Path) -> std::io::Result<()> {
    let old = file_for(store, from);
    if !old.is_file() {
        return Ok(());
    }
    let (mut conversation, problem) = History::load(&old, from);
    if let Some(problem) = problem {
        return Err(std::io::Error::other(problem));
    }
    conversation.project = to.to_string_lossy().into_owned();
    conversation.save(&file_for(store, to))
}

impl History {
    pub fn chats(&self) -> impl Iterator<Item = &Conversation> {
        std::iter::once(&self.active).chain(&self.saved)
    }

    pub fn load(file: &Path, project: &Path) -> (Self, Option<String>) {
        let mut fresh = Self { project: project.to_string_lossy().into_owned(), ..Self::default() };
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (fresh, None),
            Err(error) => {
                let problem = format!("Cannot open {}. Chats will stay in memory. {error}", file.display());
                fresh.blocked = Some(problem.clone());
                return (fresh, Some(problem));
            }
        };
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(mut history) => {
                for chat in std::iter::once(&mut history.active).chain(&mut history.saved) {
                    chat.sessions.retain(|_, id| session_id_ok(id));
                    if let Some(turn) = chat.turns.last_mut().filter(|turn| turn.outcome == Outcome::Running) {
                        turn.outcome = Outcome::Stopped;
                    }
                }
                (history, None)
            }
            Err(error) => {
                let mut kept = file.with_extension("json.unreadable");
                if kept.exists() {
                    kept = file.with_extension(format!("json.{}.unreadable", super::run_id()));
                }
                let problem = match std::fs::rename(file, &kept) {
                    Ok(()) => format!("Could not read the chat history. Kelvin kept it as {}. {error}", kept.display()),
                    Err(moved) => {
                        let problem = format!("Cannot keep a copy of {}. Chats will stay in memory. {moved}", file.display());
                        fresh.blocked = Some(problem.clone());
                        problem
                    }
                };
                (fresh, Some(problem))
            }
        }
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(problem) = &self.blocked {
            return Err(std::io::Error::other(problem.clone()));
        }
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut bytes = serde_json::to_vec(self)?;
        bytes.push(b'\n');
        kelvin_engine::atomic_file::replace_entry(file, &bytes)
    }
}
