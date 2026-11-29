# storage-views Specification

## Purpose

Presents scan results in views that help the user understand where space went: an overview, curated culprits, a visual explorer, large files, and developer junk. Each item has a detailed info panel.

## Requirements

### Requirement: Overview view
The Overview SHALL show:
- each scanned drive's used and free space
- the total size of rule-matched reclaimable items, grouped by safety tier
- the largest top-level folders
- the amount currently selected for cleanup

#### Scenario: After a scan
- **WHEN** a scan of C: completes
- **THEN** the Overview shows C:'s usage bar, reclaimable totals for SAFE, SAFE\*, and CAUTION, and the top folders by size

### Requirement: Smart Cleanup view
The Smart Cleanup view SHALL list rule-matched items grouped by category (for example Temporary files, Browser caches, Windows leftovers, App caches, Developer). Each row SHALL show:
- name
- size
- tier badge
- the number of matched locations

Rows SHALL be sortable by size and tier. No row SHALL be selected by default.

#### Scenario: Nothing pre-selected
- **WHEN** the Smart Cleanup view first opens after a scan
- **THEN** every checkbox is unchecked and the selected total is 0 bytes

#### Scenario: Grouped multi-location item
- **WHEN** temp files are found in both `%TEMP%` and `C:\Windows\Temp`
- **THEN** the row shows the combined size, and expanding it lists each location with its own size

### Requirement: Explorer view
The Explorer SHALL show the scanned tree as a size-proportional treemap together with a navigable folder list. Items SHALL be colored by safety tier, with Unknown shown in a neutral color. The user SHALL be able to drill into a folder and navigate back up.

#### Scenario: Drill down
- **WHEN** the user double-clicks a folder in the treemap
- **THEN** the treemap and list re-root to that folder and a breadcrumb shows the path back to the drive

### Requirement: Large Files view
The Large Files view SHALL list the largest individual files in the scan. It SHALL show size, type, last modified date, and tier, and SHALL let the user filter by minimum size and by type.

#### Scenario: Filter by size
- **WHEN** the user sets the minimum size to 1 GB
- **THEN** only files of 1 GB or more are listed, largest first

### Requirement: Dev Junk view
The Dev Junk view SHALL list developer artifacts matched by developer rules, grouped by project or tool, such as:
- `node_modules`
- Rust `target`
- Gradle and Maven caches
- package manager caches
- Docker data

It SHALL show each project's last-modified date so stale projects are easy to spot.

#### Scenario: Stale project highlighted
- **WHEN** a project's newest source file is older than 90 days
- **THEN** its build artifacts are marked "Stale" in the Dev Junk view

### Requirement: Info panel for every item
Selecting any item in any view SHALL open an info panel. For rule-matched items the panel SHALL show:
- full path
- size
- tier with its explanation
- what it is
- what creates it
- what happens if removed
- how to restore it
- the available action (delete, or the native tool to use)

For Unknown items the panel SHALL follow the path-classification Unknown requirement.

#### Scenario: Info for a SAFE\* item
- **WHEN** the user selects the npm cache
- **THEN** the panel explains it is downloaded package data, that removing it makes future installs re-download packages, and that it is rebuilt automatically

### Requirement: Open location
Every item SHALL offer "Show in File Explorer", which opens the item's location without modifying anything.

#### Scenario: Reveal item
- **WHEN** the user clicks "Show in File Explorer" on an item
- **THEN** File Explorer opens with that item highlighted
