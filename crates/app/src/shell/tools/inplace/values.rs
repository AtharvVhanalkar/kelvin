use super::*;
use kelvin_engine::sch::{annotate::symbol_ref, field::FieldId, lib_symbol::str_num_cmp};
use std::collections::HashSet;

struct Part {
    id: Kiid,
    name: String,
    row: usize,
}

pub(super) struct Series {
    parts: Vec<Part>,
    pub(super) index: usize,
}

fn ordered(s: &State) -> Option<Vec<Part>> {
    if s.ui.view != View::Schematic || s.tools.active.is_some() || s.selected.len() < 2 {
        return None;
    }
    let sheets = s.sheets.as_ref()?;
    let schematic = s.schematic()?;
    let path = &schematic.hierarchy.get(sheets.current)?.path;
    let mut ids: HashSet<_> = s.shown_selection().into_iter().collect();
    for sub in &sheets.subs {
        if sub.kind == "symbol field" && ids.remove(&sub.id) {
            ids.insert(sheets.items[sub.owner].uuid);
        }
    }
    if ids.len() < 2 {
        return None;
    }
    let mut parts = Vec::new();
    for (row, item) in sheets.screen(schematic).items.iter().enumerate() {
        if let SchItem::Symbol(symbol) = item
            && ids.contains(&symbol.uuid)
            && symbol.fields.iter().any(|f| f.id == FieldId::Value)
        {
            parts.push(Part { id: symbol.uuid, name: symbol_ref(symbol, path), row });
        }
    }
    if parts.len() != ids.len() {
        return None;
    }
    parts.sort_by(|a, b| str_num_cmp(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));
    Some(parts)
}

pub fn available(s: &State) -> bool {
    ordered(s).is_some()
}

pub fn edit(s: &mut State) {
    let Some(parts) = ordered(s) else {
        return s.say(Kind::Info, "Edit values", "Select two or more symbols on this sheet.");
    };
    if commit(s) {
        show(s, Series { parts, index: 0 });
    }
}

fn show(s: &mut State, series: Series) {
    let Part { id, name: reference, .. } = &series.parts[series.index];
    let Some((value, at, above)) = field_row(s, *id, "Value") else {
        return s.say(Kind::Refusal { near: None }, "Value unavailable", format!("Select {reference} again."));
    };
    if super::super::per_point(s) > 1_270.0 {
        let radius = V2::new(80_000, 80_000);
        s.go_to(at - radius, at + radius, false);
    } else {
        s.reveal_finding([f64::from(at.x), f64::from(at.y)]);
    }
    open(s, Target::Field { id: *id, name: "Value".to_owned() }, (at, above), value);
    if let Some(card) = s.tools.inplace.card.as_mut() {
        card.series = Some(series);
    }
}

pub(super) fn advance(s: &mut State, forward: bool) {
    let Some(at) = s.tools.inplace.card.as_ref().and_then(|card| card.series.as_ref().map(|series| series.index)) else { return };
    if forward { go_to(s, at + 1); } else if at > 0 { go_to(s, at - 1); }
}

fn go_to(s: &mut State, next: usize) {
    let Some(mut series) = s.tools.inplace.card.as_mut().and_then(|card| card.series.take()) else { return };
    if !commit(s) {
        if let Some(card) = s.tools.inplace.card.as_mut() {
            card.series = Some(series);
        }
        return;
    }
    series.index = next;
    if series.index < series.parts.len() {
        show(s, series);
    }
}

impl Series {
    pub(super) fn title(&self) -> String {
        format!("{} value · {} of {}", self.parts[self.index].name, self.index + 1, self.parts.len())
    }

    pub(super) fn actions(&self, s: &State) -> El {
        let last = self.index + 1 == self.parts.len();
        let names = self.parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>().join("  ·  ");
        let order =
            text(names.clone()).font(ty::LABEL).color(s.theme.c.ink_muted).truncate().help_when_truncated(names.clone()).label(format!("Edit order, {names}")).grow(1.0).min_w(0.0);
        row()
            .gap(space::BUTTON_GAP)
            .items_center()
            .child(order)
            .child(chrome::button(&s.theme.kit, "inplace-next", if last { "Done" } else { "Next" }, chrome::Weight::Secondary).on_press(|s: &mut State| advance(s, true)))
    }
}

pub fn inspector(s: &State) -> Option<El> {
    let card = s.tools.inplace.card.as_ref()?;
    let series = card.series.as_ref()?;
    let items = &s.sheets.as_ref()?.screen(s.schematic()?).items;
    let c = &s.theme.c;
    let rows = series.parts.iter().enumerate().map(|(i, Part { id, name, row: index })| {
        let editing = i == series.index;
        let value = if editing { card.input.text.clone() } else {
            let item = items.get(*index).filter(|item| item.uuid() == *id).or_else(|| items.iter().find(|item| item.uuid() == *id));
            item.and_then(|item| {
                let SchItem::Symbol(symbol) = item else { return None };
                let field = symbol.fields.iter().find(|field| field.id == FieldId::Value)?;
                Some(kelvin_engine::sch::common::unescape_string(&field.text.text))
            }).unwrap_or_else(|| "Unavailable".to_owned())
        };
        let mut line = row().key(format!("edit-value-{i}")).role("button").label(format!("{} of {}, {name}, {value}", i + 1, series.parts.len()))
            .gap(8.0).items_center().h(space::ROW_H).px(space::ROW_PAD).radius(radius::ROW)
            .child(text(name).font(ty::LABEL_STRONG).color(c.ink).min_w(0.0).grow(1.0).truncate().help_when_truncated(name))
            .child(text(&value).font(ty::FIGURE).color(c.ink).min_w(0.0).grow(2.0).truncate().help_when_truncated(value));
        if editing {
            line = line.fill(c.selected_wash).child(text("Editing").font(ty::LABEL).color(c.accent));
        }
        line.hover(c.hover).press(c.pressed).focusable(true).cursor(rune::Cursor::Pointer)
            .on_press_tx(move |s: &mut State, tx| {
                if !editing { go_to(s, i); }
                tx.focus_when_shown(FIELD_KEY, true);
            })
    });
    let list = chrome::scrolled(col().key("value-order").min_h(0.0).grow(1.0).children(rows));
    Some(col().padding(space::ROW_PAD).gap(8.0).min_h(0.0).grow(1.0)
        .child(text("Edit values").font(ty::BODY_MEDIUM).color(c.ink))
        .child(text(format!("{} symbols", series.parts.len())).font(ty::LABEL).color(c.ink))
        .child(list)
        .child(text("Tab for next · Shift+Tab for previous").font(ty::LABEL).color(c.ink_muted).wrap()))
}

pub(super) fn scene(s: &mut State) {
    let Some(schematic) = s.schematic() else { return };
    let Some(sheets) = &s.sheets else { return };
    let path = &schematic.hierarchy[sheets.current].path;
    let ids = sheets
        .screen(schematic)
        .items
        .iter()
        .filter_map(|item| {
            let SchItem::Symbol(symbol) = item else { return None };
            matches!(symbol_ref(symbol, path).as_str(), "R1" | "R2" | "R10").then_some(symbol.uuid)
        })
        .collect();
    s.set_selection(ids);
    edit(s);
}
