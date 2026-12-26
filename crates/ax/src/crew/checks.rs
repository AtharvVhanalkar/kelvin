use std::path::Path;

use kelvin_engine::core::DocId;

use super::Point;
use crate::access::Job;
use crate::cli::execute;

pub fn run(project: &Path, named: &[String], design: Option<Job>, scratch: &Path) -> Vec<Point> {
    let mut checks = named.to_vec();
    if let Some(access) = design {
        for (check, document) in [("erc", DocId::Screen(0)), ("drc", DocId::Board)] {
            let required = document == DocId::Board || access == Job::Schematic || project.with_extension("kicad_sch").is_file();
            if required && access.allows_document(document) && !named.iter().any(|name| name.eq_ignore_ascii_case(check)) {
                checks.push(check.to_owned());
            }
        }
    }
    let mut points = Vec::new();
    for want in checks {
        let mut result = found(project, &want, scratch);
        if design.is_some() && result.as_ref().is_some_and(|result| result.0) && !populated(project, &want) {
            result = Some((false, "The design is missing or empty".to_owned()));
        }
        points.push(Point { want, found: result, claim: None });
    }
    if design.is_some() && !project.is_file() {
        points.push(Point { want: "Design".to_owned(), found: Some((false, "The design is missing or empty".to_owned())), claim: None });
    }
    points
}

fn populated(project: &Path, check: &str) -> bool {
    let board = check.eq_ignore_ascii_case("drc");
    let extension = if board { "kicad_pcb" } else { "kicad_sch" };
    let Ok(source) = std::fs::read_to_string(project.with_extension(extension)) else { return false };
    let Ok(root) = kelvin_engine::sexpr::parse(&source) else { return false };
    root.children().any(|item| if board {
        matches!(item.name(), "footprint" | "segment" | "arc" | "via" | "zone")
    } else {
        matches!(item.name(), "symbol" | "sheet")
    })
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
