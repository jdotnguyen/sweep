# Sweep rules

Rules are how Sweep knows what a folder or file is. Each rule says where something lives, what it is, how safe it is to remove, and how to get it back. Sweep shows that to the user in the info panel and uses the tier to decide what may be selected.

Rules are plain YAML, one pack per area:

```
rules/
  windows/system.yaml               protected Windows locations (info only)
  windows/temp-and-leftovers.yaml   temp files, update caches, crash dumps, Windows.old
  windows/browsers.yaml             Chrome, Edge, Brave, Opera, Firefox
  windows/apps.yaml                 Teams, Discord, Slack, Spotify, Adobe, games, your folders
  dev/developer.yaml                node_modules, target/, package caches, SDKs, Docker
  rules.schema.json                 JSON Schema for editors and CI
```

## A rule

```yaml
- id: chrome-cache                  # unique, kebab-case
  name: Chrome cache                # shown in lists
  os: [windows]                     # windows | macos | linux
  category: browser-caches          # see "Categories" below
  tier: SAFE                        # SAFE | SAFE* | CAUTION | DANGER
  match:
    paths:
      - "%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache"
  what: Copies of web pages and images Chrome saved to load sites faster.
  creator: Google Chrome
  if_removed: Sites load a little slower until the cache refills. You stay signed in.
  restore: Rebuilt automatically as you browse.
  action: delete                    # delete | none | native:<tool>
  sources: ["Google Chrome Help: Clear cache & cookies"]
```

Optional fields:

| Field | Default | Meaning |
|---|---|---|
| `needs_admin` | `false` | Removing it needs administrator rights; Sweep asks Windows for permission for this item only. |
| `contents_only` | `false` | Clean what is inside but keep the folder itself. Use it for folders programs expect to exist, such as `%TEMP%`. |
| `item_only` | `false` | The rule describes only the matched item, not what is inside. Use it for containers such as your user folder, whose contents are many unrelated things. |

## Tiers

| Tier | Use it when | Example |
|---|---|---|
| `SAFE` | It regenerates automatically and the user will not notice. | Browser cache, temp files |
| `SAFE*` | It regenerates, but at a cost: a re-download, a rebuild, a slower first run. | npm cache, `node_modules`, shader caches |
| `CAUTION` | It is the user's data, or hard to recreate. | Downloads, browser profiles, Android emulators |
| `DANGER` | Removing it can break Windows or installed programs. | `C:\Windows`, Program Files, WinSxS |

If you are unsure between two tiers, pick the more cautious one.

## Matching

**`paths`** are absolute locations that start with an anchor:

`%SYSTEMDRIVE%` `%WINDIR%` `%PROGRAMFILES%` `%PROGRAMFILES(X86)%` `%PROGRAMDATA%` `%USERPROFILE%` `%APPDATA%` `%LOCALAPPDATA%` `%TEMP%` `~`

- Use `/` as the separator, even on Windows.
- `*` matches one folder name (`User Data/*/Cache` matches `User Data/Default/Cache`, not `User Data/a/b/Cache`).
- `**` matches any depth. Use it sparingly.
- Matching is case-insensitive on Windows.

**`dir_name`** matches a folder by name anywhere, but only when one of the `requires_sibling` files sits next to it. This is how build output is recognized without matching every folder called `target` or `build`:

```yaml
  match:
    dir_name: node_modules
    requires_sibling: [package.json]
```

When several rules match the same item, the most specific one wins (the one with the most literal folder names). If two are equally specific, the more cautious tier wins.

## Actions

| Action | Meaning |
|---|---|
| `delete` | Sweep may move it to the Recycle Bin after the user reviews and confirms. |
| `none` | Information only. The item itself can't be selected. Single items inside it can, and they are treated as CAUTION. |
| `native:<tool>` | Sweep offers the proper tool instead of deleting files: `apps-uninstall`, `dism-cleanup`, `storage-sense`, `docker-prune` or `disk-cleanup`. |

## What rules can never do

- **Unlock system locations.** Everything under `C:\Windows`, Program Files and `ProgramData\Microsoft` is DANGER no matter what a rule says. A short list of exceptions (such as `Windows\Temp`) lives in `src-tauri/src/classify/floor.rs`, in code, so only a reviewed code change can add one.
- **Match by name alone.** `dir_name` without `requires_sibling` is rejected.
- **Be too broad.** A deleting rule like `%TEMP%/**` is rejected; it needs at least one literal folder name after the anchor.
- **Delete DANGER items.** A DANGER rule can't use `action: delete`.

## Checking your rule

```
npm run validate:rules   # schema check, fast
npm run test:rust        # full check: the build validates every rule, and tests make sure personal files never come out SAFE
```

See [CONTRIBUTING.md](../CONTRIBUTING.md) for how rule pull requests are reviewed.
