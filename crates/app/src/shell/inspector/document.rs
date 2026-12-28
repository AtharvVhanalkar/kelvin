use std::path::Path;

use kelvin_engine::drawing_sheet::PageSizeType;
use kelvin_engine::drawing_sheet::TitleBlock;
use kelvin_engine::pcb::layer::Lset;
use rune::{El, col, el, row, text};

use super::super::chrome::{self, Cut, face, group_label, panel, scrolled};
use super::super::keymap::Action;
use super::super::model::{length, length_text};
use super::super::{State, View, parts};
use super::{HEAD_H, NAME_WIDTH, empty, members, plain};
use crate::theme::{space, step, text as ty};

fn line(s: &State, label: &str, value: &str) -> El {
    let c = &s.theme.c;
    let name = Cut::Tail.text(s.tr(label)).font(ty::LABEL).color(c.ink_muted).w(NAME_WIDTH).max_lines(1);
    parts::field_row(name, el().grow(1.0).min_w(0.0).child(plain(value, c.read_only_ink)), false)
        .key(format!("document-{label}")).min_h(space::ROW_H).px(space::ROW_PAD).gap(space::ROW_PAD)
}

fn open(s: &State, key: &'static str, label: &'static str, action: Action) -> El {
    chrome::button(&s.theme.kit, key, label, chrome::Weight::Secondary).grow(1.0).on_press(move |s: &mut State| s.run(action))
}

fn counts<const N: usize>(s: &State, rows: [(&'static str, usize); N]) -> impl Iterator<Item = El> {
    rows.into_iter().map(|(label, count)| line(s, label, &count.to_string()))
}

fn title_lines(s: &State, title: &TitleBlock) -> Vec<El> {
    [("Title", &title.title), ("Revision", &title.revision), ("Date", &title.date), ("Company", &title.company)].into_iter().filter(|(_, value)| !value.is_empty()).map(|(label, value)| line(s, label, value)).collect()
}

fn page(s: &State, name: &str, kind: &'static str, rows: El, actions: [El; 2]) -> El {
    let c = &s.theme.c;
    let heading = row().key("document-head").h(HEAD_H).px(space::DIALOG_PAD).gap(step::S2).items_center()
        .child(Cut::Middle.text(name.to_owned()).font(ty::BODY_STRONG).color(c.ink).min_w(0.0).shrink())
        .child(text(s.tr(kind).to_owned()).font(ty::LABEL).color(c.ink_muted));
    let actions = row().px(space::ROW_PAD).py(space::ROW_PAD).gap(step::S1H).children(actions);
    panel(c).key("inspector").w_full().grow(1.0).min_h(0.0)
        .child(face(col().h_full().min_h(0.0), "inspector-face").child(heading).child(scrolled(rows.w_full().px(space::ROW_PAD)).grow(1.0).min_h(0.0)).child(actions))
}

fn board(s: &State) -> Option<El> {
    let board = s.doc_board.as_deref()?;
    let (facts, unrouted) = s.pcb.as_deref().map(|pcb| (pcb.facts, pcb.edges.len())).or(s.board_facts)?;
    let units = s.doc.cursor.units;
    let name = Path::new(&board.file_name).file_stem().map_or_else(|| s.doc.project.clone(), |stem| stem.to_string_lossy().into_owned());
    let size = facts.size.map_or_else(|| "No board outline".to_owned(), |size| format!("{} \u{d7} {}", length(size.x.into(), units).0, length_text(size.y.into(), units)));
    let footprints = match facts.back {
        0 => facts.front.to_string(),
        back => format!("{} ({} front, {back} back)", facts.front + back, facts.front),
    };
    let unrouted = if s.connecting.is_some() || s.pcb.is_none() { "\u{2026}".to_owned() } else { unrouted.to_string() };
    let layers = board.enabled_layers.and(Lset::all_cu()).cu_stack().len();
    let rows = col()
        .child(line(s, "Size", &size))
        .child(line(s, "Thickness", &length_text(board.design.board_thickness.into(), units)))
        .child(line(s, "Copper", &format!("{layers} {}", if layers == 1 { "layer" } else { "layers" })))
        .children(title_lines(s, &board.title_block))
        .child(group_label(&s.theme.c, s.tr("Contents")))
        .child(line(s, "Footprints", &footprints))
        .children(counts(s, [("Pads", facts.pads), ("Tracks", facts.tracks), ("Vias", facts.vias), ("Zones", facts.zones), ("Nets", facts.nets)]))
        .child(line(s, "Unrouted", &unrouted).help("Connections of the ratsnest that have no track yet."));
    Some(page(s, &name, "Board", rows, [open(s, "board-setup", "Board Setup...", Action::BoardSetup), open(s, "board-statistics", "Statistics...", Action::BoardStatistics)]))
}

fn sheet(s: &State) -> Option<El> {
    let sheets = s.sheets.as_ref()?;
    let (entry, facts) = (sheets.entries.get(sheets.current)?, sheets.facts.get(sheets.current)?);
    let units = s.doc.cursor.units;
    let nm = |mils: f64| (mils * 25_400.0).round() as i64;
    let paper = match facts.page.page_type {
        PageSizeType::User => format!("{} \u{d7} {}", length(nm(facts.page.width_mils), units).0, length_text(nm(facts.page.height_mils), units)),
        standard => format!("{} {}", standard.name(), if facts.page.portrait { "portrait" } else { "landscape" }),
    };
    let label = |title| group_label(&s.theme.c, s.tr(title));
    let rows = col()
        .child(line(s, "File", &facts.file))
        .child(line(s, "Page", &entry.page))
        .child(line(s, "Paper", &paper))
        .children(title_lines(s, &facts.title_block))
        .child(label("Contents"))
        .children(counts(s, [("Symbols", facts.symbols), ("Wires", facts.wires), ("Buses", facts.buses), ("Labels", facts.labels), ("No connects", facts.no_connects), ("Subsheets", facts.subsheets)]))
        .children((sheets.entries.len() > 1).then(|| {
            col().key("document-whole").child(label("Whole schematic")).children(counts(s, [("Sheets", sheets.entries.len()), ("Symbols", sheets.facts.iter().map(|sheet| sheet.symbols).sum())]))
        }));
    Some(page(s, &entry.name, "Sheet", rows, [open(s, "schematic-setup", "Schematic Setup...", Action::SchematicSetup), open(s, "page-settings", "Page Settings...", Action::PageSettings)]))
}

impl State {
    pub(in crate::shell) fn note_board_facts(&mut self) {
        if let Some(pcb) = self.pcb.as_deref() {
            self.board_facts = Some((pcb.facts, pcb.edges.len()));
        }
    }
}

pub fn document(s: &State) -> El {
    let nothing_else_to_show = s.shown_selection().is_empty() && members::group(s).is_none() && s.vertex_pane.is_none();
    let shown = match s.ui.view {
        View::Board if nothing_else_to_show => board(s),
        View::Schematic if nothing_else_to_show => sheet(s),
        _ => None,
    };
    shown.unwrap_or_else(|| empty(s))
}
