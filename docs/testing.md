# Testing

## Automated

| Suite | Command | What it covers |
|---|---|---|
| Rust unit and integration | `npm run prepare:helper && npm run test:rust` | Scanner (sizes, hard links, junctions, access denied, cancel, read-only), rule validation and matching, classification and the DANGER floor, plan tokens and acknowledgements, re-validation against junction swaps, Recycle Bin and permanent delete, locked files, Stop, the Recycle Bin capacity check, history, the admin helper's path checks, and the real helper over the real pipe |
| UI unit | `npm test` | Selection rules, views, info panel, history, treemap layout, virtual list, rule schema |
| UI end-to-end | `npm run test:ui` | Every screen against the simulated drive: scan and cancel, drill-down, review scenarios, permanent delete hold, oversized items, Stop, native tools, history, 200k-row scrolling |

The end-to-end tests use a simulated drive (`src/lib/fake`), so they never touch real files.

## Manual checks on a real Windows 11 PC

These need a person: they involve UAC prompts or real Windows tools, or they remove real files. Run them before each release and record the result below.

Build first: `npm run tauri dev` (or install the release build).

### A. Administrator cleaning (task 6.7)

1. Scan **C:**.
2. In Smart Cleanup → Temporary files, select **Windows temporary files** (marked *Admin*). Note its size.
   - If it isn't listed, `C:\Windows\Temp` wasn't readable without admin rights, so it measured 0 B. In that case use **Component servicing logs** or **Windows Update downloads** instead.
3. Review & Clean → the review says "1 item needs administrator permission". Confirm.
4. **Expect:** exactly one UAC prompt, for "sweep-helper". Accept it.
5. **Expect:** the summary shows the item removed or partly removed, with files in use listed as "In use". The main Sweep window was never elevated: Task Manager → Details → "Elevated" column shows "No" for `sweep.exe`.
6. Repeat steps 2–3 and **decline** the UAC prompt. **Expect:** the item is "Skipped — Administrator permission declined", and any other selected items were still cleaned.

### B. Native tools (task 6.8)

| Tool | How to reach it | Expect |
|---|---|---|
| Uninstall in Settings | Explorer → Program Files → any app → details → "Uninstall in Settings" → Open it | Settings opens on Apps > Installed apps. Sweep deleted nothing. |
| Open Storage Sense | Smart Cleanup → Windows.old (only if present) → Open it | Settings opens on System > Storage. |
| Open Disk Cleanup | Explorer → System Volume Information → details → Open Disk Cleanup | The Disk Cleanup window opens. |
| Clean up with DISM | Explorer → Windows → WinSxS → details → Clean up with DISM → Run it | One UAC prompt; DISM output streams into the dialog and ends with "DISM finished…". Can take several minutes. |
| Run docker system prune | Dev Junk → Docker Desktop data (only with Docker installed and running) → Run it | Docker's output streams in and ends with "Total reclaimed space". Volumes are untouched (`docker volume ls` shows the same list). |
| Cancel | Any tool → Cancel | Nothing runs. |

### C. End to end (task 8.3)

1. Scan **C:** and note the free space shown on the home screen.
2. Smart Cleanup → select **Your temporary files** and one browser cache.
3. Review & Clean → check the total and that the destination is "Recycle Bin" → confirm.
4. **Expect:** the summary shows space freed and lists files in use as skipped.
5. History → **expect** the new entry, newest first, with each item's original location and "Restore it from the Recycle Bin."
6. Open the Recycle Bin → restore one item → **expect** it back at its original location.
7. Scan again → **expect** free space up by roughly the amount freed (minus what you restored). The Recycle Bin still holds the rest until you empty it.

### Results

| Date | Build | A | B | C | Notes |
|---|---|---|---|---|---|
| 2026-11-28 | 0.1.0 (feat/sweep-v1) | not run | not run | not run | Tasks 6.7, 6.8 and 8.3 were closed at the owner's request before these checks ran. Their automated parts pass (helper protocol and refusals, tool routing, review and history flows). Run A–C before the first public release. |
