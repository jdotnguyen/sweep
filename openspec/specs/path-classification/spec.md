# path-classification Specification

## Purpose

Identifies what scanned folders and files are, using a curated rules database. For each item it says how safe removal is and what removing it means. Items it does not recognize get no advice.

## Requirements

### Requirement: Rules database ships with the app
The system SHALL ship a rules database of known folders and files, organized as rule packs per area (for example Windows system, browsers, developer tools, games). It SHALL work fully offline.

#### Scenario: Classification offline
- **WHEN** the computer has no network connection
- **THEN** scanned items are still classified using the bundled rules

### Requirement: Every rule carries complete information
Each rule SHALL define:
- the paths it matches
- the operating systems it applies to
- a safety tier
- a plain-language description of what the item is
- what creates it
- what happens if it is removed
- how to restore it

The rules database SHALL be rejected at build time if any rule is missing these fields.

#### Scenario: Incomplete rule rejected
- **WHEN** a rule pack contains a rule with no "what happens if removed" text
- **THEN** rules validation fails and names the rule and the missing field

### Requirement: Safety tiers
Every matched item SHALL have exactly one tier:
- **SAFE**: regenerates automatically with no user impact.
- **SAFE\***: regenerates, but with a cost such as re-downloading or rebuilding.
- **CAUTION**: user data or hard to recreate.
- **DANGER**: removing it can break the operating system or installed apps.

#### Scenario: Tier displayed
- **WHEN** an item matches a rule with tier CAUTION
- **THEN** the item shows the CAUTION badge and the rule's warning text

### Requirement: Paths are matched precisely
Rules SHALL match by known locations, including environment-based locations such as the user's temp folder. A rule SHALL NOT match by folder name alone anywhere on disk unless the rule explicitly declares a marker that must also be present, such as a `package.json` beside a `node_modules` folder.

#### Scenario: Name-only folder not matched
- **WHEN** a user folder named `cache` contains personal files and no rule covers that location
- **THEN** the folder is classified as Unknown, not SAFE

#### Scenario: Marker-based developer rule
- **WHEN** a `node_modules` folder sits next to a `package.json`
- **THEN** it matches the node_modules rule with tier SAFE\* and a restore method of "run npm install"

#### Scenario: Marker rules ignore program and tool data
- **WHEN** a `node_modules` folder with a `package.json` beside it sits inside an installed program, application data, or a tool folder such as `~/.vscode`
- **THEN** it is not matched as a project's build output, because it belongs to that program

### Requirement: Most specific rule wins
When more than one rule matches an item, the system SHALL apply the rule with the most specific (longest) matching path. If equally specific rules disagree on tier, the system SHALL use the more cautious tier.

#### Scenario: Nested rules
- **WHEN** a broad rule covers `%LOCALAPPDATA%` as CAUTION and a specific rule covers `%LOCALAPPDATA%\Google\Chrome\User Data\*\Cache` as SAFE
- **THEN** the Chrome cache folder is classified SAFE and its sibling profile data stays CAUTION

### Requirement: System-critical locations are DANGER
Operating system and installed program locations SHALL be classified DANGER, including the Windows directory, System32, WinSxS, Program Files, the page file, and the hibernation file. This SHALL hold even if a more specific rule tries to mark something inside them as deletable, except for rules that route to a native tool and the code-owned exemptions below.

#### Scenario: Program Files protected
- **WHEN** the user views `C:\Program Files\SomeApp`
- **THEN** it is classified DANGER, offers "Uninstall via Settings > Apps", and offers no delete action

#### Scenario: Rule pack cannot unlock a system path
- **WHEN** a rule pack marks `C:\Windows\System32\DriverStore` as SAFE with a delete action
- **THEN** the item is still classified DANGER

### Requirement: System-path exemptions are owned by the application code
The only system-critical locations where deletion is allowed SHALL be a fixed exemption list defined in the application code, not in rule packs, such as the Windows temp folder, the Windows Update download cache, and crash dumps. Inside an exempt location, the matching rule decides the tier.

#### Scenario: Code-owned exemption
- **WHEN** the user views `C:\Windows\Temp`
- **THEN** it is classified by its rule (SAFE) and can be selected for cleanup

### Requirement: Unknown items get facts, not advice
Items that match no rule SHALL be classified Unknown. The system SHALL show:
- size
- item count
- last modified date
- the likely owning application, inferred from known parent folders, labeled as a guess

It SHALL NOT state that an Unknown item is safe to remove.

#### Scenario: Unrecognized folder
- **WHEN** the user selects a folder no rule covers
- **THEN** the info panel shows "Unknown — not in Sweep's rules", the facts above, and a "Search the web for this folder" link

### Requirement: Web search is user-initiated only
The system SHALL make no network requests during classification. The "Search the web" link SHALL open the user's default browser only when clicked. The query SHALL contain the folder name, not the user's full path or user name.

#### Scenario: Search query omits user name
- **WHEN** the user clicks "Search the web" for `C:\Users\alex\AppData\Local\FooBar`
- **THEN** the browser opens a search for the folder name and its generic location (for example "FooBar AppData Local folder") without "alex"
