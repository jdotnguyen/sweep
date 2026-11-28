//! The rules database: loading, validating and matching rule packs (spec: path-classification).
//!
//! Packs live in `rules/` at the repository root. `build.rs` validates them
//! and embeds them, so the app works offline and an invalid rule never ships.

mod model;

use std::collections::HashMap;
use std::path::Path;

use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};

pub use model::{parse_pack, validate, Match, Rule, Tier, ANCHORS, CATEGORIES, NATIVE_TOOLS};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/packs.rs"));
}

/// The rule packs compiled into this build, as (pack path, YAML text).
pub fn embedded_packs() -> &'static [(&'static str, &'static str)] {
    embedded::PACKS
}

/// Where anchors such as `%LOCALAPPDATA%` point. Injectable for tests.
pub trait Env {
    /// The absolute folder an anchor stands for, if it exists on this system.
    fn anchor(&self, anchor: &str) -> Option<String>;
}

/// The real environment of the running user.
pub struct SystemEnv;

impl Env for SystemEnv {
    fn anchor(&self, anchor: &str) -> Option<String> {
        let var = match anchor {
            "%SYSTEMDRIVE%" => "SystemDrive",
            "%WINDIR%" => "WINDIR",
            "%PROGRAMFILES%" => "ProgramFiles",
            "%PROGRAMFILES(X86)%" => "ProgramFiles(x86)",
            "%PROGRAMDATA%" => "ProgramData",
            "%USERPROFILE%" => "USERPROFILE",
            "%APPDATA%" => "APPDATA",
            "%LOCALAPPDATA%" => "LOCALAPPDATA",
            "%TEMP%" => "TEMP",
            "~" => if cfg!(windows) { "USERPROFILE" } else { "HOME" },
            _ => return None,
        };
        let value = std::env::var(var).ok()?;
        // "C:" alone means the drive root.
        let value = if value.len() == 2 && value.ends_with(':') { format!("{value}\\") } else { value };
        // Resolve 8.3 short names (C:\Users\JOHNSM~1) to the names a scan sees.
        let resolved = std::fs::canonicalize(&value)
            .map(|p| {
                let s = p.to_string_lossy().into_owned();
                s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s)
            })
            .unwrap_or(value);
        Some(resolved)
    }
}

/// Normalizes a path for matching: `/` separators, no trailing slash, and
/// lowercase on Windows where paths are case-insensitive.
pub fn normalize(path: &str) -> String {
    let mut s = path.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') && !s.ends_with(":/") {
        s.pop();
    }
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// Expands a rule pattern's anchor, escaping glob characters in the anchor's
/// value. `None` when the anchor does not exist on this system.
pub fn expand(pattern: &str, env: &dyn Env) -> Option<String> {
    let (anchor, rest) = match pattern.find('/') {
        Some(i) => (&pattern[..i], &pattern[i..]),
        None => (pattern, ""),
    };
    let base = normalize(&env.anchor(anchor)?);
    let base = base.trim_end_matches('/');
    let rest = if cfg!(windows) { rest.to_lowercase() } else { rest.to_owned() };
    Some(format!("{}{rest}", globset::escape(base)))
}

/// How specific a match is: its number of literal path segments.
fn specificity(expanded: &str) -> u16 {
    expanded.split('/').filter(|s| !s.is_empty() && !s.contains(['*', '?', '[', '{'])).count() as u16
}

/// Rules for this OS, compiled for fast matching.
pub struct RuleSet {
    pub rules: Vec<Rule>,
    globs: GlobSet,
    /// Glob index -> (rule index, specificity).
    glob_rules: Vec<(usize, u16)>,
    /// Lowercased `dir_name` -> rule indices.
    by_name: HashMap<String, Vec<usize>>,
    /// Lowercased marker file names, in bit order (see [`RuleSet::markers`]).
    markers: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub rule: usize,
    pub specificity: u16,
}

impl RuleSet {
    /// Loads the embedded packs for `os`.
    pub fn load(os: &str, env: &dyn Env) -> Result<Self, String> {
        let mut rules = Vec::new();
        for (name, text) in embedded_packs() {
            let pack = parse_pack(text).map_err(|e| format!("{name}: {e}"))?;
            rules.extend(pack);
        }
        Self::from_rules(rules, os, env)
    }

    pub fn from_rules(all: Vec<Rule>, os: &str, env: &dyn Env) -> Result<Self, String> {
        let rules: Vec<Rule> = all.into_iter().filter(|r| r.os.iter().any(|o| o == os)).collect();
        let mut builder = GlobSetBuilder::new();
        let mut glob_rules = Vec::new();
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut markers: Vec<String> = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            for pattern in &rule.matcher.paths {
                let Some(expanded) = expand(pattern, env) else { continue };
                let glob = glob(&expanded).map_err(|e| format!("rule '{}': {e}", rule.id))?;
                builder.add(glob);
                glob_rules.push((index, specificity(&expanded)));
            }
            if let Some(name) = &rule.matcher.dir_name {
                by_name.entry(name.to_lowercase()).or_default().push(index);
                for marker in &rule.matcher.requires_sibling {
                    let marker = marker.to_lowercase();
                    if !markers.contains(&marker) {
                        markers.push(marker);
                    }
                }
            }
        }
        if markers.len() > 32 {
            return Err("more than 32 distinct requires_sibling markers".into());
        }
        let globs = builder.build().map_err(|e| e.to_string())?;
        Ok(Self { rules, globs, glob_rules, by_name, markers })
    }

    /// Marker file names the scanner should look out for, in bit order.
    pub fn markers(&self) -> &[String] {
        &self.markers
    }

    /// Location rules matching a normalized path.
    pub fn path_hits(&self, normalized: &str, out: &mut Vec<Hit>) {
        for i in self.globs.matches(normalized) {
            let (rule, specificity) = self.glob_rules[i];
            out.push(Hit { rule, specificity });
        }
    }

    /// Name rules whose marker is present beside the item. `parent_markers`
    /// is the bitmask the scanner recorded for the item's folder.
    pub fn name_hits(&self, name: &str, parent_markers: u32, depth: u16, out: &mut Vec<Hit>) {
        let Some(candidates) = self.by_name.get(&name.to_lowercase()) else { return };
        for &rule in candidates {
            let wanted = &self.rules[rule].matcher.requires_sibling;
            let present = wanted.iter().any(|m| {
                let m = m.to_lowercase();
                self.markers.iter().position(|x| *x == m).is_some_and(|bit| parent_markers & (1 << bit) != 0)
            });
            if present {
                out.push(Hit { rule, specificity: depth });
            }
        }
    }

    /// The winner among hits: most specific, then most cautious tier.
    pub fn best(&self, hits: &[Hit]) -> Option<usize> {
        hits.iter()
            .max_by_key(|h| (h.specificity, self.rules[h.rule].tier.caution_rank()))
            .map(|h| h.rule)
    }

    pub fn get(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.id == id)
    }
}

fn glob(pattern: &str) -> Result<Glob, globset::Error> {
    // `*` stays inside one segment; `**` crosses segments.
    GlobBuilder::new(pattern).literal_separator(true).build()
}

/// Normalized form of a real path.
pub fn normalize_path(path: &Path) -> String {
    normalize(&path.to_string_lossy())
}

#[cfg(test)]
pub(crate) mod tests;
