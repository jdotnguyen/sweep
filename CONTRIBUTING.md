# Contributing to Sweep

Thanks for helping. Sweep deletes files on other people's computers, so the bar for correctness is high. A wrong "SAFE" label is the worst bug this project can have.

## The easiest way to help: rules

Most of Sweep's value is in `rules/`: what each folder is and whether it is safe to remove. If you know what a folder is for, you can add a rule without writing any Rust. See [rules/README.md](rules/README.md) for the format.

A good rule pull request:

1. **Matches narrowly.** Use the exact known location (`%LOCALAPPDATA%/Vendor/App/Cache`), not a pattern that could catch someone's personal folder.
2. **Says what happens.** `what`, `if_removed` and `restore` are written for a non-technical reader. "Sites load slower once" beats "invalidates the HTTP cache".
3. **Cites a source.** Put at least one reference in `sources` that a reviewer can check: the vendor's documentation, a support article, or the tool's own command (for example `npm cache clean`). Prefer official links.
4. **Picks the cautious tier when in doubt.** SAFE means "the user will not notice". If they might, it is SAFE* or CAUTION.
5. **Passes the checks:**
   ```
   npm run validate:rules
   npm run test:rust
   ```

Maintainers review every rule by hand before merging.

## Code

Requirements: Node 22.12+ and Rust (stable). On Windows, the WebView2 runtime (preinstalled on Windows 11).

```
npm install
npm run tauri dev     # run the app
npm test              # unit tests (Vitest)
npm run test:ui       # UI tests (Playwright, uses Edge)
npm run test:rust     # Rust tests, including rule validation
npm run check         # type check
```

Where things live:

| Path | What |
|---|---|
| `src-tauri/src/scan/` | Parallel disk walker |
| `src-tauri/src/rules/` | Rule format, validation, matching |
| `src-tauri/src/classify/` | Applies rules to a scan; the DANGER floor (`floor.rs`) |
| `src-tauri/src/plan/` | Turns a selection into a reviewed, confirmed plan |
| `src-tauri/src/exec/` | Recycle Bin, permanent delete, native tools |
| `src-tauri/src/history/` | Local cleanup history |
| `src-tauri/src/platform/` | OS-specific code behind one trait |
| `src/` | Svelte UI |
| `openspec/` | Specs and design docs |

Changes to `classify/floor.rs`, `plan/`, `exec/` or the elevated helper need extra review: they are the code that keeps users' files safe.

## Ground rules

- No telemetry, analytics or network calls. The only network use is a link the user clicks.
- Nothing may delete files without going through the review screen and a confirmed plan.
- By contributing you agree your work is released under the MIT License.
