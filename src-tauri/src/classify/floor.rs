//! The DANGER floor: system locations that are never deletable, whatever a
//! rule pack says. The exemption list lives here, in code, on purpose: a
//! rule-pack change can never unlock a system path (spec: path-classification).

use crate::rules::{expand, Env};

/// Everything beneath these is DANGER.
const PROTECTED_TREES: &[&str] = &[
    "%WINDIR%",
    "%PROGRAMFILES%",
    "%PROGRAMFILES(X86)%",
    "%PROGRAMDATA%/Microsoft",
    "%SYSTEMDRIVE%/System Volume Information",
    "%SYSTEMDRIVE%/$Recycle.Bin",
    "%SYSTEMDRIVE%/Recovery",
    "%SYSTEMDRIVE%/Boot",
];

/// Only these exact items are DANGER; what is inside them is classified normally.
const PROTECTED_ITEMS: &[&str] = &[
    "%SYSTEMDRIVE%",
    "%SYSTEMDRIVE%/Users",
    "%SYSTEMDRIVE%/Users/Public",
    "%USERPROFILE%",
    "%USERPROFILE%/AppData",
    "%APPDATA%",
    "%LOCALAPPDATA%",
    "%PROGRAMDATA%",
    "%SYSTEMDRIVE%/pagefile.sys",
    "%SYSTEMDRIVE%/hiberfil.sys",
    "%SYSTEMDRIVE%/swapfile.sys",
];

/// Inside a protected tree, these subtrees are decided by their rules.
pub const EXEMPT_TREES: &[&str] = &[
    "%WINDIR%/Temp",
    "%WINDIR%/SoftwareDistribution/Download",
    "%WINDIR%/Minidump",
    "%WINDIR%/LiveKernelReports",
    "%WINDIR%/Logs/CBS",
    "%WINDIR%/Prefetch",
];

/// Unix equivalents, for when other platforms ship.
const PROTECTED_TREES_UNIX: &[&str] = &["~/Library/Keychains"];
const PROTECTED_ITEMS_UNIX: &[&str] = &["~", "~/Library", "~/.config", "~/.local", "~/.local/share"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// Not protected.
    None,
    /// This exact item is protected; its contents are not.
    Item,
    /// The item is inside a protected tree.
    Tree,
}

pub struct Floor {
    trees: Vec<String>,
    items: Vec<String>,
    exempt: Vec<String>,
}

impl Floor {
    pub fn new(env: &dyn Env) -> Self {
        let expand_all = |list: &[&str]| -> Vec<String> {
            list.iter().filter_map(|p| expand(p, env)).map(|p| unescape(&p)).collect()
        };
        let (trees, items) = if cfg!(windows) {
            (expand_all(PROTECTED_TREES), expand_all(PROTECTED_ITEMS))
        } else {
            (expand_all(PROTECTED_TREES_UNIX), expand_all(PROTECTED_ITEMS_UNIX))
        };
        Self { trees, items, exempt: expand_all(EXEMPT_TREES) }
    }

    /// How a normalized path is protected.
    pub fn check(&self, normalized: &str) -> Protection {
        if self.items.iter().any(|p| p == normalized) {
            return Protection::Item;
        }
        let inside = |root: &String| within(normalized, root);
        if self.trees.iter().any(inside) && !self.exempt.iter().any(inside) {
            return Protection::Tree;
        }
        Protection::None
    }

    /// True when a path is inside a code-owned exemption.
    pub fn exempt(&self, normalized: &str) -> bool {
        self.exempt.iter().any(|root| within(normalized, root))
    }
}

/// `path` is `root` or beneath it.
pub fn within(path: &str, root: &str) -> bool {
    path == root
        || (path.starts_with(root)
            && (root.ends_with('/') || path.as_bytes().get(root.len()) == Some(&b'/')))
}

/// `expand` escapes glob characters; the floor compares plain strings.
fn unescape(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' {
            // globset::escape turns "x" into "[x]" for special characters.
            if let (Some(inner), Some(']')) = (chars.next(), chars.peek().copied()) {
                chars.next();
                out.push(inner);
                continue;
            }
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_respects_segment_boundaries() {
        assert!(within("c:/windows/temp", "c:/windows"));
        assert!(within("c:/windows", "c:/windows"));
        assert!(!within("c:/windowsapps", "c:/windows"));
        assert!(within("c:/anything", "c:/"));
    }

    #[test]
    fn unescape_reverses_glob_escape() {
        let escaped = globset::escape("c:/program files (x86)/a[b]*");
        assert_eq!(unescape(&escaped), "c:/program files (x86)/a[b]*");
    }
}
