use super::{Accepted, Finding, Loaded, Report};

pub fn accept(_loaded: &Loaded, report: &Report, at: String) -> Accepted {
    Accepted { at, boards: Default::default(), report: serde_json::to_value(report).expect("a report serializes") }
}

pub fn changes(_loaded: &Loaded, _report: &Report) -> Vec<Finding> {
    Vec::new()
}
