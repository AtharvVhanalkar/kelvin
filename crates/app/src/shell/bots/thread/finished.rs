use std::collections::BTreeMap;
use std::path::PathBuf;

use kelvin_ax::crew::{Member, Note, Phase};
use rune::{Align, Cursor, El, Side, TextEdit, col, el, icon, row, text};
use rune_kit::glyphs;

use super::super::super::model::field_length;
use super::super::super::chrome::{Cut, Weight, button, choice_mark, icon_button, pressable, surface};
use super::super::preview::Shot;
use super::super::{Here, State, act, composer};
use super::pins;
use crate::theme::{motion, radius, size, space, step, stroke, text as ty};

const MENU_W: f32 = 200.0;
const MARK: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Gerbers,
    Parts,
    Case,
    Firmware,
}

impl Made {
    fn name(self) -> &'static str {
        match self {
            Made::Gerbers => "Gerbers",
            Made::Parts => "Parts list",
            Made::Case => "Case",
            Made::Firmware => "Firmware",
        }
    }
}

#[derive(Default)]
pub struct Finished {
    pub files: Vec<(Made, PathBuf)>,
    pub saved_version: Option<String>,
}

#[derive(Default)]
pub struct Own {
    pub made: BTreeMap<String, Finished>,
    pub files_open: bool,
    pub(super) lit: Option<usize>,
    pub(in super::super) changing: Option<String>,
}

pub(super) fn applies(s: &State, member: &Member) -> bool {
    member.parent.is_none() && matches!(member.phase, Phase::Done | Phase::Short) && s.bots.chat().is_some_and(|chat| chat.crew.plan().is_some_and(|planned| planned.can_deliver() || chat.crew.full()))
}

fn open_project(s: &mut State) {
    let Some(file) = s.bots.chat().and_then(|chat| chat.project.clone()) else { return };
    super::super::leave(s);
    if !crate::shell::workspace::open_project(s, file.clone(), false) {
        crate::project_manager::open_in_place(s, file, false);
    }
}

fn open_file(s: &mut State, path: &std::path::Path) {
    s.bots.thread.finished.files_open = false;
    if !cfg!(test) && !rune::is_headless() && !crate::project_manager::files::open_in_system(path.as_os_str()) {
        s.bots.problem = Some(format!("Kelvin could not open {}.", path.display()));
    }
}

pub(super) fn change_this(s: &mut State, words: &str, tx: &mut rune::Tx) {
    s.bots.thread.finished.changing = Some(words.to_owned());
    tx.focus(composer::INPUT, false);
}

pub(super) fn lit(s: &State) -> Option<usize> {
    let own = &s.bots.thread.finished;
    let Some(changing) = &own.changing else { return own.lit };
    s.bots.chat()?.crew.decided().position(|note| note.text == *changing)
}

pub(super) fn light(s: &mut State, index: usize, on: bool) {
    let lit = &mut s.bots.thread.finished.lit;
    if on { *lit = Some(index); } else if *lit == Some(index) { *lit = None; }
}

fn undo(s: &mut State) {
    let Here::Chat { chat, .. } = &s.bots.here else { return };
    let Some(version) = s.bots.thread.finished.made.get(chat).and_then(|made| made.saved_version.clone()) else { return };
    s.bots.edit = TextEdit::new(&format!("Undo all of this. Put the project back to the version saved before you started, {version}."));
    act::send(s);
}

fn heading(s: &State, words: &str) -> El {
    text(words).font(ty::BODY_MEDIUM).color(s.theme.c.ink).role("heading")
}

fn short(s: &State, member: &Member) -> Option<El> {
    if member.phase != Phase::Short { return None; }
    let c = &s.theme.c;
    let missed: Vec<(String, Option<String>)> = member.points.iter().filter_map(|point| match (&point.found, &point.claim) {
        (Some((true, _)), _) => None,
        (Some((false, found)), _) => Some((point.want.clone(), Some(found.clone()))),
        (None, Some((_, claim))) => Some((point.want.clone(), Some(format!("Not confirmed: {claim}")))),
        (None, None) => Some((point.want.clone(), None)),
    }).collect();
    if missed.is_empty() { return None; }
    Some(col().key("bots-short").gap(step::S2).min_w(0.0)
        .child(heading(s, "Fell short"))
        .children(missed.into_iter().map(|(want, found)| col().min_w(0.0)
            .child(text(want).font(ty::BODY).color(c.ink).wrap_anywhere().selectable(true))
            .children(found.map(|found| text(found).font(ty::LABEL).color(c.error).wrap_anywhere().selectable(true))))))
}

fn check(s: &State, name: &str, met: bool, detail: &str) -> El {
    let c = &s.theme.c;
    let clean = met && detail.starts_with("No ");
    let mark = match (met, clean) {
        (true, true) => icon(&glyphs::CHECK_SMALL, MARK).color(c.ink),
        (true, false) => el().size(MARK, MARK).center().child(el().size(size::STATUS_DOT, size::STATUS_DOT).radius(radius::FULL).border(stroke::RING, c.warning)),
        _ => icon(&glyphs::CIRCLE_X, MARK).color(c.error),
    };
    let words = if clean { format!("{name} checks pass") } else { format!("{name}: {detail}") };
    row().gap(step::S1).items_center().min_w(0.0).child(mark.a11y_hidden())
        .child(Cut::Tail.text(words).font(ty::BODY_MEDIUM).color(c.ink).max_lines(1).min_w(0.0).shrink())
}

pub(super) fn verdict(s: &State, shot: Option<&Shot>) -> Option<El> {
    let c = &s.theme.c;
    let member = s.bots.member().filter(|member| applies(s, member))?;
    let checks = [("erc", "Electrical"), ("drc", "Board")].into_iter().filter_map(|(key, name)| {
        let (met, detail) = member.points.iter().find(|point| point.want.eq_ignore_ascii_case(key))?.found.as_ref()?;
        Some(check(s, name, *met, detail))
    });
    let units = s.doc.cursor.units;
    let tenth = |mm: f64| (mm * 10.0).round() as i64 * 100_000;
    let board = shot.and_then(|shot| shot.board).filter(|(parts, _)| *parts > 0).map(|(parts, [w, h])| {
        let count = if parts == 1 { "1 part".to_owned() } else { format!("{parts} parts") };
        if w > 0.0 && h > 0.0 { vec![count, format!("{} × {} {}", field_length(tenth(w), units), field_length(tenth(h), units), units.short_name())] } else { vec![count] }
    }).unwrap_or_default();
    let all: Vec<El> = checks.chain(board.into_iter().map(|fact| text(fact).font(ty::BODY).color(c.ink_muted).max_lines(1))).collect();
    (!all.is_empty()).then(|| row().key("bots-verdict").flex_wrap().gap(step::S4).px(step::S3).py(step::S2H).min_w(0.0).items_center().border_sides([1.0, 0.0, 0.0, 0.0], c.rule)
        .role("group").label("Checks").children(all))
}

fn choice(s: &State, index: usize, note: &Note, placed: bool) -> El {
    let c = &s.theme.c;
    let words = note.text.clone();
    let lit = lit(s) == Some(index);
    pressable(row().key(format!("bots-decided-{index}")).min_h(space::ICON_BUTTON).gap(step::S2H).items_start().py(step::S1H).px(step::S2).mx(-step::S2).min_w(0.0).radius(radius::CONTROL), c)
        .fill(if lit { c.hover } else { rune::Color::TRANSPARENT })
        .cursor(Cursor::Pointer).focusable(true).focus_ring(stroke::RING, -stroke::RING, c.focus_ring)
        .role("button").label(format!("Decision {}, {words}. Change it", index + 1))
        .child(pins::badge(s, index + 1, placed))
        .child(col().grow(1.0).min_w(0.0)
            .child(text(&note.text).font(ty::BODY).color(c.ink).wrap_anywhere())
            .child(text(&note.instead).font(ty::LABEL).color(c.ink_muted).wrap_anywhere()))
        .child(text("Change").font(ty::LABEL).color(if lit { c.ink } else { rune::Color::TRANSPARENT }).a11y_hidden().mt(step::HALF))
        .on_hover_change(move |s: &mut State, inside, _| light(s, index, inside))
        .on_press_tx(move |s: &mut State, tx| change_this(s, &words, tx))
}

fn decided(s: &State) -> Option<El> {
    let chat = s.bots.chat()?;
    let shot = super::reply::shown(s);
    let notes: Vec<&Note> = chat.crew.decided().collect();
    (!notes.is_empty()).then(|| col().gap(step::S1).min_w(0.0)
        .child(heading(s, "Decided for you"))
        .children(notes.into_iter().enumerate().map(|(index, note)| choice(s, index, note, shot.is_some_and(|shot| !pins::boxes(shot, note).is_empty())))))
}

fn unchecked(s: &State) -> Option<El> {
    let c = &s.theme.c;
    let unchecked = &s.bots.chat()?.crew.plan()?.plan.unchecked;
    (!unchecked.is_empty()).then(|| col().gap(step::S1).min_w(0.0)
        .child(heading(s, "Nobody could check"))
        .children(unchecked.iter().map(|item| text(item).font(ty::BODY).color(c.ink_muted).wrap().selectable(true))))
}

pub(super) fn files_menu(s: &State, member: &Member) -> Option<El> {
    let finished = &s.bots.thread.finished;
    if !finished.files_open || !applies(s, member) { return None; }
    let made = finished.made.get(&s.bots.chat()?.id).filter(|made| !made.files.is_empty())?;
    let c = &s.theme.c;
    Some(surface(c).key("bots-files-menu").w(MENU_W).padding(step::S1).gap(step::HALF)
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .anchored_fit("bots-files", Side::Top, Align::Start, step::S1)
        .modal(true, |s: &mut State| s.bots.thread.finished.files_open = false)
        .role("menu").label("Files").focus_group()
        .children(made.files.iter().enumerate().map(|(index, (kind, path))| {
            let path = path.clone();
            let item = pressable(row().key(format!("bots-file-{}", kind.name())).h(space::CONTROL).px(step::S2).items_center().radius(radius::ROW), c)
                .cursor(Cursor::Pointer).focusable(true).focus_ring(stroke::RING, -stroke::RING, c.focus_ring)
                .role("menuitem").label(kind.name())
                .child(text(kind.name()).font(ty::BODY).color(c.ink))
                .on_press(move |s: &mut State| open_file(s, &path));
            if index == 0 { item.autofocus() } else { item }
        })))
}

fn actions(s: &State, made: &Finished) -> El {
    let c = &s.theme.c;
    let open = s.bots.thread.finished.files_open;
    let files = (!made.files.is_empty()).then(|| button(&s.theme.kit, "bots-files", "Files", Weight::Secondary).h(space::PRIMARY_H).gap(step::S1H).expanded(open)
        .child(choice_mark(c, open))
        .on_press(|s: &mut State| s.bots.thread.finished.files_open = !s.bots.thread.finished.files_open));
    row().flex_wrap().gap(space::BUTTON_GAP).items_center()
        .children(s.bots.chat().filter(|chat| chat.project.is_some()).map(|_| button(&s.theme.kit, "bots-open-project", "Open the project", Weight::Primary).h(space::PRIMARY_H).on_press(open_project)))
        .children(files)
        .children(made.saved_version.as_ref().map(|_| button(&s.theme.kit, "bots-undo-all", "Undo all", Weight::Secondary).h(space::PRIMARY_H).on_press(undo)))
}

pub(in super::super) fn chip(s: &State) -> Option<El> {
    let c = &s.theme.c;
    let words = s.bots.thread.finished.changing.as_ref()?;
    Some(row().key("bots-changing").min_h(space::ICON_BUTTON).pl(step::S2H).gap(step::S1H).items_center().min_w(0.0).radius(radius::CONTROL).fill(c.well)
        .role("group").label(format!("Changing {words}"))
        .child(text("Changing").font(ty::LABEL).color(c.ink_muted).max_lines(1))
        .child(Cut::Tail.text(words.clone()).font(ty::LABEL_STRONG).color(c.ink).max_lines(1).grow(1.0).min_w(0.0))
        .child(icon_button(c, "bots-changing-off".into(), &glyphs::CLOSE, space::ICON_BUTTON, false).role("button").label("Keep it as it is").help("Keep it as it is")
            .on_press_tx(|s: &mut State, tx| {
                s.bots.thread.finished.changing = None;
                tx.focus(composer::INPUT, false);
            })))
}

pub(super) fn view(s: &State, member: &Member, column: f32) -> Option<El> {
    let chat = s.bots.chat()?;
    let none = Finished::default();
    let made = s.bots.thread.finished.made.get(&chat.id).unwrap_or(&none);
    Some(col().key("bots-finished").w(column).min_w(0.0).gap(step::S5).role("region").label("The finished work")
        .children(short(s, member))
        .children(decided(s))
        .children(unchecked(s))
        .children(super::super::delivery::action(s, chat))
        .child(actions(s, made)))
}
