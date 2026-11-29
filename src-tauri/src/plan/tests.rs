use std::fs;
use std::sync::Arc;

use super::*;
use crate::platform;
use crate::rules::tests::{rule, FakeEnv};
use crate::rules::{RuleSet, SystemEnv, Tier};
use crate::scan::{self, ScanOptions, ScanTree};

/// A synthetic C:\ session (paths need not exist) for plan-building tests.
fn session() -> Session {
    let mut temp = rule("temp", Tier::Safe, &["%TEMP%"]);
    temp.contents_only = true;
    let mut avd = rule("avd", Tier::Caution, &["~/.android/avd"]);
    avd.if_removed = "Your emulators are gone.".into();
    let rules = RuleSet::from_rules(vec![temp, avd], "windows", &FakeEnv).unwrap();
    let tree = ScanTree::from_listing(
        r"C:\",
        &[
            ("Users/alex/AppData/Local/Temp/a/x.bin", 3_000_000),
            ("Users/alex/AppData/Local/Temp/b.bin", 2_000_000),
            ("Users/alex/.android/avd/pixel.img", 8_000_000),
            ("Users/alex/Videos/old.mkv", 9_000_000),
            ("Windows/System32/kernel32.dll", 2_000_000),
        ],
        &[],
    );
    Session::new(tree, rules, &FakeEnv)
}

fn id(s: &Session, path: &str) -> NodeId {
    s.tree.find(Path::new(path)).unwrap_or_else(|| panic!("{path}"))
}

#[test]
fn plan_collapses_nested_selection_and_drops_protected() {
    let s = session();
    let temp = id(&s, r"C:\Users\alex\AppData\Local\Temp");
    let inner = id(&s, r"C:\Users\alex\AppData\Local\Temp\a");
    let kernel = id(&s, r"C:\Windows\System32\kernel32.dll");
    let plan = create(&s, &[inner, temp, kernel], Destination::RecycleBin);
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].id, temp);
    assert!(plan.items[0].contents_only);
    // Cleaned child by child, so the Recycle Bin check uses the biggest child.
    assert_eq!(plan.items[0].largest_part, 3_000_000);
    assert_eq!(plan.total, 5_000_000);
    assert_eq!(plan.dropped.len(), 1);
    assert!(plan.dropped[0].path.contains("kernel32"));
}

#[test]
fn unknown_items_are_reviewed_as_caution() {
    let s = session();
    let mkv = id(&s, r"C:\Users\alex\Videos\old.mkv");
    let plan = create(&s, &[mkv], Destination::RecycleBin);
    assert_eq!(plan.items[0].tier, "CAUTION");
    assert!(plan.items[0].unknown);
    assert!(plan.items[0].needs_ack());
}

#[test]
fn tokens_are_random_and_long() {
    let s = session();
    let a = create(&s, &[], Destination::RecycleBin).token;
    let b = create(&s, &[], Destination::RecycleBin).token;
    assert_eq!(a.len(), 32);
    assert_ne!(a, b);
}

#[test]
fn authorize_requires_the_current_token_once() {
    let s = session();
    let temp = id(&s, r"C:\Users\alex\AppData\Local\Temp");
    let pending = Pending::default();
    assert_eq!(pending.authorize("anything", &[]).unwrap_err(), AuthError::NoPlan);

    let plan = create(&s, &[temp], Destination::RecycleBin);
    let token = plan.token.clone();
    pending.set(plan);
    assert_eq!(pending.authorize("wrong", &[]).unwrap_err(), AuthError::WrongToken);
    assert!(pending.authorize(&token, &[]).is_ok());
    // Single use.
    assert_eq!(pending.authorize(&token, &[]).unwrap_err(), AuthError::NoPlan);
}

#[test]
fn a_new_plan_invalidates_the_old_token() {
    let s = session();
    let pending = Pending::default();
    let old = create(&s, &[], Destination::RecycleBin);
    let old_token = old.token.clone();
    pending.set(old);
    pending.set(create(&s, &[], Destination::RecycleBin));
    assert_eq!(pending.authorize(&old_token, &[]).unwrap_err(), AuthError::WrongToken);
}

#[test]
fn caution_items_need_acknowledgement() {
    let s = session();
    let avd = id(&s, r"C:\Users\alex\.android\avd");
    let mkv = id(&s, r"C:\Users\alex\Videos\old.mkv");
    let temp = id(&s, r"C:\Users\alex\AppData\Local\Temp");
    let pending = Pending::default();
    let plan = create(&s, &[avd, mkv, temp], Destination::RecycleBin);
    let token = plan.token.clone();
    pending.set(plan);
    match pending.authorize(&token, &[avd]) {
        Err(AuthError::NotAcknowledged(paths)) => {
            assert_eq!(paths.len(), 1);
            assert!(paths[0].ends_with("old.mkv"));
        }
        other => panic!("expected NotAcknowledged, got {other:?}"),
    }
    // A failed attempt does not consume the plan.
    assert!(pending.authorize(&token, &[avd, mkv]).is_ok());
}

// --- Re-validation against the real disk --------------------------------

fn real_session(root: &Path) -> Session {
    let rules = RuleSet::from_rules(vec![], "windows", &SystemEnv).unwrap();
    let tree = scan::scan(platform::current(), root, &ScanOptions::default(), &Arc::new(scan::Progress::default()), |_| {});
    Session::new(tree, rules, &SystemEnv)
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![1u8; bytes]).unwrap();
}

#[test]
fn revalidate_drops_missing_items() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("gone/f.bin"), 2_000_000);
    write(&dir.path().join("kept/f.bin"), 2_000_000);
    let s = real_session(dir.path());
    let gone = s.tree.find(&dir.path().join("gone")).unwrap();
    let kept = s.tree.find(&dir.path().join("kept")).unwrap();
    let plan = create(&s, &[gone, kept], Destination::RecycleBin);
    fs::remove_dir_all(dir.path().join("gone")).unwrap();
    let (keep, dropped) = revalidate(&plan, &Floor::new(&SystemEnv));
    assert_eq!(keep.len(), 1);
    assert!(keep[0].path.ends_with("kept"));
    assert_eq!(dropped[0].reason, "No longer exists — skipped");
}

#[cfg(windows)]
#[test]
fn revalidate_drops_a_folder_swapped_for_a_junction() {
    let dir = tempfile::tempdir().unwrap();
    let precious = tempfile::tempdir().unwrap();
    write(&precious.path().join("thesis.docx"), 10);
    let victim = dir.path().join("cache");
    write(&victim.join("f.bin"), 2_000_000);
    let s = real_session(dir.path());
    let id = s.tree.find(&victim).unwrap();
    let plan = create(&s, &[id], Destination::RecycleBin);

    // After review, the folder is replaced by a junction to precious data.
    fs::remove_dir_all(&victim).unwrap();
    let out = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&victim).arg(precious.path()).output().unwrap();
    assert!(out.status.success());

    let (keep, dropped) = revalidate(&plan, &Floor::new(&SystemEnv));
    assert!(keep.is_empty());
    assert_eq!(dropped[0].reason, "Changed since scan — skipped");
    assert!(precious.path().join("thesis.docx").exists());
}

#[cfg(windows)]
#[test]
fn revalidate_drops_items_under_a_parent_swapped_for_a_junction() {
    let dir = tempfile::tempdir().unwrap();
    let precious = tempfile::tempdir().unwrap();
    write(&precious.path().join("inner/thesis.docx"), 10);
    write(&dir.path().join("parent/inner/f.bin"), 2_000_000);
    let s = real_session(dir.path());
    let id = s.tree.find(&dir.path().join("parent/inner")).unwrap();
    let plan = create(&s, &[id], Destination::RecycleBin);

    fs::remove_dir_all(dir.path().join("parent")).unwrap();
    let out = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(dir.path().join("parent")).arg(precious.path()).output().unwrap();
    assert!(out.status.success());

    let (keep, dropped) = revalidate(&plan, &Floor::new(&SystemEnv));
    assert!(keep.is_empty(), "{keep:?}");
    assert_eq!(dropped[0].reason, "Changed since scan — skipped");
}
