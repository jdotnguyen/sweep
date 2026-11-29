# cleanup-review Specification

## Purpose

Ensures nothing is removed without the user's explicit, informed choice. Selection always leads to a review screen and a confirmation, with stronger safeguards for riskier items.

## Requirements

### Requirement: Explicit selection only
The system SHALL NOT select any item automatically. Items SHALL enter the cleanup selection only through a user action on that item or on a category the user expands and checks.

#### Scenario: Category checkbox
- **WHEN** the user checks the "Browser caches" category
- **THEN** only SAFE and SAFE\* items in that category are selected, and the selected total updates

### Requirement: DANGER and Unknown items cannot be selected for deletion
DANGER items SHALL NOT be selectable for deletion. They SHALL show only info and, where defined, a native-tool action. Unknown items SHALL be selectable only from the Explorer or Large Files views, individually, and SHALL be treated as CAUTION during review.

#### Scenario: DANGER checkbox disabled
- **WHEN** the user views WinSxS
- **THEN** it has no selectable checkbox and offers "Clean up with DISM" instead

#### Scenario: Unknown treated as CAUTION
- **WHEN** the user selects an Unknown 3 GB folder in Explorer and opens Review
- **THEN** the folder appears with the CAUTION treatment and the text "Sweep does not recognize this item"

### Requirement: Review screen is mandatory
The system SHALL NOT perform any removal without first showing a review screen. The review screen SHALL list:
- every selected item, grouped by tier, with its size
- the total size
- the destination (Recycle Bin or permanent)

There SHALL be no control anywhere in the app that removes items without passing through review.

#### Scenario: Clean button opens review
- **WHEN** the user has items selected and presses "Review & Clean"
- **THEN** the review screen opens and nothing has been removed yet

### Requirement: CAUTION items require per-item acknowledgement
Each CAUTION item on the review screen SHALL show its warning and restore method and SHALL require its own "I understand" acknowledgement. The confirm button SHALL stay disabled until every CAUTION item is acknowledged or removed from the selection.

#### Scenario: Unacknowledged item blocks confirm
- **WHEN** the review contains two CAUTION items and only one is acknowledged
- **THEN** the confirm button is disabled and shows "1 item needs acknowledgement"

### Requirement: Items can be removed from review
The user SHALL be able to remove any item from the selection on the review screen. Pressing Cancel SHALL return to the previous view with the selection intact.

#### Scenario: Cancel keeps selection
- **WHEN** the user presses Cancel on the review screen
- **THEN** no files are changed and the previous selection is still checked

### Requirement: Permanent delete needs stronger confirmation
Permanent deletion SHALL be off by default and enabled only in Settings. When the destination is permanent:
- the review screen SHALL state that items cannot be restored
- the confirm control SHALL require a deliberate action (press-and-hold or typing the item count)

#### Scenario: Permanent confirm
- **WHEN** permanent delete is enabled and the user reaches review
- **THEN** the confirm control is styled as destructive and must be held for 2 seconds to proceed

### Requirement: Selection is re-validated before execution
Immediately before execution, the system SHALL re-check each selected path. It SHALL drop items that no longer exist, have become links, or now classify as DANGER, and SHALL tell the user what was dropped.

#### Scenario: Path changed since scan
- **WHEN** a selected folder was replaced by a junction after the scan
- **THEN** it is skipped and the summary lists it as "Changed since scan — skipped"
