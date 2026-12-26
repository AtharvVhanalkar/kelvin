use std::path::PathBuf;

use kelvin_ax::access::Job;
use kelvin_ax::bots::{Bot, Mate, Model, Schedule, Standing};
use kelvin_ax::crew::{Crew, Event, Message, Party, Phase, Seat};
use rune::{TextEdit, Tx};

use super::{Chat, Here, Side, State, now, programs, store};

fn chat(s: &mut State) -> Option<&mut Chat> {
    let Here::Chat { chat, .. } = &s.bots.here else { return None };
    let id = chat.clone();
    s.bots.chats.iter_mut().find(|known| known.id == id)
}

pub(super) fn record(s: &mut State, event: Event) {
    let at = now();
    let Some(chat) = chat(s) else { return };
    if let Err(fault) = chat.apply(at, event) {
        s.bots.problem = Some(format!("Kelvin could not do that. {fault}"));
    }
}

pub(super) fn add_bot(s: &mut State, name: String, project: PathBuf) -> String {
    let id = format!("custom-{}", kelvin_engine::kiid::Kiid::random());
    let mate = |bot: &str, most| Mate { bot: bot.into(), model: None, most };
    s.bots.bots.insert(id.clone(), Bot {
        id: id.clone(), instructions: format!("Look after {name}. Split larger changes between the specialists and check their work together."), name,
        requested: Job::Whole, grant: Some(Job::Whole), account: None, model: String::new(), effort: String::new(), schedule: Schedule::Manual, project: Some(project),
        team: vec![mate("schematic", 1), mate("parts", 3), mate("layout", 1), mate("reviewer", 1)], helpers: Vec::new(), face: None, crew_trigger: String::new(), full: false, makes: false, made_by: None,
    });
    s.bots.order.insert(0, id.clone());
    id
}

pub(super) fn go(s: &mut State, here: Here) {
    store::keep_draft(&mut s.bots);
    store::sync(&mut s.bots);
    arrive(s, here);
}

pub(super) fn arrive(s: &mut State, here: Here) {
    s.bots.here = here;
    s.bots.picking = None;
    s.bots.problem = store::unsaved(&s.bots);
    s.bots.drawer = false;
    let opened = match &s.bots.here {
        Here::New { bot, .. } | Here::Page(bot) => Some(bot.clone()),
        _ => s.bots.chat().map(|chat| chat.bot.clone()),
    };
    if let Some(bot) = opened {
        s.bots.store.layout.fresh.remove(&bot);
    }
    let draft = chat(s).map(|chat| {
        chat.unread = false;
        chat.draft.clone()
    });
    let draft = match &s.bots.here {
        Here::New { bot, .. } => s.bots.store.layout.drafts.get(bot).cloned(),
        _ => draft,
    };
    s.bots.edit = TextEdit::new(draft.as_deref().unwrap_or_default());
    match s.bots.here.clone() {
        Here::New { bot, .. } if s.bots.store.home.is_some() => {
            let own = s.bots.bot(&bot).and_then(|bot| Some(Model { account: bot.account.clone()?, model: bot.model.clone(), effort: bot.effort.clone() }));
            s.bots.model = own.unwrap_or_else(|| programs::default_model(&s.bots));
        }
        Here::Page(bot) => store::reopen(&mut s.bots, &bot),
        _ => {}
    }
}

fn held_back(s: &State, model: &Model) -> Option<String> {
    s.bots.account(&model.account).filter(|account| !account.allowed).map(|account| format!("Allow {} in Accounts first.", account.name))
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

pub(super) fn say(s: &mut State, to: Party, text: String, answers: Option<u64>, on_behalf: Option<String>) {
    let Some(number) = chat(s).map(|chat| chat.crew.messages().len() as u64 + 1) else { return };
    record(s, Event::Said(Message { number, from: Party::Person, to, text, ask: false, answers, about: Vec::new(), choices: Vec::new(), why: String::new(), on_behalf, passed: None }));
}

pub(super) fn send(s: &mut State) {
    let text = s.bots.edit.text.trim().to_owned();
    if text.is_empty() { return super::thread::plan::build_if_waiting(s); }
    let model = s.bots.member().map_or_else(|| s.bots.model.clone(), |member| member.seat.model.clone());
    if let Some(problem) = held_back(s, &model) {
        s.bots.problem = Some(problem);
        return;
    }
    let member = match &s.bots.here {
        Here::Chat { member, .. } => member.clone(),
        Here::New { bot, project } => {
            let (bot, project) = (bot.clone(), project.clone());
            return start(s, &bot, project, text);
        }
        _ => return,
    };
    let to = Party::Bot(member);
    s.bots.edit = TextEdit::default();
    match question(s) {
        Some(number) => answer(s, number, &text),
        None => say(s, to, text, None, None),
    }
}

fn start(s: &mut State, bot: &str, project: Option<PathBuf>, text: String) {
    let Some(known) = s.bots.bot(bot) else { return };
    let Some(access) = known.effective_job() else {
        s.bots.problem = Some(format!("{} has no permission yet. Set it on the bot's page.", s.bots.name(bot)));
        return;
    };
    let at = now();
    let projects = projects(s);
    let seat = Seat { full: super::composer::full_for(s, known), ..Seat::lead(known, &s.bots.bots, access, s.bots.model.clone(), project.clone(), projects) };
    let id = format!("chat-{}", kelvin_engine::kiid::Kiid::random());
    let title = text.lines().next().unwrap_or_default().to_owned();
    let mut chat = Chat { id: id.clone(), bot: bot.to_owned(), name: s.bots.name(bot).to_owned(), project, title, crew: Crew::default(), draft: String::new(), unread: false, held: false, log: Vec::new() };
    if let Err(fault) = chat.apply(at, Event::Opened { seat }) {
        s.bots.problem = Some(format!("Kelvin could not do that. {fault}"));
        return;
    }
    s.bots.edit = TextEdit::default();
    s.bots.chats.push(chat);
    go(s, Here::Chat { chat: id, member: "lead".into() });
    say(s, Party::Bot("lead".into()), text, None, None);
}

fn projects(s: &State) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = super::page::open_project(s).into_iter()
        .chain(s.bots.bots.values().filter_map(|bot| bot.project.clone()))
        .chain(s.manager.recent.iter().filter(|recent| recent.exists).map(|recent| recent.file.clone()))
        .collect();
    found.sort();
    found.dedup();
    found
}

pub(super) fn drop_bot(s: &mut State, id: &str) {
    s.bots.bots.remove(id);
    s.bots.order.retain(|known| known != id);
    for bot in s.bots.bots.values_mut() {
        bot.team.retain(|mate| mate.bot != id);
    }
    s.bots.page.memory.remove(id);
}

pub(super) fn take_back(s: &mut State, bot: &str, key: &str) {
    let Some(before) = s.bots.store.versions.get(bot).and_then(|versions| versions.iter().find(|version| version.key == key)).map(|version| version.before.clone()) else { return };
    store::settle(&mut s.bots, bot, key, Standing::Undone, before);
}

pub(super) fn use_version(s: &mut State, bot: &str, key: &str, instructions: String) {
    store::settle(&mut s.bots, bot, key, Standing::Used, instructions);
}

pub(super) fn retry(s: &mut State, name: &str) {
    say(s, Party::Bot(name.to_owned()), "Try again".into(), None, None);
}

pub(super) fn attach(_: &mut State, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: "Add a project".into(), ..Default::default() }.filter("KiCad project", &["kicad_pro"]);
    tx.open_file(options, |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| match result {
        Ok(Some(file)) => match &mut s.bots.here {
            Here::New { project, .. } => *project = Some(file),
            _ => {
                if let Some(chat) = chat(s) { chat.project = Some(file); }
            }
        },
        Ok(None) => {}
        Err(error) => s.bots.problem = Some(error.to_string()),
    });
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

pub(super) fn explain(s: &mut State, number: u64, words: &str) {
    let Some(asked) = s.bots.chat().and_then(|chat| chat.crew.message(number)).cloned() else { return };
    say(s, asked.from, words.to_owned(), None, None);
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

pub(super) fn choose_model(s: &mut State, model: Model) {
    match &s.bots.here {
        Here::Chat { member, .. } => record(s, Event::Chose { name: member.clone(), model }),
        _ => s.bots.model = model,
    }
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
