//! Windows implementation of [`Platform`].

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FileIdBothDirectoryInfo, FileIdBothDirectoryRestartInfo, GetDiskFreeSpaceExW,
    GetDriveTypeW, GetFileInformationByHandleEx, GetLogicalDrives, GetVolumeInformationW,
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_BOTH_DIR_INFO, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::{Drive, EntryKind, Platform, RawEntry};

pub struct Windows;

/// Reparse tags that make an entry a link Sweep must not follow. Other tags
/// (OneDrive placeholders, deduplicated files, ...) are ordinary items.
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;
const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;

/// Seconds between 1601-01-01 (FILETIME epoch) and 1970-01-01.
const FILETIME_UNIX_OFFSET: i64 = 11_644_473_600;

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

fn filetime_to_unix(t: i64) -> u64 {
    let secs = t / 10_000_000 - FILETIME_UNIX_OFFSET;
    secs.max(0) as u64
}

/// A long-path form, so folders deeper than MAX_PATH still open.
fn long_path(path: &Path) -> Vec<u16> {
    let s = path.as_os_str().to_string_lossy();
    if s.starts_with(r"\\?\") {
        wide(&*s)
    } else if let Some(unc) = s.strip_prefix(r"\\") {
        wide(format!(r"\\?\UNC\{unc}"))
    } else {
        wide(format!(r"\\?\{s}"))
    }
}

struct Handle(windows_sys::Win32::Foundation::HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Platform for Windows {
    fn drives(&self) -> Vec<Drive> {
        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            let root_w = wide(&root);
            let kind = unsafe { GetDriveTypeW(root_w.as_ptr()) };
            if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
                continue;
            }
            let (mut free, mut total) = (0u64, 0u64);
            let ok = unsafe {
                GetDiskFreeSpaceExW(root_w.as_ptr(), &mut free, &mut total, std::ptr::null_mut())
            };
            if ok == 0 {
                continue; // e.g. an empty card reader
            }
            let mut label = [0u16; 261];
            let has_label = unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    label.as_mut_ptr(),
                    label.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            } != 0;
            let label = if has_label {
                let end = label.iter().position(|&c| c == 0).unwrap_or(0);
                String::from_utf16_lossy(&label[..end])
            } else {
                String::new()
            };
            drives.push(Drive { root, label, total_bytes: total, free_bytes: free });
        }
        drives
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<RawEntry>> {
        self.read_dir_until(path, &|| false)
    }

    fn read_dir_until(&self, path: &Path, stop: &dyn Fn() -> bool) -> io::Result<Vec<RawEntry>> {
        let name = long_path(path);
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                // Backup semantics opens a directory; open-reparse-point means a
                // junction swapped in after listing is never entered.
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let handle = Handle(handle);

        // 64 KiB, 8-byte aligned: one call returns hundreds of entries.
        let mut buf = vec![0u64; 8192];
        let mut out = Vec::new();
        let mut class = FileIdBothDirectoryRestartInfo;
        loop {
            if stop() {
                break;
            }
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    handle.0,
                    class,
                    buf.as_mut_ptr().cast(),
                    (buf.len() * 8) as u32,
                )
            };
            class = FileIdBothDirectoryInfo;
            if ok == 0 {
                let error = unsafe { GetLastError() };
                if error == ERROR_NO_MORE_FILES {
                    break;
                }
                return Err(io::Error::from_raw_os_error(error as i32));
            }
            let base = buf.as_ptr().cast::<u8>();
            let mut offset = 0usize;
            loop {
                // SAFETY: the API fills the buffer with a chain of aligned records.
                let info = unsafe { &*base.add(offset).cast::<FILE_ID_BOTH_DIR_INFO>() };
                let name_len = info.FileNameLength as usize / 2;
                let name_ptr = std::ptr::addr_of!(info.FileName).cast::<u16>();
                let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(name_ptr, name_len) });
                if name != "." && name != ".." {
                    out.push(entry_from(info, name));
                }
                if info.NextEntryOffset == 0 {
                    break;
                }
                offset += info.NextEntryOffset as usize;
            }
        }
        Ok(out)
    }

    fn trash(&self, paths: &[PathBuf]) -> Vec<io::Result<()>> {
        paths
            .iter()
            .map(|p| trash::delete(p).map_err(|e| io::Error::other(e.to_string())))
            .collect()
    }

    fn reveal(&self, path: &Path) -> io::Result<()> {
        let mut arg = std::ffi::OsString::from("/select,\"");
        arg.push(path.as_os_str());
        arg.push("\"");
        // explorer.exe exits with 1 even on success, so only spawning is checked.
        Command::new("explorer.exe").raw_arg(arg).spawn().map(|_| ())
    }

    fn open_uri(&self, uri: &str) -> io::Result<()> {
        let verb = wide("open");
        let target = wide(uri);
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute returns a value above 32 on success.
        if result as usize > 32 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    fn os(&self) -> &'static str {
        "windows"
    }
}

use std::os::windows::process::CommandExt;

fn entry_from(info: &FILE_ID_BOTH_DIR_INFO, name: String) -> RawEntry {
    let attrs = info.FileAttributes;
    let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
    // For a reparse point, EaSize carries the reparse tag.
    let is_link = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0
        && matches!(info.EaSize, IO_REPARSE_TAG_MOUNT_POINT | IO_REPARSE_TAG_SYMLINK | IO_REPARSE_TAG_APPEXECLINK);
    let kind = if is_link {
        EntryKind::Link
    } else if is_dir {
        EntryKind::Dir
    } else {
        EntryKind::File
    };
    RawEntry {
        name,
        kind,
        allocated: if kind == EntryKind::File { info.AllocationSize.max(0) as u64 } else { 0 },
        modified: filetime_to_unix(info.LastWriteTime),
        file_id: (kind == EntryKind::File).then_some(info.FileId as u64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_conversion() {
        // 2020-01-01T00:00:00Z
        assert_eq!(filetime_to_unix(132_223_104_000_000_000), 1_577_836_800);
        assert_eq!(filetime_to_unix(0), 0);
    }

    #[test]
    fn lists_files_and_dirs() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("a.bin"), vec![7u8; 10_000]).unwrap();
        let mut entries = Windows.read_dir(dir.path()).unwrap();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "a.bin");
        assert_eq!(entries[0].kind, EntryKind::File);
        assert!(entries[0].allocated >= 10_000, "allocated {}", entries[0].allocated);
        assert!(entries[0].file_id.is_some());
        assert_eq!(entries[1].kind, EntryKind::Dir);
    }

    #[test]
    fn listing_stops_between_batches_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..3000 {
            std::fs::write(dir.path().join(format!("file-with-a-longish-name-{i:05}.tmp")), b"").unwrap();
        }
        assert_eq!(Windows.read_dir(dir.path()).unwrap().len(), 3000);
        // Stop at once: nothing listed.
        assert!(Windows.read_dir_until(dir.path(), &|| true).unwrap().is_empty());
        // Stop after the first batch: some, not all.
        let calls = std::cell::Cell::new(0);
        let partial = Windows
            .read_dir_until(dir.path(), &|| {
                calls.set(calls.get() + 1);
                calls.get() > 1
            })
            .unwrap();
        assert!(!partial.is_empty() && partial.len() < 3000, "{}", partial.len());
    }

    #[test]
    fn drives_include_system_drive() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let drives = Windows.drives();
        let found = drives.iter().find(|d| d.root.starts_with(&system)).expect("system drive listed");
        assert!(found.total_bytes > 0);
        assert!(found.free_bytes <= found.total_bytes);
    }
}
