# Sweep

**An open-source disk cleaner that explains what every folder is before you delete it.**

Sweep scans your drive, shows where the space went, and tells you what each big folder actually is: who created it, what happens if you remove it, and how to get it back. Nothing is selected for you, and nothing is removed without a review screen. By default everything goes to the Recycle Bin.

![Overview](docs/screenshots/overview.png)

> **Status:** early development (v0.1). Windows 10/11 first; macOS and Linux are planned.

## What it does

- **Smart Cleanup.** Lists the caches, temp files and leftovers Sweep recognizes, grouped by what they are: browser caches, Windows Update downloads, crash dumps, app caches, game shader caches and more.
- **Explorer.** A treemap of your drive, colored by how safe each item is to remove.
- **Large Files.** The biggest single files, filterable by size and type (videos, disk images, installers, archives…).
- **Dev Junk.** `node_modules`, Rust `target/`, Gradle/Maven/npm/pip/NuGet caches and SDKs, grouped by project. Projects untouched for 90+ days are flagged as stale.
- **Info panel.** Click anything to see what it is, what creates it, what happens if it's removed, and how to restore it.
- **History.** Every cleanup is logged locally with each item's original location and how to restore it.

![Smart Cleanup with the info panel](docs/screenshots/smart-cleanup.png)

## The safety model

Sweep is built so that a wrong click can't cost you your files.

| | |
|---|---|
| **Nothing pre-selected** | You choose every item. A category checkbox only selects that category's SAFE items. |
| **Mandatory review** | Every cleanup goes through a review screen. The core refuses to run any plan that didn't: each review gets a one-time token. |
| **Caution needs consent** | Items that are your data, or that Sweep doesn't recognize, each need their own "I understand". |
| **Recycle Bin by default** | Permanent delete is a setting that's off by default. With it on, you press and hold to confirm. Items too big for the Recycle Bin are flagged and need the same hold. |
| **System files are off-limits** | Windows, Program Files and similar locations are protected in code, not just by rules. A rule pack can't unlock them. Where a Windows tool is the right way to clean something (DISM, Storage Sense, Settings > Apps), Sweep opens that tool instead of deleting files. |
| **Re-checked before deleting** | Right before anything runs, every path is checked again. If a folder was swapped for a link since the scan, it is skipped. Links are never followed. |
| **Least privilege** | Sweep runs as a normal user. When an item needs admin rights (such as `C:\Windows\Temp`), a tiny separate helper asks Windows for permission for that batch only. It re-validates every path itself and only touches locations whose rule allows administrator cleaning. |

![Review before cleaning](docs/screenshots/review.png)

### Safety tiers

| Tier | Meaning | Examples |
|---|---|---|
| **Safe** | Regenerates automatically; you won't notice it's gone | Temp files, browser caches |
| **Safe\*** | Regenerates, at a cost: re-download, rebuild, slower first run | `node_modules`, package caches, shader caches |
| **Caution** | Your data, or hard to recreate | Downloads, emulator images, unknown folders |
| **Danger** | Removing it breaks Windows or programs; Sweep never deletes it | `C:\Windows`, Program Files, WinSxS |
| **Unknown** | Not in Sweep's rules; facts only, no advice | Anything else |

## Privacy

- No telemetry, analytics, accounts or update checks. **Sweep makes no network requests.**
- The only web use is the "Search the web for this folder" button, which opens your own browser when you click it. The search uses the folder name and a generic location such as "AppData Local", never your user name or full path.
- History is stored only on your PC in `%APPDATA%\Sweep\history`. You can clear it in Settings.

## How it knows what things are

Sweep's knowledge lives in plain YAML rule packs in [`rules/`](rules/). There are 86 rules covering Windows, browsers, common apps, games and developer tools. Each rule states its location, tier, a plain-language explanation and a source. Rules are validated when the app is built, and tests ensure personal folders never come out as Safe. Adding a rule needs no Rust; see [rules/README.md](rules/README.md).

![Explorer, dark theme](docs/screenshots/explorer-dark.png)

## Building from source

Requirements: [Node.js](https://nodejs.org) 22.12+, [Rust](https://rustup.rs) (stable), and on Windows the WebView2 runtime (preinstalled on Windows 11).

```
git clone https://github.com/<you>/sweep.git
cd sweep
npm install
npm run tauri dev        # run the app
npm run tauri build      # build installers (NSIS and MSI) into src-tauri/target/release/bundle
```

Tests:

```
npm test                 # UI unit tests (Vitest)
npm run test:ui          # UI end-to-end tests (Playwright, uses Microsoft Edge)
npm run prepare:helper   # build the admin helper (needed once before Rust tests)
npm run test:rust        # Rust tests, including rule validation
npm run validate:rules   # rule pack schema check
npm run check            # type check
```

In a plain browser (`npm run dev`), the UI runs against a built-in simulated drive, so you can work on the interface without scanning anything.

## Project layout

| Path | What |
|---|---|
| `src-tauri/src/scan` | Parallel disk walker |
| `src-tauri/src/rules`, `classify` | Rule matching and the protected-locations floor |
| `src-tauri/src/plan`, `exec` | Review tokens, re-validation, Recycle Bin and permanent delete |
| `src-tauri/src/elevate`, `src/bin/sweep-helper.rs` | The on-demand administrator helper |
| `src` | Svelte 5 UI |
| `rules/` | Rule packs |
| `openspec/` | Specs and design documents |

## Contributing

Contributions are welcome, especially rules for folders you know well. Please read [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
