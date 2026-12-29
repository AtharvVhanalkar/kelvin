// Port of KiCad 10.0.8 libs/kiplatform/os/common/io.cpp (MakeSiblingTempPath, OpenUniqueSiblingTempFile, ResolveSymlinkTarget, FlushDirectory, AtomicRename, CommitTempFile, AtomicWriteFile), libs/kiplatform/os/unix/io.cpp (DuplicatePermissions, FlushToDisk) and libs/kiplatform/os/apple/io.mm (FlushToDisk).

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const TEMP_MARK: &str = ".kicad-save-";

fn sibling_temp_path(target: &Path) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = target.as_os_str().to_os_string();
    name.push(format!("{TEMP_MARK}{}-{counter}", std::process::id()));
    PathBuf::from(name)
}

fn open_unique_sibling_temp(target: &Path, _target_is_file: bool) -> io::Result<(File, PathBuf)> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if _target_is_file { 0o600 } else { 0o666 });
    }
    for _ in 0..32 {
        let candidate = sibling_temp_path(target);
        match options.open(&candidate) {
            Ok(file) => return Ok((file, candidate)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "Exhausted temp-file retry budget"))
}

fn resolve_symlink_target(path: &Path) -> PathBuf {
    if fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
        && let Ok(resolved) = fs::canonicalize(path)
    {
        return resolved;
    }
    path.to_path_buf()
}

fn flush_to_disk(file: &File) -> io::Result<()> {
    let flushed = file.sync_all();
    // Forced by macOS: F_FULLFSYNC, which sync_all uses, is refused by remote volumes and some FUSE mounts.
    #[cfg(target_os = "macos")]
    if flushed.is_err() {
        return fsync(file);
    }
    flushed
}

#[cfg(unix)]
fn fsync(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    if unsafe { libc::fsync(file.as_raw_fd()) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(unix)]
fn flush_directory(directory: &Path) -> io::Result<()> {
    // Forced by NFS and some FUSE mounts: they refuse to open or to fsync a directory.
    let tolerated = |error: &io::Error| matches!(error.raw_os_error(), Some(libc::EINVAL | libc::ENOTSUP));
    File::open(directory).and_then(|handle| fsync(&handle)).or_else(|error| if tolerated(&error) { Ok(()) } else { Err(error) })
}

#[cfg(not(unix))]
fn flush_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

pub fn flush_directories<'a>(directories: impl IntoIterator<Item = &'a Path>) -> io::Result<()> {
    let mut seen = BTreeSet::new();
    for directory in directories {
        let directory = if directory.as_os_str().is_empty() { Path::new(".") } else { directory };
        if seen.insert(directory) {
            flush_directory(directory)?;
        }
    }
    Ok(())
}

pub fn flush_parent_directories<'a>(paths: impl IntoIterator<Item = &'a Path>) -> io::Result<()> {
    let directories: Vec<PathBuf> = paths
        .into_iter()
        .map(|path| {
            let resolved = resolve_symlink_target(path);
            resolved.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf()
        })
        .collect();
    flush_directories(directories.iter().map(PathBuf::as_path))
}

fn commit_temp(temp: &Path, target: &Path, _metadata: Option<&fs::Metadata>, _fresh: bool, flush_dir: bool) -> io::Result<()> {
    // Forced by cloud drives and FAT volumes: they refuse a change of permissions.
    #[cfg(unix)]
    {
        let fresh_meta;
        let existing = if _fresh {
            fresh_meta = fs::metadata(target).ok();
            fresh_meta.as_ref().filter(|meta| meta.is_file())
        } else {
            _metadata.filter(|meta| meta.is_file())
        };
        if let Some(existing) = existing {
            let _ = fs::set_permissions(temp, existing.permissions());
        }
    }
    fs::rename(temp, target)?;
    if flush_dir {
        let directory = target.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
        flush_directory(directory)?;
    }
    Ok(())
}

pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    write_with(path, |file| file.write_all(contents))
}

pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    write_with(path, |file| crate::richio::write_text_mode(file, text.as_bytes()))
}

pub fn write_output(path: &Path, contents: &[u8]) -> io::Result<()> {
    write_with_output(path, |file| file.write_all(contents))
}

pub fn write_text_output(path: &Path, text: &str) -> io::Result<()> {
    write_with_output(path, |file| crate::richio::write_text_mode(file, text.as_bytes()))
}

pub(crate) fn write_with(path: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    crate::frame_guard::touch("file write", || path.display().to_string());
    write_to(&resolve_symlink_target(path), fill)
}

pub(crate) fn write_with_output(path: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    crate::frame_guard::touch("file write", || path.display().to_string());
    write_output_to(&resolve_symlink_target(path), fill)
}

pub fn replace_entry(path: &Path, contents: &[u8]) -> io::Result<()> {
    crate::frame_guard::touch("file write", || path.display().to_string());
    write_to(path, |file| file.write_all(contents))
}

fn write_to(target: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let (staged, _) = stage(target, fill, true, true)?;
    staged.commit()
}

fn write_output_to(target: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let metadata = fs::metadata(target).ok();
    refuse_read_only(target, metadata.as_ref())?;
    let (mut file, temp) = open_unique_sibling_temp(target, metadata.as_ref().is_some_and(fs::Metadata::is_file))?;
    let mut staged = Staged { temp: Some(temp), target: target.to_owned(), flush_dir: false };
    let result = fill(&mut file);
    drop(file);
    result?;
    staged.commit_with(metadata.as_ref(), false, false)
}

pub(crate) struct Staged {
    temp: Option<PathBuf>,
    target: PathBuf,
    flush_dir: bool,
}

impl Staged {
    pub(crate) fn commit(mut self) -> io::Result<()> {
        self.commit_with(None, true, self.flush_dir)
    }

    fn commit_with(&mut self, metadata: Option<&fs::Metadata>, fresh: bool, flush_dir: bool) -> io::Result<()> {
        let result = commit_temp(self.temp.as_ref().unwrap(), &self.target, metadata, fresh, flush_dir);
        if result.is_ok() {
            self.temp = None;
        }
        result
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if let Some(temp) = &self.temp {
            let _ = fs::remove_file(temp);
        }
    }
}

pub(crate) fn stage_bytes(path: &Path, bytes: &[u8]) -> io::Result<Staged> {
    stage(&resolve_symlink_target(path), |file| file.write_all(bytes), true, true).map(|(staged, _)| staged)
}

fn stage(target: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>, flush: bool, flush_dir: bool) -> io::Result<(Staged, Option<fs::Metadata>)> {
    let metadata = fs::metadata(target).ok();
    refuse_read_only(target, metadata.as_ref())?;
    let (mut file, temp) = open_unique_sibling_temp(target, metadata.as_ref().is_some_and(fs::Metadata::is_file))?;
    let staged = Staged { temp: Some(temp), target: target.to_owned(), flush_dir };
    let result = fill(&mut file).and_then(|()| if flush { flush_to_disk(&file) } else { Ok(()) });
    drop(file);
    result.map(|()| (staged, metadata))
}

pub fn copy(source: &Path, target: &Path) -> io::Result<()> {
    crate::frame_guard::touch("file read", || source.display().to_string());
    write(target, &fs::read(source)?)
}

#[cfg_attr(not(unix), allow(unused_variables))]
fn refuse_read_only(path: &Path, metadata: Option<&fs::Metadata>) -> io::Result<()> {
    if !metadata.is_some_and(fs::Metadata::is_file) {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        if unsafe { libc::access(name.as_ptr(), libc::W_OK) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(unix))]
    if metadata.is_some_and(|meta| meta.permissions().readonly()) { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;


    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[cfg(unix)]
    #[test]
    fn a_write_through_a_symlink_reaches_the_referent_keeps_its_mode_and_leaves_no_temp_file() {
        use std::os::unix::fs::PermissionsExt;
        let directory = crate::test_ref::scratch("link");
        let shared = directory.join("shared.kicad_pcb");
        fs::write(&shared, "old").unwrap();
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o640)).unwrap();
        let link = directory.join("board.kicad_pcb");
        std::os::unix::fs::symlink(&shared, &link).unwrap();
        fs::write(directory.join("board.kicad_pcb.tmp"), "the user's own file").unwrap();
        write(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link stays a link");
        assert_eq!(fs::read_to_string(&shared).unwrap(), "new");
        assert_eq!(fs::metadata(&shared).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(fs::read_to_string(directory.join("board.kicad_pcb.tmp")).unwrap(), "the user's own file");
        assert_eq!(names(&directory), ["board.kicad_pcb", "board.kicad_pcb.tmp", "shared.kicad_pcb"]);
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_write_that_fails_leaves_the_old_file_and_no_temp_file() {
        let directory = crate::test_ref::scratch("fail");
        let target = directory.join("is-a-directory");
        fs::create_dir_all(target.join("child")).unwrap();
        assert!(write(&target, b"new").is_err());
        assert_eq!(names(&directory), ["is-a-directory"]);
        let _ = fs::remove_dir_all(&directory);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_refused_with_the_error_of_the_system_also_behind_a_link() {
        use std::os::unix::fs::PermissionsExt;
        let directory = crate::test_ref::scratch("readonly");
        let (file, link) = (directory.join("a.kicad_sch"), directory.join("link.kicad_sch"));
        fs::write(&file, "x").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        write(&file, b"y").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
        for target in [&file, &link] {
            assert_eq!(write(target, b"z").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        }
        assert_eq!(copy(&directory.join("a.kicad_sch"), &file).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!((fs::read_to_string(&file).unwrap(), names(&directory)), ("y".to_owned(), vec!["a.kicad_sch".to_owned(), "link.kicad_sch".to_owned()]));
        write(&directory.join("absent"), b"new").unwrap();
        let _ = fs::remove_dir_all(&directory);
    }
}
