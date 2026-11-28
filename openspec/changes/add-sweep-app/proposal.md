# Proposal

## Why

Windows users run out of disk space without knowing where it went or what is safe to remove. Existing tools are either opaque one-click "cleaners" that people rightly distrust, or size visualizers (WinDirStat-style) that show *what is big* but not *what it is*. Sweep is an open-source (MIT), Windows-first, cross-platform-ready desktop app that finds space hogs, explains what each one is, and only removes what the user explicitly chooses after a review step.

## What Changes

- New Tauri 2 desktop app (Rust core, Svelte 5 + TypeScript UI) in this repository.
- Disk scanning with live progress and a size-ranked tree of the drive.
- A curated, community-maintainable rules database (YAML, schema-validated in CI) that identifies known folders/files and assigns a safety tier: SAFE, SAFE\*, CAUTION, DANGER. Unmatched items are shown as "Unknown" with facts only, no advice.
- Views: Overview, Smart Cleanup (rule-matched culprits), Explorer (treemap), Large Files, Dev Junk, History.
- Every item shows an info panel: what it is, who creates it, what happens if removed, how to restore it.
- A mandatory review-and-confirm flow: nothing is pre-selected, no one-click delete, CAUTION items require per-item acknowledgement, DANGER items are never deletable by Sweep.
- Deletion to the Recycle Bin by default; permanent delete is an opt-in setting with stronger confirmation.
- Routing to native tools where file deletion is wrong (Settings > Apps uninstall, DISM component cleanup, Storage Sense, `docker system prune`).
- Unelevated by default; a small, allowlisted elevated helper is launched on demand (UAC) only for operations that need it.
- A local History log of every cleanup with sizes, destinations, and a link to restore from the Recycle Bin.
- No telemetry, no network calls except a user-initiated "search the web for this folder" link that opens the browser.
- Out of scope for v1: AI explanations, macOS/Linux rule packs (architecture supports them), NTFS MFT fast-scan (spike only), auto-update, scheduled cleaning.

## Capabilities

### New Capabilities
- `disk-scan`: Walking a chosen drive or folder, measuring sizes, reporting progress, handling access-denied and cancellation.
- `path-classification`: The rules database format, matching scanned paths to rules, safety tiers, item info (description, restore method, consequences), and the Unknown state.
- `storage-views`: The Overview, Smart Cleanup, Explorer treemap, Large Files, and Dev Junk views and the per-item info panel.
- `cleanup-review`: User selection, the review screen, per-item acknowledgement for CAUTION, blocking of DANGER, and confirmation rules.
- `cleanup-execution`: Moving items to the Recycle Bin or deleting permanently, skipping locked files, native-tool routing, and on-demand elevation through the allowlisted helper.
- `cleanup-history`: Recording completed cleanups and presenting them for review and restore.

### Modified Capabilities
<!-- None: this is a new project with no existing specs. -->

## Impact

- New codebase: `src-tauri/` (Rust: scanner, classifier, executor, platform layer, elevated helper), `src/` (Svelte UI), `rules/` (YAML rule packs), `rules.schema.json`.
- Dependencies: Tauri 2, Svelte 5, Vite, TypeScript, Vitest, Playwright; Rust crates for parallel directory walking, YAML/JSON-schema parsing, and the Windows shell/Recycle Bin APIs.
- CI: GitHub Actions for build, tests, and rules-schema validation; Windows installer artifacts. Code signing (e.g. SignPath for OSS) and winget publishing are follow-ups.
- Licensing: MIT for the app and rules.
