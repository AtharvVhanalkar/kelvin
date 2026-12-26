use std::path::Path;

use kelvin_engine::core::DocId;

use crate::access::Job;
use crate::cli::execute;

pub fn run(project: &Path, checks: &[String], scratch: &Path) -> Vec<(String, Option<(bool, String)>)> {
    checks.iter().map(|check| (check.clone(), found(project, check, scratch))).collect()
}

pub fn owed(project: &Path, named: &[String], access: Job) -> Vec<String> {
    let mut checks = named.to_vec();
    for (check, extension, document) in [("erc", "kicad_sch", DocId::Screen(0)), ("drc", "kicad_pcb", DocId::Board)] {
        if access.allows_document(document) && project.with_extension(extension).is_file() && !named.iter().any(|name| name.eq_ignore_ascii_case(check)) {
            checks.push(check.to_owned());
        }
    }
    checks
}

fn found(project: &Path, check: &str, scratch: &Path) -> Option<(bool, String)> {
    let (words, extension): (&[&str], &str) = match check.to_ascii_lowercase().as_str() {
        "drc" => (&["pcb", "drc"], "kicad_pcb"),
        "erc" => (&["sch", "erc"], "kicad_sch"),
        _ => return None,
    };
    let file = project.with_extension(extension);
    if !file.is_file() {
        return Some((false, format!("There is no {extension} file to check.")));
    }
    let report = scratch.join(format!("{extension}-report.json"));
    let mut argv = vec!["kelvin".to_owned()];
    argv.extend(words.iter().map(|word| (*word).to_owned()));
    argv.extend(["--severity-error", "--exit-code-violations", "--format", "json", "-o"].map(str::to_owned));
    argv.extend([report.to_string_lossy().into_owned(), file.to_string_lossy().into_owned()]);
    let outcome = execute(&argv);
    Some(match outcome.code {
        0 => (true, "No errors.".to_owned()),
        5 => (false, first_errors(&report)),
        _ => (false, outcome.stderr.lines().next().unwrap_or("The check did not run.").to_owned()),
    })
}

fn first_errors(report: &Path) -> String {
    let found: serde_json::Value = std::fs::read(report).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let mut all = Vec::new();
    let mut stack = vec![&found];
    while let Some(value) = stack.pop() {
        match value {
            serde_json::Value::Object(fields) => match fields.get("description").and_then(|text| text.as_str()) {
                Some(text) if fields.contains_key("severity") => all.push(text.to_owned()),
                _ => stack.extend(fields.values()),
            },
            serde_json::Value::Array(list) => stack.extend(list),
            _ => {}
        }
    }
    all.truncate(3);
    if all.is_empty() { "Errors were found.".to_owned() } else { all.join(", ") }
}
