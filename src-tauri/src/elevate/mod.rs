//! On-demand elevation through the separate `sweep-helper` program (task 6.6,
//! design D6).
//!
//! The app never runs elevated. When confirmed items need administrator
//! rights, it opens a named pipe that only this user can connect to, starts
//! `sweep-helper.exe` with the "runas" verb (one UAC prompt), and sends it a
//! single request. The helper trusts nothing in that request beyond the
//! paths it names: it re-checks each one against the DANGER floor and its own
//! embedded rules, and only acts on paths covered by a rule that is marked
//! `needs_admin` with action `delete`. Anything else is refused.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use crate::classify::{Floor, Protection};
use crate::exec::{self, Elevation, ItemResult, NoElevation};
use crate::plan::{Destination, PlanItem};
use crate::platform::Platform;
use crate::rules::{self, Env, RuleSet};

/// One request from the app to the helper. Unknown operations or fields are
/// rejected by deserialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Request {
    /// Clean these paths, each re-validated by the helper.
    Clean { nonce: String, destination: Destination, items: Vec<PlanItem> },
    /// Run DISM component-store cleanup, streaming its output.
    DismCleanup { nonce: String },
}

impl Request {
    pub fn nonce(&self) -> &str {
        match self {
            Request::Clean { nonce, .. } | Request::DismCleanup { nonce } => nonce,
        }
    }
}

/// Lines the helper sends back.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Reply {
    Results { results: Vec<ItemResult> },
    Line { text: String },
    Exit { code: i32 },
    Refused { reason: String },
}

/// Why the helper refuses a path, or `None` when it may clean it. Returns
/// the rule-derived `contents_only` for an accepted path.
pub fn check_path(path: &Path, rules: &RuleSet, floor: &Floor) -> Result<bool, String> {
    let text = path.to_string_lossy();
    if !path.is_absolute() || text.contains("..") {
        return Err("not a plain absolute path".into());
    }
    // A junction or symlink anywhere on the way would redirect the delete.
    let canonical = std::fs::canonicalize(path).map_err(|_| "does not exist".to_string())?;
    let canonical = canonical.to_string_lossy();
    let canonical = canonical.strip_prefix(r"\\?\").unwrap_or(&canonical);
    if !canonical.eq_ignore_ascii_case(&text) {
        return Err("path goes through a link".into());
    }
    let normalized = rules::normalize(&text);
    if floor.check(&normalized) != Protection::None {
        return Err("protected system location".into());
    }
    let mut hits = Vec::new();
    rules.path_hits(&normalized, &mut hits);
    let rule = rules.best(&hits).map(|i| &rules.rules[i]).ok_or("not covered by a rule")?;
    if !rule.needs_admin || rule.action != "delete" {
        return Err(format!("rule '{}' does not allow administrator cleaning", rule.id));
    }
    Ok(rule.contents_only)
}

/// The helper's whole job, minus the pipe: validate and run one request.
pub fn handle(request: Request, platform: &dyn Platform, rules: &RuleSet, floor: &Floor, out: &mut dyn FnMut(Reply)) {
    match request {
        Request::Clean { destination, items, .. } => {
            let stop = AtomicBool::new(false);
            let results = items
                .iter()
                .map(|item| match check_path(Path::new(&item.path), rules, floor) {
                    Ok(contents_only) => {
                        // The rule, not the request, decides how it is cleaned.
                        let item = PlanItem { contents_only, ..item.clone() };
                        exec::process(platform, &item, destination, &stop)
                    }
                    Err(why) => exec::skipped(item, destination, &format!("Refused by the administrator helper: {why}")),
                })
                .collect();
            out(Reply::Results { results });
        }
        Request::DismCleanup { .. } => {
            let code = run_streaming(
                "Dism.exe",
                &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
                &mut |text| out(Reply::Line { text }),
            );
            out(Reply::Exit { code });
        }
    }
}

/// Runs a program, passing each output line to `line`. Returns its exit code.
pub fn run_streaming(program: &str, args: &[&str], line: &mut dyn FnMut(String)) -> i32 {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            line(format!("Could not start {program}: {e}"));
            return -1;
        }
    };
    let stderr = child.stderr.take();
    if let Some(stdout) = child.stdout.take() {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            let l = l.trim_end_matches('\r').to_string();
            if !l.trim().is_empty() {
                line(l);
            }
        }
    }
    if let Some(stderr) = stderr {
        for l in BufReader::new(stderr).lines().map_while(Result::ok) {
            if !l.trim().is_empty() {
                line(l);
            }
        }
    }
    child.wait().ok().and_then(|s| s.code()).unwrap_or(-1)
}

/// The elevation used for items that need administrator rights.
pub fn elevation() -> Arc<dyn Elevation> {
    #[cfg(windows)]
    if let Some(exe) = windows::helper_exe() {
        return Arc::new(windows::Helper { exe });
    }
    Arc::new(NoElevation)
}

/// Runs DISM through the helper, streaming its output to `line`.
pub fn run_dism(line: &mut dyn FnMut(String)) -> Result<i32, String> {
    #[cfg(windows)]
    {
        let exe = windows::helper_exe().ok_or("The administrator helper is missing from this installation")?;
        let mut code = -1;
        windows::exchange(&exe, |nonce| Request::DismCleanup { nonce }, &mut |reply| match reply {
            Reply::Line { text } => line(text),
            Reply::Exit { code: c } => code = c,
            Reply::Refused { reason } => line(format!("Refused: {reason}")),
            Reply::Results { .. } => {}
        })?;
        Ok(code)
    }
    #[cfg(not(windows))]
    {
        let _ = line;
        Err("DISM is only available on Windows".into())
    }
}

/// Loads what the helper validates against.
pub fn helper_context(env: &dyn Env, os: &str) -> Result<(RuleSet, Floor), String> {
    Ok((RuleSet::load(os, env)?, Floor::new(env)))
}

#[cfg(windows)]
pub mod windows;

#[cfg(test)]
mod tests;
