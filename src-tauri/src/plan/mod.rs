//! Turning a selection into a reviewed, token-bound cleanup plan (spec: cleanup-review).
//!
//! This is where "no one-click delete" is enforced, in the core rather than
//! the UI (design D2):
//! - `create` builds a plan from node ids and returns it with a random,
//!   single-use token. The review screen shows exactly this plan.
//! - `Pending::authorize` hands the plan to execution only when the token
//!   matches the latest plan, has not been used, and every CAUTION or
//!   Unknown item carries an acknowledgement.
//! - Right before execution, `revalidate` re-checks every path on disk.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

use crate::classify::{self, Floor, Protection};
use crate::rules;
use crate::scan::{NodeId, NodeKind, ROOT};
use crate::view::{self, Session};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    RecycleBin,
    Permanent,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub id: NodeId,
    pub name: String,
    pub path: String,
    pub size: u64,
    /// SAFE, SAFE* or CAUTION. Unknown items are reviewed as CAUTION.
    pub tier: String,
    pub unknown: bool,
    pub rule_name: Option<String>,
    pub if_removed: Option<String>,
    pub restore: Option<String>,
    pub needs_admin: bool,
    pub contents_only: bool,
    pub was_link: bool,
    /// The biggest single thing removed in one step: the item itself, or its
    /// largest child when only the contents are cleaned.
    pub largest_part: u64,
    /// Windows would delete it permanently even with Recycle Bin chosen
    /// (too big for the bin, or the bin is off). Set by execution checks.
    pub bypasses_bin: bool,
}

impl PlanItem {
    pub fn needs_ack(&self) -> bool {
        self.tier == "CAUTION"
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dropped {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub token: String,
    pub destination: Destination,
    pub items: Vec<PlanItem>,
    pub total: u64,
    /// Selected items left out of the plan, with why.
    pub dropped: Vec<Dropped>,
    #[serde(skip)]
    pub scan_root: PathBuf,
}

/// Builds a plan for the selected node ids.
pub fn create(s: &Session, ids: &[NodeId], destination: Destination) -> Plan {
    let mut items = Vec::new();
    let mut dropped = Vec::new();
    let mut seen = HashSet::new();
    let mut ids: Vec<NodeId> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    // Parents before children, so nested selections collapse into the parent.
    ids.sort_by_key(|&id| depth(s, id));
    let mut chosen: Vec<NodeId> = Vec::new();
    for id in ids {
        if id as usize >= s.tree.nodes.len() {
            continue;
        }
        let path = s.tree.path(id).to_string_lossy().into_owned();
        if id == ROOT || !s.deletable(id) {
            dropped.push(Dropped { path, reason: "Sweep never deletes this".into() });
            continue;
        }
        if chosen.iter().any(|&c| is_ancestor(s, c, id)) {
            continue; // already covered by a selected parent
        }
        chosen.push(id);
        let node = s.tree.node(id);
        let class = s.class(id);
        let rule = class.rule.map(|r| &s.rules.rules[r as usize]);
        let tier = match class.tier {
            None => "CAUTION",
            Some(t) => view::tier_name(Some(t)),
        };
        let contents_only = class.matched_here && rule.is_some_and(|r| r.contents_only);
        // Children are sorted largest first; small files are summed, so this is an upper bound for them.
        let largest_part = if contents_only {
            node.children.first().map_or(0, |&c| s.tree.node(c).size).max(node.small_bytes.min(1 << 20))
        } else {
            node.size
        };
        items.push(PlanItem {
            id,
            name: node.name.to_string(),
            path,
            size: node.size,
            tier: tier.to_string(),
            unknown: class.tier.is_none(),
            rule_name: rule.map(|r| r.name.clone()),
            if_removed: rule.map(|r| r.if_removed.clone()),
            restore: rule.map(|r| r.restore.clone()),
            needs_admin: rule.is_some_and(|r| r.needs_admin),
            contents_only,
            largest_part,
            was_link: node.kind == NodeKind::Link,
            bypasses_bin: false,
        });
    }
    // Keep only items that were not swallowed by a parent chosen later.
    items.retain(|i| chosen.contains(&i.id));
    items.sort_by(|a, b| tier_order(&a.tier).cmp(&tier_order(&b.tier)).then(b.size.cmp(&a.size)));
    let total = items.iter().map(|i| i.size).sum();
    Plan { token: new_token(), destination, items, total, dropped, scan_root: s.tree.root_path.clone() }
}

fn tier_order(t: &str) -> u8 {
    match t {
        "SAFE" => 0,
        "SAFE*" => 1,
        _ => 2,
    }
}

fn depth(s: &Session, id: NodeId) -> usize {
    let mut d = 0;
    let mut cur = s.tree.nodes.get(id as usize).and_then(|n| n.parent);
    while let Some(p) = cur {
        d += 1;
        cur = s.tree.node(p).parent;
    }
    d
}

fn is_ancestor(s: &Session, ancestor: NodeId, id: NodeId) -> bool {
    let mut cur = s.tree.node(id).parent;
    while let Some(p) = cur {
        if p == ancestor {
            return true;
        }
        cur = s.tree.node(p).parent;
    }
    false
}

/// 128 random bits as hex, from the OS random source.
fn new_token() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("OS random source");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    NoPlan,
    WrongToken,
    NotAcknowledged(Vec<String>),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::NoPlan => write!(f, "There is no reviewed plan to run. Open the review screen first."),
            AuthError::WrongToken => write!(f, "This plan is out of date or was already used. Review again."),
            AuthError::NotAcknowledged(paths) => {
                write!(f, "{} item(s) need acknowledgement before cleaning: {}", paths.len(), paths.join(", "))
            }
        }
    }
}

/// The one plan awaiting confirmation. A new plan replaces the old one,
/// and authorizing consumes it, so a token works exactly once.
#[derive(Default)]
pub struct Pending {
    plan: Mutex<Option<Plan>>,
}

impl Pending {
    pub fn set(&self, plan: Plan) {
        *self.plan.lock().unwrap() = Some(plan);
    }

    pub fn clear(&self) {
        *self.plan.lock().unwrap() = None;
    }

    /// Releases the plan for execution if `token` matches and every item
    /// that needs it has been acknowledged.
    pub fn authorize(&self, token: &str, acknowledged: &[NodeId]) -> Result<Plan, AuthError> {
        let mut guard = self.plan.lock().unwrap();
        let plan = guard.as_ref().ok_or(AuthError::NoPlan)?;
        if !constant_time_eq(plan.token.as_bytes(), token.as_bytes()) {
            return Err(AuthError::WrongToken);
        }
        let missing: Vec<String> = plan
            .items
            .iter()
            .filter(|i| i.needs_ack() && !acknowledged.contains(&i.id))
            .map(|i| i.path.clone())
            .collect();
        if !missing.is_empty() {
            return Err(AuthError::NotAcknowledged(missing));
        }
        Ok(guard.take().unwrap())
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Re-checks every item on disk right before execution (spec: re-validation).
/// Returns the items still safe to process and the ones dropped, with why.
pub fn revalidate(plan: &Plan, floor: &Floor) -> (Vec<PlanItem>, Vec<Dropped>) {
    let root = canonical(&plan.scan_root);
    let mut keep = Vec::new();
    let mut dropped = Vec::new();
    for item in &plan.items {
        let path = Path::new(&item.path);
        match check(path, item, &plan.scan_root, root.as_deref(), floor) {
            Ok(()) => keep.push(item.clone()),
            Err(reason) => dropped.push(Dropped { path: item.path.clone(), reason }),
        }
    }
    (keep, dropped)
}

fn check(path: &Path, item: &PlanItem, scan_root: &Path, canonical_root: Option<&Path>, floor: &Floor) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| "No longer exists — skipped".to_string())?;
    if is_link(&meta) && !item.was_link {
        return Err("Changed since scan — skipped".into());
    }
    // An ancestor swapped for a junction would send the path somewhere else.
    if !item.was_link {
        if let (Some(root), Ok(rel)) = (canonical_root, path.strip_prefix(scan_root)) {
            let expected = root.join(rel);
            let actual = canonical(path).ok_or("Changed since scan — skipped")?;
            if !same_path(&expected, &actual) {
                return Err("Changed since scan — skipped".into());
            }
        }
    }
    let normalized = rules::normalize_path(path);
    if floor.check(&normalized) != Protection::None {
        return Err("Now a protected location — skipped".into());
    }
    if path.parent().is_none() || path.components().count() <= 1 {
        return Err("Sweep never deletes a drive root".into());
    }
    Ok(())
}

fn canonical(path: &Path) -> Option<PathBuf> {
    let p = std::fs::canonicalize(path).ok()?;
    let s = p.to_string_lossy();
    Some(PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s)))
}

fn same_path(a: &Path, b: &Path) -> bool {
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    if cfg!(windows) { a.eq_ignore_ascii_case(&b) } else { a == b }
}

/// Symlinks and junctions. On Windows `is_symlink` covers every
/// name-surrogate reparse point (symlinks, junctions, mount points) but not
/// OneDrive placeholders, which are ordinary items here.
pub fn is_link(meta: &std::fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Convenience for callers holding only a session.
pub fn floor_for(env: &dyn rules::Env) -> Floor {
    classify::Floor::new(env)
}

#[cfg(test)]
mod tests;
