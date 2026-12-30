use serde::Serialize;

use super::{Loaded, Role};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub role: Option<Role>,
    pub maker: String,
    pub number: String,
    pub note: String,
    pub used: Vec<String>,
    pub per_unit: u32,
    pub total: u32,
}

use crate::{fab::assembly::parts, sch::lib_symbol::str_num_cmp_ignore_case};
use std::collections::BTreeMap;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Number(String, String, String),
    Value(String, String, String),
}

pub fn rows(loaded: &Loaded, units: u32) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut groups = BTreeMap::<Key, (Row, BTreeMap<&str, Vec<String>>)>::new();
    for link in &loaded.assembly.boards {
        rows.push(Row {
            name: format!("{} bare board", link.id),
            role: None,
            maker: String::new(),
            number: String::new(),
            note: link.project.clone(),
            used: vec![link.id.clone()],
            per_unit: 1,
            total: units,
        });
        let Some(file) = loaded.boards.get(&link.id) else { continue };
        for part in parts(&file.board, &file.file) {
            if part.dnp || part.excluded_from_bom {
                continue;
            }
            let key = if part.mpn.is_empty() {
                Key::Value(part.value.clone(), part.library, part.footprint.clone())
            } else {
                Key::Number(part.mpn.clone(), part.value.clone(), part.footprint.clone())
            };
            let (row, used) = groups.entry(key).or_insert_with(|| {
                (
                    Row {
                        name: part.value,
                        role: None,
                        maker: part.manufacturer.clone(),
                        number: part.mpn,
                        note: part.footprint,
                        used: Vec::new(),
                        per_unit: 0,
                        total: 0,
                    },
                    BTreeMap::new(),
                )
            });
            if row.maker.is_empty() {
                row.maker = part.manufacturer;
            }
            row.per_unit += 1;
            used.entry(&link.id).or_default().push(part.reference);
        }
    }
    for (mut row, used) in groups.into_values() {
        for (board, mut refs) in used {
            refs.sort_by(|a, b| str_num_cmp_ignore_case(a, b));
            row.used.push(format!("{board}: {}", refs.join(" ")));
        }
        row.total = row.per_unit.saturating_mul(units);
        rows.push(row);
    }
    for thing in &loaded.assembly.things {
        let per_unit = thing.quantity.unwrap_or_else(|| thing.places.len().max(1) as u32);
        let supply = thing.supply.clone().unwrap_or_default();
        rows.push(Row {
            name: thing.name.clone(),
            role: Some(thing.role),
            maker: supply.maker,
            number: supply.number,
            note: supply.note,
            used: vec![thing.id.clone()],
            per_unit,
            total: per_unit.saturating_mul(units),
        });
    }
    rows
}
