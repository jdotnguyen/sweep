# cleanup-history Specification

## Purpose

Keeps a local, private record of every cleanup Sweep performed so users can see what was removed, how much space it freed, and how to get it back.

## Requirements

### Requirement: Every cleanup is recorded
For each executed cleanup the system SHALL record:
- date and time
- each item's path, size, and tier
- the destination (Recycle Bin, permanent, or native tool)
- the result for each item (removed, skipped with reason, or not started)
- total space freed

#### Scenario: Entry created
- **WHEN** a cleanup completes or is stopped
- **THEN** a History entry with all of the above is saved

### Requirement: History is local and private
History SHALL be stored only on the local machine in the user's application data folder and SHALL never be sent anywhere. The user SHALL be able to clear all History from Settings.

#### Scenario: Clear history
- **WHEN** the user chooses "Clear history" and confirms
- **THEN** all History entries are deleted and the History view is empty

### Requirement: History view
The History view SHALL list past cleanups, newest first, with the date, space freed, and item count. Opening an entry SHALL show its per-item details.

#### Scenario: Browse history
- **WHEN** the user opens the History view after three cleanups
- **THEN** three entries are listed newest first, each with its freed space

### Requirement: Restore guidance
For items sent to the Recycle Bin, a History entry SHALL offer to open the Recycle Bin. Each item SHALL show the original path so the user can find and restore it. For permanently deleted items and native-tool runs, the entry SHALL state that Sweep cannot restore them and show the rule's restore method, such as "run npm install".

#### Scenario: Recycle Bin item
- **WHEN** the user opens a History entry whose items went to the Recycle Bin
- **THEN** it shows "Open Recycle Bin" and each item's original location

#### Scenario: Permanently deleted item
- **WHEN** the user opens a History entry for a permanent deletion
- **THEN** each item shows "Cannot be restored by Sweep" and its restore method
