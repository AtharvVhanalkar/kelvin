use std::collections::BTreeMap;
use std::path::PathBuf;

use kelvin_ax::crew::{Member, Note, Phase};
use rune::{Align, Cursor, El, Pixels, Side, TextEdit, col, el, row, text};

use super::super::super::View;
use super::super::super::chrome::{Weight, button, choice_mark, pressable, surface};
use super::super::{Here, State, act, composer};
use crate::theme::{motion, radius, space, step, stroke, text as ty};

const RATIO: f32 = 0.43;
const MENU_W: f32 = 200.0;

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
    pub picture: Option<Pixels>,
    pub size: Option<String>,
    pub parts: Option<usize>,
    pub price: Option<String>,
    pub open_checks: Option<usize>,
    pub files: Vec<(Made, PathBuf)>,
    pub saved_version: Option<String>,
}

#[derive(Default)]
pub struct Own {
    pub made: BTreeMap<String, Finished>,
    pub files_open: bool,
}

pub(super) fn applies(s: &State, member: &Member) -> bool {
    member.parent.is_none() && matches!(member.phase, Phase::Done | Phase::Short) && s.bots.chat().is_some_and(|chat| chat.crew.plan().is_some_and(|planned| planned.can_deliver() || chat.crew.full()))
}

fn board_in_3d(s: &mut State) {
    s.bots.side = Some(super::super::Side::Design);
    s.set_view(View::Board3d);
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

fn change_this(s: &mut State, words: &str, tx: &mut rune::Tx) {
    s.bots.edit = TextEdit::new(&format!("Change this: {words}. "));
    tx.focus(composer::INPUT, false);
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

fn picture(s: &State, made: &Finished, column: f32) -> Option<El> {
    let pixels = made.picture.as_ref()?;
    let c = &s.theme.c;
    let height = (column * RATIO).floor();
    Some(el().key("bots-board").size(column, height).center().radius(radius::PLATE).fill(c.ground)
        .cursor(Cursor::Pointer).focusable(true).focus_ring(stroke::RING, 2.0, c.focus_ring)
        .role("button").label("Show the board in 3D").help("Show the board in 3D")
        .child(el().size(column - 2.0 * step::S4, height - 2.0 * step::S4).pixels_fit(pixels, rune::SurfaceFit::Fit))
        .on_press(board_in_3d))
}

fn facts(s: &State, made: &Finished, member: &Member) -> Option<El> {
    let c = &s.theme.c;
    let mut facts: Vec<String> = [
        made.size.clone(),
        made.parts.map(|parts| format!("{parts} parts")),
        made.price.clone(),
        made.open_checks.map(|open| format!("{open} open check{}", if open == 1 { "" } else { "s" })),
    ].into_iter().flatten().collect();
    for point in &member.points {
        let Some((true, detail)) = &point.found else { continue };
        if point.want.eq_ignore_ascii_case("drc") { facts.push(format!("Board · {detail}")); }
        if point.want.eq_ignore_ascii_case("erc") { facts.push(format!("Electrical · {detail}")); }
    }
    (!facts.is_empty()).then(|| row().flex_wrap().gap(step::S5).min_w(0.0)
        .children(facts.into_iter().map(|fact| text(fact).font(ty::BODY_MEDIUM).color(c.ink).max_lines(1))))
}

fn choice(s: &State, index: usize, note: &Note) -> El {
    let c = &s.theme.c;
    let words = note.text.clone();
    pressable(col().key(format!("bots-decided-{index}")).min_h(space::ICON_BUTTON).justify_center().py(step::S1).px(step::S2).mx(-step::S2).min_w(0.0).radius(radius::ROW), c)
        .cursor(Cursor::Pointer).focusable(true).focus_ring(stroke::RING, -stroke::RING, c.focus_ring)
        .role("button").label(format!("Change this: {words}")).help("Change this")
        .child(text(&note.text).font(ty::BODY).color(c.ink).wrap_anywhere())
        .child(text(&note.instead).font(ty::LABEL).color(c.ink_muted).wrap_anywhere())
        .on_press_tx(move |s: &mut State, tx| change_this(s, &words, tx))
}

fn decided(s: &State) -> Option<El> {
    let chat = s.bots.chat()?;
    let notes: Vec<&Note> = chat.crew.decided().collect();
    (!notes.is_empty()).then(|| col().gap(step::S1).min_w(0.0)
        .child(heading(s, "Decided for you"))
        .children(notes.into_iter().enumerate().map(|(index, note)| choice(s, index, note))))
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

pub(super) fn view(s: &State, member: &Member, column: f32) -> Option<El> {
    let chat = s.bots.chat()?;
    let none = Finished::default();
    let made = s.bots.thread.finished.made.get(&chat.id).unwrap_or(&none);
    let details = facts(s, made, member);
    let result = (made.picture.is_some() || details.is_some()).then(|| col().gap(step::S3).min_w(0.0).children(picture(s, made, column)).children(details));
    Some(col().key("bots-finished").w(column).min_w(0.0).gap(step::S5).role("region").label("The finished work")
        .children(short(s, member))
        .children(result)
        .children(decided(s))
        .children(unchecked(s))
        .children(super::super::delivery::action(s, chat))
        .child(actions(s, made)))
}
