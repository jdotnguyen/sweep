//! macOS: not shipped in v1. Scanning works through the portable layer;
//! the rest is wired so contributors can fill it in.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{portable, Drive, Platform, RawEntry};

pub struct MacOs;

impl Platform for MacOs {
    fn drives(&self) -> Vec<Drive> {
        vec![Drive { root: "/".into(), label: "Macintosh HD".into(), total_bytes: 0, free_bytes: 0 }]
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<RawEntry>> {
        portable::read_dir(path)
    }

    fn trash(&self, paths: &[PathBuf]) -> Vec<io::Result<()>> {
        paths.iter().map(|p| trash::delete(p).map_err(|e| io::Error::other(e.to_string()))).collect()
    }

    fn reveal(&self, path: &Path) -> io::Result<()> {
        Command::new("open").arg("-R").arg(path).spawn().map(|_| ())
    }

    fn open_uri(&self, uri: &str) -> io::Result<()> {
        Command::new("open").arg(uri).spawn().map(|_| ())
    }

    fn os(&self) -> &'static str {
        "macos"
    }
}
