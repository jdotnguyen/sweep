//! The rule-pack format. Shared with `build.rs`, which validates every pack
//! at compile time, so this file must only depend on `serde`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Tier {
    /// Regenerates automatically with no user impact.
    #[serde(rename = "SAFE")]
    Safe,
    /// Regenerates, at a cost (re-download, rebuild, slower first run).
    #[serde(rename = "SAFE*")]
    SafeStar,
    /// User data or hard to recreate.
    #[serde(rename = "CAUTION")]
    Caution,
    /// Removing it can break the OS or installed apps.
    #[serde(rename = "DANGER")]
    Danger,
}

impl Tier {
    /// Ordered from least to most cautious, so `max` picks the safer choice.
    pub fn caution_rank(self) -> u8 {
        match self {
            Tier::Safe => 0,
            Tier::SafeStar => 1,
            Tier::Caution => 2,
            Tier::Danger => 3,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// Absolute location patterns. Must start with an environment anchor
    /// such as `%LOCALAPPDATA%` or `~`. `*` matches one path segment, `**` any.
    #[serde(default)]
    pub paths: Vec<String>,
    /// A folder or file name matched anywhere, only when a marker file is
    /// also present beside it (see `requires_sibling`).
    #[serde(default)]
    pub dir_name: Option<String>,
    /// Marker file names; at least one must sit next to `dir_name`.
    #[serde(default)]
    pub requires_sibling: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    /// Display name, e.g. "Chrome cache".
    pub name: String,
    pub os: Vec<String>,
    pub category: String,
    pub tier: Tier,
    #[serde(rename = "match")]
    pub matcher: Match,
    /// What the item is.
    pub what: String,
    /// What creates it.
    pub creator: String,
    /// What happens if it is removed.
    pub if_removed: String,
    /// How to get it back.
    pub restore: String,
    /// `delete`, `native:<tool-id>` or `none`.
    pub action: String,
    /// Where the claims come from: links or references a reviewer can check.
    pub sources: Vec<String>,
    /// Removing it needs administrator rights.
    #[serde(default)]
    pub needs_admin: bool,
    /// Clean what is inside but keep the folder itself (e.g. `%TEMP%`,
    /// which programs expect to exist).
    #[serde(default)]
    pub contents_only: bool,
    /// The rule describes only the matched item itself; its contents are
    /// classified as if this rule did not exist (e.g. your user folder).
    #[serde(default)]
    pub item_only: bool,
}

pub const OSES: &[&str] = &["windows", "macos", "linux"];

pub const CATEGORIES: &[&str] = &[
    "temporary-files",
    "browser-caches",
    "windows-leftovers",
    "app-caches",
    "games",
    "developer",
    "user-data",
    "system",
];

/// Native tools a rule may route to (`action: native:<id>`).
pub const NATIVE_TOOLS: &[&str] = &[
    "apps-uninstall",
    "dism-cleanup",
    "storage-sense",
    "docker-prune",
    "disk-cleanup",
];

/// Anchors a `paths` pattern may start with.
pub const ANCHORS: &[&str] = &[
    "%SYSTEMDRIVE%",
    "%WINDIR%",
    "%PROGRAMFILES%",
    "%PROGRAMFILES(X86)%",
    "%PROGRAMDATA%",
    "%USERPROFILE%",
    "%APPDATA%",
    "%LOCALAPPDATA%",
    "%TEMP%",
    "~",
];

pub fn parse_pack(text: &str) -> Result<Vec<Rule>, String> {
    serde_yaml::from_str::<Vec<Rule>>(text).map_err(|e| e.to_string())
}

/// Checks the rules of every pack, returning one message per problem.
pub fn validate(packs: &[(String, Vec<Rule>)]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut ids = HashSet::new();
    for (pack, rules) in packs {
        for rule in rules {
            let at = format!("{pack}: rule '{}'", rule.id);
            let mut fail = |msg: String| errors.push(format!("{at}: {msg}"));

            if rule.id.is_empty() || !rule.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                fail("id must be non-empty kebab-case".into());
            }
            if !ids.insert(rule.id.clone()) {
                fail("id is used by another rule".into());
            }
            for (field, value) in [
                ("name", &rule.name),
                ("what", &rule.what),
                ("creator", &rule.creator),
                ("if_removed", &rule.if_removed),
                ("restore", &rule.restore),
            ] {
                if value.trim().is_empty() {
                    fail(format!("missing field '{field}'"));
                }
            }
            if rule.os.is_empty() || rule.os.iter().any(|o| !OSES.contains(&o.as_str())) {
                fail(format!("os must list one or more of {OSES:?}"));
            }
            if !CATEGORIES.contains(&rule.category.as_str()) {
                fail(format!("unknown category '{}'", rule.category));
            }
            if rule.sources.iter().all(|s| s.trim().is_empty()) {
                fail("missing field 'sources' (at least one reference)".into());
            }
            match rule.action.as_str() {
                "delete" | "none" => {}
                other => match other.strip_prefix("native:") {
                    Some(tool) if NATIVE_TOOLS.contains(&tool) => {}
                    _ => fail(format!("action '{other}' must be delete, none or native:<{}>", NATIVE_TOOLS.join("|"))),
                },
            }
            if rule.tier == Tier::Danger && rule.action == "delete" {
                fail("a DANGER rule cannot have action 'delete'".into());
            }

            let m = &rule.matcher;
            match (&m.dir_name, m.paths.is_empty()) {
                (None, true) => fail("match needs 'paths' or 'dir_name'".into()),
                (Some(_), false) => fail("match cannot have both 'paths' and 'dir_name'".into()),
                (Some(name), true) => {
                    if m.requires_sibling.is_empty() {
                        fail(format!("dir_name '{name}' needs 'requires_sibling' so it never matches by name alone"));
                    }
                    if name.contains(['/', '\\', '*', '?']) {
                        fail("dir_name must be a plain name".into());
                    }
                }
                (None, false) => {
                    if !m.requires_sibling.is_empty() {
                        fail("requires_sibling only applies to dir_name".into());
                    }
                }
            }
            for pattern in &m.paths {
                let anchored = ANCHORS.iter().any(|a| {
                    pattern == a || pattern.starts_with(&format!("{a}/")) || pattern.starts_with(&format!("{a}\\"))
                });
                if !anchored {
                    fail(format!("path '{pattern}' must start with one of {ANCHORS:?}"));
                }
                if pattern.contains('\\') {
                    fail(format!("path '{pattern}' must use '/' separators"));
                }
                // A deleting rule needs the anchor plus at least one literal
                // segment: no "%TEMP%/**". Info and native-tool rules delete
                // nothing, so "%PROGRAMFILES%/*" is fine for them.
                let literal = pattern.split('/').skip(1).filter(|s| !s.contains(['*', '?', '[', '{'])).count();
                if rule.action == "delete" && literal == 0 && pattern.contains('*') {
                    fail(format!("path '{pattern}' is too broad: add a literal folder name after the anchor"));
                }
            }
        }
    }
    errors
}
