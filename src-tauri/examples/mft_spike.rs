//! Spike (task 9.1): how fast can the NTFS master file table be enumerated,
//! compared with the directory walker? Needs an elevated terminal.
//!
//!   cargo run --release --manifest-path src-tauri/Cargo.toml --example mft_spike -- C:
//!
//! It enumerates every file record with FSCTL_ENUM_USN_DATA (names and parent
//! links, which is what building the tree needs). That call does not return
//! sizes; a real MFT scanner would read and parse $MFT records directly for
//! sizes, so this measures the lower bound for the enumeration part only.

#[cfg(windows)]
fn main() {
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{FSCTL_ENUM_USN_DATA, MFT_ENUM_DATA_V0, USN_RECORD_V2};

    let drive = std::env::args().nth(1).unwrap_or_else(|| "C:".into());
    let volume: Vec<u16> = format!(r"\\.\{}", drive.trim_end_matches('\\')).encode_utf16().chain([0]).collect();
    const GENERIC_READ: u32 = 0x8000_0000;
    let handle = unsafe {
        CreateFileW(volume.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
    };
    if handle == INVALID_HANDLE_VALUE {
        eprintln!("Could not open {drive} (error {}). Run this from an administrator terminal.", unsafe { GetLastError() });
        std::process::exit(1);
    }

    let started = Instant::now();
    let mut input = MFT_ENUM_DATA_V0 { StartFileReferenceNumber: 0, LowUsn: 0, HighUsn: i64::MAX };
    let mut buf = vec![0u64; 1 << 17]; // 1 MiB, 8-byte aligned
    let (mut records, mut dirs, mut name_bytes) = (0u64, 0u64, 0u64);
    loop {
        let mut returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_ENUM_USN_DATA,
                (&input as *const MFT_ENUM_DATA_V0).cast(),
                std::mem::size_of::<MFT_ENUM_DATA_V0>() as u32,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || returned <= 8 {
            break; // ERROR_HANDLE_EOF when done
        }
        let base = buf.as_ptr().cast::<u8>();
        // The first 8 bytes are the next start reference.
        input.StartFileReferenceNumber = unsafe { *(base as *const u64) };
        let mut offset = 8usize;
        while offset < returned as usize {
            let rec = unsafe { &*base.add(offset).cast::<USN_RECORD_V2>() };
            records += 1;
            if rec.FileAttributes & 0x10 != 0 {
                dirs += 1;
            }
            name_bytes += u64::from(rec.FileNameLength);
            offset += rec.RecordLength as usize;
        }
    }
    let elapsed = started.elapsed();
    unsafe { CloseHandle(handle) };
    println!("volume:        {drive}");
    println!("records:       {records}");
    println!("directories:   {dirs}");
    println!("names:         {:.1} MB (UTF-16)", name_bytes as f64 / 1_048_576.0);
    println!("enumerated in: {:.2} s", elapsed.as_secs_f64());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("NTFS only.");
}
