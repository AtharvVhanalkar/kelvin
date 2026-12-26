use kelvin_ax::crew::{Entry, Member, Message, Party, Phase, builds};
use rune::{Cursor, El, col, el, row, spacer, text};

use super::super::super::chrome::{Cut, Weight, button, icon_button};
use super::super::super::icons;
use super::super::{Chat, Here, Side, State, act, busy, faces, member_name, thread};
use thread::plan;
use crate::theme::{radius, space, step, text as ty};

const FACE: f32 = 24.0;
const SMALL_FACE: f32 = 18.0;
const CHOICE_H: f32 = 36.0;
const MOST_FACES: usize = 5;

fn asked(s: &State) -> Option<&Message> {
    let number = act::question(s)?;
    s.bots.chat()?.crew.message(number)
}

pub(super) fn choose(s: &mut State) -> bool {
    let Some(message) = asked(s) else { return false };
    let Some(choice) = s.bots.edit.text.trim().parse::<usize>().ok().and_then(|number| message.choices.get(number.checked_sub(1)?)) else { return false };
    let (number, choice) = (message.number, choice.label.clone());
    s.bots.edit = rune::TextEdit::default();
    act::answer(s, number, &choice);
    true
}

fn question(s: &State, chat: &Chat, message: &Message) -> El {
    let c = &s.theme.c;
    let asker = message.on_behalf.as_deref().or(match &message.from {
        Party::Bot(name) => Some(name.as_str()),
        _ => None,
    });
    let member = asker.and_then(|name| chat.crew.member(name));
    let bot = member.map_or("projects", |member| member.seat.bot.as_str());
    let name = member.map_or_else(|| "Kelvin".to_owned(), |member| thread::who(s, member));
    let waiting = chat.crew.open_questions().filter(|other| other.to == Party::Person).count().saturating_sub(1);
    let head = row().gap(step::S2).items_center().min_w(0.0)
        .child(faces::face(s, bot, FACE))
        .child(Cut::Tail.text(name).font(ty::BODY_STRONG).color(c.ink).max_lines(1).min_w(0.0).shrink())
        .child(text("needs a decision").font(ty::LABEL).color(c.ink_muted).max_lines(1))
        .child(spacer())
        .children((waiting > 0).then(|| text(format!("{waiting} more")).font(ty::LABEL).color(c.ink)));
    let number = message.number;
    let choices = message.choices.iter().enumerate().map(|(index, choice)| {
        let answer = choice.label.clone();
        row().key(format!("bots-choice-{}", index + 1)).min_h(CHOICE_H).gap(step::S3).px(step::S3).items_center().radius(radius::CONTROL).fill(c.hover)
            .cursor(Cursor::Pointer).hover(c.active).press(c.pressed).focusable(true).role("button").label(choice.label.clone())
            .child(text(&choice.label).font(ty::BODY_MEDIUM).color(c.ink).wrap().grow(1.0).min_w(0.0))
            .child(el().min_w(20.0).h(20.0).center().radius(radius::KEYCAP).fill(c.raised).border(0.5, c.edge).a11y_hidden()
                .child(text(format!("{}", index + 1)).font(ty::MICRO).color(c.keycap_ink)))
            .on_press(move |s: &mut State| act::answer(s, number, &answer))
    });
    col().key("bots-question").min_w(0.0).padding(step::S4).gap(step::S2H).fill(c.raised)
        .corners([radius::PLATE, radius::PLATE, 0.0, 0.0]).border_sides([1.0, 1.0, 0.0, 1.0], c.edge)
        .role("region").label("A decision is needed")
        .child(head)
        .child(text(&message.text).font(ty::MESSAGE).color(c.ink).wrap_anywhere().selectable(true))
        .children(thread::items(s, "bots-question", &message.about))
        .child(col().gap(step::S1).children(choices))
}

fn held(s: &State, chat: &Chat) -> El {
    let c = &s.theme.c;
    let at_work: Vec<&Member> = chat.crew.members().filter(|member| busy(&member.phase)).collect();
    let words = match at_work.as_slice() {
        [] => "The bot was at work when Kelvin closed. Its work is kept.".to_owned(),
        [member] => format!("{} was at work when Kelvin closed. Its work is kept.", member_name(s, member)),
        more => format!("{} bots were at work when Kelvin closed. Their work is kept.", more.len()),
    };
    col().key("bots-held").min_w(0.0).padding(step::S4).gap(step::S3).fill(c.raised)
        .corners([radius::PLATE, radius::PLATE, 0.0, 0.0]).border_sides([1.0, 1.0, 0.0, 1.0], c.edge)
        .role("region").label("Work was held")
        .child(text(words).font(ty::MESSAGE).color(c.ink).wrap())
        .child(row().gap(space::BUTTON_GAP).flex_wrap()
            .child(button(&s.theme.kit, "bots-continue", "Continue", Weight::Primary).on_press(act::resume))
            .child(button(&s.theme.kit, "bots-leave", "Leave stopped", Weight::Secondary).on_press(act::leave)))
}

fn last_did(member: &Member) -> Option<(u64, &str)> {
    member.entries.iter().rev().find_map(|(at, entry)| match entry {
        Entry::Did(words) => Some((*at, words.as_str())),
        _ => None,
    })
}

fn looked_up(s: &State, chat: &Chat, others: &[&Member]) -> Option<String> {
    if chat.crew.plan().is_some() || others.iter().any(|member| member.parent.is_none() || builds(member.seat.access)) { return None; }
    let mut names: Vec<String> = Vec::new();
    for name in others.iter().map(|member| s.bots.name(&member.seat.bot).to_owned()) {
        if !names.contains(&name) { names.push(name); }
    }
    let subjects: Vec<String> = others.iter().map(|member| {
        let job = member.seat.job.lines().next().unwrap_or_default().trim_end_matches('.');
        job.strip_prefix("Look up ").or_else(|| job.strip_prefix("Find ")).unwrap_or(job).to_owned()
    }).collect();
    let verb = if names.len() == 1 { "looks" } else { "look" };
    Some(format!("{} {verb} up {}", thread::listed(&names), thread::listed(&subjects)))
}

fn matters(s: &State, chat: &Chat, others: &[&Member]) -> String {
    let crew = &chat.crew;
    if let Some(words) = looked_up(s, chat, others) { return words; }
    let waits = crew.open_questions().find_map(|message| {
        let (Party::Bot(from), Party::Bot(to)) = (&message.from, &message.to) else { return None };
        others.iter().any(|member| member.seat.name == *from).then(|| Some((crew.member(from)?, crew.member(to)?)))?
    });
    if let Some((from, to)) = waits {
        return format!("{} waits for {}", thread::who(s, from), thread::who(s, to));
    }
    match others.iter().filter_map(|member| Some((last_did(member)?, *member))).max_by_key(|((at, _), _)| *at) {
        Some(((_, words), member)) => format!("{}: {words}", thread::who(s, member)),
        None => format!("{} is working", thread::who(s, others[0])),
    }
}

fn crew_line(s: &State, chat: &Chat, member: &Member) -> Option<El> {
    let c = &s.theme.c;
    let helpers = member.parent.is_some();
    let others: Vec<&Member> = if helpers {
        chat.crew.below(&member.seat.name)
    } else {
        chat.crew.members().filter(|other| other.seat.name != member.seat.name).collect()
    }.into_iter().filter(|other| busy(&other.phase)).collect();
    let full = chat.crew.full() && busy(&member.phase);
    let others = if others.is_empty() && full { vec![member] } else { others };
    if others.is_empty() || s.bots.side == Some(Side::Crew) && !full { return None; }
    let bots: Vec<&str> = others.iter().take(MOST_FACES).map(|other| other.seat.bot.as_str()).collect();
    let words = matters(s, chat, &others);
    let working = others.iter().filter(|other| other.phase == Phase::Working).count();
    let count = if working == 0 { "Waiting".to_owned() } else { format!("{working} working") };
    let line = row().key("bots-crew-line").h(space::PRIMARY_H).grow(1.0).gap(step::S2).px(step::S2H).items_center().min_w(0.0).radius(radius::CONTROL)
        .cursor(Cursor::Pointer).hover(c.hover).press(c.pressed).focusable(true).role("button").label(format!("{words}, {count}. Show the crew"))
        .child(thread::faces_of(s, &bots, SMALL_FACE))
        .child(Cut::Tail.text(words).font(ty::LABEL).color(c.ink).max_lines(1).grow(1.0).min_w(0.0))
        .child(text(count).font(ty::LABEL).color(c.ink_muted))
        .on_press(|s: &mut State| act::side(s, Side::Crew));
    let name = member.seat.name.clone();
    let stop = full.then(|| icon_button(c, "bots-crew-stop".into(), &icons::STOP, space::PRIMARY_H, false)
        .role("button").label("Stop").help("Stop").on_press(move |s: &mut State| act::stop(s, &name)));
    Some(row().min_w(0.0).items_center().gap(step::S1).child(line).children(stop))
}

pub(super) fn view(s: &State) -> Option<(El, bool)> {
    let chat = s.bots.chat()?;
    if let Some(message) = asked(s) {
        return Some((question(s, chat, message), true));
    }
    if chat.held {
        return Some((held(s, chat), true));
    }
    let Here::Chat { .. } = s.bots.here else { return None };
    let member = s.bots.member()?;
    if let Some(row) = plan::ready(s, chat, member) {
        return Some((row, true));
    }
    crew_line(s, chat, member).map(|line| (line, false))
}
