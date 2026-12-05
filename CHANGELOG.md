# Changelog

What changed in each version of Chjave, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- **Notes when creating an entry**: the new-entry sheet has a Notes field, so recovery
  codes or a security question go in at once instead of through Edit afterwards.
- **Rename or move an entry**, as `pass mv` does: Edit has a Name field. Typing
  `perso/github` instead of `github` moves the entry to the `perso` folder. If the new
  folder is encrypted for other people, the entry is encrypted again for them. Its history
  and what Chjave knows of its use follow it, and the sync journal says who moved what.
- **An installation window**: the disk image opens on the app, Applications and a path
  of squares between them, on the paper of the app, with one line: drag Chjave into
  Applications.

### Fixed

- A save and the sync that follows it could run Git at the same moment, and a `git status`
  could drop what the save had just staged. Git now runs without its optional locks.

## [0.1.0] - not released yet

The first version meant to be installed. It works on the real store, with the real key.

### Added

- **Licence**: Chjave is free software, under the GNU GPL, version 3 or later. The text
  ships inside the app and is shown in Settings › About.
- **Floating panel**, opened from anywhere with `⌥Space`: search, copy the password with
  `↵`, the 2FA code with `⌘↵`, most used entries first.
- **The island**: after a copy, the notch says what was copied and counts down until the
  clipboard is cleared. On a screen without a notch it hangs from the menu bar.
- **Menu bar item**: sync state, recent entries, lock.
- **Window**: sections and folders, list, detail; create, edit and delete an entry;
  password generator; sync state and journal; first launch in four steps; lock with
  Touch ID.
- **Settings, main menu and About window.**
- **Command line** `chjave`: full-screen selector, `show`, `otp`, `ls`, `add`, `gen`,
  `status`, `sync`, `init`, `doctor`, each with `--json`.
- English and French, light and dark themes, shortcuts that work on every keyboard layout.
- App icon, menu bar icon and logo. Inter and JetBrains Mono ship inside the app.
- `scripts/release.sh` builds a signed disk image, and notarizes it when a Developer ID
  certificate is available.

### Known limits

- Apple silicon only.
- Not notarized yet: the build runs on the Mac that built it.
- No move, rename, history, sharing or import in the app yet. See [ROADMAP.md](ROADMAP.md).
