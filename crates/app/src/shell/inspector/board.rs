use std::path::Path;

use kelvin_engine::pcb::layer::Lset;
use rune::{El, col, el, row, text};

use super::super::chrome::{self, Cut, face, group_label, panel, scrolled};
use super::super::keymap::Action;
use super::super::model::{length, length_text};
use super::super::{State, parts};
use super::{HEAD_H, NAME_WIDTH, empty, members, plain};
use crate::theme::{space, step, text as ty};

fn line(s: &State, label: &str, value: &str) -> El {
    let c = &s.theme.c;
    let name = Cut::Tail.text(s.tr(label)).font(ty::LABEL).color(c.ink_muted).w(NAME_WIDTH).max_lines(1);
    parts::field_row(name, el().grow(1.0).min_w(0.0).child(plain(value, c.read_only_ink)), false)
        .key(format!("board-{label}")).min_h(space::ROW_H).px(space::ROW_PAD).gap(space::ROW_PAD)
}

fn open(s: &State, key: &'static str, label: &'static str, action: Action) -> El {
    chrome::button(&s.theme.kit, key, label, chrome::Weight::Secondary).grow(1.0).on_press(move |s: &mut State| s.run(action))
}

pub fn board(s: &State) -> El {
    let nothing_else_to_show = s.shown_selection().is_empty() && members::group(s).is_none() && s.vertex_pane.is_none();
    let (Some(board), Some(pcb), true) = (s.doc_board.as_deref(), s.pcb.as_deref(), nothing_else_to_show) else { return empty(s) };
    let c = &s.theme.c;
    let (facts, units) = (pcb.facts, s.doc.cursor.units);
    let name = Path::new(&board.file_name).file_stem().map_or_else(|| s.doc.project.clone(), |stem| stem.to_string_lossy().into_owned());
    let heading = row().key("board-head").h(HEAD_H).px(space::DIALOG_PAD).gap(step::S2).items_center()
        .child(Cut::Middle.text(name).font(ty::BODY_STRONG).color(c.ink).min_w(0.0).shrink())
        .child(text(s.tr("Board").to_owned()).font(ty::LABEL).color(c.ink_muted));
    let size = facts.size.map_or_else(|| "No board outline".to_owned(), |size| format!("{} \u{d7} {}", length(size.x.into(), units).0, length_text(size.y.into(), units)));
    let footprints = match facts.back {
        0 => facts.front.to_string(),
        back => format!("{} ({} front, {back} back)", facts.front + back, facts.front),
    };
    let unrouted = if s.connecting.is_some() { "\u{2026}".to_owned() } else { pcb.edges.len().to_string() };
    let layers = board.enabled_layers.and(Lset::all_cu()).cu_stack().len();
    let title = &board.title_block;
    let named = [("Title", &title.title), ("Revision", &title.revision), ("Date", &title.date), ("Company", &title.company)];
    let rows = col().w_full().px(space::ROW_PAD)
        .child(line(s, "Size", &size))
        .child(line(s, "Thickness", &length_text(board.design.board_thickness.into(), units)))
        .child(line(s, "Copper", &format!("{layers} {}", if layers == 1 { "layer" } else { "layers" })))
        .children(named.into_iter().filter(|(_, value)| !value.is_empty()).map(|(label, value)| line(s, label, value)))
        .child(group_label(c, s.tr("Contents")))
        .child(line(s, "Footprints", &footprints))
        .children([("Pads", facts.pads), ("Tracks", facts.tracks), ("Vias", facts.vias), ("Zones", facts.zones), ("Nets", facts.nets)].map(|(label, count)| line(s, label, &count.to_string())))
        .child(line(s, "Unrouted", &unrouted).help("Connections of the ratsnest that have no track yet."));
    let actions = row().px(space::ROW_PAD).py(space::ROW_PAD).gap(step::S1H)
        .child(open(s, "board-setup", "Board Setup...", Action::BoardSetup))
        .child(open(s, "board-statistics", "Statistics...", Action::BoardStatistics));
    panel(c).key("inspector").w_full().grow(1.0).min_h(0.0)
        .child(face(col().h_full().min_h(0.0), "inspector-face").child(heading).child(scrolled(rows).grow(1.0).min_h(0.0)).child(actions))
}
