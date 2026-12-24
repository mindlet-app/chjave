# Roadmap

One feature at a time, through every layer: Rust core, bridge, app.
The mockups in `design/chjave.figcraft` are the reference for each screen.

## Prototype: replace the launcher extension on the Mac

- [x] List the entries of the store
- [x] Search: type a few letters, the list narrows
- [x] Floating panel, opened from anywhere with `⌥Space`
- [x] Copy the password with `↵`: decrypt with GnuPG, concealed clipboard, cleared after 45 s
- [x] Copy the 2FA code with `⌘↵`
- [x] Add a 2FA code from its QR code (capture, paste or drop) or its secret key alone
- [x] Most used entries first
- [x] Banner after a copy, with the countdown until the clipboard is cleared
- [x] Menu bar item: sync state, recent entries
- [x] Sync with Git from the panel and the menu, state always visible
- [x] Explicit errors: missing key, locked agent, no 2FA code, offline

## Mac application window

- [x] Three columns: sections and folders, list, detail of an entry
- [x] Reveal, copy password, username and 2FA code; "Codes 2FA" and "Récents" views
- [x] Create (with the password generator), edit, delete an entry
- [x] Sync state and journal, offline
- [x] First launch in four steps: store, key, backup, Mac
- [x] Locked window, dark theme
- [x] Shortcuts on every keyboard layout: `⌘1` is the 1 key, on AZERTY too
- [x] `⌘N` and `⌘O` from the floating panel; what was searched becomes the new name
- [x] A short notice after a copy, fading in and out, instead of a 45 s banner
- [x] The island: after a copy the notch of the MacBook opens and says "password
      copied", then keeps two small signs, one on each side: the square of Chjave and
      a square outline that empties until the clipboard is cleared. On a screen
      without a notch it hangs from the middle of the menu bar.
- [x] The island, next: a click on it clears the clipboard now; sync and lock can
      speak there too
- [ ] Check with real input: mouse, focus, Touch ID, GnuPG passphrase dialog
- [x] A choice of colours in the settings (General › Colour): violet, blue, green,
      graphite. Every colour is a role written once in `design/kit.py`; an accent is one
      more set of its three roles, exported to `Assets.xcassets/Accents`, read live
- [x] Settings window (`⌘,`): open at login, appearance, global shortcut, lock delay,
      lock on sleep, clipboard and reveal delays, sync, keys and their backup, about
- [x] A full menu bar while a window is open, one path per shortcut: what a menu lists,
      the menu runs
- [x] Logo, app icon, menu bar icon drawn from the sign; fonts bundled in the app
- [x] Move and rename an entry from Edit, as `pass mv` does
- [x] The assistant: describe a new account in a sentence, a model suggests where to file
      it and fills in the fields. Anthropic first, behind an interface any provider can
      take; the key in the keychain; the person chooses what leaves the Mac
- [x] "Tidy my store" (`⌘⇧T`): the assistant reads the names only, proposes a plan of
      moves, each accepted or skipped one by one, each its own commit
- [ ] The assistant, next: more providers (OpenAI…)
- [x] History and restore: the versions of an entry (`⌘Y`), each compared with today field
      by field, the old password copied or revealed on demand; restoring chosen fields
      makes a new version
- [x] Health (`⌘5`): one list of points to look at, the most serious first, each with
      the button that settles it: the key backup, unsent changes, reused, weak and old
      passwords, websites without 2FA, keys that expire. Decrypted in memory, never written
- [x] Import from another password manager (`⌘⇧I`): the CSV of Apple Passwords,
      Bitwarden, 1Password, Chrome or Firefox, each account filed by its address, one
      commit; then the file in clear is erased, not put in the Trash
- [x] Sharing a folder: who can decrypt it, a person added once their fingerprint is
      read aloud, a person taken off with the passwords to change, followed in Health
- [x] Resolve a sync conflict in the app
- [x] Folders as a tree; move or rename a folder (`⌘E`)
- [x] Search by several words, in any order, glued or with a slip
- [x] Sheets and columns that fit a small window
- [ ] A shared folder with its own Git repository, inside each person's private store, as
      `pass` allows: the others see that folder only, not the names of the rest

## Command line

- [x] `chjave` alone: full-screen selector, `↵` copies the password, `ctrl-o` the 2FA code
- [x] `show`, `otp`, `ls`, `add`, `gen`, `status`, `sync`, `init`, `doctor`, with `--json`
- [x] English and French, colours that degrade (`NO_COLOR`), exit codes that mean something
- [x] Secrets for developers: `env:` and `expires:` lines, `.env.chjave` references,
      `run` and `env`, `add --env --expires --from-file`; a Dev section in the window
- [ ] Dev secrets, next: a hook for direnv, a reminder from the menu bar before a key
      expires, `${VAR}` expansion in `.env.chjave`
- [x] Completion in zsh: commands, options, entries found by their letters and the most
      used first, folders, fields, dev secrets
- [ ] Completion in bash and fish
- [ ] `edit`, `mv`, `rm`, `log`, `restore`, `share`
- [ ] `gen --words` (needs a word list)

## Later

- [ ] iPhone app and AutoFill; the copy countdown as a Live Activity in the Dynamic Island
- [ ] Intel Macs
- [x] Signed and notarized builds: Developer ID of Mindlet, accepted by Apple
- [x] Updates from the app: Sparkle, the appcast on GitHub Releases, signed with EdDSA,
      installed when the app quits
