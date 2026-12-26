use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use kelvin_ax::access::Job;
use kelvin_ax::bots::{Bot, Library, Model, Standing, Taught, Version};
use kelvin_ax::crew::{Cause, Crew, Event, Message, Party, Phase, Seat};
use kelvin_engine::atomic_file;
use serde::{Deserialize, Serialize};

use super::{Chat, Desk, Here};
use crate::shell::agentbar::Home;
use crate::shell::agentbar::store::{Conversation, History, Outcome};

const ELSEWHERE: &str = "This bot changed in another window. Reopen the bot before editing it.";
const MEMORY_ELSEWHERE: &str = "Memory changed. Reopen the bot before editing it.";

type Stamp = (usize, String, bool, bool, Option<PathBuf>);

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Layout {
    order: Vec<String>,
    pub(super) drafts: BTreeMap<String, String>,
    pub(super) allowed: BTreeSet<String>,
    imported: bool,
    pub(super) fresh: BTreeSet<String>,
}

#[derive(Default)]
pub struct Own {
    pub(super) home: Option<Home>,
    pub(super) layout: Layout,
    written: Layout,
    stored: BTreeMap<String, Bot>,
    tried: BTreeMap<String, Option<Bot>>,
    remembered: BTreeMap<String, String>,
    tried_memory: BTreeMap<String, String>,
    chats: BTreeMap<String, Stamp>,
    failing: BTreeMap<String, String>,
    said: Option<String>,
    pub(super) versions: BTreeMap<String, Vec<Version>>,
    pub(super) arrived: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    id: String,
    bot: String,
    name: String,
    project: Option<PathBuf>,
    title: String,
    draft: String,
    unread: bool,
    held: bool,
    events: Vec<(u64, Event)>,
}

pub(super) struct Chats(PathBuf);

impl Chats {
    fn of(home: &Home) -> Self {
        Chats(home.config.with_file_name("desk").join("chats"))
    }

    fn file(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.json"))
    }

    fn read(path: &Path) -> Result<Chat, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let kept: Kept = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let mut crew = Crew::default();
        for (at, event) in &kept.events {
            crew.apply(*at, event.clone()).map_err(|fault| format!("{fault}"))?;
        }
        let asked = kept.events.iter().any(|(_, event)| matches!(event, Event::Said(_)));
        let interrupted = crew.members().any(|member| matches!(member.phase, Phase::Working | Phase::Waiting) || asked && member.phase == Phase::Ready);
        let held = kept.held || interrupted;
        Ok(Chat { id: kept.id, bot: kept.bot, name: kept.name, project: kept.project, title: kept.title, draft: kept.draft, unread: kept.unread, held, crew, log: kept.events })
    }

    fn load(&self) -> (Vec<Chat>, Option<String>) {
        let mut chats = Vec::new();
        let mut problem = None;
        let entries = match std::fs::read_dir(&self.0) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return (chats, None),
            Err(error) => return (chats, Some(format!("Could not read your chats. {error}"))),
        };
        for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
            if path.extension().is_none_or(|extension| extension != "json") { continue; }
            match Self::read(&path) {
                Ok(chat) => chats.push(chat),
                Err(error) => problem = Some(format!("Could not read a chat in {}. {error}", path.display())),
            }
        }
        chats.sort_by_key(|chat| (chat.log.first().map(|(at, _)| *at), chat.id.clone()));
        (chats, problem)
    }

    fn save(&self, chat: &Chat) -> io::Result<()> {
        let kept = Kept {
            id: chat.id.clone(), bot: chat.bot.clone(), name: chat.name.clone(), project: chat.project.clone(), title: chat.title.clone(),
            draft: chat.draft.clone(), unread: chat.unread, held: chat.held, events: chat.log.clone(),
        };
        std::fs::create_dir_all(&self.0)?;
        atomic_file::replace_entry(&self.file(&chat.id), &serde_json::to_vec(&kept)?)
    }

    fn remove(&self, id: &str) -> io::Result<()> {
        match std::fs::remove_file(self.file(id)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

fn layout_file(home: &Home) -> PathBuf {
    home.config.with_file_name("desk.json")
}

fn read_layout(home: &Home) -> Result<Layout, String> {
    match std::fs::read(layout_file(home)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Layout::default()),
        Err(error) => Err(error.to_string()),
    }
}

fn write_layout(home: &Home, layout: &Layout) -> io::Result<()> {
    let file = layout_file(home);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    atomic_file::replace_entry(&file, &serde_json::to_vec_pretty(layout)?)
}

fn unchanged_stock(bot: &Bot) -> bool {
    Bot::stock().any(|stock| stock == *bot)
}

pub(super) fn load(desk: &mut Desk, home: Home) {
    let library = home.library();
    let mut problem = None;
    desk.bots = Bot::stock().map(|bot| (bot.id.clone(), bot)).collect();
    match library.list() {
        Ok(saved) => {
            for bot in saved {
                desk.store.stored.insert(bot.id.clone(), bot.clone());
                desk.bots.insert(bot.id.clone(), bot);
            }
        }
        Err(error) => problem = Some(format!("Cannot read your bot settings. {error}")),
    }
    match read_layout(&home) {
        Ok(layout) => desk.store.layout = layout,
        Err(error) => {
            let aside = layout_file(&home).with_extension("unreadable.json");
            problem = Some(match std::fs::rename(layout_file(&home), &aside) {
                Ok(()) => format!("Could not read the order of your bots. The file is kept as {}. {error}", aside.display()),
                Err(_) => format!("Cannot read {}. {error}", layout_file(&home).display()),
            });
        }
    }
    desk.store.written = desk.store.layout.clone();
    let mut order: Vec<String> = desk.store.layout.order.iter().filter(|id| desk.bots.contains_key(*id)).cloned().collect();
    let stock = Bot::stock().map(|bot| bot.id);
    for id in std::iter::once("projects".to_owned()).chain(desk.bots.keys().filter(|id| id.starts_with("custom-")).cloned()).chain(stock) {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    desk.order = order;
    for id in desk.bots.keys() {
        match library.memory(id) {
            Ok(memory) if !memory.is_empty() => {
                desk.store.remembered.insert(id.clone(), memory.clone());
                desk.page.memory.insert(id.clone(), memory);
            }
            Ok(_) => {}
            Err(error) => problem = Some(format!("Cannot read a bot's memory. {error}")),
        }
    }
    let (chats, unread) = Chats::of(&home).load();
    for chat in &chats {
        desk.store.chats.insert(chat.id.clone(), stamp(chat));
    }
    desk.chats = chats;
    problem = problem.or(unread);
    let ids: Vec<String> = desk.chats.iter().map(|chat| chat.id.clone()).collect();
    for id in ids {
        learn(desk, &library, &id);
    }
    for id in desk.bots.keys() {
        match library.versions(id) {
            Ok(versions) if !versions.is_empty() => {
                desk.store.versions.insert(id.clone(), versions);
            }
            Ok(_) => {}
            Err(error) => problem = Some(format!("Cannot read a bot's earlier instructions. {error}")),
        }
    }
    if !desk.store.layout.imported {
        match import(&home, &desk.bots) {
            Ok(found) => {
                desk.chats.extend(found);
                desk.chats.sort_by_key(|chat| (chat.log.first().map(|(at, _)| *at), chat.id.clone()));
                desk.store.layout.imported = true;
            }
            Err(error) => problem = Some(error),
        }
    }
    desk.problem = problem;
    desk.store.home = Some(home);
}

fn stamp(chat: &Chat) -> Stamp {
    (chat.log.len(), chat.draft.clone(), chat.unread, chat.held, chat.project.clone())
}

pub(super) fn keep_draft(desk: &mut Desk) {
    let text = desk.edit.text.clone();
    match &desk.here {
        Here::Chat { chat, .. } => {
            if let Some(chat) = desk.chats.iter_mut().find(|known| known.id == *chat) {
                chat.draft = text;
            }
        }
        Here::New { bot, .. } => {
            if text.is_empty() {
                desk.store.layout.drafts.remove(bot);
            } else {
                desk.store.layout.drafts.insert(bot.clone(), text);
            }
        }
        Here::Page(_) | Here::Accounts | Here::History => {}
    }
}

fn write_bot(library: &Library, disk: Option<&Bot>, bot: &Bot) -> io::Result<()> {
    let found = library.find(&bot.id)?;
    if found.as_ref() != disk && found.as_ref() != Some(bot) {
        return Err(io::Error::other(ELSEWHERE));
    }
    library.save(bot)
}

fn erase_bot(library: &Library, disk: &Bot) -> io::Result<()> {
    match library.find(&disk.id)? {
        None => Ok(()),
        Some(found) if found == *disk => {
            library.clear_memory(&disk.id)?;
            library.clear_log(&disk.id)?;
            library.remove(&disk.id)
        }
        Some(_) => Err(io::Error::other(ELSEWHERE)),
    }
}

fn save_bots(desk: &mut Desk, library: &Library) {
    let ids: BTreeSet<String> = desk.bots.keys().chain(desk.store.stored.keys()).cloned().collect();
    for id in ids {
        let now = desk.bots.get(&id);
        let disk = desk.store.stored.get(&id);
        let key = format!("bot:{id}");
        if now == disk || disk.is_none() && now.is_some_and(unchanged_stock) {
            desk.store.failing.remove(&key);
            continue;
        }
        if desk.store.tried.get(&id).is_some_and(|tried| tried.as_ref() == now) { continue; }
        let done = match (now, disk) {
            (Some(bot), _) => write_bot(library, disk, bot),
            (None, Some(disk)) => erase_bot(library, disk),
            (None, None) => Ok(()),
        };
        match done {
            Ok(()) => {
                match now.cloned() {
                    Some(bot) => desk.store.stored.insert(id.clone(), bot),
                    None => desk.store.stored.remove(&id),
                };
                desk.store.tried.remove(&id);
                desk.store.failing.remove(&key);
            }
            Err(error) => {
                desk.store.tried.insert(id.clone(), now.cloned());
                desk.store.failing.insert(key, format!("Not saved. {error}"));
            }
        }
    }
}

fn write_memory(library: &Library, id: &str, was: &str, now: &str) -> io::Result<()> {
    let found = library.memory(id)?;
    if found != was && found != now {
        return Err(io::Error::other(MEMORY_ELSEWHERE));
    }
    library.write_memory(id, now)
}

fn save_memory(desk: &mut Desk, library: &Library) {
    let ids: BTreeSet<String> = desk.page.memory.keys().chain(desk.store.remembered.keys()).cloned().collect();
    for id in ids.into_iter().filter(|id| desk.bots.contains_key(id)) {
        let now = desk.page.memory.get(&id).cloned().unwrap_or_default();
        let was = desk.store.remembered.get(&id).cloned().unwrap_or_default();
        let key = format!("memory:{id}");
        if now == was {
            desk.store.failing.remove(&key);
            continue;
        }
        if desk.store.tried_memory.get(&id) == Some(&now) { continue; }
        match write_memory(library, &id, &was, &now) {
            Ok(()) => {
                desk.store.remembered.insert(id.clone(), now);
                desk.store.tried_memory.remove(&id);
                desk.store.failing.remove(&key);
            }
            Err(error) => {
                desk.store.tried_memory.insert(id, now);
                desk.store.failing.insert(key, format!("Not saved. {error}"));
            }
        }
    }
}

fn reread(desk: &mut Desk, library: &Library, id: &str) -> io::Result<()> {
    if let Some(bot) = library.find(id)? {
        desk.bots.insert(id.to_owned(), bot.clone());
        desk.store.stored.insert(id.to_owned(), bot);
        if !desk.order.iter().any(|known| known == id) {
            desk.order.push(id.to_owned());
        }
    }
    let versions = library.versions(id)?;
    if !versions.is_empty() {
        desk.store.versions.insert(id.to_owned(), versions);
    }
    if desk.page.bound == id {
        desk.page.bound.clear();
    }
    Ok(())
}

fn learn(desk: &mut Desk, library: &Library, chat: &str) {
    let Some(known) = desk.chats.iter().find(|known| known.id == chat) else { return };
    let made = known.crew.made().to_vec();
    let lessons = known.crew.lessons().to_vec();
    let key = format!("learn:{chat}");
    let done = (|| -> io::Result<()> {
        for bot in made {
            let Some(maker) = bot.made_by.clone() else { continue };
            if library.admit(&bot, &maker)? {
                desk.store.layout.fresh.insert(bot.id.clone());
                desk.store.arrived.insert(bot.id.clone());
                reread(desk, library, &bot.id)?;
                reread(desk, library, &maker)?;
            }
        }
        for (index, lesson) in lessons.iter().enumerate() {
            let by = desk.chats.iter().find(|known| known.id == chat).and_then(|known| known.crew.member(&lesson.by)).map_or_else(String::new, |member| member.seat.bot.clone());
            let name = format!("{chat}:{index}");
            let taught = Taught { key: &name, by: &by, instructions: &lesson.instructions, because: &lesson.because, began: lesson.began, at: lesson.at };
            if library.teach(&lesson.bot, &taught)? {
                reread(desk, library, &lesson.bot)?;
            }
        }
        Ok(())
    })();
    match done {
        Ok(()) => desk.store.failing.remove(&key),
        Err(error) => desk.store.failing.insert(key, format!("Not saved. {error}")),
    };
}

pub(super) fn settle(desk: &mut Desk, bot: &str, key: &str, standing: Standing, instructions: String) {
    if let Some(known) = desk.bots.get_mut(bot) {
        known.instructions = instructions;
    }
    desk.page.bound.clear();
    for version in desk.store.versions.entry(bot.to_owned()).or_default().iter_mut().filter(|version| !key.is_empty() && version.key == key) {
        version.standing = standing;
    }
    sync(desk);
    let Some(home) = desk.store.home.clone() else { return };
    let library = home.library();
    let marked = if key.is_empty() { Ok(()) } else { library.mark(bot, key, standing) };
    if let Err(error) = marked.and_then(|()| reread(desk, &library, bot)) {
        desk.problem = Some(format!("Not saved. {error}"));
    }
}

fn save_chats(desk: &mut Desk, chats: &Chats, library: &Library) {
    let changed: Vec<String> = desk.chats.iter().filter(|chat| desk.store.chats.get(&chat.id) != Some(&stamp(chat))).map(|chat| chat.id.clone()).collect();
    for id in &changed {
        learn(desk, library, id);
    }
    for chat in &desk.chats {
        let now = stamp(chat);
        if desk.store.chats.get(&chat.id) == Some(&now) { continue; }
        let key = format!("chat:{}", chat.id);
        match chats.save(chat) {
            Ok(()) => desk.store.failing.remove(&key),
            Err(error) => desk.store.failing.insert(key, format!("Chat not saved. {error}")),
        };
        desk.store.chats.insert(chat.id.clone(), now);
    }
    let gone: Vec<String> = desk.store.chats.keys().filter(|id| !desk.chats.iter().any(|chat| chat.id == **id)).cloned().collect();
    for id in gone {
        let key = format!("chat:{id}");
        match chats.remove(&id) {
            Ok(()) => desk.store.failing.remove(&key),
            Err(error) => desk.store.failing.insert(key, format!("Chat not removed. {error}")),
        };
        desk.store.chats.remove(&id);
    }
}

pub(super) fn sync(desk: &mut Desk) {
    let Some(home) = desk.store.home.clone() else { return };
    keep_draft(desk);
    let library = home.library();
    save_bots(desk, &library);
    save_memory(desk, &library);
    save_chats(desk, &Chats::of(&home), &library);
    desk.store.layout.order.clone_from(&desk.order);
    if desk.store.layout != desk.store.written {
        desk.store.written = desk.store.layout.clone();
        match write_layout(&home, &desk.store.layout) {
            Ok(()) => desk.store.failing.remove("layout"),
            Err(error) => desk.store.failing.insert("layout".into(), format!("Not saved. {error}")),
        };
    }
    match desk.store.failing.values().next() {
        Some(problem) => {
            desk.problem = Some(problem.clone());
            desk.store.said = Some(problem.clone());
        }
        None => {
            if desk.store.said.take().is_some_and(|said| desk.problem.as_ref() == Some(&said)) {
                desk.problem = None;
            }
        }
    }
}

pub(super) fn unsaved(desk: &Desk) -> Option<String> {
    desk.store.failing.values().next().cloned()
}

pub(super) fn retry(desk: &mut Desk) {
    for key in desk.store.failing.keys() {
        if let Some(id) = key.strip_prefix("bot:") {
            desk.store.tried.remove(id);
        } else if let Some(id) = key.strip_prefix("memory:") {
            desk.store.tried_memory.remove(id);
        } else if let Some(id) = key.strip_prefix("chat:").or_else(|| key.strip_prefix("learn:")) {
            desk.store.chats.remove(id);
        } else {
            desk.store.written = Layout::default();
        }
    }
    sync(desk);
}

pub(super) fn reopen(desk: &mut Desk, id: &str) {
    let Some(home) = desk.store.home.clone() else { return };
    let library = home.library();
    let key = format!("bot:{id}");
    let conflict = desk.store.failing.get(&key).is_some_and(|problem| problem.ends_with(ELSEWHERE));
    let pending = desk.bots.get(id) != desk.store.stored.get(id) && !desk.bots.get(id).is_some_and(unchanged_stock);
    if (!pending || conflict) && let Ok(Some(disk)) = library.find(id) {
        desk.bots.insert(id.to_owned(), disk.clone());
        desk.store.stored.insert(id.to_owned(), disk);
        desk.store.tried.remove(id);
        desk.store.failing.remove(&key);
    }
    let key = format!("memory:{id}");
    let conflict = desk.store.failing.get(&key).is_some_and(|problem| problem.ends_with(MEMORY_ELSEWHERE));
    let pending = desk.page.memory.get(id) != desk.store.remembered.get(id);
    if (!pending || conflict) && let Ok(memory) = library.memory(id) {
        if memory.is_empty() {
            desk.page.memory.remove(id);
            desk.store.remembered.remove(id);
        } else {
            desk.page.memory.insert(id.to_owned(), memory.clone());
            desk.store.remembered.insert(id.to_owned(), memory);
        }
        desk.store.tried_memory.remove(id);
        desk.store.failing.remove(&key);
    }
    desk.page.bound.clear();
}

fn imported(at: u64, conversation: &Conversation, bot: &str) -> Option<Vec<(u64, Event)>> {
    let seat = Seat { name: "lead".into(), bot: bot.into(), run: String::new(), job: String::new(), done: Vec::new(), checks: Vec::new(), access: Job::Read, model: Model::default(), project: None, tokens: 0, seconds: 0, helpers: Vec::new(), team: Vec::new(), give: Vec::new(), part: None, full: false, makes: false, projects: Vec::new() };
    let mut events = vec![Event::Opened { seat }];
    let mut number = 0;
    let lead = || Party::Bot("lead".into());
    let mut say = |from: Party, to: Party, text: &str| {
        if text.trim().is_empty() { return None; }
        number += 1;
        let text = text.chars().take(kelvin_ax::crew::MAX_TEXT).collect();
        Some(Event::Said(Message { number, from, to, text, ask: false, answers: None, about: Vec::new(), choices: Vec::new(), why: String::new(), on_behalf: None, passed: None }))
    };
    for turn in &conversation.turns {
        events.extend(say(Party::Person, lead(), &turn.prompt));
        events.extend(say(lead(), Party::Person, &turn.reply));
    }
    let phase = match conversation.turns.last().map(|turn| &turn.outcome) {
        Some(Outcome::Answered) => Some(Phase::Done),
        Some(Outcome::Failed(_)) => Some(Phase::Failed(Cause::Died)),
        Some(Outcome::Running | Outcome::Stopped) => Some(Phase::Stopped),
        None => None,
    };
    events.extend(phase.map(|phase| Event::Ended { name: "lead".into(), phase, text: String::new(), points: Vec::new() }));
    let mut crew = Crew::default();
    let events: Vec<(u64, Event)> = events.into_iter().map(|event| (at, event)).collect();
    events.iter().try_for_each(|(at, event)| crew.apply(*at, event.clone())).ok()?;
    Some(events)
}

fn import(home: &Home, bots: &BTreeMap<String, Bot>) -> Result<Vec<Chat>, String> {
    let failed = |error: String| format!("Could not bring in your older conversations. {error}");
    let entries = match std::fs::read_dir(&home.store) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed(error.to_string())),
    };
    let chats = Chats::of(home);
    let mut found = Vec::new();
    for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
        if path.extension().is_none_or(|extension| extension != "json") { continue; }
        let at = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |time| time.as_secs());
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok(history) = serde_json::from_slice::<History>(&bytes) else { continue };
        let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let project = (!history.project.is_empty()).then(|| PathBuf::from(&history.project));
        for conversation in history.chats().filter(|chat| !chat.turns.is_empty() || !chat.draft.is_empty()) {
            let known = format!("old-{stem}-{}", conversation.id);
            if chats.file(&known).exists() { continue; }
            let old = conversation.bot.id();
            let id = if old == "assistant" { "projects".to_owned() } else { old };
            let Some(log) = imported(at, conversation, &id) else { continue };
            let mut crew = Crew::default();
            log.iter().try_for_each(|(at, event)| crew.apply(*at, event.clone())).map_err(|fault| failed(format!("{fault}")))?;
            let title = conversation.turns.first().map_or(conversation.draft.as_str(), |turn| turn.prompt.as_str());
            let title = title.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("New chat").to_owned();
            let name = bots.get(&id).map_or_else(|| "Removed bot".to_owned(), |bot| bot.name.clone());
            let chat = Chat { id: known, bot: id, name, project: project.clone(), title, draft: conversation.draft.clone(), unread: false, held: false, crew, log };
            chats.save(&chat).map_err(|error| failed(error.to_string()))?;
            found.push(chat);
        }
    }
    Ok(found)
}
