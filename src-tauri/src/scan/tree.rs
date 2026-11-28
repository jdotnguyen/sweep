//! The scan result: an arena of nodes with parent links.

use std::path::PathBuf;
use std::time::Duration;

pub type NodeId = u32;

/// The scanned folder itself is always node 0.
pub const ROOT: NodeId = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Dir,
    File,
    /// A link (symlink, junction, mount point). Listed, never followed.
    Link,
    /// A folder Sweep could not read.
    Inaccessible,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub name: Box<str>,
    pub parent: Option<NodeId>,
    pub kind: NodeKind,
    /// Allocated bytes of everything beneath (or of the file itself).
    pub size: u64,
    /// Number of files beneath (1 for a file node).
    pub files: u64,
    /// Newest modification time beneath, Unix seconds.
    pub modified: u64,
    /// Files below the size threshold directly in this folder, summed.
    pub small_bytes: u64,
    pub small_files: u64,
    /// Which of the scan's marker names sit directly in this folder.
    pub markers: u32,
    /// Children, largest first.
    pub children: Vec<NodeId>,
}

impl Node {
    pub fn leaf(name: String, parent: NodeId, kind: NodeKind, size: u64, modified: u64) -> Self {
        Self {
            name: name.into_boxed_str(),
            parent: Some(parent),
            kind,
            size,
            files: u64::from(kind == NodeKind::File),
            modified,
            small_bytes: 0,
            small_files: 0,
            markers: 0,
            children: Vec::new(),
        }
    }

    pub fn is_dir(&self) -> bool {
        matches!(self.kind, NodeKind::Dir | NodeKind::Inaccessible)
    }
}

#[derive(Debug, Clone)]
pub struct ScanTree {
    pub root_path: PathBuf,
    pub nodes: Vec<Node>,
    /// True when the scan was cancelled before it finished.
    pub partial: bool,
    pub inaccessible: u64,
    pub elapsed: Duration,
}

impl ScanTree {
    pub fn new(root_path: PathBuf, partial: bool, elapsed: Duration) -> Self {
        Self { root_path, nodes: Vec::new(), partial, inaccessible: 0, elapsed }
    }

    pub(super) fn push(&mut self, node: Node) -> NodeId {
        self.nodes.push(node);
        (self.nodes.len() - 1) as NodeId
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id as usize]
    }

    pub fn root(&self) -> &Node {
        self.node(ROOT)
    }

    /// The full path of a node.
    pub fn path(&self, id: NodeId) -> PathBuf {
        let mut names = Vec::new();
        let mut current = Some(id);
        while let Some(node_id) = current {
            if node_id == ROOT {
                break;
            }
            let node = self.node(node_id);
            names.push(&*node.name);
            current = node.parent;
        }
        let mut path = self.root_path.clone();
        for name in names.iter().rev() {
            path.push(name);
        }
        path
    }

    /// Builds a tree from a listing, for tests and fixtures. Each entry is a
    /// path relative to `root` (`/`-separated) and a size; a path ending in
    /// `/` is a folder. A file whose name is in `markers` is recorded as a
    /// marker on its folder (and, like a small file, gets no node).
    pub fn from_listing(root: &str, entries: &[(&str, u64)], markers: &[String]) -> ScanTree {
        let mut tree = ScanTree::new(PathBuf::from(root), false, Duration::ZERO);
        tree.push(Node {
            name: root.into(),
            parent: None,
            kind: NodeKind::Dir,
            size: 0,
            files: 0,
            modified: 0,
            small_bytes: 0,
            small_files: 0,
            markers: 0,
            children: Vec::new(),
        });
        for (rel, size) in entries {
            let is_dir = rel.ends_with('/');
            let parts: Vec<&str> = rel.trim_end_matches('/').split('/').collect();
            let mut current = ROOT;
            for (i, part) in parts.iter().enumerate() {
                let last = i == parts.len() - 1;
                let existing = tree.node(current).children.iter().copied().find(|&c| &*tree.node(c).name == *part);
                current = match existing {
                    Some(c) => c,
                    None if last && !is_dir => {
                        if let Some(bit) = markers.iter().position(|m| m.eq_ignore_ascii_case(part)) {
                            tree.nodes[current as usize].markers |= 1 << bit;
                            tree.nodes[current as usize].small_files += 1;
                            break;
                        }
                        let id = tree.push(Node::leaf(part.to_string(), current, NodeKind::File, *size, 0));
                        tree.nodes[current as usize].children.push(id);
                        id
                    }
                    None => {
                        let mut dir = Node::leaf(part.to_string(), current, NodeKind::Dir, 0, 0);
                        dir.files = 0;
                        let id = tree.push(dir);
                        tree.nodes[current as usize].children.push(id);
                        id
                    }
                };
            }
        }
        fn total(tree: &mut ScanTree, id: NodeId) -> (u64, u64) {
            let children = tree.node(id).children.clone();
            let (mut size, mut files) = (tree.node(id).small_bytes, tree.node(id).small_files);
            if tree.node(id).kind == NodeKind::File {
                return (tree.node(id).size, 1);
            }
            for c in children {
                let (s, f) = total(tree, c);
                size += s;
                files += f;
            }
            let node = &mut tree.nodes[id as usize];
            node.size = size;
            node.files = files;
            (size, files)
        }
        total(&mut tree, ROOT);
        tree
    }

    /// Finds a node by its path relative to the root (case-insensitive on Windows).
    pub fn find(&self, path: &std::path::Path) -> Option<NodeId> {
        let rel = path.strip_prefix(&self.root_path).ok()?;
        let mut current = ROOT;
        for part in rel.components() {
            let part = part.as_os_str().to_string_lossy();
            current = *self.node(current).children.iter().find(|&&c| {
                let name = &*self.node(c).name;
                if cfg!(windows) { name.eq_ignore_ascii_case(&part) } else { name == part }
            })?;
        }
        Some(current)
    }
}
