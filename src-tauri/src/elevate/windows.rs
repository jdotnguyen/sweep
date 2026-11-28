//! Windows plumbing for the elevated helper: a user-only named pipe and a
//! "runas" launch (one UAC prompt per batch).

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_CANCELLED, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

use super::{Reply, Request};
use crate::exec::{self, Elevation, ItemResult};
use crate::plan::{Destination, PlanItem};
use crate::platform::wide;

pub const HELPER_NAME: &str = "sweep-helper.exe";

/// The helper next to the running app, if it was installed.
pub fn helper_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.parent()?.join(HELPER_NAME);
    exe.is_file().then_some(exe)
}

pub struct Helper {
    pub exe: PathBuf,
}

impl Elevation for Helper {
    fn run(&self, items: &[PlanItem], destination: Destination) -> Result<Vec<ItemResult>, String> {
        let mut results = None;
        let mut refused = None;
        exchange(
            &self.exe,
            |nonce| Request::Clean { nonce, destination, items: items.to_vec() },
            &mut |reply| match reply {
                Reply::Results { results: r } => results = Some(r),
                Reply::Refused { reason } => refused = Some(reason),
                _ => {}
            },
        )?;
        if let Some(reason) = refused {
            return Err(format!("Refused by the administrator helper: {reason}"));
        }
        let results = results.ok_or("The administrator helper did not answer")?;
        // One result per item, in order; fill gaps defensively.
        Ok(items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                results
                    .get(i)
                    .filter(|r| r.path == item.path)
                    .cloned()
                    .unwrap_or_else(|| exec::skipped(item, destination, "No answer from the administrator helper"))
            })
            .collect())
    }
}

fn random_hex() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("OS random source");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Starts the helper elevated, sends it one request and passes every reply
/// to `on_reply` until it exits.
pub fn exchange(exe: &Path, make: impl FnOnce(String) -> Request, on_reply: &mut dyn FnMut(Reply)) -> Result<(), String> {
    exchange_using(launch, exe, make, on_reply)
}

/// Like [`exchange`] but starts the helper without elevation. It grants no
/// privilege; it exists so tests can exercise the real pipe protocol.
pub fn exchange_unelevated(
    exe: &Path,
    make: impl FnOnce(String) -> Request,
    on_reply: &mut dyn FnMut(Reply),
) -> Result<(), String> {
    exchange_using(launch_plain, exe, make, on_reply)
}

fn exchange_using(
    launcher: fn(&Path, &str, &str) -> Result<Process, String>,
    exe: &Path,
    make: impl FnOnce(String) -> Request,
    on_reply: &mut dyn FnMut(Reply),
) -> Result<(), String> {
    let nonce = random_hex();
    let name = format!(r"\\.\pipe\sweep-helper-{}", random_hex());
    let pipe = create_pipe(&name)?;
    let process = launcher(exe, &name, &nonce)?;

    // Wait for the helper to connect, or to exit without connecting.
    let raw = pipe.as_raw_handle() as usize;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let ok = unsafe { ConnectNamedPipe(raw as HANDLE, std::ptr::null_mut()) } != 0
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        let _ = tx.send(ok);
    });
    let started = Instant::now();
    let connected = loop {
        if let Ok(ok) = rx.recv_timeout(Duration::from_millis(200)) {
            break ok;
        }
        let exited = unsafe { WaitForSingleObject(process.0, 0) } == 0;
        if exited || started.elapsed() > Duration::from_secs(120) {
            // Unblock the waiting connect by connecting to ourselves.
            let _ = std::fs::OpenOptions::new().read(true).write(true).open(&name);
            let _ = rx.recv_timeout(Duration::from_secs(2));
            return Err("The administrator helper did not start".into());
        }
    };
    if !connected {
        return Err("Could not connect to the administrator helper".into());
    }

    let mut writer = pipe.try_clone().map_err(|e| e.to_string())?;
    let request = serde_json::to_string(&make(nonce)).map_err(|e| e.to_string())?;
    writeln!(writer, "{request}").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    for line in BufReader::new(pipe).lines() {
        let Ok(line) = line else { break };
        if let Ok(reply) = serde_json::from_str::<Reply>(&line) {
            on_reply(reply);
        }
    }
    unsafe { WaitForSingleObject(process.0, 30_000) };
    Ok(())
}

struct Process(HANDLE, Option<std::process::Child>);

impl Drop for Process {
    fn drop(&mut self) {
        // A Child owns its handle and closes it itself.
        if self.1.is_none() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn launch_plain(exe: &Path, pipe: &str, nonce: &str) -> Result<Process, String> {
    let child = std::process::Command::new(exe)
        .args(["--pipe", pipe, "--nonce", nonce])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(Process(child.as_raw_handle() as HANDLE, Some(child)))
}

/// Launches the helper with the "runas" verb. Declining the UAC prompt is
/// reported as such, so the items can be skipped with that reason.
fn launch(exe: &Path, pipe: &str, nonce: &str) -> Result<Process, String> {
    let verb = wide("runas");
    let file = wide(exe.as_os_str());
    let params = wide(format!("--pipe {pipe} --nonce {nonce}"));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = 0; // SW_HIDE
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = unsafe { GetLastError() };
        return Err(if error == ERROR_CANCELLED {
            "Administrator permission declined".into()
        } else {
            format!("Could not start the administrator helper (error {error})")
        });
    }
    if info.hProcess.is_null() {
        return Err("The administrator helper did not start".into());
    }
    Ok(Process(info.hProcess, None))
}

/// A pipe only the current user can open, local clients only, and the first
/// instance of its (random) name so nobody can squat it.
fn create_pipe(name: &str) -> Result<File, String> {
    let sid = current_user_sid()?;
    // Protected DACL: full access for this user only.
    let sddl = wide(format!("D:P(A;;GA;;;{sid})"));
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) } == 0 {
        return Err("Could not secure the helper pipe".into());
    }
    let attrs = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let wname = wide(name);
    let handle = unsafe {
        CreateNamedPipeW(
            wname.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64 * 1024,
            64 * 1024,
            0,
            &attrs,
        )
    };
    unsafe { LocalFree(sd) };
    if handle == INVALID_HANDLE_VALUE {
        return Err(format!("Could not create the helper pipe (error {})", unsafe { GetLastError() }));
    }
    Ok(unsafe { File::from_raw_handle(handle) })
}

/// The current user's SID as a string, e.g. "S-1-5-21-…".
pub fn current_user_sid() -> Result<String, String> {
    let mut token: HANDLE = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err("Could not read the current user".into());
    }
    let mut buf = vec![0u8; 256];
    let mut len = 0u32;
    let ok = unsafe { GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), buf.len() as u32, &mut len) };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err("Could not read the current user".into());
    }
    let user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let mut text: *mut u16 = std::ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) } == 0 {
        return Err("Could not read the current user".into());
    }
    let len = (0..).take_while(|&i| unsafe { *text.add(i) } != 0).count();
    let sid = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) });
    unsafe { LocalFree(text.cast()) };
    Ok(sid)
}

/// Exit code of a finished process (unused helper for diagnostics).
#[allow(dead_code)]
fn exit_code(process: &Process) -> Option<u32> {
    let mut code = 0u32;
    (unsafe { GetExitCodeProcess(process.0, &mut code) } != 0).then_some(code)
}
