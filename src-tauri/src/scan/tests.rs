use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;
use crate::platform;

const MB: usize = 1024 * 1024;

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![1u8; bytes]).unwrap();
}

/// a/            2 MB file + small file
/// a/b/          3 MB file
/// c/            empty
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/big.bin"), 2 * MB);
    write(&dir.path().join("a/small.txt"), 100);
    write(&dir.path().join("a/b/bigger.bin"), 3 * MB);
    fs::create_dir_all(dir.path().join("c")).unwrap();
    dir
}

fn find<'a>(tree: &'a ScanTree, rel: &str) -> &'a Node {
    let id = tree.find(&tree.root_path.join(rel)).unwrap_or_else(|| panic!("{rel} not in tree"));
    tree.node(id)
}

#[test]
fn folder_size_includes_descendants() {
    let dir = fixture();
    let tree = scan_quiet(platform::current(), dir.path());
    let a = find(&tree, "a");
    let b = find(&tree, "a/b");
    assert!(b.size >= (3 * MB) as u64);
    assert!(a.size >= (5 * MB) as u64);
    assert_eq!(a.files, 3);
    assert_eq!(tree.root().size, a.size);
    assert!(!tree.partial);
}

#[test]
fn small_files_are_aggregated_and_big_files_get_nodes() {
    let dir = fixture();
    let tree = scan_quiet(platform::current(), dir.path());
    let a = find(&tree, "a");
    assert_eq!(a.small_files, 1);
    let big = find(&tree, "a/big.bin");
    assert_eq!(big.kind, NodeKind::File);
    assert!(tree.find(&dir.path().join("a/small.txt")).is_none());
}

#[test]
fn children_are_sorted_largest_first() {
    let dir = fixture();
    let tree = scan_quiet(platform::current(), dir.path());
    let sizes: Vec<u64> = tree.root().children.iter().map(|&c| tree.node(c).size).collect();
    let mut sorted = sizes.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(sizes, sorted);
}

#[test]
fn hard_links_are_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("one/data.bin"), 4 * MB);
    fs::create_dir_all(dir.path().join("two")).unwrap();
    fs::hard_link(dir.path().join("one/data.bin"), dir.path().join("two/data.bin")).unwrap();
    let tree = scan_quiet(platform::current(), dir.path());
    let total = tree.root().size;
    assert!(total >= (4 * MB) as u64 && total < (5 * MB) as u64, "total {total}");
}

#[cfg(windows)]
fn junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(status.status.success(), "mklink failed: {status:?}");
}

#[cfg(windows)]
#[test]
fn junctions_are_listed_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("huge.bin"), 6 * MB);
    write(&dir.path().join("real/f.bin"), 2 * MB);
    junction(&dir.path().join("link"), outside.path());
    let tree = scan_quiet(platform::current(), dir.path());
    let link = find(&tree, "link");
    assert_eq!(link.kind, NodeKind::Link);
    assert_eq!(link.size, 0);
    assert!(tree.root().size < (3 * MB) as u64, "followed the junction: {}", tree.root().size);
}

#[cfg(windows)]
#[test]
fn unreadable_folders_are_reported_and_scan_continues() {
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    write(&locked.join("secret.bin"), MB);
    write(&dir.path().join("open/f.bin"), 2 * MB);
    let user = std::env::var("USERNAME").unwrap();
    let deny = Command::new("icacls").arg(&locked).args(["/deny", &format!("{user}:(RX)")]).output().unwrap();
    assert!(deny.status.success(), "{deny:?}");

    let tree = scan_quiet(platform::current(), dir.path());

    let _ = Command::new("icacls").arg(&locked).args(["/remove:d", &user]).output();
    assert_eq!(find(&tree, "locked").kind, NodeKind::Inaccessible);
    assert_eq!(tree.inaccessible, 1);
    assert!(find(&tree, "open").size >= (2 * MB) as u64);
}

#[test]
fn cancel_before_start_returns_partial_root() {
    let dir = fixture();
    let progress = Arc::new(Progress::default());
    progress.cancel();
    let tree = scan(platform::current(), dir.path(), &ScanOptions::default(), &progress, |_| {});
    assert!(tree.partial);
    assert_eq!(tree.nodes.len(), 1);
}

#[test]
fn cancel_mid_scan_stops_within_two_seconds() {
    // A real, large, read-only tree.
    let root = std::env::var("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|_| "/usr".into());
    let progress = Arc::new(Progress::default());
    let canceller = progress.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        canceller.cancel();
    });
    // Its own thread pool, as in the app: other tests' scans running in
    // parallel would otherwise queue ahead of this one's remaining work.
    let pool = rayon::ThreadPoolBuilder::new().build().unwrap();
    let started = Instant::now();
    let tree = pool.install(|| scan(platform::current(), &root, &ScanOptions::default(), &progress, |_| {}));
    let took = started.elapsed();
    assert!(took < Duration::from_millis(2300), "took {took:?}");
    // On a fast machine the scan can finish before the cancel lands.
    if tree.partial {
        assert!(tree.nodes.len() >= 1);
    }
}

#[test]
fn progress_is_reported() {
    let dir = fixture();
    let progress = Arc::new(Progress::default());
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = seen.clone();
    // Slow platform so at least one tick happens.
    struct Slow;
    impl crate::platform::Platform for Slow {
        fn drives(&self) -> Vec<crate::platform::Drive> { vec![] }
        fn read_dir(&self, p: &Path) -> std::io::Result<Vec<crate::platform::RawEntry>> {
            std::thread::sleep(Duration::from_millis(200));
            platform::current().read_dir(p)
        }
        fn trash(&self, _: &[std::path::PathBuf]) -> Vec<std::io::Result<()>> { vec![] }
        fn reveal(&self, _: &Path) -> std::io::Result<()> { Ok(()) }
        fn open_uri(&self, _: &str) -> std::io::Result<()> { Ok(()) }
        fn os(&self) -> &'static str { "test" }
    }
    scan(&Slow, dir.path(), &ScanOptions::default(), &progress, move |s| sink.lock().unwrap().push(s));
    let seen = seen.lock().unwrap();
    assert!(!seen.is_empty(), "no progress ticks");
    assert!(seen.iter().any(|s| s.items > 0));
}

/// Path -> (len, modified, contents hash) for every entry under `root`.
fn snapshot(root: &Path) -> BTreeMap<String, (u64, u128, u64)> {
    use std::hash::{Hash, Hasher};
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let meta = fs::symlink_metadata(entry.path()).unwrap();
            let mtime = meta.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            if meta.is_file() {
                fs::read(entry.path()).unwrap().hash(&mut hasher);
            } else if meta.is_dir() {
                stack.push(entry.path());
            }
            out.insert(entry.path().to_string_lossy().into_owned(), (meta.len(), mtime, hasher.finish()));
        }
    }
    out
}

#[test]
fn scanning_never_modifies_the_disk() {
    let dir = fixture();
    let before = snapshot(dir.path());
    let _ = scan_quiet(platform::current(), dir.path());
    assert_eq!(before, snapshot(dir.path()));
}
