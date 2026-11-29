//! Scans a folder with the bundled rules and prints what Smart Cleanup would
//! list: `cargo run --release --example classify_report -- %USERPROFILE%`

use std::path::PathBuf;
use std::sync::Arc;

use sweep_lib::classify::{self, Floor};
use sweep_lib::platform;
use sweep_lib::rules::{RuleSet, SystemEnv};
use sweep_lib::scan::{scan, Progress, ScanOptions};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| std::env::var("USERPROFILE").unwrap()));
    let rules = RuleSet::load(platform::current().os(), &SystemEnv).expect("rules load");
    let options = ScanOptions { markers: rules.markers().to_vec(), ..Default::default() };
    let tree = scan(platform::current(), &root, &options, &Arc::new(Progress::default()), |_| {});
    let floor = Floor::new(&SystemEnv);
    let started = std::time::Instant::now();
    let classes = classify::classify(&tree, &rules, &floor);
    println!("scanned {} nodes in {:.1}s, classified in {} ms", tree.nodes.len(), tree.elapsed.as_secs_f64(), started.elapsed().as_millis());

    let mut items: Vec<(u64, String, String, String, bool)> = Vec::new();
    for (id, node) in tree.nodes.iter().enumerate() {
        let class = classes.of(id as u32);
        if !class.matched_here {
            continue;
        }
        let rule = &rules.rules[class.rule.unwrap() as usize];
        let deletable = classify::deletable(&rules, class);
        items.push((node.size, format!("{:?}", class.tier.unwrap()), rule.id.clone(), tree.path(id as u32).display().to_string(), deletable));
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    for (size, tier, rule, path, deletable) in items.iter().take(40) {
        println!("{:>9.1} MB  {:<8} {:<24} {} {}", *size as f64 / 1_048_576.0, tier, rule, if *deletable { "  " } else { "x " }, path);
    }
}
