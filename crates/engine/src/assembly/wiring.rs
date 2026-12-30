use serde::Serialize;

use super::{Loaded, PinRef, Report};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trace {
    pub nets: Vec<(String, String)>,
    pub pins: Vec<PinRef>,
    pub links: Vec<String>,
}

pub fn check(_loaded: &Loaded) -> Report {
    Report::default()
}

pub fn traces(_loaded: &Loaded) -> Vec<Trace> {
    Vec::new()
}
