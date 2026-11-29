//! Native tools for items that must not be deleted as files (task 6.8), and
//! the process elevation check.
//!
//! Each tool is a fixed entry here; rules can only name one by id.

use serde::Serialize;

use crate::platform::Platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Opens a Windows screen; the user finishes there.
    Opens,
    /// Runs a command and streams its output.
    Runs,
}

pub struct Tool {
    pub id: &'static str,
    pub kind: Kind,
}

pub const TOOLS: &[Tool] = &[
    Tool { id: "apps-uninstall", kind: Kind::Opens },
    Tool { id: "storage-sense", kind: Kind::Opens },
    Tool { id: "disk-cleanup", kind: Kind::Opens },
    Tool { id: "docker-prune", kind: Kind::Runs },
    Tool { id: "dism-cleanup", kind: Kind::Runs },
];

pub fn find(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDone {
    pub tool: String,
    pub ok: bool,
    pub message: String,
}

/// Runs a tool, passing output lines to `line`. Returns what to tell the user.
pub fn run(platform: &dyn Platform, id: &str, line: &mut dyn FnMut(String)) -> ToolDone {
    let done = |ok: bool, message: &str| ToolDone { tool: id.to_string(), ok, message: message.to_string() };
    match id {
        "apps-uninstall" => match platform.open_uri("ms-settings:appsfeatures") {
            Ok(()) => done(true, "Settings > Apps is open. Uninstall the program there."),
            Err(e) => done(false, &format!("Could not open Settings: {e}")),
        },
        "storage-sense" => match platform.open_uri("ms-settings:storagesense") {
            Ok(()) => done(true, "Storage settings are open. Use \"Temporary files\" > \"Previous Windows installation(s)\"."),
            Err(e) => done(false, &format!("Could not open Settings: {e}")),
        },
        "disk-cleanup" => match std::process::Command::new("cleanmgr.exe").spawn() {
            Ok(_) => done(true, "Disk Cleanup is open. Choose \"Clean up system files\" to see everything."),
            Err(e) => done(false, &format!("Could not open Disk Cleanup: {e}")),
        },
        "docker-prune" => {
            // -f skips docker's own prompt: the user confirmed in Sweep.
            let code = crate::elevate::run_streaming("docker", &["system", "prune", "-f"], line);
            if code == 0 {
                done(true, "Docker removed unused images, stopped containers and build cache.")
            } else {
                done(false, "docker system prune did not finish. Is Docker Desktop running?")
            }
        }
        "dism-cleanup" => match crate::elevate::run_dism(line) {
            Ok(0) => done(true, "DISM finished cleaning up the component store."),
            Ok(code) => done(false, &format!("DISM ended with code {code}.")),
            Err(e) => done(false, &e),
        },
        _ => done(false, "Unknown tool"),
    }
}

/// True when this process runs with administrator rights.
#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut size = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
    };
    unsafe { CloseHandle(token) };
    ok != 0 && elevation.TokenIsElevated != 0
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_tool_has_an_implementation() {
        for id in crate::rules::NATIVE_TOOLS {
            assert!(find(id).is_some(), "rules allow native:{id} but exec has no such tool");
        }
        assert!(find("format-disk").is_none());
    }

    #[test]
    fn unknown_tools_do_nothing() {
        struct Never;
        impl Platform for Never {
            fn drives(&self) -> Vec<crate::platform::Drive> { vec![] }
            fn read_dir(&self, _: &std::path::Path) -> std::io::Result<Vec<crate::platform::RawEntry>> { Ok(vec![]) }
            fn trash(&self, _: &[std::path::PathBuf]) -> Vec<std::io::Result<()>> { panic!("must not trash") }
            fn reveal(&self, _: &std::path::Path) -> std::io::Result<()> { panic!("must not reveal") }
            fn open_uri(&self, _: &str) -> std::io::Result<()> { panic!("must not open") }
            fn os(&self) -> &'static str { "test" }
        }
        let done = run(&Never, "format-disk", &mut |_| {});
        assert!(!done.ok);
    }

    #[test]
    fn settings_tools_open_the_right_pages() {
        use std::sync::Mutex;
        struct Recorder(Mutex<Vec<String>>);
        impl Platform for Recorder {
            fn drives(&self) -> Vec<crate::platform::Drive> { vec![] }
            fn read_dir(&self, _: &std::path::Path) -> std::io::Result<Vec<crate::platform::RawEntry>> { Ok(vec![]) }
            fn trash(&self, _: &[std::path::PathBuf]) -> Vec<std::io::Result<()>> { vec![] }
            fn reveal(&self, _: &std::path::Path) -> std::io::Result<()> { Ok(()) }
            fn open_uri(&self, uri: &str) -> std::io::Result<()> {
                self.0.lock().unwrap().push(uri.to_string());
                Ok(())
            }
            fn os(&self) -> &'static str { "test" }
        }
        let r = Recorder(Mutex::new(vec![]));
        assert!(run(&r, "apps-uninstall", &mut |_| {}).ok);
        assert!(run(&r, "storage-sense", &mut |_| {}).ok);
        assert_eq!(*r.0.lock().unwrap(), vec!["ms-settings:appsfeatures", "ms-settings:storagesense"]);
    }
}
