# Tasks

## 1. Project scaffold

- [x] 1.1 Scaffold a Tauri 2 + Svelte 5 + TypeScript + Vite app in the repo root (app name "Sweep", identifier `dev.sweep.app`) and verify `npm run tauri dev` opens an empty window
- [x] 1.2 Add Vitest, Playwright, svelte-check, and the `test`, `test:ui`, `test:rust`, `check` scripts (mirroring agent-deck) and verify each script runs successfully on the empty app
- [x] 1.3 Add a `.gitignore` covering `node_modules/`, `dist/`, `src-tauri/target/`, and test output, and verify `git status` is clean after a build
- [x] 1.4 Create the Rust module skeleton (`scan`, `rules`, `classify`, `plan`, `exec`, `history`, `platform` with a `Platform` trait, `windows.rs`, and `macos.rs`/`linux.rs` stubs) and verify `cargo check` passes
- [x] 1.5 Add a GitHub Actions workflow (Windows runner) running check, unit tests, and cargo tests on push and PR, and verify it passes on the first push

## 2. Disk scanning (spec: disk-scan)

- [x] 2.1 Implement the drive listing command (name, total, free) and verify with a cargo test plus a manual check that C: appears with correct sizes
- [x] 2.2 Implement the parallel walker into an arena ScanTree with allocated-size measurement and file counts, and verify with cargo tests on a temp fixture tree
- [x] 2.3 Skip reparse points (symlinks, junctions, mount points) and dedupe hard links by file ID, and verify with fixture tests that create a junction and a hard link
- [x] 2.4 Record inaccessible folders without aborting, and verify with a fixture folder with a deny ACL
- [x] 2.5 Add 250 ms progress events and AtomicBool cancellation that keeps partial results, and verify with a test that cancels mid-scan and gets a partial tree within 2 s
- [x] 2.6 Add a test that hashes the fixture tree before and after a scan, and verify the scan modifies nothing
- [x] 2.7 Benchmark a full C: scan and record the result in `docs/performance.md`, then verify it meets the under-60 s goal or document the gap

## 3. Rules database and classification (spec: path-classification)

- [x] 3.1 Write `rules/rules.schema.json` (fields: id, os, category, tier, match.paths | match.dir_name + requires_sibling, what, creator, if_removed, restore, action, sources), and verify it rejects sample invalid rules
- [x] 3.2 Add the rule loader with env-var expansion and `build.rs`/CI validation that fails on missing fields or an unconstrained `dir_name`, and verify with failing and passing fixture packs
- [x] 3.3 Implement matching with most-specific-wins precedence, more-cautious-tier tie-breaking, and the DANGER floor clamp, and verify with unit tests for each rule in the spec scenarios
- [x] 3.4 Implement Unknown classification with the likely-owner guess from known parent folders, and verify with unit tests
- [x] 3.5 Author the v1 Windows rule packs: system temp and leftovers, browsers (Chrome, Edge, Firefox, Brave, Opera), communication apps (Teams, Discord, Slack, Zoom), games (Steam, Epic, NVIDIA/AMD shader caches), and other app caches (Adobe, Spotify). Verify CI validation passes.
- [x] 3.6 Author the v1 developer rule packs: node_modules, npm/yarn/pnpm caches, Rust target and cargo registry, Gradle, Maven, pip, NuGet, Docker, and Android AVDs. Verify CI validation passes.
- [x] 3.7 Add a "user data never SAFE" regression test over a fixture of Documents, Desktop, Pictures, browser profile data, and project source paths, and verify it passes
- [x] 3.8 Document the rule format and contribution rules in `CONTRIBUTING.md` and `rules/README.md`, and verify the documented example rule passes validation

## 4. App shell and views (spec: storage-views)

- [x] 4.1 Build the app shell: navigation rail, theme variables (light and dark, tier colors), selection bar, info panel slot, and scan start/progress screen. Verify with a Playwright smoke test.
- [x] 4.2 Build the Overview view (drive bars, reclaimable by tier, top folders), and verify with a component test using a fixture scan result
- [x] 4.3 Build the Smart Cleanup view (categories, grouped multi-location rows, sorting, nothing pre-selected), and verify with component tests for the spec scenarios
- [x] 4.4 Build the Explorer view: Canvas squarified treemap, folder list, drill-down, and breadcrumb. Verify that layout unit tests and a Playwright drill-down test pass.
- [x] 4.5 Build the Large Files view with size and type filters, and verify with a component test
- [x] 4.6 Build the Dev Junk view grouped by project, with the Stale marker for projects older than 90 days, and verify with a component test
- [x] 4.7 Build the info panel (rule info, Unknown facts, web-search link without user name, "Show in File Explorer"), and verify with tests that the search URL omits the user name
- [x] 4.8 Virtualize long lists and verify the Explorer and Large Files views scroll smoothly with a 200k-item fixture

## 5. Selection and review (spec: cleanup-review)

- [x] 5.1 Implement the selection store with category selection (SAFE/SAFE\* only), DANGER non-selectable, and Unknown individually selectable from Explorer and Large Files only. Verify with unit tests.
- [x] 5.2 Implement the `plan::create` command returning a token-bound CleanupPlan, and `exec::run` rejecting a missing or reused token or unacknowledged CAUTION items. Verify with cargo tests.
- [x] 5.3 Build the review screen (grouped by tier, totals, destination, per-item CAUTION acknowledgement, remove from review, Cancel keeps selection), and verify with Playwright tests for each spec scenario
- [x] 5.4 Implement permanent-delete mode (off by default in Settings) with the 2 s hold-to-confirm control, and verify with a Playwright test
- [x] 5.5 Implement pre-execution re-validation that drops missing, linked, or now-DANGER paths, and verify with a cargo test that swaps a folder for a junction after planning

## 6. Execution and elevation (spec: cleanup-execution)

- [x] 6.1 Implement Recycle Bin deletion via `Platform::trash` with per-item results, and verify with an integration test on a temp folder that items appear in the bin
- [x] 6.2 Implement permanent delete that removes junctions as links without descending, and verify with a fixture test that the junction target is untouched
- [x] 6.3 Skip and report locked or denied items, and verify with a test that holds a file open
- [x] 6.4 Detect items that would bypass the Recycle Bin (too large or bin disabled) and flag them as permanent on review, and verify with a unit test of the capacity check
- [x] 6.5 Add execution progress events, the Stop control, and the completion summary, and verify with a Playwright test that stops midway
- [x] 6.6 Build `sweep-helper.exe` with a user-SID-restricted named pipe, the operation allowlist, and in-helper path re-validation, and verify with tests that disallowed operations and paths are refused
- [ ] 6.7 Wire on-demand UAC elevation for items that need it, including the declined-prompt path, and verify manually on Windows 11 with `C:\Windows\Temp`
- [ ] 6.8 Implement native tools (apps-uninstall, storage-sense, dism-cleanup through the helper, docker-prune, disk-cleanup) with explanation and confirmation, and verify each opens or runs correctly with a manual checklist in `docs/testing.md`

## 7. History (spec: cleanup-history)

- [x] 7.1 Implement the JSON Lines history store in `%APPDATA%\Sweep\history`, written on completion or stop, and verify with cargo tests
- [x] 7.2 Build the History view (list, detail, Open Recycle Bin, restore methods, "Cannot be restored by Sweep"), and verify with component tests
- [x] 7.3 Add Clear history to Settings with confirmation, and verify with a Playwright test

## 8. Release readiness

- [x] 8.1 Write the README (what Sweep does, screenshots, safety model, tiers, privacy and no-telemetry statement, build instructions), and verify the build instructions work from a fresh clone
- [x] 8.2 Add a CI release workflow that builds MSI/NSIS installers on tag, and verify a test tag produces downloadable artifacts
- [ ] 8.3 Run an end-to-end check on a real Windows 11 machine: scan C:, review, clean SAFE items to the Recycle Bin, confirm History, restore one item. Record the results in `docs/testing.md`.

## 9. Spikes

- [x] 9.1 Spike: NTFS MFT fast-scan via the elevated helper. Measure speed against the walker on C: and record a go/no-go for v1.1 in `docs/performance.md`.

## Workflow follow-up

- Apply for SignPath Foundation OSS code signing and publish a winget manifest after the first release.
- Archive the change after v1 ships and the specs are reviewed.
