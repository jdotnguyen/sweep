//! Applying rules to a scan tree: tiers, Unknown items and the DANGER floor
//! (spec: path-classification).

pub mod floor;

use std::path::Path;

use serde::Serialize;

use crate::rules::{self, Env, Hit, RuleSet, Tier};
use crate::scan::{NodeId, NodeKind, ScanTree, ROOT};

pub use floor::{Floor, Protection};

/// How one node is classified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class {
    /// `None` means Unknown: not covered by any rule.
    pub tier: Option<Tier>,
    /// The rule that decided the tier, if any.
    pub rule: Option<u32>,
    /// The rule matched this node itself (not an ancestor). These are the
    /// items Smart Cleanup lists.
    pub matched_here: bool,
    /// The DANGER floor overrode whatever the rule said.
    pub protected: bool,
}

impl Class {
    pub const UNKNOWN: Class = Class { tier: None, rule: None, matched_here: false, protected: false };

    fn inherited(self) -> Class {
        Class { matched_here: false, ..self }
    }
}

/// The class of every node, indexed like `ScanTree::nodes`.
pub struct Classification {
    pub classes: Vec<Class>,
}

impl Classification {
    pub fn of(&self, id: NodeId) -> Class {
        self.classes[id as usize]
    }
}

/// Places where programs and tools keep their own files. Build-output rules
/// (`dir_name` + marker) never fire here: a `node_modules` inside VS Code,
/// nvm or an Electron app is part of that program, not a project to clean.
pub struct ToolAreas {
    roots: Vec<String>,
    profile: Option<String>,
}

const TOOL_AREAS: &[&str] = &[
    "%APPDATA%",
    "%LOCALAPPDATA%",
    "%USERPROFILE%/AppData",
    "%PROGRAMFILES%",
    "%PROGRAMFILES(X86)%",
    "%PROGRAMDATA%",
    "%WINDIR%",
    "~/Library",
];

impl ToolAreas {
    pub fn new(env: &dyn Env) -> Self {
        let roots = TOOL_AREAS
            .iter()
            .filter_map(|a| rules::expand(a, env))
            .map(|p| p.replace(['[', ']'], ""))
            .collect();
        let profile = env.anchor("~").map(|p| rules::normalize(&p));
        Self { roots, profile }
    }

    /// True inside app data, program folders, or a dot-folder in the user's
    /// home (`~/.vscode`, `~/.cargo`, ...).
    pub fn contains(&self, normalized: &str) -> bool {
        if self.roots.iter().any(|r| floor::within(normalized, r)) {
            return true;
        }
        match &self.profile {
            Some(profile) if floor::within(normalized, profile) && normalized != profile => {
                normalized[profile.len()..].trim_start_matches('/').starts_with('.')
            }
            _ => false,
        }
    }
}

/// Classifies every node of `tree`.
pub fn classify(tree: &ScanTree, rules: &RuleSet, floor: &Floor) -> Classification {
    classify_with(tree, rules, floor, &ToolAreas::new(&rules::SystemEnv))
}

/// [`classify`] with explicit tool areas (for tests).
pub fn classify_with(tree: &ScanTree, rules: &RuleSet, floor: &Floor, tools: &ToolAreas) -> Classification {
    let mut classes = vec![Class::UNKNOWN; tree.nodes.len()];
    if tree.nodes.is_empty() {
        return Classification { classes };
    }
    let root_path = rules::normalize_path(&tree.root_path);
    let depth = root_path.split('/').filter(|s| !s.is_empty()).count() as u16;
    // Iterative DFS: (node, its normalized path, the class children inherit, depth).
    let mut stack = vec![(ROOT, root_path, Class::UNKNOWN, depth)];
    let mut hits = Vec::new();
    while let Some((id, path, parent_class, depth)) = stack.pop() {
        let node = tree.node(id);
        let parent_markers = node.parent.map_or(0, |p| tree.node(p).markers);

        hits.clear();
        rules.path_hits(&path, &mut hits);
        if node.kind != NodeKind::Link {
            let before = hits.len();
            rules.name_hits(&node.name, parent_markers, depth, &mut hits);
            // Build-output rules apply to projects only: not inside program
            // or tool data, and not inside something already cleanable.
            let parent_covers = parent_class.rule.is_some_and(|r| rules.rules[r as usize].action != "none");
            if hits.len() > before && (parent_covers || tools.contains(&path)) {
                hits.truncate(before);
            }
        }
        let own = decide(rules, &hits, parent_class);
        // An item-only rule (your user folder) says nothing about the contents.
        let item_only = own.matched_here && own.rule.is_some_and(|r| rules.rules[r as usize].item_only);
        let inheritable = if item_only { parent_class } else { own };
        let (class, passed_down) = apply_floor(rules, floor, &path, own, inheritable, parent_class);
        classes[id as usize] = class;

        for &child in &node.children {
            let name = &*tree.node(child).name;
            let name = if cfg!(windows) { name.to_lowercase() } else { name.to_owned() };
            let child_path = if path.ends_with('/') { format!("{path}{name}") } else { format!("{path}/{name}") };
            stack.push((child, child_path, passed_down.inherited(), depth + 1));
        }
    }
    Classification { classes }
}

/// The node's own class from its rule hits, or what it inherits.
fn decide(rules: &RuleSet, hits: &[Hit], parent: Class) -> Class {
    match rules.best(hits) {
        // The same rule again inside its own match (node_modules within
        // node_modules) is part of the outer item, not a new one.
        Some(rule) if parent.rule != Some(rule as u32) => Class {
            tier: Some(rules.rules[rule].tier),
            rule: Some(rule as u32),
            matched_here: true,
            protected: false,
        },
        _ => parent.inherited(),
    }
}

/// Applies the floor. Returns (this node's class, the class its children inherit).
fn apply_floor(rules: &RuleSet, floor: &Floor, path: &str, own: Class, inheritable: Class, parent: Class) -> (Class, Class) {
    // A native-tool rule keeps its rule (and so its tool button) but is never
    // deletable as files; everything else is clamped to DANGER.
    let native = own.rule.is_some_and(|r| rules.rules[r as usize].action.starts_with("native:"));
    let clamp = |c: Class| -> Class { Class { tier: Some(Tier::Danger), protected: !native || !c.matched_here, ..c } };
    match floor.check(path) {
        Protection::Tree => {
            let class = clamp(own);
            (class, class)
        }
        // Only the item itself is protected; children keep the class they
        // would have had without it.
        Protection::Item => (clamp(own), if own.matched_here { inheritable } else { parent }),
        Protection::None => (own, inheritable),
    }
}

/// True if a node may be put into a cleanup selection at all.
pub fn deletable(rules: &RuleSet, class: Class) -> bool {
    if class.protected || class.tier == Some(Tier::Danger) {
        return false;
    }
    match class.rule {
        // Unknown: only individually, as CAUTION (spec: cleanup-review).
        None => true,
        Some(rule) => {
            let action = &rules.rules[rule as usize].action;
            if class.matched_here {
                action == "delete"
            } else {
                // Inside an info-only folder (Videos) single items may go; inside
                // a native-tool item (Windows.old) nothing is removed piecemeal.
                !action.starts_with("native:")
            }
        }
    }
}

/// Info shown for an item no rule covers (spec: path-classification).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnknownFacts {
    pub size: u64,
    pub files: u64,
    pub modified: u64,
    /// The application that probably owns it, from its parent folders. A guess.
    pub owner_guess: Option<String>,
    /// Folder name plus generic location, never the user's name.
    pub search_query: String,
}

/// Folders under which the next folder name is usually the owning app.
const OWNER_ROOTS: &[&str] = &["%LOCALAPPDATA%", "%APPDATA%", "%PROGRAMDATA%", "%PROGRAMFILES%", "%PROGRAMFILES(X86)%", "%USERPROFILE%/AppData/LocalLow"];
/// Vendor folders that hold one folder per product.
const VENDORS: &[&str] = &["microsoft", "google", "adobe", "packages", "programs", "apple", "mozilla", "jetbrains", "nvidia corporation", "amd", "intel"];

pub fn unknown_facts(tree: &ScanTree, id: NodeId, env: &dyn Env) -> UnknownFacts {
    let node = tree.node(id);
    let path = tree.path(id);
    let (owner_guess, location) = owner_and_location(&path, env);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let search_query = match &location {
        Some(location) => format!("\"{name}\" {location} folder"),
        None => format!("\"{name}\" folder"),
    };
    UnknownFacts { size: node.size, files: node.files, modified: node.modified, owner_guess, search_query }
}

/// The likely owner and a generic description of where the item sits.
fn owner_and_location(path: &Path, env: &dyn Env) -> (Option<String>, Option<String>) {
    let original = path.to_string_lossy().replace('\\', "/");
    let normalized = rules::normalize(&original);
    for anchor in OWNER_ROOTS {
        let Some(root) = env.anchor(anchor.split('/').next().unwrap()) else { continue };
        let mut root = rules::normalize(&root);
        if let Some(rest) = anchor.split_once('/').map(|(_, r)| r) {
            root = format!("{root}/{}", rest.to_lowercase());
        }
        if !floor::within(&normalized, &root) || normalized == root {
            continue;
        }
        let rest = &original[root.len()..].trim_start_matches('/');
        let segments: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        let owner = match segments.as_slice() {
            [vendor, product, ..] if VENDORS.contains(&vendor.to_lowercase().as_str()) => format!("{vendor} {product}"),
            [first, ..] => (*first).to_owned(),
            [] => continue,
        };
        let location = match *anchor {
            "%LOCALAPPDATA%" => "AppData Local",
            "%APPDATA%" => "AppData Roaming",
            "%PROGRAMDATA%" => "ProgramData",
            "%USERPROFILE%/AppData/LocalLow" => "AppData LocalLow",
            _ => "Program Files",
        };
        return (Some(owner), Some(location.to_owned()));
    }
    (None, None)
}

#[cfg(test)]
mod tests;
