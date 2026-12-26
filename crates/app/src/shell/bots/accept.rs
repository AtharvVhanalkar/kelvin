use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use kelvin_ax::crew::{Changes, Phase};
use kelvin_engine::core::{Author, task_merge::{self, Prepared}};
use kelvin_engine::sexpr;
use kelvin_engine::vcs::LocalHistory;
use kelvin_engine::vcs::three_way::{Clash, Side as Version, Take};
use rune::{El, col, row, text};

use super::super::chrome::{Weight, button};
use crate::project_manager::open_in_place;
use super::{Chat, Side, State, act};
use crate::shell::workspace::open_project;
use crate::theme::{radius, space, step, text as ty};

struct Found {
    at: u64,
    changes: Changes,
    words: String,
    takes: BTreeMap<PathBuf, Take>,
    conflicts: Vec<(PathBuf, Clash)>,
    revision: Option<u64>,
    waits: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Look,
    Put,
}

struct Intent {
    chat: String,
    wanted: Wanted,
    opened: bool,
}

struct Ghost {
    chat: String,
    session: u64,
    before: u64,
}

struct Applying {
    chat: String,
    before: u64,
    save: bool,
}

#[derive(Default)]
pub struct Put {
    found: BTreeMap<String, Found>,
    asked: BTreeMap<String, u64>,
    intent: Option<Intent>,
    ghost: Option<Ghost>,
    applying: Option<Applying>,
    done: BTreeMap<String, (String, u64)>,
}

fn finished(chat: &Chat) -> Option<(u64, &Path)> {
    let lead = chat.crew.lead()?;
    (lead.phase == Phase::Done).then_some(())?;
    let project = lead.seat.project.as_deref().or_else(|| chat.project.as_deref().filter(|_| !lead.seat.run.is_empty()))?;
    Some((lead.result, project))
}

pub(super) fn heard(s: &mut State, chat: String, at: u64, changes: Result<Changes, String>) {
    let changes = match changes {
        Ok(changes) => changes,
        Err(problem) => {
            s.bots.problem = Some(problem);
            return;
        }
    };
    match summary(&changes) {
        Some(words) => {
            s.bots.put.done.remove(&chat);
            let found = Found { at, changes, words, takes: BTreeMap::new(), conflicts: Vec::new(), revision: None, waits: false };
            s.bots.put.found.insert(chat, found);
        }
        None => handled(s, &chat, at),
    }
}

fn handled(s: &mut State, chat: &str, at: u64) {
    s.bots.put.found.remove(chat);
    s.bots.store.delivered.insert(chat.to_owned(), at);
}

fn settled(s: &mut State, chat: &str) {
    if let Some(at) = s.bots.put.found.get(chat).map(|found| found.at) {
        handled(s, chat, at);
    }
}

fn items(source: &str) -> BTreeMap<String, (String, String)> {
    let Ok(root) = sexpr::parse(source) else { return BTreeMap::new() };
    root.children().filter_map(|item| {
        let id = item.child("uuid")?.atom(0)?.text().into_owned();
        Some((id, (item.name().to_owned(), source[item.span.clone()].to_owned())))
    }).collect()
}

fn summary(changes: &Changes) -> Option<String> {
    let [mut parts, mut tracks, mut vias, mut texts, mut others] = [0_usize; 5];
    let mut documents = BTreeSet::new();
    for (path, proposed) in &changes.proposed {
        let Some(original) = changes.original.get(path).filter(|original| *original != proposed) else { continue };
        documents.insert(if path.extension().is_some_and(|extension| extension == "kicad_pcb") { "Board" } else { "Schematic" });
        let (old, new) = (items(original), items(proposed));
        for id in old.keys().chain(new.keys()).collect::<BTreeSet<_>>() {
            let (before, after) = (old.get(id), new.get(id));
            if before == after { continue; }
            match after.or(before).map(|item| item.0.as_str()) {
                Some("footprint" | "symbol") => parts += 1,
                Some("segment" | "arc") => tracks += 1,
                Some("via") => vias += 1,
                Some("gr_text" | "text") => texts += 1,
                _ => others += 1,
            }
        }
    }
    let documents: Vec<&str> = documents.into_iter().collect();
    if documents.is_empty() { return None; }
    let counted: Vec<String> = [(parts, "part"), (tracks, "track"), (vias, "via"), (texts, "text"), (others, "other item")].into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}{}", if count == 1 { "" } else { "s" }))
        .collect();
    let what = match counted.split_last() {
        None => "the settings".to_owned(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    };
    Some(format!("Changed {what} on {}", documents.join(" and ")))
}

fn here(s: &State, project: &Path) -> bool {
    s.engine.as_ref().is_some_and(|engine| Some(engine.design().dir.as_path()) == project.parent())
}

fn name(project: &Path) -> String {
    project.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

fn want(s: &mut State, chat: String, wanted: Wanted) {
    s.bots.put.intent = Some(Intent { chat, wanted, opened: false });
}

pub(super) fn poll(s: &mut State) -> bool {
    let fresh: Vec<(String, u64)> = s.bots.chats.iter().filter_map(|chat| {
        let (at, _) = finished(chat)?;
        (at > s.bots.store.delivered.get(&chat.id).copied().unwrap_or_default() && s.bots.put.asked.get(&chat.id) != Some(&at))
            .then(|| (chat.id.clone(), at))
    }).collect();
    if let Some(feed) = &s.bots.feed {
        for (chat, at) in fresh {
            feed.propose(&chat, at);
            s.bots.put.asked.insert(chat, at);
        }
    }
    let mut changed = follow_ghost(s) | follow_apply(s);
    if s.bots.put.intent.is_none() && s.bots.put.ghost.is_none() && s.bots.put.applying.is_none() {
        let next = s.bots.chats.iter()
            .find(|chat| chat.crew.full() && s.bots.put.found.get(&chat.id).is_some_and(|found| !found.waits))
            .map(|chat| chat.id.clone());
        if let Some(chat) = next {
            want(s, chat, Wanted::Put);
        }
    }
    changed |= act_on_intent(s);
    changed
}

fn follow_ghost(s: &mut State) -> bool {
    let Some(ghost) = &s.bots.put.ghost else { return false };
    if s.agents.pending.as_ref().is_some_and(|pending| pending.session == ghost.session) { return false; }
    let (chat, before) = (ghost.chat.clone(), ghost.before);
    s.bots.put.ghost = None;
    if s.engine.as_ref().is_some_and(|engine| engine.revision() != before) {
        s.bots.put.applying = Some(Applying { chat, before, save: false });
    }
    true
}

fn follow_apply(s: &mut State) -> bool {
    if s.away.is_some() { return false; }
    let Some(applying) = s.bots.put.applying.take() else { return false };
    let revision = s.engine.as_ref().map(|engine| engine.revision());
    let project = s.bots.chats.iter().find(|chat| chat.id == applying.chat).and_then(finished).map(|(_, project)| project.to_owned());
    let (Some(revision), Some(project)) = (revision.filter(|revision| *revision != applying.before), project) else {
        if let Some(found) = s.bots.put.found.get_mut(&applying.chat) {
            found.waits = true;
        }
        return true;
    };
    if applying.save {
        s.save_now();
    }
    let revision = s.engine.as_ref().map_or(revision, |engine| engine.revision());
    settled(s, &applying.chat);
    s.bots.put.done.insert(applying.chat, (name(&project), revision));
    true
}

fn act_on_intent(s: &mut State) -> bool {
    let Some(intent) = &s.bots.put.intent else { return false };
    let (id, wanted, opened) = (intent.chat.clone(), intent.wanted, intent.opened);
    let Some(chat) = s.bots.chats.iter().find(|chat| chat.id == id) else {
        s.bots.put.intent = None;
        return false;
    };
    let Some((_, project)) = finished(chat).map(|(at, project)| (at, project.to_owned())) else {
        s.bots.put.intent = None;
        return false;
    };
    let full = chat.crew.full();
    let label = format!("Changes from {}", s.bots.name(&chat.bot));
    let version = format!("Before {}: {}", s.bots.name(&chat.bot), chat.title);
    let author = s.bots.name(&chat.bot).to_owned();
    if !here(s, &project) {
        if !opened {
            if let Some(intent) = &mut s.bots.put.intent {
                intent.opened = true;
            }
            if !open_project(s, project.clone(), false) {
                open_in_place(s, project, false);
            }
            return true;
        }
        return false;
    }
    if s.away.is_some() || s.agents.pending.is_some() { return false; }
    s.bots.put.intent = None;
    let unsaved = s.unsaved_work();
    let (Some(engine), Some(found)) = (s.engine.as_mut(), s.bots.put.found.get_mut(&id)) else { return false };
    let before = engine.revision();
    let parked = match task_merge::prepare(engine, &found.changes.original, &found.changes.proposed, &found.takes, found.revision) {
        Ok(Prepared::Ready(parked)) => parked,
        Ok(Prepared::Conflicts(conflicts)) => {
            if found.revision != Some(before) {
                found.takes.clear();
            }
            (found.conflicts, found.revision, found.waits) = (conflicts, Some(before), true);
            return true;
        }
        Ok(Prepared::Unchanged) => {
            settled(s, &id);
            s.bots.problem = Some("The project already has these changes.".into());
            return true;
        }
        Err(problem) => {
            found.waits = true;
            s.bots.problem = Some(problem);
            return true;
        }
    };
    found.waits = true;
    let lines = found.changes.proposed.iter().filter(|(path, source)| found.changes.original.get(*path) != Some(*source))
        .map(|(path, _)| format!("Update {}", path.display())).collect();
    let session = (u64::from_str_radix(&kelvin_engine::kiid::Kiid::random().to_string()[..8], 16).unwrap_or_default()) | (1 << 62);
    if full && wanted == Wanted::Put && let Some(folder) = project.parent() {
        LocalHistory::new(folder).commit_full_project_snapshot(&version);
    }
    s.propose_parked(parked, None, label, Author::Agent { name: author }, session, None, None, lines, serde_json::json!({}));
    if s.agents.pending.as_ref().is_none_or(|pending| pending.session != session) {
        s.bots.problem = Some("Kelvin could not show these changes on the design.".into());
        return true;
    }
    match wanted {
        Wanted::Look => {
            s.bots.put.ghost = Some(Ghost { chat: id, session, before });
            act::side(s, Side::Design);
        }
        Wanted::Put => {
            s.settle_proposal(true);
            s.bots.put.applying = Some(Applying { chat: id, before, save: full && !unsaved });
        }
    }
    true
}

fn put(s: &mut State, chat: String) {
    if s.bots.put.ghost.as_ref().is_some_and(|ghost| ghost.chat == chat) {
        s.settle_proposal(true);
    } else {
        want(s, chat, Wanted::Put);
    }
}

fn not_now(s: &mut State, chat: String) {
    if s.bots.put.ghost.take_if(|ghost| ghost.chat == chat).is_some() {
        s.settle_proposal(false);
    }
    settled(s, &chat);
}

fn choose(s: &mut State, chat: String, path: PathBuf, clash: String, side: Version) {
    let Some(found) = s.bots.put.found.get_mut(&chat) else { return };
    found.takes.entry(path.clone()).or_default().each.insert(clash.clone(), side);
    found.conflicts.retain(|(file, open)| *file != path || open.id != clash);
    if found.conflicts.is_empty() {
        want(s, chat, Wanted::Put);
    }
}

fn plate(s: &State, key: &'static str, label: &'static str) -> El {
    let c = &s.theme.c;
    col().key(key).min_w(0.0).padding(step::S4).gap(step::S3).fill(c.raised)
        .corners([radius::PLATE, radius::PLATE, 0.0, 0.0]).border_sides([1.0, 1.0, 0.0, 1.0], c.edge)
        .role("region").label(label)
}

pub(super) fn card(s: &State, chat: &Chat) -> Option<El> {
    let c = &s.theme.c;
    let kit = &s.theme.kit;
    let words = |line: String| text(line).font(ty::MESSAGE).color(c.ink).wrap();
    if let Some((project, revision)) = s.bots.put.done.get(&chat.id) {
        let fresh = s.engine.as_ref().is_some_and(|engine| engine.revision() == *revision);
        let id = chat.id.clone();
        return Some(plate(s, "bots-put-done", "Changes are in the project")
            .child(row().gap(space::BUTTON_GAP).items_center().flex_wrap()
                .child(words(format!("Put into {project}.")))
                .children(fresh.then(|| button(kit, "bots-put-undo", "Undo", Weight::Secondary).on_press(move |s: &mut State| {
                    s.history(false);
                    s.bots.put.done.remove(&id);
                })))));
    }
    let found = s.bots.put.found.get(&chat.id)?;
    let id = chat.id.clone();
    let clashes = found.conflicts.iter().enumerate().map(|(index, (path, clash))| {
        let pick = |side: Version, key: &str, label: &str| {
            let (chat, path, clash) = (id.clone(), path.clone(), clash.id.clone());
            button(kit, format!("{key}-{index}"), label, Weight::Secondary)
                .on_press(move |s: &mut State| choose(s, chat.clone(), path.clone(), clash.clone(), side))
        };
        row().gap(space::BUTTON_GAP).items_center().min_w(0.0)
            .child(text(format!("{} changed here too", clash.name)).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
            .child(pick(Version::Ours, "bots-put-mine", "Mine"))
            .child(pick(Version::Theirs, "bots-put-theirs", "Theirs"))
    });
    let looking = s.bots.put.ghost.as_ref().is_some_and(|ghost| ghost.chat == chat.id);
    let busy = s.bots.put.applying.is_some() || s.bots.put.intent.is_some();
    let actions = row().gap(space::BUTTON_GAP).flex_wrap()
        .children((!looking).then(|| {
            let id = id.clone();
            button(kit, "bots-put-look", "Look", Weight::Secondary).on_press(move |s: &mut State| want(s, id.clone(), Wanted::Look))
        }))
        .child({
            let id = id.clone();
            button(kit, "bots-put", "Put into the project", Weight::Primary).on_press(move |s: &mut State| put(s, id.clone()))
        })
        .child({
            let id = id.clone();
            button(kit, "bots-put-not-now", "Not now", Weight::Secondary).on_press(move |s: &mut State| not_now(s, id.clone()))
        });
    Some(plate(s, "bots-put-card", "Changes wait for you")
        .child(words(found.words.clone()))
        .children(clashes)
        .children((!busy && found.conflicts.is_empty()).then_some(actions)))
}
