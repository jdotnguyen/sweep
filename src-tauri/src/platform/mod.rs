//! Everything that differs between operating systems, behind one trait.
//!
//! Windows is implemented first (`windows.rs`). macOS and Linux have stubs
//! that compile and fall back to portable `std` behavior where they can.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[cfg(windows)]
mod windows;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
mod portable;

/// A mounted drive or volume the user can scan.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    /// Root path, e.g. `C:\`.
    pub root: String,
    /// Volume label, possibly empty.
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// What kind of directory entry this is. Links are never followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    /// Symbolic link, junction, mount point or any other reparse point.
    Link,
}

/// One entry of a directory listing, as the platform reports it.
#[derive(Debug, Clone)]
pub struct RawEntry {
    pub name: String,
    pub kind: EntryKind,
    /// Space the entry occupies on disk (allocated, not logical, size).
    pub allocated: u64,
    /// Last modification time in Unix seconds, 0 when unknown.
    pub modified: u64,
    /// A volume-unique file identity, used to count hard links once.
    pub file_id: Option<u64>,
}

/// The operating system services Sweep relies on.
pub trait Platform: Send + Sync {
    /// Mounted drives with their sizes.
    fn drives(&self) -> Vec<Drive>;

    /// Lists one directory without following links.
    fn read_dir(&self, path: &Path) -> io::Result<Vec<RawEntry>>;

    /// Like `read_dir`, but gives up between batches once `stop` returns
    /// true, returning what it has, so a cancel never waits for a huge folder.
    fn read_dir_until(&self, path: &Path, stop: &dyn Fn() -> bool) -> io::Result<Vec<RawEntry>> {
        let _ = stop;
        self.read_dir(path)
    }

    /// Moves items to the Recycle Bin / Trash. One result per path, in order.
    fn trash(&self, paths: &[PathBuf]) -> Vec<io::Result<()>>;

    /// Opens the system file manager with the item highlighted.
    fn reveal(&self, path: &Path) -> io::Result<()>;

    /// Opens a URI (https:, ms-settings:, ...) with the system handler.
    fn open_uri(&self, uri: &str) -> io::Result<()>;

    /// The OS name rule packs are tagged with: "windows", "macos" or "linux".
    fn os(&self) -> &'static str;
}

/// The platform Sweep is running on.
pub fn current() -> &'static dyn Platform {
    #[cfg(windows)]
    {
        &windows::Windows
    }
    #[cfg(target_os = "macos")]
    {
        &macos::MacOs
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        &linux::Linux
    }
}

pub use portable::remove_permanently;
#[cfg(windows)]
pub use windows::wide;
