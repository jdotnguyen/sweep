# Performance

## Full-drive scan (task 2.7)

Goal (design.md): scan a typical 500 GB SSD with about 1–2M files in under 60 s, using a plain (non-MFT) directory walk, unelevated.

Command:

```
cargo run --release --manifest-path src-tauri/Cargo.toml --example bench_scan -- C:\
```

| Date | Machine | Items | Files | Tree nodes | Size found | Inaccessible folders | Time |
|---|---|---|---|---|---|---|---|
| 2026-11-28 | Windows 11 Pro, NVMe SSD, 476 GB volume | 1,307,700 | 975,975 | 351,402 | 330.3 GB | 589 | **14.8 s** |

**Result:** meets the goal with about 4x headroom.

### Why "size found" is below "used space"

Windows reported 363 GB used; the unelevated scan found 330 GB. The gap is expected:

- **Folders unreadable without admin rights** (589 here). These include `System Volume Information`, which holds restore points and shadow copies and is often 10+ GB, plus other users' profiles and parts of `C:\Windows`.
- **Hard links counted once.** `WinSxS` and `System32` share many files. Explorer counts them twice, and Sweep counts them once.
- **NTFS metadata** (`$MFT`, the journal) is not visible to a directory walk.

The UI reports inaccessible folders after a scan (spec: disk-scan). An elevated scan is part of the MFT spike (task 9.1).

### How the walk is fast

- Each directory is listed with one `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)` call per 64 KiB buffer. That returns allocated size, times and file ID for hundreds of entries at once, with no per-file system calls.
- Subfolders are walked in parallel with rayon.
- Files under 1 MB are summed into their folder instead of getting their own node, which keeps memory to about one node per folder or large file.

## Spike: NTFS MFT fast scan (task 9.1)

Tools such as WizTree read the NTFS master file table (MFT) directly instead of walking folders, which is roughly 10x faster but needs administrator rights.

`src-tauri/examples/mft_spike.rs` measures the enumeration half of that: it lists every file record with `FSCTL_ENUM_USN_DATA` (names and parent links, enough to build the tree). That call does not return sizes, so a real implementation would also have to parse `$MFT` records for sizes. This spike gives a lower bound.

Run from an **administrator** terminal:

```
cargo run --release --manifest-path src-tauri/Cargo.toml --example mft_spike -- C:
```

| Date | Machine | Records | Enumeration time | Walker time (above) | Decision |
|---|---|---|---|---|---|
| 2026-11-28 | Same PC as the walker benchmark | 1,404,014 (359,628 folders, 70.5 MB of names) | 6.09 s | 14.8 s | **No-go for v1.1** |

**How to decide for v1.1:**
- The walker already scans 1.3M items in about 15 s unelevated.
- An MFT path needs the elevated helper on every scan (a UAC prompt each time), and raw `$MFT` parsing, which is a large, delicate piece of code.
- Recommend **go** only if enumeration plus estimated size parsing is under about 3 s and users want "instant" scans enough to accept a prompt. Otherwise **no-go**: keep the walker, and consider an optional "elevated scan" only to count the folders that are unreadable today.

### Result

Enumerating the MFT took **6.1 s**. That is about 2.4x faster than the walker, but for names and parent links only, while the walker's 14.8 s already includes sizes, file IDs and dates. Getting sizes from the MFT means also reading and parsing every `$MFT` record, so a complete MFT scan would land well above 6 s, nowhere near the roughly 3 s bar set above.

**Decision: no-go for v1.1.** A gain of under 2x doesn't justify a UAC prompt on every scan plus a raw NTFS parser in the elevated helper. Keep the unelevated walker. Revisit only if users ask for an optional elevated scan to measure the 589 folders that are unreadable today.
