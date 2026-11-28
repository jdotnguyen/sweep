//! Behavior that works the same on every OS, built on `std`.

use std::fs;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

use super::{EntryKind, RawEntry};

/// Lists a directory with `std::fs`, reporting links as links. Sizes are
/// logical sizes rounded up to 4 KiB, the common allocation unit.
#[allow(dead_code)] // The fallback on Windows, the main path elsewhere.
pub fn read_dir(path: &Path) -> io::Result<Vec<RawEntry>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(path)? {
        let Ok(entry) = entry else { continue };
        let Ok(meta) = entry.metadata() else { continue };
        let kind = if meta.file_type().is_symlink() || is_reparse(&meta) {
            EntryKind::Link
        } else if meta.is_dir() {
            EntryKind::Dir
        } else {
            EntryKind::File
        };
        let allocated = if kind == EntryKind::File { round_up(meta.len(), 4096) } else { 0 };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        out.push(RawEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            kind,
            allocated,
            modified,
            file_id: file_id(&meta),
        });
    }
    Ok(out)
}

pub fn round_up(value: u64, unit: u64) -> u64 {
    if unit == 0 { value } else { value.div_ceil(unit) * unit }
}

#[cfg(windows)]
fn is_reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse(_meta: &fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn file_id(meta: &fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    // Only files with more than one link can be double counted.
    (meta.nlink() > 1).then(|| meta.ino() ^ meta.dev().rotate_left(32))
}

#[cfg(not(unix))]
fn file_id(_meta: &fs::Metadata) -> Option<u64> {
    None
}

/// Deletes a file, link or folder for good. Links (symlinks, junctions) are
/// removed as links: their targets are never entered or touched.
pub fn remove_permanently(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || is_reparse(&meta) {
        // A directory link is removed with remove_dir, a file link with remove_file.
        return fs::remove_dir(path).or_else(|_| fs::remove_file(path));
    }
    if !meta.is_dir() {
        return remove_file(path);
    }
    let mut first_error = None;
    for entry in fs::read_dir(path)? {
        let result = entry.and_then(|e| remove_permanently(&e.path()));
        if let Err(error) = result {
            first_error.get_or_insert(error);
        }
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    fs::remove_dir(path)
}

fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            // A read-only file: clear the flag and try once more.
            let mut perms = fs::metadata(path)?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            fs::set_permissions(path, perms)?;
            fs::remove_file(path)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_to_allocation_unit() {
        assert_eq!(round_up(0, 4096), 0);
        assert_eq!(round_up(1, 4096), 4096);
        assert_eq!(round_up(4096, 4096), 4096);
        assert_eq!(round_up(4097, 4096), 8192);
    }

    #[test]
    fn permanent_delete_removes_tree() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("victim");
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("a/b/f.txt"), b"x").unwrap();
        fs::write(root.join("top.txt"), b"y").unwrap();
        remove_permanently(&root).unwrap();
        assert!(!root.exists());
    }
}
