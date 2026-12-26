use std::path::PathBuf;

use kelvin_ax::access::Job;
use kelvin_ax::bots::{Bot, Mate, Schedule};
use kelvin_ax::crew::{Event, Message, Party, Phase};
use rune::{TextEdit, Tx};

use super::{Chat, Here, Side, State};

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn chat(s: &mut State) -> Option<&mut Chat> {
    let Here::Chat { chat, .. } = &s.bots.here else { return None };
    let id = chat.clone();
    s.bots.chats.iter_mut().find(|known| known.id == id)
}

fn record(s: &mut State, event: Event) {
    let at = now();
    let Some(chat) = chat(s) else { return };
    if let Err(fault) = chat.crew.apply(at, event) {
        s.bots.problem = Some(format!("Kelvin could not do that. {fault:?}"));
    }
}

fn keep_draft(s: &mut State) {
    let text = std::mem::take(&mut s.bots.edit.text);
    if let Some(chat) = chat(s) {
        chat.draft = text;
    }
}

pub(super) fn add_bot(s: &mut State, name: String, project: PathBuf) -> String {
    let id = format!("custom-{}", kelvin_engine::kiid::Kiid::random());
    let mate = |bot: &str, most| Mate { bot: bot.into(), model: None, most };
    s.bots.bots.insert(id.clone(), Bot {
        id: id.clone(), instructions: format!("Look after {name}. Split larger changes between the specialists and check their work together."), name,
        requested: Job::Design, grant: Some(Job::Design), account: None, model: String::new(), effort: String::new(), schedule: Schedule::Manual, project: Some(project),
        team: vec![mate("schematic", 1), mate("parts", 3), mate("layout", 1), mate("reviewer", 1)], helpers: Vec::new(), face: None, crew_trigger: String::new(),
    });
    s.bots.order.insert(0, id.clone());
    id
}

pub(super) fn go(s: &mut State, here: Here) {
    keep_draft(s);
    s.bots.here = here;
    s.bots.picking = None;
    s.bots.problem = None;
    s.bots.drawer = false;
    let draft = chat(s).map(|chat| {
        chat.unread = false;
        chat.draft.clone()
    });
    s.bots.edit = TextEdit::new(draft.as_deref().unwrap_or_default());
}

pub(super) fn open_bot(s: &mut State, bot: &str, project: Option<PathBuf>) {
    let here = match s.bots.latest(bot) {
        Some(chat) => Here::Chat { chat: chat.id.clone(), member: lead(chat) },
        None => Here::New { bot: bot.to_owned(), project },
    };
    go(s, here);
}

pub(super) fn open_chat(s: &mut State, id: &str) {
    let Some(member) = s.bots.chats.iter().find(|chat| chat.id == id).map(lead) else { return };
    go(s, Here::Chat { chat: id.to_owned(), member });
}

fn lead(chat: &Chat) -> String {
    chat.crew.lead().map(|member| member.seat.name.clone()).unwrap_or_default()
}

pub(super) fn open_member(s: &mut State, name: &str) {
    let Here::Chat { chat, .. } = &s.bots.here else { return };
    let here = Here::Chat { chat: chat.clone(), member: name.to_owned() };
    go(s, here);
}

fn say(s: &mut State, to: Party, text: String, answers: Option<u64>, on_behalf: Option<String>) {
    let Some(number) = chat(s).map(|chat| chat.crew.messages().len() as u64 + 1) else { return };
    record(s, Event::Said(Message { number, from: Party::Person, to, text, ask: false, answers, about: Vec::new(), choices: Vec::new(), on_behalf, passed: None }));
}

pub(super) fn send(s: &mut State) {
    let text = s.bots.edit.text.trim().to_owned();
    if text.is_empty() { return; }
    let Here::Chat { member, .. } = &s.bots.here else { return };
    let to = Party::Bot(member.clone());
    s.bots.edit = TextEdit::default();
    match question(s) {
        Some(number) => answer(s, number, &text),
        None => say(s, to, text, None, None),
    }
}

pub(super) fn question(s: &State) -> Option<u64> {
    let chat = s.bots.chat()?;
    let asked = chat.crew.for_person()?;
    let Here::Chat { member, .. } = &s.bots.here else { return None };
    (asked.from == Party::Bot(member.clone())).then_some(asked.number)
}

pub(super) fn answer(s: &mut State, number: u64, text: &str) {
    let Some(asked) = s.bots.chat().and_then(|chat| chat.crew.message(number)).cloned() else { return };
    let behalf = match &asked.to {
        Party::Bot(name) => Some(name.clone()),
        _ => None,
    };
    say(s, asked.from, text.to_owned(), Some(number), behalf);
}

pub(super) fn stop(s: &mut State, name: &str) {
    let Some(chat) = s.bots.chat() else { return };
    let names: Vec<String> = chat.crew.member(name).into_iter().chain(chat.crew.below(name))
        .filter(|member| super::busy(&member.phase)).map(|member| member.seat.name.clone()).collect();
    for name in names {
        record(s, Event::Ended { name, phase: Phase::Stopped, text: String::new(), points: Vec::new() });
    }
}

pub(super) fn again(s: &mut State, name: &str) {
    let Some(mut launch) = s.bots.chat().and_then(|chat| chat.crew.member(name)).and_then(|member| member.launch.clone()) else { return };
    launch.attempt += 1;
    record(s, Event::Launched { name: name.to_owned(), launch });
}

pub(super) fn resume(s: &mut State) {
    if let Some(chat) = chat(s) { chat.held = false; }
}

pub(super) fn leave(s: &mut State) {
    resume(s);
    let Some(lead) = s.bots.chat().map(lead) else { return };
    stop(s, &lead);
}

pub(super) fn side(s: &mut State, side: Side) {
    s.bots.side = if s.bots.side == Some(side) { None } else { Some(side) };
}

pub(super) fn back(s: &mut State, tx: &mut Tx) -> bool {
    if s.bots.picking.take().is_some() || std::mem::take(&mut s.bots.drawer) || s.bots.side.take().is_some() { return true; }
    let up = s.bots.chat().and_then(|chat| Some((s.bots.member()?.parent.clone()?, chat.id.clone())));
    if let Some((parent, _)) = up {
        open_member(s, &parent);
        return true;
    }
    tx.blur();
    true
}
