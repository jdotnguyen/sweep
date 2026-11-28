//! sweep-helper: the small program Sweep starts with administrator rights
//! (one UAC prompt) for the few cleanups that need them. It reads exactly
//! one request from the pipe named on its command line, re-validates every
//! path itself (see `sweep_lib::elevate::check_path`), answers, and exits.
//!
//! Usage (started by Sweep, not by hand):
//!   sweep-helper.exe --pipe \\.\pipe\sweep-helper-<random> --nonce <random>

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{BufRead, BufReader, Write};

use sweep_lib::elevate::{self, Reply, Request};
use sweep_lib::platform;
use sweep_lib::rules::SystemEnv;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let (Some(pipe), Some(nonce)) = (arg("--pipe"), arg("--nonce")) else {
        eprintln!("sweep-helper is started by Sweep; it does nothing on its own.");
        std::process::exit(2);
    };
    if !pipe.starts_with(r"\\.\pipe\sweep-helper-") {
        std::process::exit(2);
    }
    let Ok(stream) = std::fs::OpenOptions::new().read(true).write(true).open(&pipe) else {
        std::process::exit(3);
    };
    let mut writer = stream.try_clone().expect("pipe handle");
    let mut send = |reply: Reply| {
        if let Ok(line) = serde_json::to_string(&reply) {
            let _ = writeln!(writer, "{line}");
            let _ = writer.flush();
        }
    };

    let mut line = String::new();
    if BufReader::new(stream).read_line(&mut line).is_err() {
        std::process::exit(4);
    }
    let request: Request = match serde_json::from_str(&line) {
        Ok(r) => r,
        Err(e) => {
            send(Reply::Refused { reason: format!("unsupported request: {e}") });
            std::process::exit(5);
        }
    };
    if request.nonce() != nonce {
        send(Reply::Refused { reason: "request did not come from the app that started this helper".into() });
        std::process::exit(6);
    }
    let platform = platform::current();
    let (rules, floor) = match elevate::helper_context(&SystemEnv, platform.os()) {
        Ok(ctx) => ctx,
        Err(e) => {
            send(Reply::Refused { reason: e });
            std::process::exit(7);
        }
    };
    elevate::handle(request, platform, &rules, &floor, &mut send);
}
