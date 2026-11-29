//! Read-only views of a classified scan, shaped for the UI (spec: storage-views).
//! The UI never receives the whole tree; it asks for the slice it shows.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::classify::{self, Class, Classification, ToolAreas};
use crate::platform::Drive;
use crate::rules::{Env, RuleSet, Tier};
use crate::scan::{NodeId, NodeKind, ScanTree, ROOT};

/// A scan together with its classification and the rules that produced it.
pub struct Session {
    pub tree: ScanTree,
    pub classes: Classification,
    pub rules: RuleSet,
}

impl Session {
    pub fn new(tree: ScanTree, rules: RuleSet, env: &dyn Env) -> Self {
        let floor = classify::Floor::new(env);
        let classes = classify::classify_with(&tree, &rules, &floor, &ToolAreas::new(env));
        Self { tree, classes, rules }
    }

    pub fn class(&self, id: NodeId) -> Class {
        self.classes.of(id)
    }

    pub fn deletable(&self, id: NodeId) -> bool {
        id != ROOT && classify::deletable(&self.rules, self.class(id))
    }
}

pub fn tier_name(tier: Option<Tier>) -> &'static str {
    match tier {
        Some(Tier::Safe) => "SAFE",
        Some(Tier::SafeStar) => "SAFE*",
        Some(Tier::Caution) => "CAUTION",
        Some(Tier::Danger) => "DANGER",
        None => "UNKNOWN",
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeView {
    pub id: NodeId,
    pub name: String,
    pub path: String,
    pub kind: NodeKind,
    pub size: u64,
    pub files: u64,
    pub modified: u64,
    pub tier: &'static str,
    pub rule_id: Option<String>,
    pub rule_name: Option<String>,
    pub category: Option<String>,
    pub matched_here: bool,
    pub deletable: bool,
    pub action: Option<String>,
    pub child_count: usize,
    pub small_bytes: u64,
    pub small_files: u64,
}

pub fn node_view(s: &Session, id: NodeId) -> NodeView {
    let node = s.tree.node(id);
    let class = s.class(id);
    let rule = class.rule.map(|r| &s.rules.rules[r as usize]);
    NodeView {
        id,
        name: if id == ROOT { s.tree.root_path.to_string_lossy().into_owned() } else { node.name.to_string() },
        path: s.tree.path(id).to_string_lossy().into_owned(),
        kind: node.kind,
        size: node.size,
        files: node.files,
        modified: node.modified,
        tier: tier_name(class.tier),
        rule_id: rule.map(|r| r.id.clone()),
        rule_name: rule.map(|r| r.name.clone()),
        category: rule.map(|r| r.category.clone()),
        matched_here: class.matched_here,
        deletable: s.deletable(id),
        action: rule.filter(|_| class.matched_here).map(|r| r.action.clone()),
        child_count: node.children.len(),
        small_bytes: node.small_bytes,
        small_files: node.small_files,
    }
}

// --- Overview -------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Reclaimable {
    pub safe: u64,
    pub safe_star: u64,
    pub caution: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub root: NodeView,
    pub partial: bool,
    pub inaccessible: u64,
    pub elapsed_ms: u64,
    pub drive: Option<Drive>,
    pub reclaimable: Reclaimable,
    pub top_folders: Vec<NodeView>,
}

pub fn overview(s: &Session, drives: &[Drive]) -> Overview {
    let mut reclaimable = Reclaimable::default();
    for item in cleanup_nodes(s) {
        if !s.deletable(item) {
            continue;
        }
        let size = s.tree.node(item).size;
        match s.class(item).tier {
            Some(Tier::Safe) => reclaimable.safe += size,
            Some(Tier::SafeStar) => reclaimable.safe_star += size,
            Some(Tier::Caution) => reclaimable.caution += size,
            _ => {}
        }
    }
    let root_str = s.tree.root_path.to_string_lossy().to_lowercase();
    let drive = drives.iter().find(|d| root_str.starts_with(&d.root.to_lowercase())).cloned();
    let top_folders = s.tree.root().children.iter().take(8).map(|&c| node_view(s, c)).collect();
    Overview {
        root: node_view(s, ROOT),
        partial: s.tree.partial,
        inaccessible: s.tree.inaccessible,
        elapsed_ms: s.tree.elapsed.as_millis() as u64,
        drive,
        reclaimable,
        top_folders,
    }
}

/// Rule-matched items that Smart Cleanup lists: matched here, with a delete
/// or native action, and not inside another listed item (no double counting).
pub fn cleanup_nodes(s: &Session) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![(ROOT, false)];
    while let Some((id, covered)) = stack.pop() {
        let class = s.class(id);
        let listed = !covered
            && class.matched_here
            && class.rule.is_some_and(|r| s.rules.rules[r as usize].action != "none");
        if listed {
            out.push(id);
        }
        for &child in &s.tree.node(id).children {
            stack.push((child, covered || listed));
        }
    }
    out
}

// --- Smart Cleanup --------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupRow {
    pub rule_id: String,
    pub name: String,
    pub tier: &'static str,
    pub category: String,
    pub action: String,
    pub needs_admin: bool,
    pub deletable: bool,
    pub size: u64,
    pub locations: Vec<NodeView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupGroup {
    pub category: String,
    pub label: &'static str,
    pub size: u64,
    pub rows: Vec<CleanupRow>,
}

pub fn category_label(category: &str) -> &'static str {
    match category {
        "temporary-files" => "Temporary files",
        "browser-caches" => "Browser caches",
        "windows-leftovers" => "Windows leftovers",
        "app-caches" => "App caches",
        "games" => "Games",
        "developer" => "Developer",
        "user-data" => "Your files",
        "system" => "System",
        _ => "Other",
    }
}

const CATEGORY_ORDER: &[&str] =
    &["temporary-files", "browser-caches", "windows-leftovers", "app-caches", "games", "developer", "user-data", "system"];

pub fn cleanup_groups(s: &Session) -> Vec<CleanupGroup> {
    let mut by_rule: BTreeMap<u32, Vec<NodeId>> = BTreeMap::new();
    for id in cleanup_nodes(s) {
        by_rule.entry(s.class(id).rule.unwrap()).or_default().push(id);
    }
    let mut groups: BTreeMap<usize, CleanupGroup> = BTreeMap::new();
    for (rule_index, ids) in by_rule {
        let rule = &s.rules.rules[rule_index as usize];
        let mut locations: Vec<NodeView> = ids.iter().map(|&id| node_view(s, id)).collect();
        locations.sort_by(|a, b| b.size.cmp(&a.size));
        let size = locations.iter().map(|l| l.size).sum();
        if size == 0 {
            continue;
        }
        let order = CATEGORY_ORDER.iter().position(|c| *c == rule.category).unwrap_or(CATEGORY_ORDER.len());
        let group = groups.entry(order).or_insert_with(|| CleanupGroup {
            category: rule.category.clone(),
            label: category_label(&rule.category),
            size: 0,
            rows: Vec::new(),
        });
        group.size += size;
        group.rows.push(CleanupRow {
            rule_id: rule.id.clone(),
            name: rule.name.clone(),
            tier: tier_name(Some(rule.tier)),
            category: rule.category.clone(),
            action: rule.action.clone(),
            needs_admin: rule.needs_admin,
            deletable: locations.iter().any(|l| l.deletable),
            size,
            locations,
        });
    }
    let mut out: Vec<CleanupGroup> = groups.into_values().collect();
    for g in &mut out {
        g.rows.sort_by(|a, b| b.size.cmp(&a.size));
    }
    out
}

// --- Explorer ---------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Crumb {
    pub id: NodeId,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Children {
    pub node: NodeView,
    pub breadcrumb: Vec<Crumb>,
    pub children: Vec<NodeView>,
    /// Children left out beyond the limit, summed.
    pub more_count: usize,
    pub more_bytes: u64,
}

pub fn children(s: &Session, id: NodeId, limit: usize) -> Option<Children> {
    if id as usize >= s.tree.nodes.len() {
        return None;
    }
    let node = s.tree.node(id);
    let mut breadcrumb = Vec::new();
    let mut current = Some(id);
    while let Some(c) = current {
        let name = if c == ROOT { s.tree.root_path.to_string_lossy().into_owned() } else { s.tree.node(c).name.to_string() };
        breadcrumb.push(Crumb { id: c, name });
        current = s.tree.node(c).parent;
    }
    breadcrumb.reverse();
    let shown: Vec<NodeView> = node.children.iter().take(limit).map(|&c| node_view(s, c)).collect();
    let rest = &node.children[shown.len()..];
    Some(Children {
        node: node_view(s, id),
        breadcrumb,
        children: shown,
        more_count: rest.len(),
        more_bytes: rest.iter().map(|&c| s.tree.node(c).size).sum(),
    })
}

// --- Large Files -------------------------------------------------------------

pub fn file_type(name: &str) -> &'static str {
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "wmv" | "webm" | "m4v" => "video",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" => "archive",
        "iso" | "img" | "vhd" | "vhdx" | "vmdk" | "qcow2" | "wim" | "esd" => "disk-image",
        "exe" | "msi" | "msix" | "appx" | "dmg" | "pkg" => "installer",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "psd" | "ai" => "document",
        "jpg" | "jpeg" | "png" | "gif" | "heic" | "raw" | "cr2" | "nef" | "arw" | "tif" | "tiff" | "webp" => "image",
        "mp3" | "flac" | "wav" | "m4a" | "aac" | "ogg" => "audio",
        "dll" | "sys" | "pak" | "bin" | "dat" | "db" | "sqlite" | "log" => "data",
        _ => "other",
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFile {
    #[serde(flatten)]
    pub node: NodeView,
    pub file_type: &'static str,
}

pub fn large_files(s: &Session, min_size: u64, kind: Option<&str>, limit: usize) -> Vec<LargeFile> {
    let mut ids: Vec<NodeId> = (0..s.tree.nodes.len() as NodeId)
        .filter(|&id| {
            let n = s.tree.node(id);
            n.kind == NodeKind::File && n.size >= min_size && kind.is_none_or(|k| file_type(&n.name) == k)
        })
        .collect();
    ids.sort_by(|a, b| s.tree.node(*b).size.cmp(&s.tree.node(*a).size));
    ids.into_iter()
        .take(limit)
        .map(|id| LargeFile { node: node_view(s, id), file_type: file_type(&s.tree.node(id).name) })
        .collect()
}

// --- Dev Junk ------------------------------------------------------------------

pub const STALE_DAYS: u64 = 90;

/// Folder names that say little on their own ("src-tauri" holds a Rust
/// project inside a bigger one); such projects are titled with their parent.
const GENERIC_PROJECT_DIRS: &[&str] =
    &["src-tauri", "src", "app", "client", "server", "backend", "frontend", "web", "api", "core", "desktop", "native"];

pub fn project_title(s: &Session, project: NodeId) -> String {
    let name = &*s.tree.node(project).name;
    match s.tree.node(project).parent {
        Some(parent) if GENERIC_PROJECT_DIRS.iter().any(|g| g.eq_ignore_ascii_case(name)) => {
            format!("{} / {name}", s.tree.node(parent).name)
        }
        _ => name.to_string(),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevGroup {
    /// Project folder name, or a tool group title.
    pub title: String,
    pub path: Option<String>,
    pub is_project: bool,
    /// Newest change in the project outside its build output.
    pub modified: u64,
    pub stale: bool,
    pub size: u64,
    pub items: Vec<NodeView>,
}

pub fn dev_junk(s: &Session, now: u64) -> Vec<DevGroup> {
    let mut projects: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut tools: Vec<NodeId> = Vec::new();
    for id in cleanup_nodes(s) {
        let class = s.class(id);
        let rule = &s.rules.rules[class.rule.unwrap() as usize];
        if rule.category != "developer" {
            continue;
        }
        match (rule.matcher.dir_name.is_some(), s.tree.node(id).parent) {
            (true, Some(parent)) => projects.entry(parent).or_default().push(id),
            _ => tools.push(id),
        }
    }
    let mut out = Vec::new();
    for (project, items) in projects {
        let node = s.tree.node(project);
        let modified = node
            .children
            .iter()
            .filter(|c| !items.contains(c))
            .map(|&c| s.tree.node(c).modified)
            .max()
            .unwrap_or(node.modified);
        let size = items.iter().map(|&i| s.tree.node(i).size).sum();
        out.push(DevGroup {
            title: project_title(s, project),
            path: Some(s.tree.path(project).to_string_lossy().into_owned()),
            is_project: true,
            modified,
            stale: modified > 0 && now.saturating_sub(modified) > STALE_DAYS * 86_400,
            size,
            items: items.iter().map(|&i| node_view(s, i)).collect(),
        });
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    if !tools.is_empty() {
        let mut items: Vec<NodeView> = tools.iter().map(|&i| node_view(s, i)).collect();
        items.sort_by(|a, b| b.size.cmp(&a.size));
        out.push(DevGroup {
            title: "Tool caches and SDKs".into(),
            path: None,
            is_project: false,
            modified: 0,
            stale: false,
            size: items.iter().map(|i| i.size).sum(),
            items,
        });
    }
    out
}

// --- Info panel ----------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub what: String,
    pub creator: String,
    pub if_removed: String,
    pub restore: String,
    pub action: String,
    pub needs_admin: bool,
    pub contents_only: bool,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInfo {
    pub node: NodeView,
    pub rule: Option<RuleInfo>,
    /// The matched folder this item sits inside, when the rule is inherited.
    pub inside_of: Option<Crumb>,
    pub protected: bool,
    pub unknown: Option<classify::UnknownFacts>,
}

pub fn info(s: &Session, id: NodeId, env: &dyn Env) -> Option<ItemInfo> {
    if id as usize >= s.tree.nodes.len() {
        return None;
    }
    let class = s.class(id);
    let rule = class.rule.map(|r| {
        let r = &s.rules.rules[r as usize];
        RuleInfo {
            id: r.id.clone(),
            name: r.name.clone(),
            category: r.category.clone(),
            what: r.what.clone(),
            creator: r.creator.clone(),
            if_removed: r.if_removed.clone(),
            restore: r.restore.clone(),
            action: r.action.clone(),
            needs_admin: r.needs_admin,
            contents_only: r.contents_only,
            sources: r.sources.clone(),
        }
    });
    let inside_of = if class.rule.is_some() && !class.matched_here {
        let mut current = s.tree.node(id).parent;
        let mut found = None;
        while let Some(p) = current {
            let pc = s.class(p);
            if pc.matched_here && pc.rule == class.rule {
                found = Some(Crumb { id: p, name: s.tree.node(p).name.to_string() });
                break;
            }
            current = s.tree.node(p).parent;
        }
        found
    } else {
        None
    };
    Some(ItemInfo {
        node: node_view(s, id),
        rule,
        inside_of,
        protected: class.protected,
        unknown: class.tier.is_none().then(|| classify::unknown_facts(&s.tree, id, env)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::{rule, FakeEnv};

    fn session() -> Session {
        let mut temp = rule("temp", Tier::Safe, &["%TEMP%"]);
        temp.category = "temporary-files".into();
        let mut nested = rule("nested", Tier::Safe, &["%TEMP%/inner"]);
        nested.category = "temporary-files".into();
        let mut winold = rule("windows-old", Tier::Caution, &["%SYSTEMDRIVE%/Windows.old"]);
        winold.action = "native:storage-sense".into();
        winold.category = "windows-leftovers".into();
        let rules = RuleSet::from_rules(vec![temp, nested, winold], "windows", &FakeEnv).unwrap();
        let tree = ScanTree::from_listing(
            r"C:\",
            &[
                ("Users/alex/AppData/Local/Temp/a.bin", 3_000_000),
                ("Users/alex/AppData/Local/Temp/inner/b.bin", 2_000_000),
                ("Windows.old/x.bin", 9_000_000),
                ("Users/alex/Documents/huge.mkv", 50_000_000),
            ],
            &[],
        );
        Session::new(tree, rules, &FakeEnv)
    }

    #[test]
    fn nested_items_are_not_double_counted() {
        let s = session();
        let o = overview(&s, &[]);
        assert_eq!(o.reclaimable.safe, 5_000_000);
        let groups = cleanup_groups(&s);
        let temp_rows: Vec<_> = groups.iter().flat_map(|g| &g.rows).filter(|r| r.category == "temporary-files").collect();
        assert_eq!(temp_rows.len(), 1);
    }

    #[test]
    fn native_items_are_listed_but_not_deletable() {
        let s = session();
        let groups = cleanup_groups(&s);
        let row = groups.iter().flat_map(|g| &g.rows).find(|r| r.rule_id == "windows-old").unwrap();
        assert!(!row.deletable);
        assert_eq!(row.action, "native:storage-sense");
        assert_eq!(overview(&s, &[]).reclaimable.caution, 0);
    }

    #[test]
    fn large_files_filter_by_size_and_type() {
        let s = session();
        let files = large_files(&s, 10_000_000, None, 100);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file_type, "video");
        assert!(large_files(&s, 1, Some("archive"), 100).is_empty());
    }

    #[test]
    fn info_for_unknown_and_inherited() {
        let s = session();
        let mkv = s.tree.find(Path::new(r"C:\Users\alex\Documents\huge.mkv")).unwrap();
        let i = info(&s, mkv, &FakeEnv).unwrap();
        assert_eq!(i.node.tier, "UNKNOWN");
        assert!(i.unknown.is_some());
        let a = s.tree.find(Path::new(r"C:\Users\alex\AppData\Local\Temp\a.bin")).unwrap();
        let i = info(&s, a, &FakeEnv).unwrap();
        assert_eq!(i.rule.unwrap().id, "temp");
        assert_eq!(i.inside_of.unwrap().name, "Temp");
    }

    #[test]
    fn generic_project_folders_are_titled_with_their_parent() {
        let rules = RuleSet::from_rules(vec![], "windows", &FakeEnv).unwrap();
        let tree = ScanTree::from_listing(
            r"C:\",
            &[("code/sweep/src-tauri/x.bin", 2_000_000), ("code/game/x.bin", 2_000_000)],
            &[],
        );
        let s = Session::new(tree, rules, &FakeEnv);
        let tauri = s.tree.find(Path::new(r"C:\code\sweep\src-tauri")).unwrap();
        let game = s.tree.find(Path::new(r"C:\code\game")).unwrap();
        assert_eq!(project_title(&s, tauri), "sweep / src-tauri");
        assert_eq!(project_title(&s, game), "game");
    }

    #[test]
    fn breadcrumb_walks_to_root() {
        let s = session();
        let id = s.tree.find(Path::new(r"C:\Users\alex\Documents")).unwrap();
        let c = children(&s, id, 10).unwrap();
        let names: Vec<_> = c.breadcrumb.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec![r"C:\", "Users", "alex", "Documents"]);
    }
}
