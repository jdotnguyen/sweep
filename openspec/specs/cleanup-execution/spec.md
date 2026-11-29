# cleanup-execution Specification

## Purpose

Carries out a confirmed cleanup safely. It moves items to the Recycle Bin by default, routes system areas to the proper native tools, and requests administrator rights only for the specific operations that need them.

## Requirements

### Requirement: Recycle Bin by default
Confirmed items SHALL be moved to the Recycle Bin unless the user enabled permanent delete and confirmed it on the review screen.

#### Scenario: Default destination
- **WHEN** the user confirms a cleanup with default settings
- **THEN** the items are moved to the Recycle Bin and can be restored from there

### Requirement: Locked or failed items are skipped
If an item cannot be removed because it is in use or permission is denied, the system SHALL skip it, continue with the remaining items, and report each skipped item with its reason.

#### Scenario: File in use
- **WHEN** a temp file is held open by another process
- **THEN** it is skipped, the rest of the cleanup completes, and the summary lists it as "In use"

### Requirement: Execution stays inside selected paths
The system SHALL remove only the confirmed paths and their contents. It SHALL NOT follow links or junctions out of a selected folder while removing it.

#### Scenario: Junction inside selected folder
- **WHEN** a selected folder contains a junction pointing to `C:\Users\<user>\Documents`
- **THEN** the junction itself is removed and the Documents folder is untouched

### Requirement: Progress and summary
The system SHALL show progress during execution. On completion it SHALL show a summary with:
- space freed
- items removed
- items skipped, with reasons
- the destination used

#### Scenario: Completion summary
- **WHEN** a cleanup finishes
- **THEN** the summary shows the bytes freed and links to the History entry

### Requirement: Native-tool routing
Items whose rule specifies a native tool SHALL run or open that tool instead of file deletion. Before it runs, the system SHALL show what the tool does and get a confirmation. Native tools include:
- Settings > Apps uninstall
- DISM component cleanup
- Storage Sense / Windows.old removal
- `docker system prune`

#### Scenario: Uninstall routing
- **WHEN** the user chooses "Uninstall" on a large installed application
- **THEN** Windows Settings > Apps opens on the uninstall page and Sweep deletes nothing itself

#### Scenario: DISM routing
- **WHEN** the user chooses "Clean up with DISM" and confirms
- **THEN** the system runs the component cleanup with elevation and shows its output and result

### Requirement: Unelevated by default, elevation on demand
The app SHALL run without administrator rights. When a confirmed operation needs elevation, the system SHALL request it through the operating system prompt for that operation only. The elevated part SHALL accept only a fixed allowlist of operations on paths that have been re-validated.

#### Scenario: System temp cleanup needs elevation
- **WHEN** a confirmed cleanup includes `C:\Windows\Temp`
- **THEN** the user sees one UAC prompt before that item, and the main app stays unelevated

#### Scenario: Elevation declined
- **WHEN** the user declines the UAC prompt
- **THEN** items that need elevation are skipped with the reason "Administrator permission declined" and all other items proceed

#### Scenario: Disallowed elevated request
- **WHEN** the elevated part receives a request for an operation or path outside its allowlist
- **THEN** it refuses the request and nothing is changed

### Requirement: Cleanup can be stopped
The user SHALL be able to stop a running cleanup. Items already processed SHALL stay processed, the remaining items SHALL be left untouched, and both SHALL be reported.

#### Scenario: Stop midway
- **WHEN** the user presses Stop after 40 of 100 items
- **THEN** no further items are removed and the summary shows 40 processed and 60 not started
