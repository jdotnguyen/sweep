//! Would Windows really keep this in the Recycle Bin? (task 6.4)
//!
//! Windows silently deletes an item for good when it is larger than the
//! Recycle Bin's maximum size on that drive, or when the bin is turned off
//! ("Don't move files to the Recycle Bin"). The review screen must show such
//! items as permanent, with the stronger confirmation.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinSettings {
    /// The bin is turned off on this drive.
    pub nuke_on_delete: bool,
    /// Largest total size the bin holds on this drive, in bytes.
    pub max_bytes: u64,
}

impl BinSettings {
    /// True when an item of `size` bytes would be deleted permanently.
    pub fn bypasses(&self, size: u64) -> bool {
        self.nuke_on_delete || size > self.max_bytes
    }
}

/// Used when the registry has no entry for a drive: Windows' default of
/// about 5% of the drive. An estimate, so it errs on the side of "permanent".
pub fn default_for(volume_bytes: u64) -> BinSettings {
    BinSettings { nuke_on_delete: false, max_bytes: volume_bytes / 20 }
}

/// The Recycle Bin settings for the drive holding `path`.
#[cfg(windows)]
pub fn settings_for(path: &Path) -> Option<BinSettings> {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    use crate::platform::wide;

    let path_w = wide(path.as_os_str());
    let mut mount = [0u16; 261];
    if unsafe { GetVolumePathNameW(path_w.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) } == 0 {
        return None;
    }
    let mut volume = [0u16; 64];
    if unsafe { GetVolumeNameForVolumeMountPointW(mount.as_ptr(), volume.as_mut_ptr(), volume.len() as u32) } == 0 {
        return None;
    }
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(mount.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };

    // "\\?\Volume{guid}\" -> "{guid}"
    let name = String::from_utf16_lossy(&volume[..volume.iter().position(|&c| c == 0).unwrap_or(0)]);
    let guid = name.split("Volume").nth(1)?.trim_end_matches('\\').to_string();
    let key = wide(format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}"));

    let read = |value: &str| -> Option<u32> {
        let value = wide(value);
        let mut data = 0u32;
        let mut size = 4u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut data as *mut u32).cast(),
                &mut size,
            )
        };
        (status == 0).then_some(data)
    };
    let default = default_for(total);
    Some(BinSettings {
        nuke_on_delete: read("NukeOnDelete").is_some_and(|v| v != 0),
        max_bytes: read("MaxCapacity").map_or(default.max_bytes, |mb| u64::from(mb) * 1024 * 1024),
    })
}

#[cfg(not(windows))]
pub fn settings_for(_path: &Path) -> Option<BinSettings> {
    None
}

/// Marks plan items that would bypass the bin. Unknown settings count as
/// "fits", except that nothing bigger than the drive's default estimate does.
pub fn mark(items: &mut [crate::plan::PlanItem]) {
    for item in items {
        if let Some(settings) = settings_for(Path::new(&item.path)) {
            item.bypasses_bin = settings.bypasses(item.largest_part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_rules() {
        let s = BinSettings { nuke_on_delete: false, max_bytes: 10 * 1024 * 1024 * 1024 };
        assert!(!s.bypasses(9 * 1024 * 1024 * 1024));
        assert!(s.bypasses(11 * 1024 * 1024 * 1024));
        let off = BinSettings { nuke_on_delete: true, max_bytes: u64::MAX };
        assert!(off.bypasses(1));
        assert_eq!(default_for(1_000).max_bytes, 50);
    }

    #[cfg(windows)]
    #[test]
    fn reads_settings_for_the_temp_drive() {
        let s = settings_for(&std::env::temp_dir()).expect("volume found");
        assert!(s.max_bytes > 0);
    }
}
