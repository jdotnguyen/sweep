use super::*;

/// A Windows-like environment for user "alex".
pub struct FakeEnv;

impl Env for FakeEnv {
    fn anchor(&self, anchor: &str) -> Option<String> {
        Some(
            match anchor {
                "%SYSTEMDRIVE%" => r"C:\",
                "%WINDIR%" => r"C:\Windows",
                "%PROGRAMFILES%" => r"C:\Program Files",
                "%PROGRAMFILES(X86)%" => r"C:\Program Files (x86)",
                "%PROGRAMDATA%" => r"C:\ProgramData",
                "%USERPROFILE%" | "~" => r"C:\Users\alex",
                "%APPDATA%" => r"C:\Users\alex\AppData\Roaming",
                "%LOCALAPPDATA%" => r"C:\Users\alex\AppData\Local",
                "%TEMP%" => r"C:\Users\alex\AppData\Local\Temp",
                _ => return None,
            }
            .to_owned(),
        )
    }
}

pub fn rule(id: &str, tier: Tier, paths: &[&str]) -> Rule {
    Rule {
        id: id.into(),
        name: id.into(),
        os: vec!["windows".into()],
        category: "app-caches".into(),
        tier,
        matcher: Match { paths: paths.iter().map(|p| p.to_string()).collect(), ..Default::default() },
        what: "w".into(),
        creator: "c".into(),
        if_removed: "i".into(),
        restore: "r".into(),
        action: if tier == Tier::Danger { "none".into() } else { "delete".into() },
        sources: vec!["s".into()],
        needs_admin: false,
        contents_only: false,
        item_only: false,
    }
}

fn errors_for(yaml: &str) -> Vec<String> {
    let rules = parse_pack(yaml).expect("parses");
    validate(&[("test.yaml".into(), rules)])
}

const VALID: &str = r#"
- id: chrome-cache
  name: Chrome cache
  os: [windows]
  category: browser-caches
  tier: SAFE
  match:
    paths: ["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"]
  what: Copies of pages.
  creator: Google Chrome
  if_removed: Pages load slower at first.
  restore: Rebuilt automatically.
  action: delete
  sources: ["https://support.google.com/chrome/answer/2392709"]
"#;

#[test]
fn valid_pack_passes() {
    assert_eq!(errors_for(VALID), Vec::<String>::new());
}

#[test]
fn missing_if_removed_is_rejected_by_name() {
    let yaml = VALID.replace("  if_removed: Pages load slower at first.\n", "");
    // serde rejects a missing required field outright, naming it.
    let error = parse_pack(&yaml).unwrap_err();
    assert!(error.contains("if_removed"), "{error}");
    // An empty one is caught by validation, naming rule and field.
    let yaml = VALID.replace("Pages load slower at first.", "\"\"");
    let errors = errors_for(&yaml);
    assert!(errors.iter().any(|e| e.contains("chrome-cache") && e.contains("if_removed")), "{errors:?}");
}

#[test]
fn unknown_field_is_rejected() {
    let yaml = VALID.replace("action: delete", "action: delete\n  colour: red");
    assert!(parse_pack(&yaml).is_err());
}

#[test]
fn dir_name_without_marker_is_rejected() {
    let yaml = VALID.replace(
        r#"paths: ["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"]"#,
        "dir_name: cache",
    );
    let errors = errors_for(&yaml);
    assert!(errors.iter().any(|e| e.contains("requires_sibling")), "{errors:?}");
}

#[test]
fn unanchored_and_too_broad_paths_are_rejected() {
    let yaml = VALID.replace("%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache", "**/Cache");
    assert!(errors_for(&yaml).iter().any(|e| e.contains("must start with")));
    let yaml = VALID.replace("%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache", "%TEMP%/**");
    assert!(errors_for(&yaml).iter().any(|e| e.contains("too broad")));
}

#[test]
fn danger_rule_cannot_delete_and_actions_are_checked() {
    let yaml = VALID.replace("tier: SAFE", "tier: DANGER");
    assert!(errors_for(&yaml).iter().any(|e| e.contains("DANGER")));
    let yaml = VALID.replace("action: delete", "action: native:format-disk");
    assert!(errors_for(&yaml).iter().any(|e| e.contains("action")));
}

#[test]
fn duplicate_ids_are_rejected() {
    let rules = parse_pack(VALID).unwrap();
    let errors = validate(&[("a.yaml".into(), rules.clone()), ("b.yaml".into(), rules)]);
    assert!(errors.iter().any(|e| e.contains("used by another rule")));
}

#[test]
fn bundled_rule_packs_are_valid() {
    let mut packs = Vec::new();
    for (name, text) in embedded_packs() {
        packs.push((name.to_string(), parse_pack(text).unwrap_or_else(|e| panic!("{name}: {e}"))));
    }
    assert!(!packs.is_empty());
    assert_eq!(validate(&packs), Vec::<String>::new());
    RuleSet::load("windows", &FakeEnv).expect("compiles");
}

#[test]
fn expansion_escapes_anchor_and_normalizes() {
    let expanded = expand("%PROGRAMFILES(X86)%/Steam/*", &FakeEnv).unwrap();
    if cfg!(windows) {
        assert_eq!(expanded, "c:/program files (x86)/steam/*");
    }
    assert!(expand("%NOPE%/x", &FakeEnv).is_none());
}

#[test]
fn star_stays_within_one_segment() {
    let set = RuleSet::from_rules(
        vec![rule("cache", Tier::Safe, &["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"])],
        "windows",
        &FakeEnv,
    )
    .unwrap();
    let mut hits = Vec::new();
    set.path_hits(&normalize(r"C:\Users\alex\AppData\Local\Google\Chrome\User Data\Default\Cache"), &mut hits);
    assert_eq!(hits.len(), 1);
    hits.clear();
    set.path_hits(&normalize(r"C:\Users\alex\AppData\Local\Google\Chrome\User Data\a\b\Cache"), &mut hits);
    assert!(hits.is_empty());
}

#[test]
fn most_specific_wins_and_ties_go_cautious() {
    let set = RuleSet::from_rules(
        vec![
            rule("broad", Tier::Caution, &["%LOCALAPPDATA%/*"]),
            rule("chrome", Tier::Safe, &["%LOCALAPPDATA%/Google"]),
            rule("tie-safe", Tier::Safe, &["%LOCALAPPDATA%/Tie"]),
            rule("tie-caution", Tier::Caution, &["%LOCALAPPDATA%/Tie"]),
        ],
        "windows",
        &FakeEnv,
    )
    .unwrap();
    let best = |p: &str| {
        let mut hits = Vec::new();
        set.path_hits(&normalize(p), &mut hits);
        set.best(&hits).map(|i| set.rules[i].id.clone())
    };
    assert_eq!(best(r"C:\Users\alex\AppData\Local\Google").as_deref(), Some("chrome"));
    assert_eq!(best(r"C:\Users\alex\AppData\Local\Other").as_deref(), Some("broad"));
    assert_eq!(best(r"C:\Users\alex\AppData\Local\Tie").as_deref(), Some("tie-caution"));
}

#[test]
fn rules_for_other_oses_are_skipped() {
    let mut mac = rule("mac-only", Tier::Safe, &["~/Library/Caches"]);
    mac.os = vec!["macos".into()];
    let set = RuleSet::from_rules(vec![mac], "windows", &FakeEnv).unwrap();
    assert!(set.rules.is_empty());
}
