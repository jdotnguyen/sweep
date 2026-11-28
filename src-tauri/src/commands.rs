//! Tauri commands: the only way the UI reaches the core.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use std::sync::atomic::{AtomicBool, Ordering};

use crate::exec::{self, Outcome};
use crate::history::{self, History};
use crate::plan::{self, Destination, Plan};
use crate::platform::{self, Drive};
use crate::rules::{RuleSet, SystemEnv};
use crate::scan::{self, NodeId, Progress, ScanOptions};
use crate::view::{self, Session};

/// Everything the app holds between commands.
pub struct AppState {
    pub session: RwLock<Option<Arc<Session>>>,
    pub progress: Mutex<Option<Arc<Progress>>>,
    pub pending: plan::Pending,
    pub stop: Mutex<Option<Arc<AtomicBool>>>,
    pub history: History,
    pub elevation: Arc<dyn exec::Elevation>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            session: RwLock::default(),
            progress: Mutex::default(),
            pending: plan::Pending::default(),
            stop: Mutex::default(),
            history: History::new(history::default_dir()),
            elevation: crate::elevate::elevation(),
        }
    }
}

impl AppState {
    pub fn session(&self) -> Result<Arc<Session>, String> {
        self.session.read().unwrap().clone().ok_or_else(|| "No scan yet".to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub root: String,
    pub partial: bool,
    pub size: u64,
    pub files: u64,
    pub inaccessible: u64,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

#[tauri::command]
pub fn list_drives() -> Vec<Drive> {
    platform::current().drives()
}

/// Starts a scan in the background. Progress arrives as `scan-progress`
/// events and the result as one `scan-done` event.
#[tauri::command]
pub fn start_scan(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<(), String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("{path} is not a folder Sweep can open"));
    }
    let progress = Arc::new(Progress::default());
    {
        let mut current = state.progress.lock().unwrap();
        if let Some(previous) = current.take() {
            previous.cancel();
        }
        *current = Some(progress.clone());
    }
    std::thread::spawn(move || {
        let platform = platform::current();
        let rules = match RuleSet::load(platform.os(), &SystemEnv) {
            Ok(rules) => rules,
            Err(error) => {
                let _ = app.emit("scan-done", failed(&path, error));
                return;
            }
        };
        let options = ScanOptions { markers: rules.markers().to_vec(), ..Default::default() };
        let events = app.clone();
        let tree = scan::scan(platform, &root, &options, &progress, move |p| {
            let _ = events.emit("scan-progress", p);
        });
        let session = Session::new(tree, rules, &SystemEnv);
        let summary = ScanSummary {
            root: session.tree.root_path.to_string_lossy().into_owned(),
            partial: session.tree.partial,
            size: session.tree.root().size,
            files: session.tree.root().files,
            inaccessible: session.tree.inaccessible,
            elapsed_ms: session.tree.elapsed.as_millis() as u64,
            error: None,
        };
        if let Some(state) = app.try_state::<AppState>() {
            *state.session.write().unwrap() = Some(Arc::new(session));
        }
        let _ = app.emit("scan-done", summary);
    });
    Ok(())
}

fn failed(path: &str, error: String) -> ScanSummary {
    ScanSummary { root: path.into(), partial: true, size: 0, files: 0, inaccessible: 0, elapsed_ms: 0, error: Some(error) }
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) {
    if let Some(progress) = state.progress.lock().unwrap().as_ref() {
        progress.cancel();
    }
}

#[tauri::command]
pub fn get_overview(state: State<'_, AppState>) -> Result<view::Overview, String> {
    Ok(view::overview(&*state.session()?, &platform::current().drives()))
}

#[tauri::command]
pub fn get_cleanup_groups(state: State<'_, AppState>) -> Result<Vec<view::CleanupGroup>, String> {
    Ok(view::cleanup_groups(&*state.session()?))
}

#[tauri::command]
pub fn get_children(state: State<'_, AppState>, id: NodeId) -> Result<view::Children, String> {
    view::children(&*state.session()?, id, 400).ok_or_else(|| "No such item".into())
}

#[tauri::command]
pub fn get_large_files(
    state: State<'_, AppState>,
    min_size: u64,
    file_type: Option<String>,
) -> Result<Vec<view::LargeFile>, String> {
    Ok(view::large_files(&*state.session()?, min_size, file_type.as_deref(), 2000))
}

#[tauri::command]
pub fn get_dev_junk(state: State<'_, AppState>) -> Result<Vec<view::DevGroup>, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Ok(view::dev_junk(&*state.session()?, now))
}

#[tauri::command]
pub fn get_info(state: State<'_, AppState>, id: NodeId) -> Result<view::ItemInfo, String> {
    view::info(&*state.session()?, id, &SystemEnv).ok_or_else(|| "No such item".into())
}

/// Opens File Explorer with the item highlighted. Changes nothing.
#[tauri::command]
pub fn reveal(path: String) -> Result<(), String> {
    platform::current().reveal(std::path::Path::new(&path)).map_err(|e| e.to_string())
}

/// Opens a web search in the user's browser. Only ever called on a click.
#[tauri::command]
pub fn open_search(query: String) -> Result<(), String> {
    platform::current().open_uri(&search_url(&query)).map_err(|e| e.to_string())
}

// --- Review and cleanup ------------------------------------------------------

/// Builds the plan the review screen shows. Replaces any earlier plan, so
/// only the plan on screen can be run.
#[tauri::command]
pub fn create_plan(state: State<'_, AppState>, ids: Vec<NodeId>, permanent: bool) -> Result<Plan, String> {
    let session = state.session()?;
    let destination = if permanent { Destination::Permanent } else { Destination::RecycleBin };
    let mut plan = plan::create(&session, &ids, destination);
    if destination == Destination::RecycleBin {
        exec::bin::mark(&mut plan.items);
    }
    state.pending.set(plan.clone());
    Ok(plan)
}

#[tauri::command]
pub fn discard_plan(state: State<'_, AppState>) {
    state.pending.clear();
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanDone {
    pub outcome: Outcome,
    pub history_id: Option<String>,
}

/// Runs the reviewed plan. `acknowledged` lists the CAUTION items the user
/// ticked; `confirmed_permanent` is set only after the hold-to-confirm, and
/// is required when anything will be deleted for good. Progress arrives as
/// `clean-progress` events and the result as one `clean-done` event.
#[tauri::command]
pub fn execute_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
    acknowledged: Vec<NodeId>,
    confirmed_permanent: bool,
) -> Result<(), String> {
    let plan = state.pending.authorize(&token, &acknowledged).map_err(|e| e.to_string())?;
    let permanent = plan.destination == Destination::Permanent || plan.items.iter().any(|i| i.bypasses_bin);
    if permanent && !confirmed_permanent {
        return Err("Some items will be deleted permanently. Confirm that on the review screen first.".into());
    }
    let stop = Arc::new(AtomicBool::new(false));
    *state.stop.lock().unwrap() = Some(stop.clone());
    let elevation = state.elevation.clone();
    std::thread::spawn(move || {
        let floor = plan::floor_for(&SystemEnv);
        let (items, dropped) = plan::revalidate(&plan, &floor);
        let events = app.clone();
        let outcome = exec::run(
            platform::current(),
            &items,
            plan.destination,
            dropped,
            elevation.as_ref(),
            &stop,
            &move |p| {
                let _ = events.emit("clean-progress", p);
            },
        );
        let history_id = app.try_state::<AppState>().and_then(|s| s.history.append(&outcome).ok());
        let _ = app.emit("clean-done", CleanDone { outcome, history_id });
    });
    Ok(())
}

#[tauri::command]
pub fn stop_cleanup(state: State<'_, AppState>) {
    if let Some(stop) = state.stop.lock().unwrap().as_ref() {
        stop.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub fn history_list(state: State<'_, AppState>) -> Vec<history::Summary> {
    state.history.list()
}

#[tauri::command]
pub fn history_get(state: State<'_, AppState>, id: String) -> Result<history::Entry, String> {
    state.history.get(&id).ok_or_else(|| "No such history entry".into())
}

#[tauri::command]
pub fn history_clear(state: State<'_, AppState>) -> Result<(), String> {
    state.history.clear().map_err(|e| e.to_string())
}

/// Runs a native tool after the user confirmed it in Sweep. Output lines
/// arrive as `native-output` events and the result as `native-done`.
#[tauri::command]
pub fn run_native_tool(app: AppHandle, tool: String) -> Result<(), String> {
    if exec::native::find(&tool).is_none() {
        return Err(format!("Unknown tool '{tool}'"));
    }
    std::thread::spawn(move || {
        let events = app.clone();
        let done = exec::native::run(platform::current(), &tool, &mut |line| {
            let _ = events.emit("native-output", line);
        });
        let _ = app.emit("native-done", done);
    });
    Ok(())
}

#[tauri::command]
pub fn open_recycle_bin() -> Result<(), String> {
    platform::current().open_uri("shell:RecycleBinFolder").map_err(|e| e.to_string())
}

pub fn search_url(query: &str) -> String {
    let mut encoded = String::new();
    for b in query.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(b as char),
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{b:02X}")),
        }
    }
    format!("https://duckduckgo.com/?q={encoded}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_url_encodes_query() {
        assert_eq!(super::search_url("\"Foo Bar\" AppData"), "https://duckduckgo.com/?q=%22Foo+Bar%22+AppData");
    }
}
