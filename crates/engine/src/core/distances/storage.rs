use super::super::{Design, DiskStamps, SaveError};
use super::{Distance, check_path, path};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    before: Option<String>,
    after: String,
    previous: Vec<Distance>,
    next: Vec<Distance>,
}

fn previous(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn decode(board: &Path, bytes: &[u8]) -> io::Result<Vec<Distance>> {
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Ok(serde_json::from_slice(bytes)?);
    }
    let pending: Pending = serde_json::from_slice(bytes)?;
    let current = previous(board)?.as_deref().map(hash);
    if current.as_ref() == Some(&pending.after) {
        Ok(pending.next)
    } else if current == pending.before {
        Ok(pending.previous)
    } else {
        Err(io::Error::other(
            "The board changed during an interrupted save. Restore the matching board or repair the distance file.",
        ))
    }
}

pub(in crate::core) fn load(
    board: &Path,
    file: &Path,
    draft: Option<&Vec<u8>>,
) -> io::Result<Vec<Distance>> {
    check_path(file)?;
    if let Some(bytes) = draft {
        return Ok(serde_json::from_slice(bytes)?);
    }
    previous(file)?.map_or(Ok(Vec::new()), |bytes| decode(board, &bytes))
}

impl Design {
    pub(crate) fn distance_file(&self) -> Option<(PathBuf, String)> {
        let file = path(self)?;
        if self.distances.is_empty() && !file.exists() {
            return None;
        }
        Some((
            file,
            serde_json::to_string_pretty(&self.distances).expect("serializable distances"),
        ))
    }
}

pub(in crate::core) fn save(
    board: &Path,
    text: &str,
    file: &Path,
    locks: &str,
    stamps: &DiskStamps,
) -> Result<(), SaveError> {
    let board_error = |error| SaveError {
        path: board.to_owned(),
        error,
    };
    let side_error = |error| SaveError {
        path: file.to_owned(),
        error,
    };
    check_path(file).map_err(side_error)?;
    fs::create_dir_all(file.parent().unwrap()).map_err(side_error)?;
    let staged = atomic_file::stage_text(board, text).map_err(board_error)?;
    let original = previous(file).map_err(side_error)?;
    let before = previous(board).map_err(board_error)?.as_deref().map(hash);
    let after = hash(crate::richio::text_mode(text).as_bytes());
    let pending = Pending {
        before,
        after,
        previous: original
            .as_deref()
            .map_or(Ok(Vec::new()), |b| decode(board, b))
            .map_err(side_error)?,
        next: serde_json::from_str(locks).map_err(|e| side_error(e.into()))?,
    };
    if !stamps
        .changed(&[board.to_owned(), file.to_owned()])
        .is_empty()
    {
        return Err(side_error(io::Error::other(
            "The board or its distances changed on disk. Reopen before saving.",
        )));
    }
    if pending.before.as_ref() == Some(&pending.after) {
        atomic_file::write_text(file, locks).map_err(side_error)?;
    } else {
        atomic_file::write(
            file,
            &serde_json::to_vec(&pending).expect("serializable distances"),
        )
        .map_err(side_error)?;
        let result = staged.commit();
        let finish = if result.is_ok()
            || previous(board).map_err(board_error)?.as_deref().map(hash) == Some(pending.after)
        {
            atomic_file::write_text(file, locks)
        } else if let Some(bytes) = original {
            atomic_file::write(file, &bytes)
        } else {
            fs::remove_file(file)
        };
        stamps.note([board, file]);
        finish.map_err(side_error)?;
        result.map_err(board_error)?;
    }
    stamps.note([board, file]);
    Ok(())
}
