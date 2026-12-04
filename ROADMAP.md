# Roadmap

One feature at a time, through every layer: Rust core, bridge, app.
The mockups in `design/chjave.figcraft` are the reference for each screen.

## Prototype: replace the launcher extension on the Mac

- [x] List the entries of the store
- [x] Search: type a few letters, the list narrows
- [x] Floating panel, opened from anywhere with `⌥Space`
- [ ] Copy the password with `↵`: decrypt with GnuPG, concealed clipboard, cleared after 45 s
- [ ] Copy the 2FA code with `⌘↵`
- [ ] Most used entries first

## Daily use

- [ ] Detail of an entry (`Tab`), actions (`⌘K`)
- [ ] Sync with Git, state always visible
- [ ] Create, edit, move, delete an entry
- [ ] Explicit errors: missing key, locked agent, conflict
- [ ] Fonts bundled in the app, real menu bar icon

## Command line

- [ ] `chjave ls`, `show`, `otp`, with `--json`

## Later

- [ ] Mac application window: folders, sharing, history, settings, health
- [ ] iPhone app and AutoFill
- [ ] Intel Macs, signed and notarized builds
