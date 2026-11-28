use std::fs;

use super::*;
use crate::platform;
use crate::rules::tests::rule;
use crate::rules::{SystemEnv, Tier};

/// Rules where one temp folder needs admin; everything else does not.
fn rules_with_admin(admin_root: &Path) -> RuleSet {
    struct Env1(String);
    impl Env for Env1 {
        fn anchor(&self, anchor: &str) -> Option<String> {
            if anchor == "%TEMP%" { Some(self.0.clone()) } else { SystemEnv.anchor(anchor) }
        }
    }
    let mut admin = rule("admin-cache", Tier::Safe, &["%TEMP%/admin-cache"]);
    admin.needs_admin = true;
    admin.contents_only = true;
    let normal = rule("normal-cache", Tier::Safe, &["%TEMP%/normal-cache"]);
    RuleSet::from_rules(vec![admin, normal], "windows", &Env1(admin_root.to_string_lossy().into_owned())).unwrap()
}

fn canonical_tempdir() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let c = fs::canonicalize(dir.path()).unwrap();
    let c = std::path::PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    (dir, c)
}

#[test]
fn accepts_only_paths_of_admin_rules_and_takes_contents_only_from_the_rule() {
    let (_d, root) = canonical_tempdir();
    fs::create_dir_all(root.join("admin-cache")).unwrap();
    fs::create_dir_all(root.join("normal-cache")).unwrap();
    fs::create_dir_all(root.join("documents")).unwrap();
    let rules = rules_with_admin(&root);
    let floor = Floor::new(&SystemEnv);
    assert_eq!(check_path(&root.join("admin-cache"), &rules, &floor), Ok(true));
    assert!(check_path(&root.join("normal-cache"), &rules, &floor).unwrap_err().contains("does not allow administrator"));
    assert_eq!(check_path(&root.join("documents"), &rules, &floor).unwrap_err(), "not covered by a rule");
    assert_eq!(check_path(&root.join("missing"), &rules, &floor).unwrap_err(), "does not exist");
    assert_eq!(check_path(Path::new("relative\\path"), &rules, &floor).unwrap_err(), "not a plain absolute path");
}

#[cfg(windows)]
#[test]
fn refuses_system_paths_and_links() {
    let rules = RuleSet::load("windows", &SystemEnv).unwrap();
    let floor = Floor::new(&SystemEnv);
    let system32 = std::path::PathBuf::from(std::env::var("WINDIR").unwrap()).join("System32");
    assert_eq!(check_path(&system32, &rules, &floor).unwrap_err(), "protected system location");

    // A junction named like an admin location must not pass.
    let (_d, root) = canonical_tempdir();
    let target = root.join("target");
    fs::create_dir_all(&target).unwrap();
    let rules = rules_with_admin(&root);
    let link = root.join("admin-cache");
    let out = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&target).output().unwrap();
    assert!(out.status.success());
    assert_eq!(check_path(&link, &rules, &floor).unwrap_err(), "path goes through a link");
}

#[cfg(windows)]
#[test]
fn windows_temp_is_an_admin_cleaning_location() {
    let rules = RuleSet::load("windows", &SystemEnv).unwrap();
    let floor = Floor::new(&SystemEnv);
    let wintemp = std::path::PathBuf::from(std::env::var("WINDIR").unwrap()).join("Temp");
    assert_eq!(check_path(&wintemp, &rules, &floor), Ok(true));
}

#[test]
fn unknown_operations_and_fields_are_rejected() {
    assert!(serde_json::from_str::<Request>(r#"{"op":"run-command","nonce":"x","cmd":"format c:"}"#).is_err());
    assert!(serde_json::from_str::<Request>(r#"{"op":"dism-cleanup","nonce":"x","extra":1}"#).is_err());
    assert!(serde_json::from_str::<Request>(r#"{"op":"dism-cleanup","nonce":"x"}"#).is_ok());
}

fn plan_item(path: &Path, contents_only: bool) -> PlanItem {
    PlanItem {
        id: 1,
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        size: 10,
        tier: "SAFE".into(),
        unknown: false,
        rule_name: None,
        if_removed: None,
        restore: None,
        needs_admin: true,
        contents_only,
        largest_part: 10,
        was_link: false,
        bypasses_bin: false,
    }
}

#[test]
fn handle_cleans_allowed_paths_and_refuses_the_rest() {
    let (_d, root) = canonical_tempdir();
    fs::create_dir_all(root.join("admin-cache")).unwrap();
    fs::write(root.join("admin-cache/a.tmp"), b"x").unwrap();
    fs::create_dir_all(root.join("documents")).unwrap();
    fs::write(root.join("documents/thesis.docx"), b"precious").unwrap();
    let rules = rules_with_admin(&root);
    let floor = Floor::new(&SystemEnv);
    // The request claims "not contents only" and asks for documents too.
    let request = Request::Clean {
        nonce: "n".into(),
        destination: Destination::Permanent,
        items: vec![plan_item(&root.join("admin-cache"), false), plan_item(&root.join("documents"), false)],
    };
    let mut replies = Vec::new();
    handle(request, platform::current(), &rules, &floor, &mut |r| replies.push(r));
    let Reply::Results { results } = &replies[0] else { panic!("{replies:?}") };
    assert_eq!(results[0].status, exec::Status::Removed);
    // The rule says contents only, so the folder itself stays.
    assert!(root.join("admin-cache").is_dir());
    assert!(!root.join("admin-cache/a.tmp").exists());
    assert_eq!(results[1].status, exec::Status::Skipped);
    assert!(results[1].skips[0].reason.starts_with("Refused by the administrator helper"));
    assert!(root.join("documents/thesis.docx").exists());
}
