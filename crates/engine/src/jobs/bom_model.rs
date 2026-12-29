// Port of KiCad 10.0.8 eeschema/fields_data_model.cpp (FIELDS_EDITOR_GRID_DATA_MODEL) and eeschema/sch_reference_list.cpp
// (SCH_REFERENCE, SCH_REFERENCE_LIST::Shorthand and CheckAnnotation).

use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use regex::Regex;

use crate::font::strings::{ExpandFlags, expand_text_vars, restore_escaped_markers};
use crate::geom::V2;
use crate::sch::field::{Field, FieldId, field_names_are_duplicates, is_generated_field};
use crate::sch::lib_symbol::str_num_cmp_ignore_case;
use crate::sch::netlist::Netlist;
use crate::sch::std_sort;
use crate::sch::symbol::{Symbol, Variant};
use crate::settings::bom_settings::{BomField, BomFmtPreset, BomPreset};

use super::bom_strings::value_string_compare;

pub const QUANTITY_VARIABLE: &str = "${QUANTITY}";
pub const ITEM_NUMBER_VARIABLE: &str = "${ITEM_NUMBER}";
const INDETERMINATE_STATE: &str = "-- mixed values --";

pub use super::bom_reference::{Reference, check_annotation, generated_field_display_name, is_attribute};
use super::bom_reference::{convert_kiids_to_refs, shorthand};

struct SearchMatcher {
    regex: Option<Regex>,
    wildcard: Option<Regex>,
    substring: String,
}

impl SearchMatcher {
    fn new(pattern: &str) -> SearchMatcher {
        let explicit = if pattern.starts_with('^') && pattern.ends_with('$') {
            Some(pattern.to_string())
        } else {
            pattern.strip_prefix('/').map(|rest| rest.strip_suffix('/').unwrap_or(rest).to_string())
        };
        let mut wildcard = String::new();
        for c in pattern.chars() {
            match c {
                '?' => wildcard.push('.'),
                '*' => wildcard.push_str(".*"),
                '.' | '+' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '/' | '\\' => {
                    wildcard.push('\\');
                    wildcard.push(c);
                }
                _ => wildcard.push(c),
            }
        }
        SearchMatcher { regex: explicit.and_then(|p| Regex::new(&p).ok()), wildcard: Regex::new(&wildcard).ok(), substring: pattern.to_string() }
    }

    fn find(&self, candidate: &str) -> bool {
        self.regex.as_ref().is_some_and(|r| r.is_match(candidate)) || self.wildcard.as_ref().is_some_and(|r| r.is_match(candidate)) || candidate.contains(&self.substring)
    }
}

#[derive(Clone)]
struct Column {
    id: usize,
    field_name: String,
    label: String,
    show: bool,
    group: bool,
}

#[derive(Clone, Copy, Default)]
struct Flags {
    dnp: bool,
    excluded_from_bom: bool,
    excluded_from_board: bool,
    excluded_from_sim: bool,
}

struct Row {
    refs: Vec<usize>,
    item_number: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    Sheet,
    SheetRecursive,
}

pub struct GridRow {
    pub cells: Vec<String>,
    pub inherited: Vec<bool>,
    pub symbols: Vec<GridSymbol>,
}

pub struct GridSymbol {
    pub id: crate::kiid::Kiid,
    pub reference: String,
    pub unit: i32,
    pub sheet: usize,
}

pub struct DataModel<'n, 'a> {
    netlist: &'n Netlist<'a>,
    references: Vec<Reference<'a>>,
    columns: Vec<Column>,
    rows: Vec<Row>,
    store: Vec<Vec<String>>,
    next_column_id: usize,
    ref_and_numbers: Vec<String>,
    field_indices: Vec<HashMap<Cow<'a, str>, usize>>,
    item_indices: Vec<Option<usize>>,
    rule_area_cache: RefCell<Vec<Option<Flags>>>,
    symbol_box_cache: RefCell<Vec<Option<(V2, V2)>>>,
    sheet_flags_cache: RefCell<HashMap<usize, Flags>>,
    store_variant: String,
    current_variant: String,
    variant_names: Vec<String>,
    sort_column: usize,
    sort_ascending: bool,
    filter: String,
    grouping_enabled: bool,
    exclude_dnp: bool,
    include_excluded: bool,
    scope: Scope,
    path: usize,
}

impl<'n, 'a> DataModel<'n, 'a> {
    pub fn new(netlist: &'n Netlist<'a>, mut references: Vec<Reference<'a>>) -> DataModel<'n, 'a> {
        references.iter_mut().for_each(Reference::split);
        let reference_count = references.len();
        let store = vec![Vec::new(); reference_count];
        let ref_and_numbers = references.iter().map(|reference| format!("{}{}", reference.reference, reference.ref_number_str())).collect();
        let field_indices: Vec<HashMap<Cow<'a, str>, usize>> = references
            .iter()
            .map(|reference| {
                let mut map: HashMap<Cow<'a, str>, usize> = HashMap::new();
                for (index, field) in reference.symbol.fields.iter().enumerate() {
                    let name: Cow<'a, str> = if field.id.is_mandatory() {
                        Cow::Borrowed(field.id.canonical_name())
                    } else if field.name.is_empty() {
                        Cow::Owned(format!("Field{}", field.ordinal))
                    } else {
                        Cow::Borrowed(field.name.as_str())
                    };
                    map.entry(name).or_insert(index);
                }
                map
            })
            .collect();
        let screen_maps: Vec<HashMap<usize, usize>> = (0..netlist.design.schematic.screens.len())
            .map(|screen| {
                netlist
                    .design
                    .screen(screen)
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(index, item)| match item {
                        crate::sch::screen::SchItem::Symbol(symbol) => Some((std::ptr::from_ref(symbol) as usize, index)),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        let item_indices = references
            .iter()
            .map(|reference| screen_maps[reference.screen].get(&(std::ptr::from_ref(reference.symbol) as usize)).copied())
            .collect();
        DataModel {
            netlist,
            references,
            columns: Vec::new(),
            rows: Vec::new(),
            store,
            next_column_id: 0,
            ref_and_numbers,
            field_indices,
            item_indices,
            rule_area_cache: RefCell::new(vec![None; reference_count]),
            symbol_box_cache: RefCell::new(vec![None; reference_count]),
            sheet_flags_cache: RefCell::new(HashMap::new()),
            store_variant: String::new(),
            current_variant: String::new(),
            variant_names: Vec::new(),
            sort_column: 0,
            sort_ascending: false,
            filter: String::new(),
            grouping_enabled: false,
            exclude_dnp: false,
            include_excluded: false,
            scope: Scope::All,
            path: 0,
        }
    }

    pub fn set_scope(&mut self, scope: Scope, path: usize) {
        self.scope = scope;
        self.path = path;
    }

    pub fn set_current_variant(&mut self, variant: &str) {
        if self.current_variant != variant {
            self.current_variant = variant.to_string();
            self.sheet_flags_cache.get_mut().clear();
            if self.columns.is_empty() {
                self.store_variant = self.current_variant.clone();
            }
        }
    }

    pub fn set_variant_names(&mut self, names: Vec<String>) {
        self.variant_names = names;
    }

    pub fn symbols(&self) -> impl Iterator<Item = &'a Symbol> + '_ {
        self.references.iter().map(|reference| reference.symbol)
    }

    pub fn get_field_name_col(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|column| field_names_are_duplicates(&column.field_name, name))
    }

    pub fn fields_ordered(&self) -> Vec<BomField> {
        self.columns.iter().map(|c| BomField { name: c.field_name.clone(), label: c.label.clone(), show: c.show, group_by: c.group }).collect()
    }

    pub fn add_column(&mut self, name: &str, label: &str) {
        if self.get_field_name_col(name).is_some() {
            return;
        }
        let id = self.next_column_id;
        self.next_column_id += 1;
        self.columns.push(Column { id, field_name: name.to_string(), label: label.to_string(), show: false, group: false });
        for reference in 0..self.references.len() {
            let value = self.symbol_field_value(reference, name);
            self.store[reference].push(value);
        }
    }

    pub fn update_references(&mut self) {
        if self.store_variant == self.current_variant {
            return;
        }
        for reference in 0..self.references.len() {
            for column in 0..self.columns.len() {
                self.update_data_store_symbol_field(reference, column);
            }
        }
        self.store_variant = self.current_variant.clone();
    }

    fn symbol_flag(&self, reference: &Reference, variant: &str, of_variant: impl Fn(&Variant) -> bool, plain: bool) -> bool {
        if variant.is_empty() {
            return plain;
        }
        let path = &self.netlist.design.sheets[reference.sheet].path;
        match reference.symbol.instance(path).and_then(|instance| instance.variants.get(variant)) {
            Some(found) => of_variant(found),
            None => plain,
        }
    }

    fn dnp(&self, reference: &Reference, variant: &str) -> bool {
        self.symbol_flag(reference, variant, |v| v.dnp, reference.symbol.dnp)
    }

    fn excluded_from_bom(&self, reference: &Reference, variant: &str) -> bool {
        self.symbol_flag(reference, variant, |v| v.excluded_from_bom, reference.symbol.excluded_from_bom)
    }

    fn excluded_from_board(&self, reference: &Reference, variant: &str) -> bool {
        self.symbol_flag(reference, variant, |v| v.excluded_from_board, reference.symbol.excluded_from_board)
    }

    fn excluded_from_sim(&self, reference: &Reference, variant: &str) -> bool {
        self.symbol_flag(reference, variant, |v| v.excluded_from_sim, reference.symbol.excluded_from_sim)
    }

    fn excluded_from_pos_files(&self, reference: &Reference, variant: &str) -> bool {
        self.symbol_flag(reference, variant, |v| v.excluded_from_pos_files, reference.symbol.excluded_from_pos_files)
    }

    fn symbol_box(&self, index: usize, item_index: usize) -> (V2, V2) {
        let cached = self.symbol_box_cache.borrow()[index];
        if let Some(b) = cached {
            return b;
        }
        let reference = &self.references[index];
        let b = self.netlist.symbol_box((reference.screen, item_index, reference.symbol), reference.sheet);
        self.symbol_box_cache.borrow_mut()[index] = Some(b);
        b
    }

    fn rule_area_flags(&self, index: usize) -> Flags {
        let cached = self.rule_area_cache.borrow()[index];
        if let Some(flags) = cached {
            return flags;
        }
        let reference = &self.references[index];
        let areas = &self.netlist.rule_areas[reference.screen];
        let mut flags = Flags::default();
        if !areas.is_empty() && areas.iter().any(|area| area.area.dnp || area.area.excluded_from_bom || area.area.excluded_from_board || area.area.excluded_from_sim) {
            if let Some(item_index) = self.item_indices[index] {
                let (min, max) = self.symbol_box(index, item_index);
                for area in areas {
                    if area.collides_box(min, max) {
                        let a = area.area;
                        flags.dnp |= a.dnp;
                        flags.excluded_from_bom |= a.excluded_from_bom;
                        flags.excluded_from_board |= a.excluded_from_board;
                        flags.excluded_from_sim |= a.excluded_from_sim;
                    }
                }
            }
        }
        self.rule_area_cache.borrow_mut()[index] = Some(flags);
        flags
    }

    fn compute_sheet_flags(&self, sheet: usize, variant: &str) -> Flags {
        let d = self.netlist.design;
        let path = &d.sheets[sheet].path.0;
        let mut flags = Flags::default();
        for (level, &(screen, index)) in d.sheets[sheet].chain.iter().enumerate() {
            let item = d.sheet_item(screen, index);
            let parent = crate::sch::common::KiidPath(path[..level + 1].to_vec());
            match item.instances.iter().find(|i| i.path == parent).and_then(|i| i.variants.get(variant)) {
                Some(v) => {
                    flags.dnp |= v.dnp;
                    flags.excluded_from_bom |= v.excluded_from_bom;
                    flags.excluded_from_board |= v.excluded_from_board;
                    flags.excluded_from_sim |= v.excluded_from_sim;
                }
                None => {
                    flags.dnp |= item.dnp;
                    flags.excluded_from_bom |= item.excluded_from_bom;
                    flags.excluded_from_board |= item.excluded_from_board;
                    flags.excluded_from_sim |= item.excluded_from_sim;
                }
            }
        }
        flags
    }

    fn sheet_flags_for(&self, sheet: usize, variant: &str) -> Flags {
        if variant == self.current_variant {
            let cached = self.sheet_flags_cache.borrow().get(&sheet).copied();
            if let Some(flags) = cached {
                return flags;
            }
            let flags = self.compute_sheet_flags(sheet, variant);
            self.sheet_flags_cache.borrow_mut().insert(sheet, flags);
            flags
        } else {
            self.compute_sheet_flags(sheet, variant)
        }
    }

    fn sheet_dnp(&self, reference: &Reference, variant: &str) -> bool {
        self.sheet_flags_for(reference.sheet, variant).dnp
    }

    fn sheet_excluded_from_bom(&self, reference: &Reference, variant: &str) -> bool {
        self.sheet_flags_for(reference.sheet, variant).excluded_from_bom
    }

    fn attribute_inherited_from_sheet(&self, reference: &Reference, name: &str, variant: &str) -> bool {
        let flags = self.sheet_flags_for(reference.sheet, variant);
        match name {
            "${DNP}" => flags.dnp,
            "${EXCLUDE_FROM_BOARD}" => flags.excluded_from_board,
            "${EXCLUDE_FROM_BOM}" => flags.excluded_from_bom,
            "${EXCLUDE_FROM_SIM}" => flags.excluded_from_sim,
            _ => false,
        }
    }

    fn row_attribute_inherited_from_sheet(&self, group: &Row, column: usize) -> bool {
        let name = &self.columns[column].field_name;
        is_attribute(name) && !group.refs.is_empty() && group.refs.iter().all(|&index| self.attribute_inherited_from_sheet(&self.references[index], name, &self.current_variant))
    }

    fn attribute_value(&self, reference: &Reference, name: &str, variant: &str) -> &'static str {
        let set = match name {
            "${DNP}" => self.dnp(reference, variant),
            "${EXCLUDE_FROM_BOARD}" => reference.symbol.excluded_from_board,
            "${EXCLUDE_FROM_BOM}" => self.excluded_from_bom(reference, variant),
            "${EXCLUDE_FROM_SIM}" => self.excluded_from_sim(reference, variant),
            "${EXCLUDE_FROM_POS_FILES}" => self.excluded_from_pos_files(reference, variant),
            _ => false,
        };
        if set { "1" } else { "0" }
    }

    fn find_field(&self, index: usize, name: &str) -> Option<&'a Field> {
        self.field_indices[index].get(name).map(|&field| &self.references[index].symbol.fields[field])
    }

    fn field_name_matches_ignore_case(field: &Field, name: &str) -> bool {
        if field.id.is_mandatory() {
            let canonical = field.id.canonical_name();
            if canonical.is_ascii() && name.is_ascii() { canonical.eq_ignore_ascii_case(name) } else { canonical.to_lowercase() == name.to_lowercase() }
        } else if field.name.is_empty() {
            let display = format!("Field{}", field.ordinal);
            if display.is_ascii() && name.is_ascii() { display.eq_ignore_ascii_case(name) } else { display.to_lowercase() == name.to_lowercase() }
        } else if field.name.is_ascii() && name.is_ascii() {
            field.name.eq_ignore_ascii_case(name)
        } else {
            field.name.to_lowercase() == name.to_lowercase()
        }
    }

    fn field_text(&self, reference: &Reference<'a>, field: &'a Field, variant: &str) -> Cow<'a, str> {
        match field.id {
            FieldId::Reference => Cow::Owned(self.netlist.design.symbol_ref(reference.screen, reference.symbol, reference.sheet, false)),
            _ => {
                if !variant.is_empty() {
                    let path = &self.netlist.design.sheets[reference.sheet].path;
                    let overridden = reference
                        .symbol
                        .instance(path)
                        .and_then(|instance| instance.variants.get(variant))
                        .and_then(|found| found.field(field.display_name().as_ref()));
                    if let Some(text) = overridden {
                        return Cow::Borrowed(text.as_str());
                    }
                }
                Cow::Borrowed(field.text.text.as_str())
            }
        }
    }

    fn symbol_field_value(&self, index: usize, name: &str) -> String {
        let reference = &self.references[index];
        let variant = &self.current_variant;
        if is_attribute(name) {
            self.attribute_value(reference, name, variant).to_string()
        } else if let Some(field) = self.find_field(index, name) {
            if field.private {
                String::new()
            } else {
                let text = self.field_text(reference, field, variant);
                if text.contains("${") || text.contains("\\@{") { convert_kiids_to_refs(self.netlist, &text) } else { text.into_owned() }
            }
        } else if is_generated_field(name) {
            name.to_string()
        } else {
            String::new()
        }
    }

    fn update_data_store_symbol_field(&mut self, index: usize, column: usize) {
        let value = {
            let name = &self.columns[column].field_name;
            self.symbol_field_value(index, name)
        };
        let id = self.columns[column].id;
        self.store[index][id] = value;
    }

    fn resolve_symbol_token(&self, index: usize, token: &mut String) -> bool {
        let reference = &self.references[index];
        let variant = &self.current_variant;
        let flag = |set: bool, message: &str| if set { message.to_string() } else { String::new() };
        let has_field = |name: &str| reference.symbol.fields.iter().any(|field| Self::field_name_matches_ignore_case(field, name));
        let value = match token.as_str() {
            "DNP" if !has_field("DNP") => flag(self.sheet_flags_for(reference.sheet, variant).dnp || self.dnp(reference, variant) || self.rule_area_flags(index).dnp, "DNP"),
            "EXCLUDE_FROM_BOM" if !has_field("EXCLUDE_FROM_BOM") => {
                flag(self.sheet_flags_for(reference.sheet, variant).excluded_from_bom || self.excluded_from_bom(reference, variant) || self.rule_area_flags(index).excluded_from_bom, "Excluded from BOM")
            }
            "EXCLUDE_FROM_BOARD" if !has_field("EXCLUDE_FROM_BOARD") => {
                let sheet = self.sheet_flags_for(reference.sheet, variant).excluded_from_board;
                flag(sheet || self.excluded_from_board(reference, variant) || self.rule_area_flags(index).excluded_from_board, "Excluded from board")
            }
            "EXCLUDE_FROM_SIM" if !has_field("EXCLUDE_FROM_SIM") => {
                let sheet = self.sheet_flags_for(reference.sheet, variant).excluded_from_sim;
                flag(sheet || self.excluded_from_sim(reference, variant) || self.rule_area_flags(index).excluded_from_sim, "Excluded from simulation")
            }
            _ => return self.netlist.design.resolve_symbol_var(reference.screen, reference.symbol, reference.sheet, token, 1),
        };
        *token = value;
        true
    }

    fn field_shown_text(&self, index: usize, name: &str) -> String {
        let reference = &self.references[index];
        if let Some(field) = self.find_field(index, name) {
            if field.private {
                return String::new();
            }
            let design = self.netlist.design;
            if field.id == FieldId::Reference {
                return design.symbol_field_text(reference.screen, reference.symbol, field, reference.sheet);
            }
            let text = self.field_text(reference, field, &self.current_variant);
            return restore_escaped_markers(&design.symbol_text(reference.screen, reference.symbol, text.as_ref(), reference.sheet, 0));
        }
        if is_generated_field(name) {
            let resolver = |token: &mut String| self.resolve_symbol_token(index, token);
            return expand_text_vars(name, Some(&resolver), ExpandFlags::default(), 0);
        }
        String::new()
    }

    fn column_is(&self, column: usize, name: &str) -> bool {
        self.columns[column].field_name == name
    }

    fn is_reference_column(&self, column: usize) -> bool {
        self.column_is(column, FieldId::Reference.canonical_name())
    }

    fn sorted_unique_references(&self, group: &Row) -> Vec<&Reference<'a>> {
        if group.refs.len() == 1 {
            return vec![&self.references[group.refs[0]]];
        }
        let mut indices = group.refs.clone();
        std_sort::sort_by(&mut indices, |&l, &r| str_num_cmp_ignore_case(&self.ref_and_numbers[l], &self.ref_and_numbers[r]).is_lt());
        let mut unique: Vec<&Reference<'a>> = Vec::new();
        let mut last: Option<usize> = None;
        for index in indices {
            let duplicate = last.is_some_and(|last| self.references[last].num_ref >= 0 && self.ref_and_numbers[last] == self.ref_and_numbers[index]);
            if !duplicate {
                unique.push(&self.references[index]);
                last = Some(index);
            }
        }
        unique
    }

    fn resolved_value(&self, index: usize, column: usize, resolve_vars: bool) -> Cow<'_, str> {
        let name = &self.columns[column].field_name;
        let stored = &self.store[index][self.columns[column].id];
        let inherited = is_attribute(name) && self.attribute_inherited_from_sheet(&self.references[index], name, &self.current_variant);
        if resolve_vars && is_generated_field(name) {
            return Cow::Owned(self.field_shown_text(index, name));
        }
        let base: &str = if inherited { "1" } else { stored.as_str() };
        if resolve_vars && base.contains("${") {
            let resolver = |token: &mut String| self.resolve_symbol_token(index, token);
            return Cow::Owned(expand_text_vars(base, Some(&resolver), ExpandFlags::default(), 0));
        }
        if inherited { Cow::Borrowed("1") } else { Cow::Borrowed(stored.as_str()) }
    }

    fn value(&self, group: &Row, column: usize, ref_delimiter: &str, ref_range_delimiter: &str, resolve_vars: bool, list_mixed_values: bool) -> String {
        let derived = self.is_reference_column(column) || self.column_is(column, QUANTITY_VARIABLE) || self.column_is(column, ITEM_NUMBER_VARIABLE);
        if derived {
            if self.is_reference_column(column) {
                if group.refs.len() == 1 {
                    return self.ref_and_numbers[group.refs[0]].clone();
                }
                let references = self.sorted_unique_references(group);
                return shorthand(&references, ref_delimiter, ref_range_delimiter);
            }
            if self.column_is(column, QUANTITY_VARIABLE) {
                if group.refs.len() == 1 {
                    return "1".to_string();
                }
                return self.sorted_unique_references(group).len().to_string();
            }
            return group.item_number.to_string();
        }
        if group.refs.len() == 1 {
            return self.resolved_value(group.refs[0], column, resolve_vars).into_owned();
        }
        if list_mixed_values {
            let mut mixed_values: BTreeSet<Cow<'_, str>> = BTreeSet::new();
            for &index in &group.refs {
                mixed_values.insert(self.resolved_value(index, column, resolve_vars));
            }
            let mut field_value = String::new();
            for value in &mixed_values {
                if value.is_empty() {
                    continue;
                }
                if field_value.is_empty() {
                    field_value.push_str(value);
                } else {
                    field_value.push(',');
                    field_value.push_str(value);
                }
            }
            field_value
        } else {
            let first = self.resolved_value(group.refs[0], column, resolve_vars);
            for &index in &group.refs[1..] {
                let value = self.resolved_value(index, column, resolve_vars);
                if value != first {
                    return INDETERMINATE_STATE.to_string();
                }
            }
            first.into_owned()
        }
    }

    fn unit_key(&self, index: usize) -> Option<(String, String)> {
        let reference = &self.references[index];
        (reference.num_ref >= 0).then(|| (reference.reference.clone(), reference.num_ref_str.clone()))
    }

    fn group_key(&self, index: usize, reference_column: Option<usize>) -> Option<Vec<String>> {
        let reference_column = reference_column?;
        let mut key = Vec::new();
        let mut match_found = false;
        if self.columns[reference_column].group {
            key.push(self.references[index].reference.clone());
            match_found = true;
        }
        for (i, column) in self.columns.iter().enumerate() {
            if i == reference_column || !column.group {
                continue;
            }
            let stored = &self.store[index][column.id];
            let value = if is_generated_field(&column.field_name) || is_generated_field(stored) {
                self.field_shown_text(index, &column.field_name)
            } else {
                stored.clone()
            };
            key.push(value);
            match_found = true;
        }
        match_found.then_some(key)
    }

    fn in_any_variant(&self, test: impl Fn(&str) -> bool) -> bool {
        if self.variant_names.is_empty() { test(&self.current_variant) } else { self.variant_names.iter().any(|name| test(name)) }
    }

    pub fn rebuild_rows(&mut self) {
        let matcher = (!self.filter.is_empty()).then(|| SearchMatcher::new(&self.filter.to_lowercase()));
        let reference_column = self.get_field_name_col(FieldId::Reference.canonical_name());
        let mut rows: Vec<Row> = Vec::new();
        let mut unit_map: HashMap<(String, String), usize> = HashMap::new();
        let mut group_map: HashMap<Vec<String>, usize> = HashMap::new();
        for index in 0..self.references.len() {
            let reference = &self.references[index];
            if let Some(matcher) = &matcher
                && !matcher.find(&reference.full_ref(self.netlist.design).to_lowercase())
            {
                continue;
            }
            if self.exclude_dnp && self.in_any_variant(|variant| self.dnp(reference, variant) || self.rule_area_flags(index).dnp || self.sheet_flags_for(reference.sheet, variant).dnp) {
                continue;
            }
            if !self.include_excluded && self.in_any_variant(|variant| {
                self.excluded_from_bom(reference, variant) || self.rule_area_flags(index).excluded_from_bom || self.sheet_flags_for(reference.sheet, variant).excluded_from_bom
            }) {
                continue;
            }
            let sheets = &self.netlist.design.sheets;
            let outside = match self.scope {
                Scope::All => false,
                Scope::Sheet => reference.sheet != self.path,
                Scope::SheetRecursive => !sheets[reference.sheet].path.0.starts_with(&sheets[self.path].path.0),
            };
            if outside {
                continue;
            }
            if !self.grouping_enabled && reference.unit_count <= 1 {
                let row_index = rows.len();
                rows.push(Row { refs: vec![index], item_number: 0 });
                if let Some(key) = self.unit_key(index) {
                    unit_map.entry(key).or_insert(row_index);
                }
                continue;
            }
            let unit = self.unit_key(index);
            let group = if self.grouping_enabled { self.group_key(index, reference_column) } else { None };
            let unit_row = unit.as_ref().and_then(|key| unit_map.get(key).copied());
            let group_row = group.as_ref().and_then(|key| group_map.get(key).copied());
            let matched = match (unit_row, group_row) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            if let Some(row_index) = matched {
                rows[row_index].refs.push(index);
            } else {
                let row_index = rows.len();
                rows.push(Row { refs: vec![index], item_number: 0 });
                if let Some(key) = unit {
                    unit_map.entry(key).or_insert(row_index);
                }
                if let Some(key) = group {
                    group_map.entry(key).or_insert(row_index);
                }
            }
        }
        self.rows = rows;
        self.sort();
    }

    fn sort(&mut self) {
        let mut rows = std::mem::take(&mut self.rows);
        for row in &mut rows {
            if row.refs.len() > 1 {
                let ref_and_numbers = &self.ref_and_numbers;
                std_sort::sort_by(&mut row.refs, |&l, &r| str_num_cmp_ignore_case(&ref_and_numbers[l], &ref_and_numbers[r]).is_lt());
            }
        }
        let sort_column = if self.sort_column < self.columns.len() { self.sort_column } else { 0 };
        let by_reference = self.is_reference_column(sort_column);
        let trim = |text: String| -> String {
            let trimmed = text.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            if trimmed.len() == text.len() { text } else { trimmed.to_string() }
        };
        let mut keyed: Vec<(Row, String)> = if by_reference {
            rows.into_iter().map(|row| (row, String::new())).collect()
        } else {
            rows.into_iter()
                .map(|row| {
                    let key = trim(self.value(&row, sort_column, ", ", "-", true, false));
                    (row, key)
                })
                .collect()
        };
        let ascending = self.sort_ascending;
        let ref_and_numbers = &self.ref_and_numbers;
        std_sort::sort_by(&mut keyed, |(lhs, lhs_key), (rhs, rhs_key)| {
            let local = |order: i32| if ascending { order < 0 } else { order > 0 };
            if lhs_key == rhs_key || by_reference {
                let l = &ref_and_numbers[lhs.refs[0]];
                let r = &ref_and_numbers[rhs.refs[0]];
                local(str_num_cmp_ignore_case(l, r) as i32)
            } else {
                local(value_string_compare(lhs_key, rhs_key))
            }
        });
        self.rows = keyed.into_iter().map(|(row, _)| row).collect();
        for (number, row) in self.rows.iter_mut().enumerate() {
            row.item_number = number as i32 + 1;
        }
    }

    pub fn apply_bom_preset(&mut self, preset: &BomPreset) {
        for column in &mut self.columns {
            column.show = false;
            column.group = false;
        }
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut order: Vec<String> = Vec::new();
        for field in &preset.fields_ordered {
            if field.name.is_empty() || !seen.insert(field.name.clone()) {
                continue;
            }
            order.push(field.name.clone());
            let column = match self.get_field_name_col(&field.name) {
                Some(column) => {
                    self.columns[column].label = field.label.clone();
                    column
                }
                None => {
                    self.add_column(&field.name, &field.label);
                    self.get_field_name_col(&field.name).expect("the column was just added")
                }
            };
            self.columns[column].group = field.group_by;
            self.columns[column].show = field.show;
        }
        self.grouping_enabled = preset.group_symbols;
        self.set_fields_order(&order);
        let sort_column = self
            .get_field_name_col(&preset.sort_field)
            .or_else(|| self.get_field_name_col(FieldId::Reference.canonical_name()))
            .expect("the reference column exists");
        self.sort_column = sort_column;
        self.sort_ascending = preset.sort_asc;
        self.filter = preset.filter_string.clone();
        self.exclude_dnp = preset.exclude_dnp;
        self.include_excluded = preset.include_excluded_from_bom;
        self.rebuild_rows();
    }

    fn set_fields_order(&mut self, order: &[String]) {
        let mut found = 0;
        for name in order {
            if found >= self.columns.len() {
                break;
            }
            if let Some(at) = self.columns.iter().position(|column| column.field_name == *name) {
                self.columns.swap(found, at);
                found += 1;
            }
        }
    }

    pub fn grid(&self, resolve_vars: bool) -> Vec<GridRow> {
        self.rows
            .iter()
            .map(|row| GridRow {
                cells: (0..self.columns.len()).map(|column| self.value(row, column, ", ", "-", resolve_vars, false)).collect(),
                inherited: (0..self.columns.len()).map(|column| self.row_attribute_inherited_from_sheet(row, column)).collect(),
                symbols: row
                    .refs
                    .iter()
                    .map(|&index| {
                        let reference = &self.references[index];
                        GridSymbol {
                            id: reference.symbol.uuid,
                            reference: self.ref_and_numbers[index].clone(),
                            unit: reference.unit,
                            sheet: reference.sheet,
                        }
                    })
                    .collect(),
            })
            .collect()
    }

    pub fn export(&self, settings: &BomFmtPreset) -> String {
        let mut out = String::new();
        if self.columns.is_empty() {
            return out;
        }
        let Some(last_column) = self.columns.iter().rposition(|column| column.show) else { return out };
        let shown: Vec<usize> = self.columns.iter().enumerate().filter(|(_, column)| column.show).map(|(i, _)| i).collect();
        let push_field = |out: &mut String, field: &str, last: bool| {
            let mut text: Cow<'_, str> = Cow::Borrowed(field);
            if !settings.keep_line_breaks && (text.contains('\r') || text.contains('\n')) {
                text = Cow::Owned(text.replace(['\r', '\n'], ""));
            }
            if !settings.keep_tabs && text.contains('\t') {
                text = Cow::Owned(text.replace('\t', ""));
            }
            if !settings.string_delimiter.is_empty() && text.contains(settings.string_delimiter.as_str()) {
                text = Cow::Owned(text.replace(settings.string_delimiter.as_str(), &format!("{0}{0}", settings.string_delimiter)));
            }
            out.push_str(&settings.string_delimiter);
            out.push_str(&text);
            out.push_str(&settings.string_delimiter);
            out.push_str(if last { "\n" } else { settings.field_delimiter.as_str() });
        };
        for &i in &shown {
            push_field(&mut out, &self.columns[i].label, i == last_column);
        }
        for row in &self.rows {
            for &i in &shown {
                let value = self.value(row, i, &settings.ref_delimiter, &settings.ref_range_delimiter, true, true);
                push_field(&mut out, &value, i == last_column);
            }
        }
        out
    }
}
