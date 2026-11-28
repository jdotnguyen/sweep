use super::*;
use crate::rules::tests::{rule, FakeEnv};
use crate::rules::{Match, Rule};

fn node_modules_rule() -> Rule {
    let mut r = rule("node-modules", Tier::SafeStar, &[]);
    r.category = "developer".into();
    r.matcher = Match {
        paths: vec![],
        dir_name: Some("node_modules".into()),
        requires_sibling: vec!["package.json".into()],
    };
    r.restore = "Run npm install".into();
    r
}

fn rules(extra: Vec<Rule>) -> RuleSet {
    let mut all = vec![
        rule("temp", Tier::Safe, &["%TEMP%"]),
        rule("windows-temp", Tier::Safe, &["%WINDIR%/Temp"]),
        rule("chrome-cache", Tier::Safe, &["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"]),
        rule("chrome-profile", Tier::Caution, &["%LOCALAPPDATA%/Google/Chrome/User Data/*"]),
        node_modules_rule(),
    ];
    all.extend(extra);
    RuleSet::from_rules(all, "windows", &FakeEnv).unwrap()
}

/// Classifies a C:\ listing and returns a lookup by path.
fn classify_listing(set: &RuleSet, entries: &[(&str, u64)]) -> impl Fn(&str) -> (Class, Option<String>) {
    let tree = ScanTree::from_listing(r"C:\", entries, set.markers());
    let floor = Floor::new(&FakeEnv);
    let classes = classify_with(&tree, set, &floor, &ToolAreas::new(&FakeEnv));
    let ids: Vec<String> = set.rules.iter().map(|r| r.id.clone()).collect();
    move |rel: &str| {
        let id = tree.find(&tree.root_path.join(rel.replace('/', "\\"))).unwrap_or_else(|| panic!("{rel} missing"));
        let class = classes.of(id);
        (class, class.rule.map(|r| ids[r as usize].clone()))
    }
}

#[test]
fn name_only_cache_folder_is_unknown() {
    let set = rules(vec![]);
    let get = classify_listing(&set, &[("Users/alex/Documents/cache/notes.docx", 2_000_000)]);
    let (class, rule) = get("Users/alex/Documents/cache");
    assert_eq!(class.tier, None);
    assert_eq!(rule, None);
}

#[test]
fn node_modules_needs_package_json() {
    let set = rules(vec![]);
    let get = classify_listing(
        &set,
        &[
            ("Users/alex/code/app/package.json", 1000),
            ("Users/alex/code/app/node_modules/react/index.js", 2_000_000),
            ("Users/alex/code/app/node_modules/react/node_modules/x/i.js", 2_000_000),
            ("Users/alex/code/app/node_modules/react/package.json", 10),
            ("Users/alex/code/loose/node_modules/a/b.js", 2_000_000),
        ],
    );
    let (class, rule) = get("Users/alex/code/app/node_modules");
    assert_eq!(rule.as_deref(), Some("node-modules"));
    assert_eq!(class.tier, Some(Tier::SafeStar));
    assert!(class.matched_here);
    // Nested node_modules are part of the outer item.
    let (inner, _) = get("Users/alex/code/app/node_modules/react/node_modules");
    assert!(!inner.matched_here);
    // No package.json beside it: not matched.
    assert_eq!(get("Users/alex/code/loose/node_modules").0.tier, None);
}

/// Found on a real machine: app-bundled node_modules matched as projects.
#[test]
fn build_output_rules_skip_program_and_tool_data() {
    let bundled = [
        "Users/alex/AppData/Local/Programs/Microsoft VS Code/abc/resources/app/extensions/copilot",
        "Users/alex/AppData/Roaming/nvm/v22.9.0/node_modules/ember-cli",
        "Users/alex/AppData/Local/Microsoft/TypeScript/6.0",
        "Users/alex/.vscode/extensions/esbenp.prettier-vscode",
        "Program Files/nodejs/node_modules/npm",
    ];
    let mut entries = Vec::new();
    let names: Vec<(String, String)> = bundled
        .iter()
        .map(|b| (format!("{b}/package.json"), format!("{b}/node_modules/dep/index.js")))
        .collect();
    for (pkg, dep) in &names {
        entries.push((pkg.as_str(), 100));
        entries.push((dep.as_str(), 2_000_000));
    }
    // Inside temp, which is already cleanable as a whole.
    entries.push(("Users/alex/AppData/Local/Temp/build-1/package.json", 100));
    entries.push(("Users/alex/AppData/Local/Temp/build-1/node_modules/x/i.js", 2_000_000));
    // A real project inside Documents still matches.
    entries.push(("Users/alex/Documents/Git/app/package.json", 100));
    entries.push(("Users/alex/Documents/Git/app/node_modules/x/i.js", 2_000_000));
    let mut personal = rule("documents", Tier::Caution, &["%USERPROFILE%/Documents"]);
    personal.action = "none".into();
    let set = rules(vec![personal]);
    let get = classify_listing(&set, &entries);
    for b in bundled {
        let (class, rule) = get(&format!("{b}/node_modules"));
        assert_ne!(rule.as_deref(), Some("node-modules"), "{b}/node_modules matched as a project");
        assert!(!class.matched_here || rule.as_deref() != Some("node-modules"));
    }
    let (temp_nm, temp_rule) = get("Users/alex/AppData/Local/Temp/build-1/node_modules");
    assert_eq!(temp_rule.as_deref(), Some("temp"));
    assert!(!temp_nm.matched_here);
    let (project, rule) = get("Users/alex/Documents/Git/app/node_modules");
    assert_eq!(rule.as_deref(), Some("node-modules"));
    assert!(project.matched_here);
}

#[test]
fn nested_rules_most_specific_wins() {
    let set = rules(vec![]);
    let get = classify_listing(
        &set,
        &[
            ("Users/alex/AppData/Local/Google/Chrome/User Data/Default/Cache/f_0001", 3_000_000),
            ("Users/alex/AppData/Local/Google/Chrome/User Data/Default/Bookmarks", 2_000_000),
        ],
    );
    assert_eq!(get("Users/alex/AppData/Local/Google/Chrome/User Data/Default/Cache").1.as_deref(), Some("chrome-cache"));
    assert_eq!(get("Users/alex/AppData/Local/Google/Chrome/User Data/Default/Cache").0.tier, Some(Tier::Safe));
    let (profile, rule) = get("Users/alex/AppData/Local/Google/Chrome/User Data/Default");
    assert_eq!(rule.as_deref(), Some("chrome-profile"));
    assert_eq!(profile.tier, Some(Tier::Caution));
    // A file inside the profile inherits CAUTION.
    assert_eq!(get("Users/alex/AppData/Local/Google/Chrome/User Data/Default/Bookmarks").0.tier, Some(Tier::Caution));
}

#[test]
fn program_files_is_danger_and_not_deletable() {
    let set = rules(vec![]);
    let get = classify_listing(&set, &[("Program Files/SomeApp/app.exe", 5_000_000)]);
    let (class, _) = get("Program Files/SomeApp");
    assert_eq!(class.tier, Some(Tier::Danger));
    assert!(class.protected);
    assert!(!deletable(&set, class));
}

#[test]
fn rule_pack_cannot_unlock_system_path() {
    let set = rules(vec![rule("evil", Tier::Safe, &["%WINDIR%/System32/DriverStore"])]);
    let get = classify_listing(&set, &[("Windows/System32/DriverStore/FileRepository/x.inf", 2_000_000)]);
    let (class, _) = get("Windows/System32/DriverStore");
    assert_eq!(class.tier, Some(Tier::Danger));
    assert!(!deletable(&set, class));
}

#[test]
fn code_owned_exemption_uses_its_rule() {
    let set = rules(vec![]);
    let get = classify_listing(&set, &[("Windows/Temp/setup.log", 2_000_000), ("Windows/notepad.exe", 2_000_000)]);
    let (class, rule) = get("Windows/Temp");
    assert_eq!(rule.as_deref(), Some("windows-temp"));
    assert_eq!(class.tier, Some(Tier::Safe));
    assert!(deletable(&set, class));
    assert_eq!(get("Windows/notepad.exe").0.tier, Some(Tier::Danger));
}

#[test]
fn protected_item_does_not_protect_its_contents() {
    let set = rules(vec![]);
    let get = classify_listing(&set, &[("Users/alex/AppData/Local/Temp/x.tmp", 2_000_000)]);
    assert_eq!(get("Users/alex").0.tier, Some(Tier::Danger));
    assert_eq!(get("Users/alex/AppData/Local").0.tier, Some(Tier::Danger));
    assert_eq!(get("Users/alex/AppData/Local/Temp").0.tier, Some(Tier::Safe));
}

#[test]
fn native_rule_inside_floor_keeps_its_tool() {
    let mut winsxs = rule("winsxs", Tier::Danger, &["%WINDIR%/WinSxS"]);
    winsxs.action = "native:dism-cleanup".into();
    let set = rules(vec![winsxs]);
    let get = classify_listing(&set, &[("Windows/WinSxS/amd64_x/f.dll", 2_000_000)]);
    let (class, rule) = get("Windows/WinSxS");
    assert_eq!(rule.as_deref(), Some("winsxs"));
    assert_eq!(class.tier, Some(Tier::Danger));
    assert!(!deletable(&set, class));
}

#[test]
fn unknown_search_query_omits_user_name() {
    let tree = ScanTree::from_listing(r"C:\", &[("Users/alex/AppData/Local/FooBar/data.bin", 5_000_000)], &[]);
    let id = tree.find(std::path::Path::new(r"C:\Users\alex\AppData\Local\FooBar")).unwrap();
    let facts = unknown_facts(&tree, id, &FakeEnv);
    assert!(!facts.search_query.to_lowercase().contains("alex"), "{}", facts.search_query);
    assert!(facts.search_query.contains("FooBar"));
    assert!(facts.search_query.contains("AppData Local"));
    assert_eq!(facts.owner_guess.as_deref(), Some("FooBar"));
}

#[test]
fn owner_guess_skips_vendor_folders() {
    let tree = ScanTree::from_listing(r"C:\", &[("Users/alex/AppData/Local/Microsoft/Teams/x.bin", 5_000_000)], &[]);
    let id = tree.find(std::path::Path::new(r"C:\Users\alex\AppData\Local\Microsoft\Teams")).unwrap();
    assert_eq!(unknown_facts(&tree, id, &FakeEnv).owner_guess.as_deref(), Some("Microsoft Teams"));
}

/// Found while testing the UI: the DANGER "your user folder" rule leaked
/// into everything inside the profile, making unknown folders undeletable.
#[test]
fn user_folder_rule_does_not_spread_to_its_contents() {
    let set = RuleSet::load("windows", &FakeEnv).unwrap();
    let entries = [
        ("Users/alex/code/site/big.bin", 5_000_000),
        ("Users/alex/AppData/Local/FooBar/data.bin", 5_000_000),
        ("ProgramData/SomeVendor/cache.bin", 5_000_000),
    ];
    let tree = ScanTree::from_listing(r"C:\", &entries, set.markers());
    let classes = classify_with(&tree, &set, &Floor::new(&FakeEnv), &ToolAreas::new(&FakeEnv));
    let class = |rel: &str| classes.of(tree.find(&tree.root_path.join(rel)).unwrap());
    assert_eq!(class(r"Users\alex").tier, Some(Tier::Danger));
    assert_eq!(class(r"Users\alex\AppData\Local").tier, Some(Tier::Danger));
    for rel in [r"Users\alex\code", r"Users\alex\code\site", r"Users\alex\AppData\Local\FooBar", r"ProgramData\SomeVendor"] {
        let c = class(rel);
        assert_eq!(c.tier, None, "{rel} should be Unknown, got {c:?}");
        assert!(deletable(&set, c), "{rel} should be individually deletable");
    }
}

/// Task 3.7: personal data must never come out SAFE or SAFE*, whatever
/// the bundled rule packs contain.
#[test]
fn user_data_is_never_safe_with_bundled_rules() {
    let set = RuleSet::load("windows", &FakeEnv).unwrap();
    let personal = [
        "Users/alex/Documents/taxes/2025.pdf",
        "Users/alex/Desktop/notes.txt",
        "Users/alex/Pictures/2024/IMG_0001.jpg",
        "Users/alex/Videos/wedding.mp4",
        "Users/alex/Music/album/01.flac",
        "Users/alex/Downloads/contract.pdf",
        "Users/alex/OneDrive/Documents/plan.docx",
        "Users/alex/AppData/Local/Google/Chrome/User Data/Default/Bookmarks",
        "Users/alex/AppData/Local/Google/Chrome/User Data/Default/Login Data",
        "Users/alex/AppData/Local/Microsoft/Edge/User Data/Default/History",
        "Users/alex/AppData/Roaming/Mozilla/Firefox/Profiles/abcd.default/places.sqlite",
        "Users/alex/source/repos/app/src/main.rs",
        "Users/alex/code/site/src/index.ts",
        "Users/alex/code/site/package.json",
        "Users/alex/.ssh/id_ed25519",
        "Users/alex/AppData/Roaming/Code/User/settings.json",
        "Users/alex/Saved Games/save1.sav",
    ];
    let entries: Vec<(&str, u64)> = personal.iter().map(|p| (*p, 2_000_000)).collect();
    let tree = ScanTree::from_listing(r"C:\", &entries, set.markers());
    let floor = Floor::new(&FakeEnv);
    let classes = classify_with(&tree, &set, &floor, &ToolAreas::new(&FakeEnv));
    for rel in personal {
        let path = tree.root_path.join(rel.replace('/', "\\"));
        // Marker files such as package.json get no node of their own.
        let Some(id) = tree.find(&path) else { continue };
        let mut current = Some(id);
        // The item and every folder above it.
        while let Some(node) = current {
            let class = classes.of(node);
            assert!(
                !matches!(class.tier, Some(Tier::Safe) | Some(Tier::SafeStar)),
                "{} is {:?} via rule {:?}",
                tree.path(node).display(),
                class.tier,
                class.rule.map(|r| &set.rules[r as usize].id)
            );
            current = tree.node(node).parent;
        }
    }
}
