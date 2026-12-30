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

pub fn rows(_loaded: &Loaded, _units: u32) -> Vec<Row> {
    Vec::new()
}
