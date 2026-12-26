use std::fs;
use std::path::{Path, PathBuf};

const KEPT: [&str; 6] = ["kicad_pro", "kicad_sch", "kicad_pcb", "kicad_sym", "kicad_mod", "kicad_dru"];
const TABLES: [&str; 2] = ["sym-lib-table", "fp-lib-table"];

pub fn make(task: &Path, from: &Path) -> Result<PathBuf, String> {
    let design = task.join("design");
    let project = design.join(from.file_name().ok_or("The project has no file name.")?);
    if !design.is_dir() {
        let part = task.join("design.part");
        let failed = |error: std::io::Error| format!("Cannot copy the project. {error}");
        if part.exists() {
            fs::remove_dir_all(&part).map_err(failed)?;
        }
        take(from.parent().ok_or("The project has no folder.")?, &part).map_err(failed)?;
        fs::rename(&part, &design).map_err(failed)?;
    }
    Ok(project)
}

fn take(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (path, name) = (entry.path(), entry.file_name());
        let words = name.to_string_lossy();
        if entry.file_type()?.is_dir() {
            if !words.starts_with('.') && !words.ends_with("-backups") {
                take(&path, &to.join(&name))?;
            }
        } else if TABLES.contains(&words.as_ref()) || path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| KEPT.contains(&extension)) {
            fs::copy(&path, to.join(&name))?;
        }
    }
    Ok(())
}
