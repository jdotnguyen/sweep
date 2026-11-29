# Design

## Context

Greenfield repository (MIT, public). See proposal.md for motivation and specs/ for required behavior. Constraints:

- **Platform**: Windows 11 is the first and only shipped target for v1. The architecture must allow macOS and Linux later without a rewrite.
- **Trust**: it is a public deletion tool, so the code paths that remove files must be small, auditable, and heavily tested.
- **Offline**: no accounts and no telemetry. The only network use is a user-clicked browser link.
- **Toolchain**: it mirrors the author's existing Tauri project (Tauri 2, Svelte 5, TypeScript, Vite, Vitest, Playwright, cargo test) to keep one familiar toolchain.

## Goals / Non-Goals

**Goals:**
- Scanning a typical 500 GB SSD with about 1–2M files in under 60 s with a plain directory walk.
- A deletion pipeline that is impossible to trigger without the review step (spec: cleanup-review), enforced in the Rust core, not only in the UI.
- Rules as data, so contributors add knowledge through YAML pull requests without touching Rust.
- A polished, visual UI: treemap, tier colors, smooth progress, light and dark themes.

**Non-Goals:**
- AI explanations. Rules plus a web-search link replace them.
- NTFS MFT direct reading in v1. It is a spike only (task 9).
- Background or scheduled cleaning, auto-update, and registry cleaning, which is never planned.
- Shipping macOS or Linux builds in v1.

## Architecture

```
 Svelte UI (src/)
   views: Overview | SmartCleanup | Explorer | LargeFiles | DevJunk | History | Settings
   stores: scanStore, selectionStore, historyStore
        |  Tauri invoke (commands)        ^ Tauri events (scan/clean progress)
        v                                 |
 Rust core (src-tauri/src/)
   scan/      parallel walker -> ScanTree (arena of nodes: name, size, count, flags)
   rules/     loader + matcher (compiled at startup from embedded rule packs)
   classify/  ScanTree x Rules -> Classification per node (tier, rule id | Unknown)
   plan/      Selection -> CleanupPlan (validated, signed by nonce from review)
   exec/      CleanupPlan -> results (trash | permanent | native tool)
   history/   JSON-lines store in %APPDATA%\Sweep\history
   platform/  trait Platform { drives, env_paths, trash, reveal, native_tools, elevate }
     windows.rs  (v1)   macos.rs / linux.rs  (stubs)
 sweep-helper.exe (src-tauri/helper/)
   tiny elevated binary; reads one JSON request from a named pipe;
   allowlist: delete_paths_in(roots), run_dism_cleanup, clear_windows_temp
```

## Decisions

### D1. Tauri 2 + Rust core + Svelte 5
Rust does the heavy, risky work (walking and deleting), and the web UI does the visuals. The installer is about 10 MB.
- **Electron**: 150 MB+ and slower file walking.
- **WinUI/.NET**: Windows-only, which blocks cross-platform; .NET is also not installed here.
- **Python + Qt**: harder to package and less polished.

### D2. Review is enforced in the core, not just the UI
`plan::create(selection)` returns a `CleanupPlan` with a single-use random token. The review screen displays the plan. `exec::run` accepts only a token-bound plan whose CAUTION items carry acknowledgements, and it re-validates every path (spec: re-validation). No other command removes files. This makes "no one-click delete" a property of the backend, so a UI bug cannot bypass it.
- **UI-only gating**: rejected because it is one bug away from failure.

### D3. Rules as YAML packs, compiled into the binary
The layout is `rules/<area>/<pack>.yaml`, validated against `rules/rules.schema.json` in CI and in a `build.rs` step. Packs are embedded with `include_str!` so the app is self-contained. Example:

```yaml
- id: chrome-cache
  os: [windows]
  category: browser-caches
  tier: SAFE
  match:
    paths: ["%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/*/Code Cache"]
  what: Temporary copies of web pages and images Chrome saved to load sites faster.
  creator: Google Chrome
  if_removed: Sites may load slightly slower until the cache refills. You stay signed in.
  restore: Rebuilt automatically as you browse.
  action: delete            # delete | native:<tool-id> | none
  sources: ["https://support.google.com/chrome/answer/2392709"]
- id: node-modules
  os: [windows, macos, linux]
  category: developer
  tier: SAFE*
  match: { dir_name: node_modules, requires_sibling: package.json }
  ...
```

- **Matching**: `paths` patterns are expanded from environment variables and compiled into a glob set. `dir_name` rules need `requires_sibling` (spec: precise matching), and CI rejects a `dir_name` rule without it.
- **Precedence**: the most specific match wins, measured by the count of literal path segments. A tie goes to the more cautious tier.
- **Hard floor**: a DANGER floor list (Windows, Program Files, ProgramData\Microsoft, pagefile and hiberfil, and the user profile root) is applied after matching. Any non-`native:` rule inside it is clamped to DANGER, except for a short exemption list defined in `classify/floor.rs`: `Windows\Temp`, `Windows\SoftwareDistribution\Download`, `Windows\Minidump`, `Windows\LiveKernelReports`, `Windows\Logs\CBS` and `Windows\Prefetch`. Keeping it in code means a rule-pack pull request can never unlock a system path; only a reviewed Rust change can.
- **Markers**: the scanner records which marker names (`package.json`, `Cargo.toml`, ...) sit in each folder as a bitmask, because small files get no node of their own.
- **Tool areas**: marker rules never fire inside program or tool data (`%APPDATA%`, `%LOCALAPPDATA%`, Program Files, `~/.<dotdir>`), nor inside an item another rule already makes cleanable. A real-machine run found `node_modules` bundled in VS Code, nvm and TypeScript that would otherwise have been offered as project junk.
- **`contents_only`**: for container folders that programs expect to exist (`%TEMP%`, `Windows\Temp`), execution removes the children and keeps the folder.
- **Remote rule updates**: rejected for v1 to keep the no-network promise. Rules update with app releases.

### D4. Scanner: parallel walk now, MFT later
v1 uses `jwalk` (rayon-parallel) or a hand-rolled rayon walker with `std::fs` and Windows `FindFirstFileExW` with large fetch for speed. The walker does not follow reparse points, deduplicates hard links by file ID (volume serial plus file index), and measures allocated size via `GetCompressedFileSizeW`, or from cluster rounding when that is too slow. Results go into an arena (`Vec<Node>` with parent indices) to keep memory around 100 bytes per node. Progress is emitted every 250 ms. Cancellation uses an `AtomicBool`.
- **MFT reading** (as WizTree does) is about 10x faster but needs admin, so it is deferred to a spike.

### D5. Deletion mechanics (Windows)
- **Recycle Bin**: `IFileOperation` with `FOFX_RECYCLEONDELETE`, batched per volume. Wrapping it with the `trash` crate is acceptable if it keeps per-item error reporting.
- **Permanent**: a custom recursive delete that removes reparse points as links (`RemoveDirectoryW` on the link) and never descends into them.
- Per-item results are collected into the plan result.

### D6. Elevation via a separate helper binary
The main app never runs elevated. A confirmed plan item that needs admin rights goes to `sweep-helper.exe`, launched with `ShellExecuteEx` using the `runas` verb. The helper and the app share a named pipe secured to the current user's SID.
- **Requests**: the helper accepts only allowlisted operations with paths re-validated against the same rules and DANGER floor. It is a second binary in the same Cargo package (`src/bin/sweep-helper.rs`) that shares the `rules`, `classify` and `exec` modules, so it validates with exactly the same code as the app. Tauri bundles every binary of the package, so the installer places it beside `sweep.exe`; `scripts/prepare-helper.mjs` builds it before dev and release builds. The helper ignores what the request says about a path: it accepts a path only when the path has no links on the way, is not under the floor, and matches an embedded rule marked `needs_admin` with action `delete`. It also takes `contents_only` from that rule.
- **Restart the app as admin**: rejected because it elevates the UI and the webview.

### D7. Native tools
Rules with `action: native:<id>` map to a fixed table in `platform/windows.rs`:

| Tool id | What it does |
|---|---|
| `apps-uninstall` | Opens `ms-settings:appsfeatures` |
| `dism-cleanup` | Runs `Dism.exe /Online /Cleanup-Image /StartComponentCleanup` through the helper |
| `storage-sense` | Opens `ms-settings:storagesense` |
| `docker-prune` | Runs `docker system prune` after showing what it removes |
| `disk-cleanup` | Runs `cleanmgr` |

Output is streamed to the UI.

### D8. UI design
Svelte 5 with runes and plain CSS variables for theming; no heavy component kit.
- **Tier colors**:
  - SAFE: green
  - SAFE\*: teal
  - CAUTION: amber
  - DANGER: red
  - Unknown: slate
- **Treemap**: a squarified layout computed in TypeScript and drawn on Canvas, since SVG is too slow beyond about 5k rectangles. It shows the top N children per level with "other" aggregation.
- **Lists**: large lists are virtualized.
- **Layout**: a left navigation rail, a main pane, a bottom or side info panel, and a sticky "Selected: X GB — Review & Clean" bar.
- **Theme and accessibility**: follows the system light or dark theme. Tier badges always include text, not color alone, for accessibility.

### D9. History storage
JSON Lines in `%APPDATA%\Sweep\history\YYYY-MM.jsonl`, one record per cleanup. It is simple, inspectable, and easy for users to delete. SQLite was rejected as unnecessary.

## Risks / Trade-offs

- [A rule mislabels user data as SAFE] → Contributions require a `sources` field. CI blocks unconstrained `dir_name` rules. The DANGER floor is applied, and a test suite asserts that a fixture tree of "user data" paths never classifies as SAFE. Rule pull requests need maintainer review.
- [Scanning is slow on HDDs or huge drives] → Progress plus partial results, folder-level scans, and the MFT spike for the future.
- [Unsigned binary triggers SmartScreen and lowers trust] → Reproducible builds in GitHub Actions. Apply to SignPath Foundation for free OSS signing, then publish to winget.
- [Recycle Bin is disabled or the item is too large for the bin, so Windows deletes it permanently] → Check the bin's capacity before running. Flag items that would bypass the bin on the review screen as permanent, which needs the stronger confirmation.
- [Elevated helper becomes an attack surface] → User-SID-restricted pipe, a fixed operation allowlist, path re-validation inside the helper, no arbitrary command execution, and dedicated tests.
- [Memory use on 5M+ file scans] → Arena nodes, interned names, and file-level detail only for files above a threshold (default 1 MB); smaller files are aggregated into their folder.

## Migration Plan

Not applicable (new app). Release path: tagged GitHub Release with an MSI or NSIS installer from CI → signing → winget manifest.

## Open Questions

- The exact Recycle Bin implementation (the `trash` crate vs direct `IFileOperation`) can be settled during implementation behind the `Platform::trash` trait.
- The app icon and visual brand.
