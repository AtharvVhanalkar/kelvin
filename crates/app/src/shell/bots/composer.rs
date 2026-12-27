mod above;

pub(crate) use above::{Asker, card};

use kelvin_ax::bots::Bot;
use rune::{Align, Cursor, El, Key, KeyEvent, Shadow, Side, TextEdit, Tx, auto_grow, col, edit_access, el, icon, row, spacer, text, text_input};

use super::super::chrome::{Weight, button, icon_button, pressable, scrolled, surface};
use super::super::{agentbar::menus, icons};
use super::{Here, Standing, State, act, busy, faces, picker, thread};
use crate::theme::{motion, radius, size, space, step, stroke, text as ty};

pub(super) const INPUT: &str = "bots-input";
const LINES: usize = 8;
const MENU_W: f32 = 280.0;
const MENU_H: f32 = 320.0;
const FACE: f32 = 20.0;
const ACCESS_W: f32 = 300.0;

pub(super) const ACCESS: [(bool, &str, &str); 2] = [
    (false, "Asks you", "Shows you the plan, asks what matters, and you put changes into the project."),
    (true, "Full access", "Asks nothing. It plans, builds, checks and puts the finished work into your project. A version is saved first."),
];

#[derive(Default)]
pub(super) struct Access {
    pub(super) open: bool,
    draft: Option<(String, bool)>,
}

pub(super) fn full_for(s: &State, bot: &Bot) -> bool {
    s.bots.thread.access.draft.as_ref().filter(|(id, _)| *id == bot.id).map_or(bot.full, |(_, on)| *on)
}

fn full_now(s: &State) -> bool {
    match &s.bots.here {
        Here::New { bot, .. } => s.bots.bot(bot).is_some_and(|bot| full_for(s, bot)),
        _ => s.bots.chat().is_some_and(|chat| chat.crew.full()),
    }
}

fn give(s: &mut State, on: bool) {
    s.bots.thread.access.open = false;
    match &s.bots.here {
        Here::New { bot, .. } => s.bots.thread.access.draft = Some((bot.clone(), on)),
        _ if full_now(s) != on => act::full(s, on),
        _ => {}
    }
}

fn access_button(s: &State) -> El {
    let c = &s.theme.c;
    let full = full_now(s);
    let open = s.bots.thread.access.open;
    let (_, name, _) = ACCESS[usize::from(full)];
    let face = pressable(row().key("bots-access").h(space::ICON_BUTTON).items_center().px(step::S2).gap(step::S1H).radius(radius::BUTTON), c)
        .cursor(Cursor::Pointer).focusable(true).focus_ring(stroke::RING, 1.0, c.focus_ring)
        .role("button").label(format!("Access, {name}")).expanded(open)
        .children(full.then(|| el().size(size::DOT, size::DOT).radius(radius::FULL).fill(c.ink).a11y_hidden()))
        .child(text(name).font(ty::LABEL).color(if full { c.ink } else { c.ink_muted }).max_lines(1))
        .on_press_tx(|s: &mut State, tx| {
            tx.instant();
            s.bots.picking = None;
            s.bots.thread.access.open = !s.bots.thread.access.open;
        });
    if open { face.fill(c.selected_wash) } else { face }
}

fn access_menu(s: &State) -> El {
    let c = &s.theme.c;
    let full = full_now(s);
    surface(c).key("bots-access-menu").w(ACCESS_W).padding(step::S1).gap(step::HALF)
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .anchored_fit("bots-access", Side::Top, Align::Start, step::S1)
        .modal(true, |s: &mut State| s.bots.thread.access.open = false)
        .role("menu").label("What it may do without you").focus_group()
        .children(ACCESS.iter().map(|&(on, name, words)| {
            let item = pressable(col().key(format!("bots-access-{on}")).px(step::S3).py(step::S2).gap(step::HALF).radius(radius::ROW), c)
                .cursor(Cursor::Pointer).focusable(true).focus_ring(stroke::RING, -stroke::RING, c.focus_ring)
                .role("menuitemradio").label(format!("{name}. {words}")).checked(on == full)
                .child(row().gap(step::S2).items_center()
                    .child(text(name).font(ty::BODY_MEDIUM).color(c.ink).grow(1.0).min_w(0.0))
                    .children((on == full).then(|| icon(&rune_kit::glyphs::CHECK_SMALL, 14.0).color(c.ink).a11y_hidden())))
                .child(text(words).font(ty::LABEL).color(c.ink_muted).wrap().w(ACCESS_W - 2.0 * step::S1 - 2.0 * step::S3))
                .on_press(move |s: &mut State| give(s, on));
            if on == full { item.fill(c.selected_wash).autofocus() } else { item }
        }))
}

#[derive(Default)]
pub(super) struct Mentions {
    pub(super) selected: Vec<(usize, String)>,
    dismissed: Option<String>,
    cursor: usize,
}

fn shown_name(s: &State) -> String {
    match (&s.bots.here, s.bots.member()) {
        (Here::New { bot, .. }, _) => s.bots.name(bot).to_owned(),
        (_, Some(member)) => thread::who(s, member),
        _ => "the bot".into(),
    }
}

fn typed(draft: &str) -> Option<(usize, &str)> {
    let at = draft.rfind('@')?;
    let starts = draft[..at].chars().next_back().is_none_or(char::is_whitespace);
    let rest = &draft[at + 1..];
    (starts && !rest.contains('\n')).then_some((at, rest))
}

fn options(s: &State) -> Vec<String> {
    let draft = &s.bots.edit.text;
    if s.bots.thread.mentions.dismissed.as_ref() == Some(draft) { return Vec::new(); }
    let Some((_, rest)) = typed(draft) else { return Vec::new() };
    let rest = rest.to_lowercase();
    let own = match &s.bots.here {
        Here::New { bot, .. } => Some(bot.as_str()),
        _ => s.bots.member().map(|member| member.seat.bot.as_str()),
    };
    s.bots.order.iter().filter(|id| Some(id.as_str()) != own && s.bots.bot(id).is_some_and(|bot| bot.name.to_lowercase().starts_with(&rest))).cloned().collect()
}

fn insert(s: &mut State, tx: &mut Tx, bot: &str) {
    let Some((at, _)) = typed(&s.bots.edit.text) else { return };
    let next = format!("{}@{} ", &s.bots.edit.text[..at], s.bots.name(bot));
    s.bots.edit = TextEdit::new(&next);
    let picker = &mut s.bots.thread.mentions;
    picker.selected.retain(|(pos, _)| *pos < at);
    picker.selected.push((at, bot.into()));
    picker.cursor = 0;
    picker.dismissed = None;
    tx.focus(INPUT, false);
}

fn choose_mention(s: &mut State, tx: &mut Tx) {
    if typed(&s.bots.edit.text).is_some_and(|(_, rest)| rest.is_empty()) {
        s.bots.thread.mentions.dismissed = None;
    } else {
        let gap = if s.bots.edit.text.is_empty() || s.bots.edit.text.ends_with(char::is_whitespace) { "" } else { " " };
        let next = format!("{}{gap}@", s.bots.edit.text);
        s.bots.edit = TextEdit::new(&next);
        s.bots.thread.mentions.cursor = 0;
        s.bots.thread.mentions.dismissed = None;
    }
    tx.focus(INPUT, false);
}

fn mention_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let options = options(s);
    if options.is_empty() { return false; }
    let cursor = s.bots.thread.mentions.cursor.min(options.len() - 1);
    match ev.key {
        Key::Down | Key::Up => {
            let offset = if ev.key == Key::Down { 1 } else { options.len() - 1 };
            let next = (cursor + offset) % options.len();
            s.bots.thread.mentions.cursor = next;
            tx.scroll_into_view(format!("bots-mention-{}", options[next]));
        }
        Key::Enter | Key::Tab if !ev.mods.shift => insert(s, tx, &options[cursor]),
        Key::Escape => s.bots.thread.mentions.dismissed = Some(s.bots.edit.text.clone()),
        _ => return false,
    }
    tx.instant();
    true
}

fn mention_menu(s: &State, width: f32) -> Option<El> {
    let options = options(s);
    if options.is_empty() { return None; }
    let c = &s.theme.c;
    let cursor = s.bots.thread.mentions.cursor.min(options.len() - 1);
    Some(scrolled(menus::card(c, "bots-mentions", MENU_W.min(width))).max_h(MENU_H)
        .role("menu").label("Mention a bot")
        .children(options.into_iter().enumerate().map(|(index, bot)| {
            menus::item(c, format!("bots-mention-{bot}"), faces::face(s, &bot, FACE), s.bots.name(&bot), None, index == cursor)
                .role("menuitem").focus_ring(stroke::RING, -stroke::RING, c.focus_ring)
                .on_press_tx(move |s: &mut State, tx| insert(s, tx, &bot))
        })))
}

fn connected(s: &State) -> bool {
    s.bots.accounts.iter().any(|account| account.allowed && matches!(account.standing, Standing::Ready | Standing::Unchecked))
}

fn submit(s: &mut State) {
    if above::choose(s) { return; }
    if connected(s) { act::send(s); } else { act::go(s, Here::Accounts); }
}

fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.bots.edit.is_composing() { return false; }
    if mention_key(s, ev, tx) { return true; }
    match &ev.key {
        Key::Escape if s.bots.thread.finished.changing.is_some() => {
            s.bots.thread.finished.changing = None;
            true
        }
        Key::Enter if !ev.mods.shift => {
            tx.instant();
            submit(s);
            true
        }
        _ => false,
    }
}

fn input(s: &State) -> El {
    let c = &s.theme.c;
    let name = shown_name(s);
    let hint = if s.bots.thread.finished.changing.is_some() { "What should it be instead?".to_owned() } else if act::question(s).is_some() { "Or write another answer".to_owned() } else { format!("Message {name}") };
    let field = text_input(&s.bots.edit, ty::MESSAGE)
        .color(c.ink)
        .key(INPUT)
        .label(format!("Message {name}"))
        .placeholder(hint, c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.bots.edit))
        .on_input_change(super::mentions::edited)
        .on_input_key(on_key)
        .autofocus();
    col().grow(1.0).min_w(0.0).min_h(space::ICON_BUTTON).justify_center().child(auto_grow(field, 1, LINES))
}

fn round(key: &str, label: &str) -> El {
    row().key(key.to_owned()).size(space::PRIMARY_H, space::PRIMARY_H).items_center().justify_center().radius(radius::FULL)
        .role("button").label(label.to_owned())
}

fn send_button(s: &State) -> El {
    let c = &s.theme.c;
    let empty = s.bots.edit.text.trim().is_empty();
    let stop = s.bots.member().filter(|member| busy(&member.phase) && !s.bots.chat().is_some_and(|chat| chat.held)).map(|member| {
        let name = member.seat.name.clone();
        round("bots-stop", "Stop").fill(if empty { c.ink } else { c.well }).cursor(Cursor::Pointer).focusable(true).help("Stop")
            .child(icon(&icons::STOP, 16.0).color(if empty { c.panel } else { c.ink }))
            .on_press(move |s: &mut State| act::stop(s, &name))
    });
    if empty && let Some(stop) = stop { return stop; }
    let button = round("bots-send", "Send").fill(if empty { c.well } else { c.ink })
        .child(icon(&&icons::MOVE_UP, 16.0).color(if empty { c.ink_muted } else { c.panel }));
    if empty {
        button.disabled(true).help("Write a message to send")
    } else {
        row().gap(step::S1).children(stop).child(button.help("Send").cursor(Cursor::Pointer).focusable(true).on_press(submit))
    }
}

pub(super) fn view(s: &State, width: f32) -> El {
    let c = &s.theme.c;
    let above = above::view(s);
    let joined = above.as_ref().is_some_and(|(_, joined)| *joined);
    let (panel, line) = match above {
        Some((panel, true)) => (Some(panel), None),
        Some((line, false)) => (None, Some(line)),
        None => (None, None),
    };
    let attach = icon_button(c, "bots-attach".into(), &icons::PLUS, space::ICON_BUTTON, false)
        .role("button").label("Add a project").help("Add a project").on_press_tx(act::attach);
    let mention = row().key("bots-at").size(space::ICON_BUTTON, space::ICON_BUTTON).items_center().justify_center().radius(radius::FULL)
        .cursor(Cursor::Pointer).hover(c.hover).press(c.pressed).focusable(true).role("button").label("Mention a bot").help("Mention a bot")
        .child(text("@").font(ty::CONTACT).color(c.ink_muted))
        .on_press_tx(choose_mention);
    let linked = connected(s);
    let tools = row().min_w(0.0).items_center().gap(step::S1)
        .child(attach)
        .child(mention)
        .children(linked.then(|| access_button(s)))
        .children(linked.then(|| picker::button(s, picker::Picking::Chat)))
        .child(spacer())
        .child(if linked { send_button(s) } else {
            button(&s.theme.kit, "bots-connect", "Connect an agent", Weight::Primary).on_press(|s: &mut State| act::go(s, Here::Accounts))
        });
    let field = col().key("bots-box").min_w(0.0).padding(step::S2H).gap(step::S2).fill(c.raised)
        .border(1.0, c.edge)
        .role("region").label("Message a bot")
        .children(thread::finished::chip(s))
        .child(row().px(step::S2).child(input(s)))
        .child(tools);
    let field = if joined {
        field.corners([0.0, 0.0, radius::PLATE, radius::PLATE])
    } else {
        field.radius(radius::PLATE).box_shadow(Shadow { y: 2.0, blur: 6.0, color: c.shadow, ..Shadow::default() })
    };
    let menu = mention_menu(s, width)
        .or_else(|| matches!(s.bots.picking, Some(picker::Picking::Chat | picker::Picking::Helpers)).then(|| picker::menu(s, width, MENU_H)).flatten())
        .map(|menu| el().h(0.0).child(menu.pin(Some(0.0), None, None, Some(step::S2))));
    let problem = s.bots.problem.as_ref().map(|words| text(words).key("bots-problem").font(ty::LABEL).color(c.error).wrap().pb(step::S2).role("alert"));
    col().key("bots-composer").w(width).min_w(0.0)
        .children(problem)
        .children(line.map(|line| col().pb(step::S2).child(line)))
        .children(menu)
        .children(panel)
        .child(field)
        .children(s.bots.thread.access.open.then(|| access_menu(s)))
}
