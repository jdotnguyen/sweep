//! Carrying out a confirmed plan: Recycle Bin, permanent delete, native tools
//! (spec: cleanup-execution).
//!
//! Only `plan::Pending::authorize` produces the items this module accepts,
//! and `plan::revalidate` has re-checked them just before. Execution never
//! follows links: a link is removed as a link, its target untouched.

pub mod bin;
pub mod native;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::plan::{Destination, Dropped, PlanItem};
use crate::platform::{self, EntryKind, Platform};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Status {
    /// Everything was removed.
    Removed,
    /// Some contents were removed, some were skipped.
    Partial,
    /// Nothing could be removed.
    Skipped,
    /// The user stopped the cleanup before this item.
    NotStarted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skip {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemResult {
    pub path: String,
    pub name: String,
    pub tier: String,
    pub size: u64,
    pub freed: u64,
    pub status: Status,
    /// Why it (or parts of it) were skipped. Trimmed to the first few.
    pub skips: Vec<Skip>,
    pub skipped_count: u64,
    pub restore: Option<String>,
    pub destination: Destination,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub started: u64,
    pub finished: u64,
    pub destination: Destination,
    pub freed: u64,
    pub removed: usize,
    pub partial: usize,
    pub skipped: usize,
    pub not_started: usize,
    pub stopped: bool,
    pub items: Vec<ItemResult>,
    /// Items re-validation left out before anything ran.
    pub dropped: Vec<Dropped>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecProgress {
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub freed: u64,
}

/// Runs items that need administrator rights. The real one is the elevated
/// helper (task 6.6); without it such items are skipped with a reason.
pub trait Elevation: Send + Sync {
    /// Processes `items` with administrator rights, one result per item.
    fn run(&self, items: &[PlanItem], destination: Destination) -> Result<Vec<ItemResult>, String>;
}

/// Used when no elevation is available.
pub struct NoElevation;

impl Elevation for NoElevation {
    fn run(&self, items: &[PlanItem], destination: Destination) -> Result<Vec<ItemResult>, String> {
        Ok(items.iter().map(|i| skipped(i, destination, "Needs administrator permission")).collect())
    }
}

const MAX_SKIPS: usize = 20;

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Executes items in order. Admin items run together through `elevation`
/// (one permission prompt) after the others.
pub fn run(
    platform: &dyn Platform,
    items: &[PlanItem],
    destination: Destination,
    dropped: Vec<Dropped>,
    elevation: &dyn Elevation,
    stop: &AtomicBool,
    on_progress: &dyn Fn(ExecProgress),
) -> Outcome {
    let started = now();
    let total = items.len();
    let mut results: Vec<Option<ItemResult>> = vec![None; total];
    let mut freed = 0;
    let mut done = 0;

    let (admin, normal): (Vec<usize>, Vec<usize>) = (0..total).partition(|&i| items[i].needs_admin && !is_elevated());

    for &i in &normal {
        on_progress(ExecProgress { done, total, current: items[i].path.clone(), freed });
        // Checked right before each item, so Stop takes effect immediately.
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let result = process(platform, &items[i], destination, stop);
        freed += result.freed;
        done += 1;
        results[i] = Some(result);
    }
    if !admin.is_empty() && !stop.load(Ordering::Relaxed) {
        let batch: Vec<PlanItem> = admin.iter().map(|&i| items[i].clone()).collect();
        on_progress(ExecProgress { done, total, current: "Waiting for administrator permission…".into(), freed });
        let outcome = elevation
            .run(&batch, destination)
            .unwrap_or_else(|e| batch.iter().map(|it| skipped(it, destination, &e)).collect());
        for (&i, result) in admin.iter().zip(outcome) {
            freed += result.freed;
            done += 1;
            results[i] = Some(result);
        }
    }
    on_progress(ExecProgress { done, total, current: String::new(), freed });

    let stopped = stop.load(Ordering::Relaxed);
    let items: Vec<ItemResult> = results
        .into_iter()
        .zip(items)
        .map(|(r, item)| r.unwrap_or_else(|| not_started(item, destination)))
        .collect();
    let count = |s: Status| items.iter().filter(|r| r.status == s).count();
    Outcome {
        started,
        finished: now(),
        destination,
        freed,
        removed: count(Status::Removed),
        partial: count(Status::Partial),
        skipped: count(Status::Skipped),
        not_started: count(Status::NotStarted),
        stopped,
        items,
        dropped,
    }
}

/// Processes one item in this process.
pub fn process(platform: &dyn Platform, item: &PlanItem, destination: Destination, stop: &AtomicBool) -> ItemResult {
    let path = PathBuf::from(&item.path);
    let mut result = ItemResult {
        path: item.path.clone(),
        name: item.name.clone(),
        tier: item.tier.to_string(),
        size: item.size,
        freed: 0,
        status: Status::Removed,
        skips: Vec::new(),
        skipped_count: 0,
        restore: item.restore.clone(),
        destination,
    };
    let targets: Vec<PathBuf> = if item.contents_only {
        match fs::read_dir(&path) {
            Ok(entries) => entries.flatten().map(|e| e.path()).collect(),
            Err(e) => {
                result.status = Status::Skipped;
                result.skips.push(Skip { path: item.path.clone(), reason: reason(&e) });
                result.skipped_count = 1;
                return result;
            }
        }
    } else {
        vec![path]
    };

    let mut any_removed = false;
    for target in targets {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let before = size_of(platform, &target);
        let outcome = remove(platform, &target, destination);
        let after = if target.exists() || fs::symlink_metadata(&target).is_ok() { size_of(platform, &target) } else { 0 };
        result.freed += before.saturating_sub(after);
        match outcome {
            Ok(()) => any_removed = true,
            Err(e) => {
                if after < before {
                    any_removed = true;
                }
                result.skipped_count += 1;
                if result.skips.len() < MAX_SKIPS {
                    result.skips.push(Skip { path: target.to_string_lossy().into_owned(), reason: reason(&e) });
                }
            }
        }
    }
    result.status = match (result.skipped_count, any_removed) {
        (0, _) => Status::Removed,
        (_, true) => Status::Partial,
        (_, false) => Status::Skipped,
    };
    result
}

/// Removes one path. Links are always removed as links (never sent through
/// the Recycle Bin, which could act on the target), and that loses nothing.
fn remove(platform: &dyn Platform, path: &Path, destination: Destination) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return fs::remove_dir(path).or_else(|_| fs::remove_file(path));
    }
    match destination {
        Destination::RecycleBin => platform.trash(&[path.to_path_buf()]).pop().unwrap_or(Ok(())),
        Destination::Permanent => platform::remove_permanently(path),
    }
}

/// Allocated size of a path, never following links.
pub fn size_of(platform: &dyn Platform, path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else { return 0 };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if !meta.is_dir() {
        return meta.len();
    }
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = platform.read_dir(&dir) else { continue };
        for e in entries {
            match e.kind {
                EntryKind::File => total += e.allocated,
                EntryKind::Dir => stack.push(dir.join(&e.name)),
                EntryKind::Link => {}
            }
        }
    }
    total
}

/// A plain-language reason for a failed removal.
pub fn reason(e: &io::Error) -> String {
    let text = e.to_string();
    let lower = text.to_lowercase();
    match e.raw_os_error() {
        Some(32) | Some(33) => return "In use".into(),
        Some(5) => return "Permission denied".into(),
        Some(2) | Some(3) => return "No longer exists".into(),
        _ => {}
    }
    if lower.contains("being used by another process") || lower.contains("0x80070020") || lower.contains("in use") {
        "In use".into()
    } else if lower.contains("access is denied") || lower.contains("0x80070005") || lower.contains("permission denied") {
        "Permission denied".into()
    } else if e.kind() == io::ErrorKind::NotFound {
        "No longer exists".into()
    } else {
        format!("Could not remove: {text}")
    }
}

pub fn skipped(item: &PlanItem, destination: Destination, why: &str) -> ItemResult {
    ItemResult {
        path: item.path.clone(),
        name: item.name.clone(),
        tier: item.tier.to_string(),
        size: item.size,
        freed: 0,
        status: Status::Skipped,
        skips: vec![Skip { path: item.path.clone(), reason: why.to_string() }],
        skipped_count: 1,
        restore: item.restore.clone(),
        destination,
    }
}

fn not_started(item: &PlanItem, destination: Destination) -> ItemResult {
    ItemResult { status: Status::NotStarted, skips: vec![], skipped_count: 0, ..skipped(item, destination, "") }
}

/// True when this process already has administrator rights.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        native::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests;
