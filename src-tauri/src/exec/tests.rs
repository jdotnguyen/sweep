use std::fs;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use super::*;

const MB: usize = 1024 * 1024;

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

fn item(path: &Path, size: u64) -> PlanItem {
    PlanItem {
        id: 1,
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        size,
        tier: "SAFE".into(),
        unknown: false,
        rule_name: None,
        if_removed: None,
        restore: Some("Rebuilt automatically.".into()),
        needs_admin: false,
        contents_only: false,
        was_link: false,
        largest_part: size,
        bypasses_bin: false,
    }
}

fn platform() -> &'static dyn Platform {
    platform::current()
}

/// Serializes tests that touch the real Recycle Bin.
static BIN: Mutex<()> = Mutex::new(());

#[cfg(windows)]
#[test]
fn recycle_bin_receives_the_item() {
    let _guard = BIN.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join(format!("sweep-test-{}", std::process::id()));
    write(&victim.join("data.bin"), 2 * MB);
    let stop = AtomicBool::new(false);
    let result = process(platform(), &item(&victim, 2 * MB as u64), Destination::RecycleBin, &stop);
    assert_eq!(result.status, Status::Removed, "{result:?}");
    assert!(result.freed >= 2 * MB as u64);
    assert!(!victim.exists());

    // It is in the bin, and can be restored from there; then clean it up.
    let in_bin: Vec<_> = trash::os_limited::list()
        .unwrap()
        .into_iter()
        .filter(|t| t.original_path() == victim)
        .collect();
    // CI runners (GitHub's Windows images) have no usable per-user Recycle
    // Bin, so Windows deletes immediately there. The full check runs on
    // real desktops; docs/testing.md section C covers restoring by hand.
    if in_bin.is_empty() && std::env::var_os("CI").is_some() {
        eprintln!("note: no Recycle Bin on this CI runner; skipped the bin listing check");
        return;
    }
    assert_eq!(in_bin.len(), 1, "not found in the Recycle Bin");
    trash::os_limited::purge_all(in_bin).unwrap();
}

#[test]
fn permanent_delete_removes_item() {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("cache");
    write(&victim.join("a/b.bin"), MB);
    let stop = AtomicBool::new(false);
    let result = process(platform(), &item(&victim, MB as u64), Destination::Permanent, &stop);
    assert_eq!(result.status, Status::Removed);
    assert!(!victim.exists());
}

#[cfg(windows)]
#[test]
fn permanent_delete_never_enters_a_junction() {
    let dir = tempfile::tempdir().unwrap();
    let precious = tempfile::tempdir().unwrap();
    write(&precious.path().join("thesis.docx"), 10);
    let victim = dir.path().join("cache");
    write(&victim.join("junk.bin"), MB);
    let out = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(victim.join("docs-link"))
        .arg(precious.path())
        .output()
        .unwrap();
    assert!(out.status.success());
    let stop = AtomicBool::new(false);
    let result = process(platform(), &item(&victim, MB as u64), Destination::Permanent, &stop);
    assert_eq!(result.status, Status::Removed, "{result:?}");
    assert!(!victim.exists());
    assert!(precious.path().join("thesis.docx").exists(), "junction target was touched");
}

#[test]
fn contents_only_keeps_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let temp = dir.path().join("Temp");
    write(&temp.join("one.tmp"), MB);
    write(&temp.join("sub/two.tmp"), MB);
    let mut it = item(&temp, 2 * MB as u64);
    it.contents_only = true;
    let stop = AtomicBool::new(false);
    let result = process(platform(), &it, Destination::Permanent, &stop);
    assert_eq!(result.status, Status::Removed);
    assert!(temp.is_dir(), "the folder itself must stay");
    assert_eq!(fs::read_dir(&temp).unwrap().count(), 0);
}

#[cfg(windows)]
fn hold_open(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    // No sharing at all: nobody else may read, write or delete it.
    fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap()
}

#[cfg(windows)]
#[test]
fn locked_files_are_skipped_and_the_rest_is_cleaned() {
    let _guard = BIN.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let temp = dir.path().join("Temp");
    write(&temp.join("free.tmp"), MB);
    write(&temp.join("locked.tmp"), MB);
    let _lock = hold_open(&temp.join("locked.tmp"));
    let mut it = item(&temp, 2 * MB as u64);
    it.contents_only = true;
    let stop = AtomicBool::new(false);
    let result = process(platform(), &it, Destination::Permanent, &stop);
    assert_eq!(result.status, Status::Partial, "{result:?}");
    assert_eq!(result.skipped_count, 1);
    assert_eq!(result.skips[0].reason, "In use");
    assert!(result.skips[0].path.ends_with("locked.tmp"));
    assert!(!temp.join("free.tmp").exists());
}

#[cfg(windows)]
#[test]
fn a_locked_single_file_is_reported_in_use() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("big.iso");
    write(&f, MB);
    let _lock = hold_open(&f);
    let stop = AtomicBool::new(false);
    let result = process(platform(), &item(&f, MB as u64), Destination::Permanent, &stop);
    assert_eq!(result.status, Status::Skipped);
    assert_eq!(result.skips[0].reason, "In use");
    assert!(f.exists());
}

#[test]
fn stop_leaves_remaining_items_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let paths: Vec<_> = (0..5).map(|i| dir.path().join(format!("item{i}"))).collect();
    for p in &paths {
        write(&p.join("f.bin"), 1000);
    }
    let items: Vec<PlanItem> = paths.iter().map(|p| item(p, 1000)).collect();
    let stop = AtomicBool::new(false);
    let seen = Mutex::new(0);
    let outcome = run(platform(), &items, Destination::Permanent, vec![], &NoElevation, &stop, &|p| {
        // Stop once two items are done.
        if p.done == 2 {
            stop.store(true, Ordering::Relaxed);
        }
        *seen.lock().unwrap() += 1;
    });
    assert!(outcome.stopped);
    assert_eq!(outcome.removed, 2);
    assert_eq!(outcome.not_started, 3);
    assert!(!paths[0].exists() && !paths[1].exists());
    assert!(paths[2..].iter().all(|p| p.exists()));
    assert!(*seen.lock().unwrap() >= 3);
}

#[test]
fn admin_items_without_elevation_are_skipped_with_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("wintemp");
    write(&p.join("f.bin"), 1000);
    let mut it = item(&p, 1000);
    it.needs_admin = true;
    let stop = AtomicBool::new(false);
    let outcome = run(platform(), &[it], Destination::Permanent, vec![], &NoElevation, &stop, &|_| {});
    if is_elevated() {
        assert_eq!(outcome.removed, 1);
    } else {
        assert_eq!(outcome.skipped, 1);
        assert_eq!(outcome.items[0].skips[0].reason, "Needs administrator permission");
        assert!(p.exists());
    }
}

#[test]
fn reasons_are_plain_language() {
    assert_eq!(reason(&io::Error::from_raw_os_error(32)), "In use");
    assert_eq!(reason(&io::Error::from_raw_os_error(5)), "Permission denied");
    assert_eq!(reason(&io::Error::other("The process cannot access the file because it is being used by another process.")), "In use");
}
