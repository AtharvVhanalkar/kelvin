// Port of KiCad 10.0.8 eeschema/sch_reference_list.cpp (SCH_REFERENCE, SCH_REFERENCE_LIST::Shorthand and CheckAnnotation).

use std::cmp::Ordering;

use crate::font::strings::{ExpandFlags, expand_text_vars};
use crate::geom::V2;
use crate::sch::connectivity::design::Design;
use crate::sch::field::FieldId;
use crate::sch::netlist::Netlist;
use crate::sch::std_sort;
use crate::sch::symbol::Symbol;

use super::bom_strings::cmp_no_case;

#[derive(Clone)]
pub struct Reference<'a> {
    pub sheet: usize,
    pub screen: usize,
    pub symbol: &'a Symbol,
    pub unit: i32,
    pub unit_count: i32,
    pub reference: String,
    pub num_ref: i32,
    pub num_ref_str: String,
    pub is_new: bool,
    pub value: String,
    pub sheet_number: i32,
    pub position: V2,
}

fn is_digit_byte(byte: u8) -> bool {
    byte.is_ascii_digit()
}

fn atoi(text: &str) -> i32 {
    let mut value: i32 = 0;
    for byte in text.bytes().take_while(u8::is_ascii_digit) {
        value = match value.checked_mul(10).and_then(|v| v.checked_add(i32::from(byte - b'0'))) {
            Some(value) => value,
            None => return 0,
        };
    }
    value
}

impl<'a> Reference<'a> {
    pub fn new(design: &Design<'a>, sheet: usize, screen: usize, symbol: &'a Symbol) -> Reference<'a> {
        let lib = design.lib_symbol(screen, symbol);
        let value = symbol.fields.iter().find(|f| f.id == FieldId::Value).map(|f| f.text.text.clone()).unwrap_or_default();
        let page_number = design.sheets[sheet].page_number.trim().parse::<i32>().unwrap_or(sheet as i32 + 1);
        Reference {
            sheet,
            screen,
            symbol,
            unit: design.unit_selection(symbol, sheet),
            unit_count: lib.map_or(0, |lib| lib.unit_count),
            reference: design.symbol_ref(screen, symbol, sheet, false),
            num_ref: -1,
            num_ref_str: String::new(),
            is_new: false,
            value: if value.is_empty() { "~".to_string() } else { value },
            sheet_number: page_number,
            position: symbol.position,
        }
    }

    pub fn split(&mut self) {
        self.num_ref = -1;
        self.num_ref_str.clear();
        if self.reference.is_ascii() {
            let bytes = self.reference.as_bytes();
            let Some(&last) = bytes.last() else { return };
            if last == b'?' {
                self.is_new = true;
                self.reference.pop();
            } else if !is_digit_byte(last) {
                self.is_new = true;
            } else if let Some(prefix_end) = bytes.iter().rposition(|&byte| byte > b' ' && !is_digit_byte(byte)) {
                self.num_ref_str = self.reference.split_off(prefix_end + 1);
                if self.num_ref_str.starts_with(|c: char| c.is_ascii_digit()) {
                    self.num_ref = atoi(&self.num_ref_str);
                }
            }
            return;
        }
        let mut text = self.reference.clone().into_bytes();
        let Some(&last) = text.last() else { return };
        if last == b'?' {
            self.is_new = true;
            text.pop();
        } else if !is_digit_byte(last) {
            self.is_new = true;
        } else if let Some(prefix_end) = text.iter().rposition(|&byte| byte > b' ' && !is_digit_byte(byte)) {
            self.num_ref_str = String::from_utf8_lossy(&text.split_off(prefix_end + 1)).into_owned();
            if self.num_ref_str.starts_with(|c: char| c.is_ascii_digit()) {
                self.num_ref = atoi(&self.num_ref_str);
            }
        }
        self.reference = String::from_utf8_lossy(&text).into_owned();
    }

    pub fn ref_number(&self) -> String {
        self.ref_number_str().to_string()
    }

    pub(super) fn ref_number_str(&self) -> &str {
        if self.num_ref < 0 { "?" } else { &self.num_ref_str }
    }

    pub(super) fn full_ref(&self, design: &Design) -> String {
        let mut out = String::new();
        out.push_str(&self.reference);
        if self.num_ref_str.is_empty() {
            out.push_str(&self.num_ref.to_string());
        } else {
            out.push_str(&self.num_ref_str);
        }
        if self.unit_count > 1 {
            out.push_str(&design.sub_reference(self.screen, self.symbol, self.unit, true));
        }
        out
    }
}

fn sorts_before_by_ref_and_value(a: &Reference, b: &Reference) -> bool {
    let mut order = match cmp_no_case(&a.reference, &b.reference) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    };
    if order == 0 {
        order = match a.value.cmp(&b.value) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        };
    }
    if order == 0 {
        order = a.unit - b.unit;
    }
    if order == 0 {
        order = a.sheet_number - b.sheet_number;
    }
    if order == 0 {
        order = a.position.x.wrapping_sub(b.position.x);
    }
    if order == 0 {
        order = a.position.y.wrapping_sub(b.position.y);
    }
    if order == 0 { a.symbol.uuid < b.symbol.uuid } else { order < 0 }
}

pub fn check_annotation(references: &[Reference]) -> i32 {
    let mut list: Vec<Reference> = references.to_vec();
    std_sort::sort_by(&mut list, sorts_before_by_ref_and_value);
    list.iter_mut().for_each(Reference::split);
    let mut error = 0;
    for item in &list {
        if item.is_new {
            error += 1;
            break;
        }
        if item.unit_count.max(1) < item.unit {
            error += 1;
            break;
        }
    }
    for [first, second] in list.array_windows() {
                if cmp_no_case(&first.reference, &second.reference) != Ordering::Equal || first.num_ref != second.num_ref {
            continue;
        }
        if first.unit == second.unit {
            error += 1;
            continue;
        }
        if first.unit_count != second.unit_count {
            error += 1;
            continue;
        }
        if first.value != second.value {
            error += 1;
        }
    }
    error
}

pub(super) fn shorthand(list: &[&Reference], ref_delimiter: &str, ref_range_delimiter: &str) -> String {
    let mut result = String::new();
    let longest = if ref_range_delimiter.is_empty() { 2 } else { usize::MAX };
    let mut rest = list;
    while let [first, following @ ..] = rest {
        let range = 1 + following.iter().zip(1..).take(longest - 1).take_while(|(next, step)| next.reference == first.reference && next.num_ref == first.num_ref + step).count();
        if !result.is_empty() {
            result.push_str(ref_delimiter);
        }
        result.push_str(&first.reference);
        result.push_str(first.ref_number_str());
        let (run, after) = rest.split_at(range);
        if let [_, .., last] = run {
            result.push_str(if range == 2 { ref_delimiter } else { ref_range_delimiter });
            result.push_str(&first.reference);
            result.push_str(last.ref_number_str());
        }
        rest = after;
    }
    result
}

pub fn is_attribute(name: &str) -> bool {
    matches!(name, "${DNP}" | "${EXCLUDE_FROM_BOARD}" | "${EXCLUDE_FROM_BOM}" | "${EXCLUDE_FROM_POS_FILES}" | "${EXCLUDE_FROM_SIM}")
}

pub fn generated_field_display_name(source: &str) -> String {
    let name_of = |_: &mut String| true;
    expand_text_vars(source, Some(&name_of), ExpandFlags::default(), 0)
}

pub(super) fn convert_kiids_to_refs(netlist: &Netlist, source: &str) -> String {
    if !source.contains("${") && !source.contains("\\@{") {
        return source.to_string();
    }
    let mut buffer = String::new();
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        if let Some(body) = rest.strip_prefix("\\${").or_else(|| rest.strip_prefix("\\@{")) {
            let mut depth = 1;
            let closing = body.char_indices().find(|&(_, c)| {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            let after = closing.map_or("", |(at, _)| &body[at + 1..]);
            buffer.push_str(&rest[..rest.len() - after.len()]);
            rest = after;
        } else if let Some(body) = rest.strip_prefix("${") {
            let (token, after) = body.split_once('}').unwrap_or((body, ""));
            let converted = cross_reference_text(netlist, token);
            buffer.push_str("${");
            buffer.push_str(converted.as_deref().unwrap_or(token));
            buffer.push('}');
            rest = after;
        } else {
            buffer.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    buffer
}

fn cross_reference_text(netlist: &Netlist, token: &str) -> Option<String> {
    let (reference, remainder) = token.split_once(':')?;
    let path: Vec<&str> = reference.split('/').filter(|part| !part.is_empty()).collect();
    let [parents @ .., uuid] = path.as_slice() else { return None };
    let uuid = uuid.to_lowercase();
    let design = netlist.design;
    let found = netlist.hierarchy().find_map(|sheet| {
        netlist.sheet_symbols(sheet).into_iter().find(|(_, _, symbol)| symbol.uuid.to_string() == uuid).map(|symbol| (sheet, symbol))
    })?;
    let (mut sheet, (screen, _, symbol)) = found;
    if !parents.is_empty() {
        let parent = parents.join("/");
        let wanted = |sheet: usize| design.sheets[sheet].path.0.iter().map(|uuid| uuid.to_string()).collect::<Vec<_>>().join("/");
        if let Some(parent_sheet) = netlist.hierarchy().find(|&candidate| wanted(candidate).trim_start_matches('/') == parent.trim_start_matches('/')) {
            sheet = parent_sheet;
        }
    }
    Some(format!("{}:{remainder}", design.symbol_ref(screen, symbol, sheet, true)))
}

