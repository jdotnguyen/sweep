# disk-scan Specification

## Purpose

Lets the user scan a drive or folder to learn how much space each folder and file uses, with live progress and without needing administrator rights.

## Requirements

### Requirement: User can scan a drive or folder
The system SHALL let the user start a scan of any mounted drive or any folder they choose, and SHALL list mounted drives with their total and free space before a scan starts.

#### Scenario: Scan a whole drive
- **WHEN** the user selects drive C: and starts a scan
- **THEN** the system walks every folder it can read under C: and builds a size-ranked tree of the drive

#### Scenario: Scan a chosen folder
- **WHEN** the user picks a folder such as `C:\Users\<user>\Documents\Git` and starts a scan
- **THEN** the system scans only that folder and its descendants

### Requirement: Sizes are measured as allocated space on disk
The system SHALL report for every folder the total allocated size of all files beneath it and the file count, and SHALL count hard-linked files only once within a scan.

#### Scenario: Folder size includes descendants
- **WHEN** a folder contains 2 GB directly and 3 GB in subfolders
- **THEN** the folder is reported as 5 GB

#### Scenario: Hard links are not double counted
- **WHEN** the same file is hard-linked from two folders within the scan
- **THEN** its size is counted once in the scan total

### Requirement: Symbolic links and junctions are not followed
The system SHALL NOT follow symbolic links, directory junctions, or mount points during a scan, and SHALL show them as zero-size link entries.

#### Scenario: Junction encountered
- **WHEN** the scan reaches a junction such as `C:\Users\All Users`
- **THEN** the junction is listed as a link and its target is not scanned through it

### Requirement: Scan reports live progress
The system SHALL show progress while scanning: bytes and items counted so far, the current path, and elapsed time. The UI SHALL remain responsive during the scan.

#### Scenario: Progress during a long scan
- **WHEN** a scan is running
- **THEN** the counts and current path update at least once per second and the user can still navigate the app

### Requirement: Scan can be cancelled
The system SHALL let the user cancel a running scan. Results gathered so far SHALL be kept and marked as partial.

#### Scenario: Cancel mid-scan
- **WHEN** the user presses Cancel during a scan
- **THEN** scanning stops within two seconds and the views show the partial results labeled "Partial scan"

### Requirement: Unreadable locations are reported, not fatal
The system SHALL continue scanning when a folder cannot be read, SHALL record the folder as inaccessible, and SHALL show the count of inaccessible folders after the scan.

#### Scenario: Access denied without elevation
- **WHEN** the unelevated scan reaches a folder it has no permission to read
- **THEN** the folder is marked "Not accessible", the scan continues, and the summary shows how many folders could not be read

### Requirement: Scanning never modifies the disk
The system SHALL NOT create, modify, or delete any file on the scanned drive as part of scanning.

#### Scenario: Read-only scan
- **WHEN** a scan completes
- **THEN** no file or folder in the scanned location has been changed by the scan
