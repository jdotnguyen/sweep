//! Walking a drive or folder into a size-ranked tree (spec: disk-scan).
//!
//! The walk is parallel (rayon), never follows links, counts hard-linked
//! files once, and can be cancelled at any time, keeping what it found.
//! Scanning only reads: it never opens anything for writing.

mod tree;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::Serialize;

use crate::platform::{EntryKind, Platform};

pub use tree::{Node, NodeId, NodeKind, ScanTree, ROOT};

/// Files at least this big get their own node (for Large Files and the
/// treemap); smaller ones are summed into their folder to save memory.
pub const DEFAULT_FILE_THRESHOLD: u64 = 1024 * 1024;

/// Live counters a scan updates and the UI reads.
#[derive(Default)]
pub struct Progress {
    pub bytes: AtomicU64,
    pub items: AtomicU64,
    pub inaccessible: AtomicU64,
    pub current: Mutex<String>,
    pub cancel: AtomicBool,
}

impl Progress {
    pub fn snapshot(&self, started: Instant) -> ProgressSnapshot {
        ProgressSnapshot {
            bytes: self.bytes.load(Ordering::Relaxed),
            items: self.items.load(Ordering::Relaxed),
            inaccessible: self.inaccessible.load(Ordering::Relaxed),
            current: self.current.lock().map(|c| c.clone()).unwrap_or_default(),
            elapsed_ms: started.elapsed().as_millis() as u64,
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressSnapshot {
    pub bytes: u64,
    pub items: u64,
    pub inaccessible: u64,
    pub current: String,
    pub elapsed_ms: u64,
}

/// Hard-link identities seen so far, sharded to keep lock contention low.
struct Seen {
    shards: Vec<Mutex<HashSet<u64>>>,
}

impl Seen {
    fn new() -> Self {
        Self { shards: (0..64).map(|_| Mutex::new(HashSet::new())).collect() }
    }

    /// True the first time an identity is seen.
    fn first(&self, id: u64) -> bool {
        let shard = (id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize;
        self.shards[shard].lock().unwrap().insert(id)
    }
}

/// One folder's results before they are flattened into the arena.
struct DirScan {
    name: String,
    kind: NodeKind,
    modified: u64,
    small_bytes: u64,
    small_files: u64,
    markers: u32,
    files: Vec<(String, u64, u64)>,
    links: Vec<String>,
    dirs: Vec<DirScan>,
}

pub struct ScanOptions {
    pub file_threshold: u64,
    /// Entry names to note per folder (bit i = `markers[i]` is present), for
    /// rules such as "node_modules beside a package.json".
    pub markers: Vec<String>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self { file_threshold: DEFAULT_FILE_THRESHOLD, markers: Vec::new() }
    }
}

fn marker_bits(name: &str, markers: &[String]) -> u32 {
    markers
        .iter()
        .enumerate()
        .filter(|(_, m)| m.eq_ignore_ascii_case(name))
        .fold(0, |bits, (i, _)| bits | (1 << i))
}

/// Scans `root`, calling `on_progress` about every 250 ms from a helper
/// thread. Returns the tree, marked partial if the scan was cancelled.
pub fn scan(
    platform: &dyn Platform,
    root: &Path,
    options: &ScanOptions,
    progress: &Arc<Progress>,
    on_progress: impl Fn(ProgressSnapshot) + Send + 'static,
) -> ScanTree {
    let started = Instant::now();
    let done = Arc::new(AtomicBool::new(false));
    let ticker = {
        let progress = progress.clone();
        let done = done.clone();
        std::thread::spawn(move || {
            // Wakes every 25 ms so a finished scan is never kept waiting,
            // and reports every 250 ms.
            let mut last = Instant::now();
            while !done.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(25));
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    on_progress(progress.snapshot(started));
                }
            }
        })
    };

    let seen = Seen::new();
    let name = root.to_string_lossy().into_owned();
    let top = walk(platform, root, name, options, progress, &seen);
    done.store(true, Ordering::Relaxed);
    let _ = ticker.join();

    let partial = progress.cancelled();
    let mut tree = ScanTree::new(root.to_path_buf(), partial, started.elapsed());
    flatten(&mut tree, top, None);
    tree.inaccessible = progress.inaccessible.load(Ordering::Relaxed);
    tree
}

fn walk(
    platform: &dyn Platform,
    path: &Path,
    name: String,
    options: &ScanOptions,
    progress: &Progress,
    seen: &Seen,
) -> DirScan {
    let mut dir = DirScan {
        name,
        kind: NodeKind::Dir,
        modified: 0,
        small_bytes: 0,
        small_files: 0,
        markers: 0,
        files: Vec::new(),
        links: Vec::new(),
        dirs: Vec::new(),
    };
    if progress.cancelled() {
        return dir;
    }
    if let Ok(mut current) = progress.current.try_lock() {
        current.clear();
        current.push_str(&path.to_string_lossy());
    }

    let entries = match platform.read_dir_until(path, &|| progress.cancelled()) {
        Ok(entries) => entries,
        Err(_) => {
            dir.kind = NodeKind::Inaccessible;
            progress.inaccessible.fetch_add(1, Ordering::Relaxed);
            return dir;
        }
    };

    let mut subdirs = Vec::new();
    let mut bytes = 0;
    for entry in entries {
        if !options.markers.is_empty() {
            dir.markers |= marker_bits(&entry.name, &options.markers);
        }
        match entry.kind {
            EntryKind::Link => dir.links.push(entry.name),
            EntryKind::Dir => subdirs.push(entry.name),
            EntryKind::File => {
                let counted = entry.file_id.is_none_or(|id| seen.first(id));
                let size = if counted { entry.allocated } else { 0 };
                bytes += size;
                dir.modified = dir.modified.max(entry.modified);
                if size >= options.file_threshold {
                    dir.files.push((entry.name, size, entry.modified));
                } else {
                    dir.small_bytes += size;
                    dir.small_files += 1;
                }
            }
        }
    }
    progress.bytes.fetch_add(bytes, Ordering::Relaxed);
    progress
        .items
        .fetch_add((dir.files.len() + dir.small_files as usize + subdirs.len()) as u64, Ordering::Relaxed);

    dir.dirs = subdirs
        .into_par_iter()
        .map(|sub| {
            let child = path.join(&sub);
            walk(platform, &child, sub, options, progress, seen)
        })
        .collect();
    dir
}

/// Moves a folder's results into the arena, returning its node id.
fn flatten(tree: &mut ScanTree, dir: DirScan, parent: Option<NodeId>) -> NodeId {
    let id = tree.push(Node {
        name: dir.name.into_boxed_str(),
        parent,
        kind: dir.kind,
        size: dir.small_bytes,
        files: dir.small_files,
        modified: dir.modified,
        small_bytes: dir.small_bytes,
        small_files: dir.small_files,
        markers: dir.markers,
        children: Vec::new(),
    });
    let mut children = Vec::with_capacity(dir.files.len() + dir.links.len() + dir.dirs.len());
    let (mut size, mut files, mut modified) = (dir.small_bytes, dir.small_files, dir.modified);
    for (name, bytes, mtime) in dir.files {
        children.push(tree.push(Node::leaf(name, id, NodeKind::File, bytes, mtime)));
        size += bytes;
        files += 1;
    }
    for name in dir.links {
        children.push(tree.push(Node::leaf(name, id, NodeKind::Link, 0, 0)));
    }
    for sub in dir.dirs {
        let child = flatten(tree, sub, Some(id));
        let node = &tree.nodes[child as usize];
        size += node.size;
        files += node.files;
        modified = modified.max(node.modified);
        children.push(child);
    }
    // Largest first: every view lists children by size.
    children.sort_by(|a, b| tree.nodes[*b as usize].size.cmp(&tree.nodes[*a as usize].size));
    let node = &mut tree.nodes[id as usize];
    node.size = size;
    node.files = files;
    node.modified = modified;
    node.children = children;
    id
}

/// Convenience for tests and the CLI: scan without progress reporting.
pub fn scan_quiet(platform: &dyn Platform, root: &Path) -> ScanTree {
    scan(platform, root, &ScanOptions::default(), &Arc::new(Progress::default()), |_| {})
}

/// The full path of a node in a tree.
pub fn path_of(tree: &ScanTree, id: NodeId) -> PathBuf {
    tree.path(id)
}

#[cfg(test)]
mod tests;
