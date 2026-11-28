//! The real helper program over the real pipe, launched without elevation
//! (no UAC prompt in tests). Checks the protocol and its refusals.

#![cfg(windows)]

use std::path::Path;

use sweep_lib::elevate::windows::exchange_unelevated;
use sweep_lib::elevate::{Reply, Request};
use sweep_lib::exec::Status;
use sweep_lib::plan::{Destination, PlanItem};

fn helper() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sweep-helper"))
}

fn item(path: &str) -> PlanItem {
    PlanItem {
        id: 1,
        name: "x".into(),
        path: path.into(),
        size: 1,
        tier: "SAFE".into(),
        unknown: false,
        rule_name: None,
        if_removed: None,
        restore: None,
        needs_admin: true,
        contents_only: false,
        largest_part: 1,
        was_link: false,
        bypasses_bin: false,
    }
}

#[test]
fn helper_refuses_paths_outside_admin_rules() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("keep.txt"), b"keep").unwrap();
    let documents = std::env::var("USERPROFILE").unwrap() + r"\Documents";
    let system32 = std::env::var("WINDIR").unwrap() + r"\System32";
    let mut replies = Vec::new();
    exchange_unelevated(
        helper(),
        |nonce| Request::Clean {
            nonce,
            destination: Destination::Permanent,
            items: vec![item(&dir.path().to_string_lossy()), item(&documents), item(&system32)],
        },
        &mut |r| replies.push(r),
    )
    .expect("exchange");
    let Some(Reply::Results { results }) = replies.into_iter().next() else { panic!("no results") };
    assert_eq!(results.len(), 3);
    for r in &results {
        assert_eq!(r.status, Status::Skipped, "{r:?}");
        assert!(r.skips[0].reason.starts_with("Refused by the administrator helper"), "{r:?}");
    }
    assert!(dir.path().join("keep.txt").exists());
}

#[test]
fn helper_rejects_a_wrong_nonce() {
    let mut replies = Vec::new();
    exchange_unelevated(helper(), |_nonce| Request::DismCleanup { nonce: "forged".into() }, &mut |r| replies.push(r))
        .expect("exchange");
    assert!(matches!(&replies[..], [Reply::Refused { .. }]), "{replies:?}");
}
