use kelvin_ax::crew::{Cause, Entry, Member, Message, Party, Phase, Point, Pointer};
use rune::{Cursor, El, col, el, icon, row, text};
use rune_kit::{Markdown, MarkdownStyle, glyphs};

use super::super::super::chrome::{Cut, Weight, button, disclosure};
use super::super::{Here, Side, State, act, faces, first_sentence, picker};
use super::{finished, listed, faces_of, made, plan, who};
use crate::theme::{radius, space, step, stroke, text as ty};

const FACE: f32 = 20.0;
const INDENT: f32 = FACE + step::S2;
const PERSON_PART: f32 = 0.76;
const MARK: f32 = 16.0;
const RING: f32 = 9.0;
const PAD_DOT: f32 = 5.0;

#[derive(Clone, PartialEq)]
enum Voice {
    Person,
    Bot(String),
    Trace,
    Document,
}

pub(super) struct Block {
    voice: Voice,
    el: El,
}

pub(super) fn trace_block(el: El) -> Block {
    Block { voice: Voice::Trace, el }
}

fn name_of(s: &State, party: &Party) -> String {
    match party {
        Party::Person => "you".into(),
        Party::Kelvin => "Kelvin".into(),
        Party::Bot(name) => s.bots.chat().and_then(|chat| chat.crew.member(name)).map_or_else(|| name.clone(), |member| who(s, member)),
    }
}

fn bot_of<'a>(s: &'a State, name: &str) -> &'a str {
    s.bots.chat().and_then(|chat| chat.crew.member(name)).map_or("projects", |member| member.seat.bot.as_str())
}

fn person(s: &State, words: &str, column: f32) -> El {
    let c = &s.theme.c;
    row().justify_end().min_w(0.0).child(
        row().min_w(0.0).shrink().max_w((column * PERSON_PART).floor()).px(step::S3H).py(step::S2H).radius(radius::PLATE).fill(c.well)
            .child(text(words).font(ty::MESSAGE).color(c.ink).wrap_anywhere().selectable(true).shrink().min_w(0.0)),
    )
}

fn ring(color: rune::Color) -> El {
    el().size(MARK, MARK).center().a11y_hidden().child(el().size(RING, RING).radius(radius::FULL).border(stroke::RING, color))
}

fn brief(s: &State, member: &Member, column: f32) -> Block {
    let c = &s.theme.c;
    let starter = member.parent.as_deref().and_then(|name| s.bots.chat()?.crew.member(name));
    let heading = starter.map(|starter| row().gap(step::S2).items_center()
        .child(faces::face(s, &starter.seat.bot, FACE))
        .child(Cut::Tail.text(who(s, starter)).font(ty::BODY_MEDIUM).color(c.ink).max_lines(1).min_w(0.0).shrink()));
    let done = member.seat.done.iter().map(|want| row().gap(step::S2).items_start().min_w(0.0)
        .child(ring(c.ink_muted).mt(step::HALF))
        .child(text(want).font(ty::BODY).color(c.ink).wrap_anywhere().selectable(true).grow(1.0).min_w(0.0)));
    let job = row().child(row().min_w(0.0).shrink().max_w((column * PERSON_PART).floor()).px(step::S3H).py(step::S2H).radius(radius::PLATE).fill(c.well)
        .child(text(&member.seat.job).font(ty::MESSAGE).color(c.ink).wrap_anywhere().selectable(true).shrink().min_w(0.0)));
    Block { voice: Voice::Person, el: col().key("bots-brief").gap(step::S2).min_w(0.0).children(heading).child(job).child(col().gap(step::S1).children(done)) }
}

pub(super) fn markdown(key: String, words: &str, style: &MarkdownStyle) -> El {
    Markdown::new(words).selectable(true).tasks_read_only().scroll_wide(true).render(style).key(key).min_w(0.0)
}

fn show_item(s: &mut State, label: &str) {
    s.bots.side = Some(Side::Design);
    let ids: std::collections::HashSet<_> = s.board().map(|board| board.footprints.iter().filter(|part| part.reference() == label).map(|part| part.uuid).collect()).unwrap_or_default();
    if ids.is_empty() { return; }
    s.set_view(super::super::super::View::Board);
    s.set_selection(ids);
    s.cross_probe(true);
}

pub(in super::super) fn items(s: &State, key: &str, about: &[Pointer]) -> Option<El> {
    if about.is_empty() { return None; }
    let c = &s.theme.c;
    Some(row().flex_wrap().gap(step::S2).children(about.iter().enumerate().map(|(index, item)| {
        let label = item.label().to_owned();
        col().key(format!("{key}-item-{index}")).min_h(space::ICON_BUTTON).justify_center().px(step::HALF).radius(radius::INSET)
            .cursor(Cursor::Pointer).hover(c.hover).press(c.pressed).focusable(true).role("button").label(format!("Show {label} on the board"))
            .help("Show on the board")
            .child(text(&label).font(ty::MONO).color(c.ink))
            .child(el().h(1.0).border(0.5, c.ink_muted).border_dash(1.0, 2.0).a11y_hidden())
            .on_press(move |s: &mut State| show_item(s, &label))
    })))
}

fn speaker_head(s: &State, bot: &str, name: String, after: Option<String>) -> El {
    let c = &s.theme.c;
    row().gap(step::S2).items_center().min_w(0.0)
        .child(faces::face(s, bot, FACE))
        .child(Cut::Tail.text(name).font(ty::BODY_MEDIUM).color(c.ink).max_lines(1).min_w(0.0).shrink())
        .children(after.map(|after| Cut::Tail.text(after).font(ty::LABEL).color(c.ink_muted).max_lines(1).min_w(0.0).shrink()))
}

fn said(s: &State, key: &str, words: &str, about: &[Pointer]) -> El {
    let c = &s.theme.c;
    col().pl(INDENT).gap(step::S1).min_w(0.0)
        .child(text(words).font(ty::BODY).color(c.ink).wrap_anywhere().selectable(true).min_w(0.0))
        .children(items(s, key, about))
}

fn exchange(s: &State, member: &Member, message: &Message, from: &str) -> Block {
    let c = &s.theme.c;
    let key = format!("bots-message-{}", message.number);
    let after = match (&message.to, message.ask) {
        (to, true) => Some(format!("asked {}", name_of(s, to))),
        (Party::Bot(to), false) if member.seat.name == from => Some(format!("told {}", name_of(s, &Party::Bot(to.clone())))),
        _ => None,
    };
    let answer = s.bots.chat().and_then(|chat| chat.crew.messages().iter().find(|known| known.answers == Some(message.number)));
    let answered = answer.and_then(|answer| {
        let Party::Bot(name) = &answer.from else { return None };
        Some(col().gap(step::S1).pl(INDENT).pt(step::S1)
            .child(speaker_head(s, bot_of(s, name), name_of(s, &answer.from), None))
            .child(said(s, &format!("{key}-answer"), &answer.text, &answer.about)))
    });
    let waiting = (message.ask && answer.is_none()).then(|| text("Waiting for an answer").font(ty::LABEL).color(c.ink_muted).pl(INDENT));
    Block {
        voice: Voice::Bot(from.to_owned()),
        el: col().key(key.clone()).gap(step::S1).min_w(0.0)
            .child(speaker_head(s, bot_of(s, from), name_of(s, &message.from), after))
            .child(said(s, &key, &message.text, &message.about))
            .children(answered)
            .children(waiting),
    }
}

fn message(s: &State, member: &Member, index: usize, number: u64, column: f32, style: &MarkdownStyle) -> Option<Block> {
    let chat = s.bots.chat()?;
    let message = chat.crew.message(number)?;
    let me = &member.seat.name;
    if chat.crew.messages().iter().any(|other| other.passed == Some(number) && other.to == Party::Person) { return None; }
    if let Some(question) = message.answers {
        let asked = chat.crew.message(question)?;
        if matches!(asked.from, Party::Bot(_)) && matches!(asked.to, Party::Bot(_)) { return None; }
    }
    if Some(number) == act::question(s) { return None; }
    let key = format!("bots-message-{number}");
    let c = &s.theme.c;
    Some(match (&message.from, &message.to) {
        (Party::Person, _) => Block { voice: Voice::Person, el: person(s, &super::super::mentions::display(&chat.crew, &message.text), column).key(key) },
        (Party::Kelvin, _) => Block { voice: Voice::Trace, el: text(&message.text).key(key).font(ty::LABEL).color(c.ink_muted).wrap_anywhere().selectable(true) },
        (Party::Bot(from), Party::Person) => match &message.on_behalf {
            Some(behalf) if message.ask => exchange(s, member, &Message { from: Party::Bot(behalf.clone()), ..message.clone() }, behalf),
            _ => Block {
                voice: Voice::Bot(from.clone()),
                el: col().key(key.clone()).gap(step::S2).min_w(0.0)
                    .child(super::reply::body(s, index, &message.text, column, style))
                    .children(items(s, &key, &message.about)),
            },
        },
        (Party::Bot(from), _) if from == me || matches!(&message.to, Party::Bot(to) if to == me) => exchange(s, member, message, from),
        _ => return None,
    })
}

fn did(s: &State, member: &Member, first: usize, steps: &[&str], live: bool) -> Block {
    let c = &s.theme.c;
    let open_key = (member.seat.name.clone(), first);
    let open = steps.len() > 1 && s.bots.thread.open.contains(&open_key);
    let newest = steps.last().copied().unwrap_or_default();
    let earlier = steps.len().saturating_sub(1);
    let more = (earlier > 0).then(|| format!("and {earlier} more step{}", if earlier == 1 { "" } else { "s" }));
    let line = row().key(format!("bots-did-{first}")).gap(step::S2).items_center().min_h(space::ICON_BUTTON).px(step::S1H).mx(-step::S1H).shrink().min_w(0.0)
        .children(live.then(|| faces::alive(s, &member.seat.bot, MARK)))
        .child(Cut::Tail.text(if open { format!("{} steps", steps.len()) } else { newest.to_owned() }).font(ty::LABEL).color(if live { c.ink } else { c.ink_muted }).max_lines(1).shrink().min_w(0.0))
        .children(more.clone().filter(|_| !open).map(|more| text(more).font(ty::LABEL).color(c.ink_muted).max_lines(1)))
        .children(more.is_some().then(|| disclosure(c, open)));
    let line = match more {
        Some(more) => line.radius(radius::ROW).cursor(Cursor::Pointer).hover(c.hover).press(c.pressed).focusable(true).role("button")
            .label(format!("{newest}, {more}. {} the steps", if open { "Hide" } else { "Show" }))
            .on_press(move |s: &mut State| {
                if !s.bots.thread.open.remove(&open_key) { s.bots.thread.open.insert(open_key.clone()); }
            }),
        None => line.role("status").label(newest.to_owned()),
    };
    let trace = open.then(|| col().key(format!("bots-steps-{first}")).ml(step::HALF).pl(step::S3).border_sides([0.0, 0.0, 0.0, 1.0], c.rule)
        .children(steps.iter().map(|words| row().gap(step::S2).items_center().min_h(space::FIELD_H).min_w(0.0)
            .child(el().size(PAD_DOT, PAD_DOT).radius(radius::FULL).fill(c.ink_muted).a11y_hidden().ml(-(step::S3 + PAD_DOT / 2.0 + 0.5)))
            .child(text(*words).font(ty::LABEL).color(c.ink_muted).wrap_anywhere().selectable(true).grow(1.0).min_w(0.0)))));
    Block { voice: Voice::Trace, el: col().min_w(0.0).child(row().min_w(0.0).child(line)).children(trace) }
}

pub(super) fn link_line(s: &State, key: String, label: String) -> El {
    let c = &s.theme.c;
    row().key(key).gap(step::S2).items_center().min_h(space::ICON_BUTTON).px(step::S1H).mx(-step::S1H).shrink().min_w(0.0)
        .radius(radius::ROW).cursor(Cursor::Pointer).hover(c.hover).press(c.pressed).focusable(true).role("button").label(label)
}

fn started(s: &State, first: usize, names: &[&str]) -> Block {
    let c = &s.theme.c;
    let crew = s.bots.chat().map(|chat| &chat.crew);
    let members: Vec<&Member> = names.iter().filter_map(|name| crew?.member(name)).collect();
    let bots: Vec<&str> = members.iter().map(|member| member.seat.bot.as_str()).collect();
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for bot in &bots {
        match counted.iter_mut().find(|(known, _)| known == bot) {
            Some((_, count)) => *count += 1,
            None => counted.push((bot, 1)),
        }
    }
    let said: Vec<String> = counted.iter().map(|&(bot, count)| if count == 1 { s.bots.name(bot).to_owned() } else { format!("{count} {}", s.bots.name(bot)) }).collect();
    let words = format!("Started {}", listed(&said));
    let line = link_line(s, format!("bots-started-{first}"), format!("{words}. Show the crew"))
        .child(faces_of(s, &bots, FACE))
        .child(Cut::Tail.text(words).font(ty::LABEL).color(c.ink_muted).max_lines(1).shrink().min_w(0.0))
        .on_press(|s: &mut State| if s.bots.side != Some(Side::Crew) { act::side(s, Side::Crew) });
    Block { voice: Voice::Trace, el: row().min_w(0.0).child(line) }
}

fn returned(s: &State, index: usize, name: &str) -> Option<Block> {
    let c = &s.theme.c;
    let member = s.bots.chat()?.crew.member(name)?;
    let result = member.entries.iter().rev().find_map(|(_, entry)| match entry {
        Entry::Ended { text, .. } => Some(text.as_str()),
        _ => None,
    }).unwrap_or_default();
    let verb = match member.phase {
        Phase::Stopped => "stopped",
        Phase::Failed(_) => "could not finish",
        _ => "finished",
    };
    let title = who(s, member);
    let words = format!("{verb}. {}", first_sentence(result));
    let words = if result.is_empty() { verb.to_owned() } else { words };
    let to = name.to_owned();
    let line = link_line(s, format!("bots-returned-{index}"), format!("{title} {words} Open its conversation"))
        .child(faces::face(s, &member.seat.bot, FACE))
        .child(text(title).font(ty::BODY_MEDIUM).color(c.ink).max_lines(1))
        .child(Cut::Tail.text(words).font(ty::LABEL).color(c.ink_muted).max_lines(1).shrink().min_w(0.0))
        .on_press(move |s: &mut State| act::open_member(s, &to));
    Some(Block { voice: Voice::Trace, el: row().min_w(0.0).child(line) })
}

fn point(s: &State, index: usize, point: &Point) -> El {
    let c = &s.theme.c;
    let (mark, state, detail) = match (&point.found, &point.claim) {
        (Some((true, found)), _) => (icon(&glyphs::CHECK_SMALL, MARK).color(c.ink), "Confirmed", Some(found.clone())),
        (Some((false, found)), _) => (icon(&glyphs::CIRCLE_X, MARK).color(c.error), "Not met", Some(found.clone())),
        (None, Some((_, claim))) => (ring(c.warning), "Not confirmed", Some(format!("Not confirmed: {claim}"))),
        (None, None) => (ring(c.warning), "Not checked", None),
    };
    row().key(format!("bots-point-{index}")).gap(step::S2).items_start().min_w(0.0).role("group").label(format!("{state}. {}", point.want))
        .child(mark.mt(step::HALF))
        .child(col().min_w(0.0).grow(1.0).gap(step::HALF)
            .child(text(&point.want).font(ty::BODY).color(c.ink).wrap_anywhere().selectable(true))
            .children(detail.map(|detail| text(detail).font(ty::LABEL).color(c.ink_muted).wrap_anywhere().selectable(true))))
}

fn failed(s: &State, member: &Member, cause: &Cause, words: &str) -> El {
    let c = &s.theme.c;
    let plain = match cause {
        Cause::Limit => "The account reached its usage limit.",
        Cause::Died => "The agent stopped unexpectedly.",
        Cause::Hung => "The agent stopped answering.",
        Cause::Account => "The account is signed out.",
        Cause::Share => "It used the time or tokens for one request. The work so far is kept.",
    };
    let said = if words.is_empty() { plain } else { words };
    let name = member.seat.name.clone();
    let again = |weight| button(&s.theme.kit, "bots-retry", "Try again", weight).on_press(move |s: &mut State| act::retry(s, &name));
    let actions: Vec<El> = match cause {
        Cause::Limit => vec![
            button(&s.theme.kit, "bots-other-model", "Use another model", Weight::Primary).on_press(|s: &mut State| s.bots.picking = Some(picker::Picking::Chat)),
            again(Weight::Secondary),
        ],
        Cause::Died | Cause::Hung => vec![again(Weight::Primary)],
        Cause::Share => vec![button(&s.theme.kit, "bots-go-on", "Continue", Weight::Primary).on_press({
            let name = member.seat.name.clone();
            move |s: &mut State| act::retry(s, &name)
        })],
        Cause::Account => vec![button(&s.theme.kit, "bots-sign-in", "Sign in", Weight::Primary).on_press(|s: &mut State| act::go(s, Here::Accounts))],
    };
    col().key("bots-failed").gap(step::S2).min_w(0.0)
        .child(row().gap(step::S2).items_start().min_w(0.0)
            .child(icon(&glyphs::CIRCLE_X, MARK).color(c.error).mt(step::HALF))
            .child(text(said).font(ty::BODY).color(c.ink).wrap_anywhere().selectable(true).grow(1.0).min_w(0.0)))
        .child(row().gap(space::BUTTON_GAP).flex_wrap().pl(MARK + step::S2).children(actions))
}

fn ended(s: &State, member: &Member, index: usize, phase: &Phase, words: &str, latest: bool, column: f32, style: &MarkdownStyle) -> Option<Block> {
    let c = &s.theme.c;
    let el = match phase {
        Phase::Stopped => text("You stopped this.").key(format!("bots-stopped-{index}")).font(ty::LABEL).color(c.ink_muted),
        Phase::Failed(cause) if latest => failed(s, member, cause, words),
        Phase::Failed(_) => text(words).key(format!("bots-failure-{index}")).font(ty::LABEL).color(c.ink_muted).wrap_anywhere(),
        _ => {
            let points = (latest && !member.points.is_empty() && !finished::applies(s, member)).then(|| col().gap(step::S2H).min_w(0.0)
                .children(member.points.iter().enumerate().map(|(at, item)| point(s, at, item))));
            if words.is_empty() && points.is_none() { return None; }
            col().key(format!("bots-ended-{index}")).gap(step::S3).min_w(0.0)
                .children((!words.is_empty()).then(|| super::reply::body(s, index, words, column, style)))
                .children(points)
        }
    };
    Some(Block { voice: Voice::Bot(member.seat.name.clone()), el })
}

pub(super) fn view(s: &State, member: &Member, column: f32, working: bool, style: &MarkdownStyle) -> Vec<El> {
    let entries = &member.entries;
    let latest_end = entries.iter().rposition(|(_, entry)| matches!(entry, Entry::Ended { .. }));
    let mut blocks: Vec<Block> = Vec::new();
    if !member.seat.job.is_empty() {
        blocks.push(brief(s, member, column));
    }
    let mut documents = plan::placed(s, member, column).into_iter().peekable();
    let place = |blocks: &mut Vec<Block>, placed: plan::Placed| blocks.push(Block { voice: if placed.document { Voice::Document } else { Voice::Trace }, el: placed.el });
    let mut index = 0;
    while index < entries.len() {
        while let Some(placed) = documents.next_if(|placed| placed.entry <= index) {
            place(&mut blocks, placed);
        }
        let until = documents.peek().map_or(entries.len(), |placed| placed.entry);
        let first = index;
        let block = match &entries[index].1 {
            Entry::Did(_) => {
                let steps: Vec<&str> = entries[index..until].iter().map_while(|(_, entry)| match entry {
                    Entry::Did(words) => Some(words.as_str()),
                    _ => None,
                }).collect();
                index += steps.len();
                Some(did(s, member, first, &steps, working && index == entries.len()))
            }
            Entry::Started(_) => {
                let names: Vec<&str> = entries[index..until].iter().map_while(|(_, entry)| match entry {
                    Entry::Started(name) => Some(name.as_str()),
                    _ => None,
                }).collect();
                index += names.len();
                Some(started(s, first, &names))
            }
            Entry::Made(_) => {
                let ids: Vec<&str> = entries[index..until].iter().map_while(|(_, entry)| match entry {
                    Entry::Made(id) => Some(id.as_str()),
                    _ => None,
                }).collect();
                index += ids.len();
                Some(made::line(s, first, &ids))
            }
            other => {
                index += 1;
                match other {
                    Entry::Message(number) => message(s, member, first, *number, column, style),
                    Entry::Returned(name) => returned(s, first, name),
                    Entry::Took { from, items } => {
                        let source = name_of(s, &Party::Bot(from.clone()));
                        let words = match items.len() {
                            1 => format!("Applied one change from {source}"),
                            count => format!("Applied {count} changes from {source}"),
                        };
                        Some(Block { voice: Voice::Trace, el: text(words).font(ty::LABEL).color(s.theme.c.ink_muted).wrap_anywhere() })
                    }
                    Entry::Ended { phase, text } => ended(s, member, first, phase, text, latest_end == Some(first), column, style),
                    Entry::Taught(lesson) => made::lesson(s, member, *lesson),
                    Entry::Did(_) | Entry::Started(_) | Entry::Made(_) => None,
                }
            }
        };
        blocks.extend(block);
        if latest_end == Some(first) && finished::applies(s, member) {
            blocks.extend(finished::view(s, member, column).map(|el| Block { voice: Voice::Document, el }));
        }
    }
    for placed in documents {
        place(&mut blocks, placed);
    }
    let mut previous: Option<Voice> = None;
    blocks.into_iter().map(|block| {
        let gap = match &previous {
            None => 0.0,
            Some(before) if *before == Voice::Document || block.voice == Voice::Document => step::S6 + step::S3,
            Some(before) if *before == block.voice || *before == Voice::Trace && matches!(block.voice, Voice::Bot(_)) || block.voice == Voice::Trace && matches!(before, Voice::Bot(_)) => step::S2H,
            Some(_) => step::S6,
        };
        previous = Some(block.voice);
        col().min_w(0.0).pt(gap).child(block.el)
    }).collect()
}
