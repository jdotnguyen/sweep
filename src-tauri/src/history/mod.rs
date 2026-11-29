//! The local record of past cleanups (spec: cleanup-history).
//!
//! One JSON object per line in `%APPDATA%\Sweep\history\YYYY-MM.jsonl`:
//! simple, readable, and easy for a user to inspect or delete. Never sent
//! anywhere.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::exec::Outcome;

/// Where history lives for this user.
pub fn default_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("Sweep").join("history")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub outcome: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub finished: u64,
    pub freed: u64,
    pub items: usize,
    pub removed: usize,
    pub skipped: usize,
    pub stopped: bool,
    pub destination: String,
}

pub struct History {
    dir: PathBuf,
}

impl History {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Records a finished (or stopped) cleanup. Returns the entry id.
    pub fn append(&self, outcome: &Outcome) -> io::Result<String> {
        fs::create_dir_all(&self.dir)?;
        let id = format!("{}-{:04x}", outcome.finished, rand_u16());
        let entry = Entry { id: id.clone(), outcome: serde_json::to_value(outcome).map_err(io::Error::other)? };
        let line = serde_json::to_string(&entry).map_err(io::Error::other)?;
        let file = self.dir.join(format!("{}.jsonl", month(outcome.finished)));
        let mut f = OpenOptions::new().create(true).append(true).open(file)?;
        writeln!(f, "{line}")?;
        Ok(id)
    }

    fn entries(&self) -> Vec<Entry> {
        let Ok(dir) = fs::read_dir(&self.dir) else { return Vec::new() };
        let mut out = Vec::new();
        for file in dir.flatten() {
            if file.path().extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let Ok(f) = fs::File::open(file.path()) else { continue };
            for line in io::BufReader::new(f).lines().map_while(Result::ok) {
                // A damaged line is skipped, not fatal.
                if let Ok(entry) = serde_json::from_str::<Entry>(&line) {
                    out.push(entry);
                }
            }
        }
        out.sort_by(|a, b| finished(b).cmp(&finished(a)).then(b.id.cmp(&a.id)));
        out
    }

    /// All cleanups, newest first.
    pub fn list(&self) -> Vec<Summary> {
        self.entries().iter().map(summary).collect()
    }

    pub fn get(&self, id: &str) -> Option<Entry> {
        self.entries().into_iter().find(|e| e.id == id)
    }

    /// Deletes all history files.
    pub fn clear(&self) -> io::Result<()> {
        let Ok(dir) = fs::read_dir(&self.dir) else { return Ok(()) };
        for file in dir.flatten() {
            if file.path().extension().is_some_and(|e| e == "jsonl") {
                fs::remove_file(file.path())?;
            }
        }
        Ok(())
    }
}

fn finished(e: &Entry) -> u64 {
    e.outcome.get("finished").and_then(|v| v.as_u64()).unwrap_or(0)
}

fn summary(e: &Entry) -> Summary {
    let o = &e.outcome;
    let num = |k: &str| o.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
    Summary {
        id: e.id.clone(),
        finished: num("finished"),
        freed: num("freed"),
        items: o.get("items").and_then(|v| v.as_array()).map_or(0, |a| a.len()),
        removed: num("removed") as usize,
        skipped: num("skipped") as usize + num("partial") as usize,
        stopped: o.get("stopped").and_then(|v| v.as_bool()).unwrap_or(false),
        destination: o.get("destination").and_then(|v| v.as_str()).unwrap_or("recycleBin").to_string(),
    }
}

/// "YYYY-MM" for a Unix timestamp (UTC).
pub fn month(ts: u64) -> String {
    // Days since epoch -> civil date (Howard Hinnant's algorithm).
    let days = (ts / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}")
}

fn rand_u16() -> u16 {
    let mut b = [0u8; 2];
    let _ = getrandom::fill(&mut b);
    u16::from_le_bytes(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::{ItemResult, Status};
    use crate::plan::Destination;

    fn outcome(finished: u64, freed: u64) -> Outcome {
        Outcome {
            started: finished - 5,
            finished,
            destination: Destination::RecycleBin,
            freed,
            removed: 1,
            partial: 0,
            skipped: 0,
            not_started: 0,
            stopped: false,
            items: vec![ItemResult {
                path: r"C:\Users\alex\AppData\Local\Temp".into(),
                name: "Temp".into(),
                tier: "SAFE".into(),
                size: freed,
                freed,
                status: Status::Removed,
                skips: vec![],
                skipped_count: 0,
                restore: Some("Not needed.".into()),
                destination: Destination::RecycleBin,
            }],
            dropped: vec![],
        }
    }

    #[test]
    fn month_names() {
        assert_eq!(month(0), "1970-01");
        assert_eq!(month(1_795_900_000), "2026-11");
        assert_eq!(month(951_782_400), "2000-02"); // 2000-02-29
    }

    #[test]
    fn append_list_get_clear() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::new(dir.path().join("history"));
        assert!(h.list().is_empty());
        let a = h.append(&outcome(1_700_000_000, 100)).unwrap();
        let b = h.append(&outcome(1_795_900_000, 300)).unwrap();
        let c = h.append(&outcome(1_795_900_100, 200)).unwrap();
        let list = h.list();
        assert_eq!(list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec![c.as_str(), b.as_str(), a.as_str()]);
        assert_eq!(list[1].freed, 300);
        assert_eq!(list[1].items, 1);
        // Stored per month.
        assert_eq!(fs::read_dir(h.dir()).unwrap().count(), 2);
        let entry = h.get(&b).unwrap();
        assert_eq!(entry.outcome["items"][0]["path"], r"C:\Users\alex\AppData\Local\Temp");
        h.clear().unwrap();
        assert!(h.list().is_empty());
    }

    #[test]
    fn damaged_lines_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::new(dir.path());
        h.append(&outcome(1_795_900_000, 1)).unwrap();
        let file = dir.path().join("2026-11.jsonl");
        let mut f = OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{{not json").unwrap();
        assert_eq!(h.list().len(), 1);
    }
}
