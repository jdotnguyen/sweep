//! Times a full scan: `cargo run --release --example bench_scan -- C:\`

use std::path::PathBuf;
use std::sync::Arc;

use sweep_lib::platform;
use sweep_lib::scan::{scan, Progress, ScanOptions};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "C:\\".into()));
    let progress = Arc::new(Progress::default());
    let tree = scan(platform::current(), &root, &ScanOptions::default(), &progress, |p| {
        eprint!("\r{:>10} items  {:>8} MB", p.items, p.bytes / 1_048_576);
    });
    eprintln!();
    println!("root:          {}", root.display());
    println!("elapsed:       {:.1} s", tree.elapsed.as_secs_f64());
    println!("items:         {}", progress.items.load(std::sync::atomic::Ordering::Relaxed));
    println!("files:         {}", tree.root().files);
    println!("nodes:         {}", tree.nodes.len());
    println!("size:          {:.1} GB", tree.root().size as f64 / 1_073_741_824.0);
    println!("inaccessible:  {}", tree.inaccessible);
}
