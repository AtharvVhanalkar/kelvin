use std::collections::HashSet;

use kelvin_engine::core::{DocId, Stamp};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use rune::{El, LiveRegion, row, text};
use rune_kit::glyphs;

use crate::shell::chrome::{self, Weight};
use crate::shell::model::PropValue;
use crate::shell::{self, State, View, props};
use crate::theme::{radius, space, stroke, text as ty};

struct Seen {
    name: String,
    rows: Vec<(String, String)>,
}

pub struct Before {
    redo: bool,
    doc: DocId,
    id: Kiid,
    was: Option<Seen>,
    count: usize,
    targets: HashSet<Kiid>,
    continuing: bool,
}

struct Place {
    view: View,
    sheet: Option<usize>,
    selected: HashSet<Kiid>,
    center: [f64; 2],
    scale: f64,
    fitted: bool,
}

pub struct Note {
    stamp: Option<Stamp>,
    title: String,
    show: String,
    targets: HashSet<Kiid>,
    board: bool,
    several: bool,
    back: Option<Place>,
}

impl State {
    fn see(&self, doc: DocId, id: Kiid) -> Option<Seen> {
        let design = self.engine.as_ref()?.design();
        let ids = [id].into_iter().collect();
        let groups = match doc {
            DocId::Board => {
                let board = &design.board.as_ref()?.1;
                let picked = props::board_items(board, &ids);
                if picked.is_empty() { return None; }
                props::groups(&picked, 1, Some(board), Some(self.display_origin_transforms()))
            }
            DocId::Screen(screen) => {
                let (schematic, sheets) = (design.schematic.as_ref()?, self.sheets.as_ref()?);
                let sheet = sheets.holding(schematic, &ids)?;
                let picked = props::screen_items(&schematic.screens.get(screen)?.screen, &[id], &schematic.hierarchy[sheet].path);
                if picked.is_empty() { return None; }
                props::groups(&picked, 1, None, None)
            }
            _ => return None,
        };
        let rows: Vec<(String, String)> = groups.iter().flat_map(|group| &group.props).filter_map(|p| Some((p.name.clone(), self.said_value(&p.value)?))).collect();
        let name = rows.iter().find(|(name, _)| name == "Reference").map(|(_, value)| value.clone()).filter(|value| !value.is_empty());
        Some(Seen { name: name.unwrap_or_else(|| "Item".to_owned()), rows })
    }

    fn said_value(&self, value: &PropValue) -> Option<String> {
        match value {
            PropValue::Text(text) => Some(text.clone()),
            PropValue::Distance { iu, schematic, area: false } => Some(shell::model::length_text(if *schematic { i64::from(*iu) * 100 } else { i64::from(*iu) }, self.doc.cursor.units)),
            PropValue::Flag(on) => Some(if *on { "Yes" } else { "No" }.to_owned()),
            PropValue::Layer { name, .. } => Some(name.clone()),
            PropValue::Color { css, .. } => Some(css.clone()),
            _ => None,
        }
    }

    pub(in crate::shell) fn history_before(&self, redo: bool) -> Option<Before> {
        let engine = self.engine.as_ref()?;
        let mut unique = HashSet::new();
        let mut first = None;
        let mut part = None;
        let mut parts = HashSet::new();
        for (doc, id, kind) in engine.history_items(redo) {
            if !matches!(doc, DocId::Board | DocId::Screen(_)) || !unique.insert((doc, id)) {
                continue;
            }
            first.get_or_insert((doc, id));
            if matches!(kind, "footprint" | "symbol") {
                part.get_or_insert((doc, id));
                parts.insert((doc, id));
            }
        }
        let (doc, id) = part.or(first)?;
        let count = unique.len();
        let targets = if parts.is_empty() { unique } else { parts };
        let targets = targets.into_iter().filter_map(|(owner, key)| (owner == doc).then_some(key)).collect();
        let was = self.see(doc, id);
        Some(Before { redo, doc, id, was, count, targets, continuing: self.current_note().is_some() })
    }

    pub(in crate::shell) fn note_history(&mut self, before: Before, description: String) {
        let Before { redo, doc, id, was, count, mut targets, continuing } = before;
        let now = self.see(doc, id);
        let Some(primary) = now.as_ref().or(was.as_ref()) else {
            return self.note_history_message(description);
        };
        let board = doc == DocId::Board;
        let name = primary.name.as_str();
        let several = count > 1;
        let title = if several {
            format!("{name} and {} more {}", count - 1, if redo { "changed again" } else { "restored" })
        } else {
            match (was.as_ref(), now.as_ref()) {
                (Some(was), Some(is)) => {
                    let mut differing = is.rows.iter().filter(|(row, value)| was.rows.iter().any(|(other, old)| other == row && old != value));
                    match (differing.next(), differing.next()) {
                        (Some((row, value)), None) => {
                            let row = if row == "Value" { String::new() } else { format!(" {row}") };
                            let value = if value.is_empty() { "empty" } else { value.as_str() };
                            if redo { format!("{name}{row} set to {value} again") } else { format!("{name}{row} restored to {value}") }
                        }
                        _ => format!("{name} {}", if redo { "changed again" } else { "restored" }),
                    }
                }
                (None, Some(_)) => format!("{name} restored"),
                _ => format!("{name} removed"),
            }
        };
        let show = if several { "Show".to_owned() } else { format!("Show {name}") };
        if let Some(engine) = &self.engine {
            targets.retain(|&key| engine.design().locate(doc, key).is_some());
        }
        self.ui.feedback.history_note = Some(Box::new(Note { stamp: self.engine.as_ref().map(|engine| engine.stamp()), title, show, targets, board, several: several || continuing, back: None }));
    }

    pub(in crate::shell) fn note_history_message(&mut self, title: String) {
        self.ui.feedback.history_note = Some(Box::new(Note {
            stamp: self.engine.as_ref().map(|engine| engine.stamp()),
            title,
            show: String::new(),
            targets: HashSet::new(),
            board: true,
            several: false,
            back: None,
        }));
    }

    fn current_note(&self) -> Option<&Note> {
        let note = self.ui.feedback.history_note.as_deref()?;
        let now = self.engine.as_ref().map(|engine| engine.stamp());
        (now == note.stamp).then_some(note)
    }

    fn note_box(&self) -> Option<[f32; 4]> {
        let note = self.current_note()?;
        if note.targets.is_empty() || self.ui.view != if note.board { View::Board } else { View::Schematic } {
            return None;
        }
        let (lo, hi): (V2, V2) = match (note.board, &self.pcb, &self.sheets) {
            (true, Some(pcb), _) => pcb.bounds(&self.canvases[shell::BOARD].scene, &note.targets)?,
            (false, _, Some(sheets)) => sheets.bounds(&self.canvases[shell::SHEET].scene, &note.targets)?,
            _ => return None,
        };
        let [x, y, w, h] = shell::tools::screen_bounds(self, lo, hi);
        let [width, height] = self.canvases[self.ui.view.canvas()].viewport().map(|side| side as f32);
        let [left, top, right, bottom] = self.panel_insets(self.ui.view).map(|side| side as f32);
        let (middle_x, middle_y) = (x + w / 2.0, y + h / 2.0);
        (middle_x >= left && middle_x <= width - right && middle_y >= top && middle_y <= height - bottom).then_some([x, y, w, h])
    }

    fn show_history_target(&mut self) {
        let Some(note) = self.current_note() else { return };
        let (targets, view) = (note.targets.clone(), if note.board { View::Board } else { View::Schematic });
        let sheet = self.sheets.as_ref().filter(|_| self.ui.view == View::Schematic).map(|sheets| sheets.current);
        let canvas = &self.canvases[self.ui.view.canvas()];
        let (center, scale) = canvas.destination();
        let place = Place { view: self.ui.view, sheet, selected: (*self.selected).clone(), center, scale, fitted: canvas.fitted };
        self.set_view(view);
        if view == View::Schematic
            && let Some(holding) = self.sheets.as_ref().zip(self.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())).and_then(|(sheets, schematic)| sheets.holding(schematic, &targets))
        {
            self.go_to_sheet(holding);
        }
        self.set_selection(targets);
        self.focus_on_selection();
        if let Some(note) = self.ui.feedback.history_note.as_deref_mut() {
            note.back = Some(place);
        }
    }

    fn leave_history_target(&mut self) {
        let Some(place) = self.ui.feedback.history_note.as_deref_mut().and_then(|note| note.back.take()) else { return };
        self.set_view(place.view);
        if let Some(sheet) = place.sheet {
            self.go_to_sheet(sheet);
        }
        self.set_selection(place.selected);
        let canvas = &mut self.canvases[self.ui.view.canvas()];
        canvas.jump_to((place.center, place.scale));
        canvas.fitted = place.fitted;
    }
}

pub(in crate::shell) fn outline(s: &State) -> Option<El> {
    let [x, y, w, h] = s.note_box()?;
    let gap = crate::theme::step::S2H;
    Some(rune::el().key("history-mark").pin(Some(x - gap), Some(y - gap), None, None).size(w + gap * 2.0, h + gap * 2.0).radius(gap).border(stroke::RING, s.theme.c.accent).inert().a11y_hidden())
}

pub(in crate::shell) fn noticed(s: &State, frame: &shell::frame::Frame, notices: El, shown: &mut bool) -> El {
    let note = view(s, frame);
    *shown |= note.is_some();
    notices.children(note.map(|note| row().key("history-note-row").justify_center().child(note)))
}

fn view(s: &State, frame: &shell::frame::Frame) -> Option<El> {
    let note = s.current_note()?;
    let width = (frame.focus_rect(s)[2] - 2.0 * space::EDGE).max(0.0);
    let c = &s.theme.c;
    let k = &s.theme.kit;
    let jump = if note.back.is_some() {
        Some(chrome::button(k, "history-back", "Back", Weight::Secondary).on_press(|s: &mut State| s.leave_history_target()))
    } else if !note.targets.is_empty() && s.note_box().is_none() {
        Some(chrome::button(k, "history-show", &note.show, Weight::Secondary).on_press(|s: &mut State| s.show_history_target()))
    } else {
        None
    };
    let history = note.several.then(|| chrome::button(k, "history-open", "History", Weight::Secondary).on_press(|s: &mut State| s.ui.feedback.history_open = true));
    let close = chrome::icon_button(c, "history-note-close".to_owned(), &glyphs::CLOSE, space::ICON_BUTTON, false)
        .label("Dismiss history notice")
        .help("Dismiss")
        .on_press(|s: &mut State| s.ui.feedback.history_note = None);
    Some(chrome::pill(c)
        .key("history-note")
        .max_w(width)
        .min_w(0.0)
        .role("status")
        .label(&note.title)
        .pl(space::EDGE)
        .pr(crate::theme::step::S1)
        .gap(space::ROW_PAD)
        .radius(radius::ROW)
        .live_region(LiveRegion::Polite)
        .child(text(&note.title).font(ty::LABEL_STRONG).color(c.ink).truncate().help_when_truncated(&note.title).min_w(0.0).shrink())
        .children(jump)
        .children(history)
        .child(close))
}
