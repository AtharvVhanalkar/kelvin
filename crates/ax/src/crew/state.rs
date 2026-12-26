use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::access::Job;
use crate::bots::Model;

pub const MAX_DEPTH: usize = 4;
pub const MAX_MEMBERS: usize = 24;
pub const MAX_TEXT: usize = 4000;
pub const MAX_UNREAD: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Party {
    Person,
    Kelvin,
    Bot(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Died,
    Hung,
    Limit,
    Account,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Ready,
    Working,
    Waiting,
    Parked,
    Done,
    Short,
    Stopped,
    Failed(Cause),
}

impl Phase {
    pub fn ended(&self) -> bool {
        matches!(self, Phase::Done | Phase::Short | Phase::Stopped | Phase::Failed(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pointer {
    Item { document: String, id: String, label: String },
    Net { name: String },
    Place { document: String, at: [i32; 2], label: String },
}

impl Pointer {
    pub fn label(&self) -> &str {
        match self {
            Pointer::Item { label, .. } | Pointer::Place { label, .. } => label,
            Pointer::Net { name } => name,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub want: String,
    #[serde(default)]
    pub claim: Option<(bool, String)>,
    #[serde(default)]
    pub found: Option<(bool, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub number: u64,
    pub from: Party,
    pub to: Party,
    pub text: String,
    #[serde(default)]
    pub ask: bool,
    #[serde(default)]
    pub answers: Option<u64>,
    #[serde(default)]
    pub about: Vec<Pointer>,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub on_behalf: Option<String>,
    #[serde(default)]
    pub passed: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub key: String,
    pub text: String,
    pub source: String,
    pub by: Party,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub name: String,
    pub bot: String,
    pub run: String,
    pub job: String,
    pub done: Vec<String>,
    pub checks: Vec<String>,
    pub access: Job,
    pub model: Model,
    #[serde(default)]
    pub project: Option<PathBuf>,
    pub tokens: u64,
    pub seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Launch {
    pub attempt: u32,
    pub pid: u32,
    pub born: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Opened { seat: Seat },
    Started { by: String, seat: Seat },
    Launched { name: String, launch: Launch },
    Doing { name: String, words: String },
    Said(Message),
    Read { name: String, upto: u64 },
    Chose { name: String, model: Model },
    Noted(Note),
    Waiting { name: String, on: Vec<String>, any: bool, until: u64 },
    Parked { name: String, on: Vec<String> },
    Taken { by: String, from: String, items: Vec<Pointer> },
    Spent { name: String, tokens: u64, seconds: u64 },
    Ended { name: String, phase: Phase, text: String, points: Vec<Point> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Did(String),
    Message(u64),
    Took { from: String, items: Vec<Pointer> },
    Started(String),
    Returned(String),
    Ended { phase: Phase, text: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub seat: Seat,
    pub parent: Option<String>,
    pub depth: usize,
    pub phase: Phase,
    pub doing: String,
    pub on: Vec<String>,
    pub any: bool,
    pub until: Option<u64>,
    pub launch: Option<Launch>,
    pub read: u64,
    pub points: Vec<Point>,
    pub spent: (u64, u64),
    pub since: u64,
    pub entries: Vec<(u64, Entry)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Empty,
    Unknown(String),
    Taken(String),
    TooDeep,
    TooMany,
    TooLong,
    Flood(String),
    Rights(String),
    Share(String),
    Ended(String),
    Circle(Vec<String>),
    NotYours(String),
    NoQuestion(u64),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Crew {
    order: Vec<String>,
    members: BTreeMap<String, Member>,
    messages: Vec<Message>,
    notes: Vec<Note>,
}

impl Crew {
    pub fn lead(&self) -> Option<&Member> {
        self.members.get(self.order.first()?)
    }

    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.order.iter().map(|name| &self.members[name])
    }

    pub fn member(&self, name: &str) -> Option<&Member> {
        self.members.get(name)
    }

    pub fn children<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Member> {
        self.members().filter(move |member| member.parent.as_deref() == Some(name))
    }

    pub fn below(&self, name: &str) -> Vec<&Member> {
        let mut found: Vec<&Member> = self.members().filter(|member| member.parent.as_deref() == Some(name)).collect();
        let mut next = 0;
        while next < found.len() {
            let name = found[next].seat.name.as_str();
            found.extend(self.children(name));
            next += 1;
        }
        found
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn message(&self, number: u64) -> Option<&Message> {
        self.messages.get(usize::try_from(number.checked_sub(1)?).ok()?)
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn answered(&self, question: u64) -> bool {
        self.messages.iter().any(|message| message.answers == Some(question))
    }

    pub fn open_questions(&self) -> impl Iterator<Item = &Message> {
        self.messages.iter().filter(|message| message.ask && !self.answered(message.number) && match &message.from {
            Party::Bot(name) => self.members.get(name).is_some_and(|member| !member.phase.ended()),
            _ => true,
        })
    }

    pub fn for_person(&self) -> Option<&Message> {
        self.open_questions().find(|message| message.to == Party::Person)
    }

    fn at(&mut self, name: &str) -> Result<&mut Member, Fault> {
        self.members.get_mut(name).ok_or_else(|| Fault::Unknown(name.to_owned()))
    }

    fn seat(&mut self, seat: Seat, parent: Option<String>, depth: usize, at: u64) -> Result<(), Fault> {
        if self.members.contains_key(&seat.name) {
            return Err(Fault::Taken(seat.name));
        }
        if depth > MAX_DEPTH {
            return Err(Fault::TooDeep);
        }
        if self.order.len() >= MAX_MEMBERS {
            return Err(Fault::TooMany);
        }
        let points = seat.done.iter().map(|want| Point { want: want.clone(), ..Point::default() }).collect();
        self.order.push(seat.name.clone());
        self.members.insert(seat.name.clone(), Member {
            seat, parent, depth, phase: Phase::Ready, doing: String::new(), on: Vec::new(), any: false, until: None,
            launch: None, read: 0, points, spent: (0, 0), since: at, entries: Vec::new(),
        });
        Ok(())
    }

    pub fn apply(&mut self, at: u64, event: Event) -> Result<(), Fault> {
        match event {
            Event::Opened { seat } => {
                if !self.order.is_empty() {
                    return Err(Fault::Taken(seat.name));
                }
                self.seat(seat, None, 0, at)?;
            }
            Event::Started { by, seat } => {
                let parent = self.members.get(&by).ok_or_else(|| Fault::Unknown(by.clone()))?;
                if parent.phase.ended() {
                    return Err(Fault::Ended(by));
                }
                if parent.seat.access.narrow(seat.access) != seat.access {
                    return Err(Fault::Rights(seat.name));
                }
                let depth = parent.depth + 1;
                let name = seat.name.clone();
                self.seat(seat, Some(by.clone()), depth, at)?;
                self.at(&by)?.entries.push((at, Entry::Started(name)));
            }
            Event::Launched { name, launch } => {
                let member = self.at(&name)?;
                member.launch = Some(launch);
                member.phase = Phase::Working;
                member.on.clear();
                member.until = None;
                member.since = at;
            }
            Event::Doing { name, words } => {
                let member = self.at(&name)?;
                member.doing.clone_from(&words);
                member.phase = Phase::Working;
                member.on.clear();
                member.until = None;
                member.entries.push((at, Entry::Did(words)));
            }
            Event::Said(message) => self.said(at, message)?,
            Event::Read { name, upto } => {
                let member = self.at(&name)?;
                member.read = member.read.max(upto);
            }
            Event::Chose { name, model } => self.at(&name)?.seat.model = model,
            Event::Noted(note) => {
                match self.notes.iter_mut().find(|old| old.key == note.key) {
                    Some(old) => *old = note,
                    None => self.notes.push(note),
                }
            }
            Event::Waiting { name, on, any, until } => {
                let member = self.at(&name)?;
                (member.phase, member.on, member.any, member.until, member.since) = (Phase::Waiting, on, any, Some(until), at);
            }
            Event::Parked { name, on } => {
                let member = self.at(&name)?;
                (member.phase, member.on, member.until, member.since) = (Phase::Parked, on, None, at);
            }
            Event::Taken { by, from, items } => self.at(&by)?.entries.push((at, Entry::Took { from, items })),
            Event::Spent { name, tokens, seconds } => self.at(&name)?.spent = (tokens, seconds),
            Event::Ended { name, phase, text, points } => {
                let member = self.at(&name)?;
                if !points.is_empty() {
                    member.points = points;
                }
                member.phase = phase.clone();
                member.on.clear();
                member.until = None;
                member.since = at;
                member.entries.push((at, Entry::Ended { phase, text }));
                if let Some(parent) = member.parent.clone() {
                    self.at(&parent)?.entries.push((at, Entry::Returned(name)));
                }
            }
        }
        Ok(())
    }

    fn said(&mut self, at: u64, message: Message) -> Result<(), Fault> {
        if message.text.chars().count() > MAX_TEXT {
            return Err(Fault::TooLong);
        }
        if message.number != self.messages.len() as u64 + 1 {
            return Err(Fault::NoQuestion(message.number));
        }
        if let Some(question) = message.answers {
            let known = self.message(question).is_some_and(|asked| asked.ask);
            if !known || self.answered(question) {
                return Err(Fault::NoQuestion(question));
            }
        }
        for party in [&message.from, &message.to] {
            if let Party::Bot(name) = party {
                self.at(name)?.entries.push((at, Entry::Message(message.number)));
            }
        }
        if let Party::Bot(name) = &message.to {
            let member = self.at(name)?;
            if member.phase.ended() || member.phase == Phase::Parked {
                (member.phase, member.since) = (Phase::Ready, at);
                member.on.clear();
            }
        }
        self.messages.push(message);
        Ok(())
    }
}
