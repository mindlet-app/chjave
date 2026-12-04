# Roadmap

One feature at a time, through every layer: Rust core, bridge, app.
The mockups in `design/chjave.figcraft` are the reference for each screen.

## Prototype: replace the launcher extension on the Mac

- [x] List the entries of the store
- [x] Search: type a few letters, the list narrows
- [x] Floating panel, opened from anywhere with `⌥Space`
- [x] Copy the password with `↵`: decrypt with GnuPG, concealed clipboard, cleared after 45 s
- [x] Copy the 2FA code with `⌘↵`
- [x] Most used entries first
- [x] Banner after a copy, with the countdown until the clipboard is cleared
- [x] Menu bar item: sync state, recent entries
- [x] Sync with Git from the panel and the menu, state always visible
- [x] Explicit errors: missing key, locked agent, no 2FA code, offline

## Daily use

- [ ] Detail of an entry (`Tab`), actions (`⌘K`)
- [ ] Create, edit, move, delete an entry
- [ ] Resolve a sync conflict in the app
- [ ] Fonts bundled in the app, real menu bar icon

## Command line

- [x] `chjave` alone: full-screen selector, `↵` copies the password, `ctrl-o` the 2FA code
- [x] `show`, `otp`, `ls`, `add`, `gen`, `status`, `sync`, `init`, `doctor`, with `--json`
- [x] English and French, colours that degrade (`NO_COLOR`), exit codes that mean something
- [ ] `edit`, `mv`, `rm`, `log`, `restore`, `share`, shell completion
- [ ] `gen --words` (needs a word list)

## Later

- [ ] Mac application window: folders, sharing, history, settings, health
- [ ] iPhone app and AutoFill
- [ ] Intel Macs, signed and notarized builds
