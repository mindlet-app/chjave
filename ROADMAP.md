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
- [x] Spaces: a shared folder with its own Git repository, inside each person's private
      store, as `pass` allows: the others see that folder only, not the names of the rest
- [x] Who changed what, a notification when someone does, a clean departure
- [x] A deletion undone from the journal
- [x] Favorites (`⌘D`), kept on this Mac
- [x] A folder at a glance: its dev secrets, its accounts, its last change, its people
- [x] Files kept with an entry (`a/b.files/name.gpg`), previewed and written out
- [ ] The files of an entry on the iPhone

## In the browser

- [x] An extension for Chrome, Brave, Edge, Arc and Chromium: username, password and 2FA
      code filled on the right site only, loaded by hand
- [x] Shipped inside the app with the `chjave` command, set up from Settings
- [ ] The Chrome Web Store, unlisted first
- [ ] A Safari extension inside the app
- [ ] Health teaches the sites of all the entries at once

## Command line

- [x] `chjave` alone: full-screen selector, `↵` copies the password, `ctrl-o` the 2FA code
- [x] `show`, `otp`, `ls`, `add`, `gen`, `status`, `sync`, `init`, `doctor`, with `--json`
- [x] English and French, colours that degrade (`NO_COLOR`), exit codes that mean something
- [x] Secrets for developers: `env:` and `expires:` lines, `.env.chjave` references,
      `run` and `env`, `add --env --expires --from-file`; a Dev section in the window
- [x] Dev secrets, next: a hook for direnv, a reminder from the menu bar before a key
      expires, `${VAR}` expansion in `.env.chjave`
- [x] Completion in zsh: commands, options, entries found by their letters and the most
      used first, folders, fields, dev secrets
- [x] Completion in bash and fish
- [x] `edit`, `mv`, `rm`, `log`, `restore`, `share`
- [x] `file`: the files kept with an entry
- [ ] `file`, next: rename a file, bring back a deleted one
- [x] Spaces from the terminal: share, join, invite, accept, leave
- [x] `chjave doctor` and the MCP server look at every space
- [ ] `edit --editor`: the whole text in your editor
- [ ] `gen --words` (needs a word list)

## iPhone

Native: SwiftUI on the same Rust core, through the same UniFFI bridge. The goal is the
Passwords app of the iPhone, on a `pass` store, and further. iOS 27 SDK, iOS 26.2 and
later: the save and generate APIs of AutoFill need it, and so does the accessory above
the tab bar.
The APIs, their versions and their sources are in [docs/ios.md](docs/ios.md).

### Phase 0: a core that runs without `gpg` and `git`

iOS starts no other program. What `gpg.rs` and `git.rs` ask of the binaries, the core
does itself; on the Mac the binaries stay, behind the same interface.

- [x] One interface for OpenPGP and one for Git in `chjave-core`, two implementations
      each: the programs (Mac, command line) and in-process (iPhone, later Android),
      behind the `native` feature
- [x] OpenPGP in-process with rPGP (`pgp`, pure Rust): decrypt, encrypt to every
      recipient of `.gpg-id`, read keys. Sequoia reads no OCB packet, which GnuPG 2.4
      writes to its own keys: a store made by GnuPG opens
- [x] Tested against a store made by GnuPG 2.5 (default keys, OCB packets, two
      recipients): `tests/native.rs`, a Mac and an iPhone sharing one store
- [ ] The same against GnuPG 2.4 and an RSA key; what cannot be read is said by name
- [x] Git in-process with `git2` (libgit2, vendored): clone, fetch, merge, rebase, push,
      history, conflicts. gitoxide does not push yet
- [x] HTTPS with a token and SSH with a key made on the iPhone (shown as a public key
      to paste on GitHub as a deploy key). GitHub's host keys are known in advance,
      other hosts are trusted on first contact
- [x] `scripts/build-core.sh` for macOS, iOS and the iOS simulator, one XCFramework
- [x] The Mac slice built for macOS 15
- [x] The licence on the App Store, whose terms do not mix with GPL-3.0: Mindlet holds
      the rights and publishes there under the terms of the store, nobody else does

### Phase 1: read on the iPhone

- [x] The Xcode project: the `ChjaveMobile` target, the mark, the accents and the
      fonts shared with the Mac (`Sources/Shared`)
- [x] The App Group and the keychain group shared with the AutoFill extension
- [x] First launch: the store cloned from a Git address, the key, Face ID. The steps of
      the Mac, shaped for a phone
- [ ] After "Erase", a new first launch opens on All, not on Settings
- [ ] Joining a space offers the menu of hosts of the first launch
- [ ] The store from a folder in Files
- [x] The key on the iPhone: the secret key exported from the Mac, as a file or pasted,
      kept in the keychain (this device only); its passphrase behind Face ID
      (`biometryCurrentSet`: new faces forget it)
- [ ] A YubiKey over NFC or USB-C (`openpgp-card`, the APDUs carried by Swift)
- [ ] A key born in the Secure Enclave that never leaves the phone, added as one more
      recipient from the Mac's Sharing (P-256: to be proven end to end first)
- [x] List, search by letters, folders, most used first
- [ ] Favourites and Recents
- [x] Detail of an entry: reveal, copy password, username, 2FA code, open the site
- [x] Copy: the clipboard of this iPhone only (`localOnly`, not sent to the Mac by
      Universal Clipboard) and emptied by iOS itself after the delay (`expirationDate`),
      even if Chjave was quit
- [x] Lock: Face ID, lock delay, the app hidden in the app switcher
- [ ] Revealed fields blurred while the screen is recorded or shared
- [x] Sync on opening and on return, pull to refresh, the state always visible
- [x] English and French
- [ ] Light and dark, the four accents, Dynamic Type, VoiceOver, checked one by one
- [ ] iPad: the three columns of the Mac

### Phase 2: write on the iPhone

- [x] Create, edit, move and rename, delete; the generator with its recipe
- [ ] Rename or move a whole folder (the core is ready)
- [x] Each change a commit, pushed at once or when the network comes back
- [x] "Sync now" finished after leaving the app, and a fetch now and then in the
      background (`BGAppRefreshTask`). A sync is a few kilobytes: the time iOS grants
      an app that leaves is enough, without `BGContinuedProcessingTask` and its system
      progress, kept for a first clone of a large store
- [x] Conflicts chosen field by field, the sync journal
- [x] History of an entry and restore, as `⌘Y` on the Mac
- [x] Add a 2FA code: scan the QR code with the camera, read it from a screenshot or a
      photo, or paste the secret key

### Phase 3: AutoFill

The extension decrypts in its own process, with a small memory budget (about 120 MB):
the core must stay lean there.

- [ ] (Written, to verify on a device.) Passwords suggested above the keyboard in Safari
      and apps. In `pass` the username and address are inside the encrypted file: the app
      learns the site of each entry, and gives iOS the names and the sites, never the
      passwords nor the usernames (`ASCredentialIdentityStore`), after every sync
- [x] The full list from the keyboard, with search, when no suggestion fits
- [ ] (Written, to verify on a device.) 2FA codes filled in the code field (iOS 18)
- [ ] Any field: "AutoFill › Chjave" inserts a username, an address, a note (iOS 18)
- [ ] Save a new password: after a sign-up or a sign-in in Safari or an app, iOS asks
      Chjave to save it; the person chooses the folder (iOS 26.2)
- [ ] Generate a password on a sign-up form, following the rules of the site (its
      `passwordrules` and Apple's list of quirks): strong, alphanumeric or words
      (iOS 26.2)
- [ ] Codes received by SMS or email, offered with the person's consent (iOS 27)
- [x] In the app, a button that turns Chjave on as an AutoFill app (iOS 18), and an
      explanation when it is off

### Phase 4: passkeys

Possible since iOS 17 for an app like Chjave: iOS asks the extension to create the
passkey and later to sign with it. Chjave keeps the private key, so it is in the `pass`
store, encrypted like a password, synced by Git, readable by any Mac of the person.

- [ ] A passkey format in an entry, lines `pass` keeps as they are: site, credential ID,
      user handle, private key, so that a passkey lives next to the password of the
      same account
- [ ] Sign in with a passkey: suggested above the keyboard and in the system sheet
- [ ] Create a passkey when a site offers one
- [ ] Automatic upgrade: right after a sign-in with a password, iOS can ask for a
      passkey without any sheet; created only if the vault is open and the account is
      known, and the password is kept (iOS 18)
- [ ] PRF and largeBlob, the extensions some sites use to encrypt with a passkey
- [ ] The signals of the sites: a passkey deleted on the site, a renamed account
      (iOS 26)
- [ ] Passkeys on the Mac too, through the same kind of extension on macOS
- [ ] In Health: accounts that could have a passkey, passwords still used next to one

### Phase 5: the system

- [ ] The island of the iPhone: after a copy, a Live Activity in the Dynamic Island and
      on the Lock Screen says what was copied and counts down; a button clears now. The
      secret is never in it
- [ ] Control Center, Lock Screen and Action button: open the search, scan a QR code,
      clear the clipboard, lock, sync
- [ ] Widgets: the state of sync, the points of Health; nothing secret, hidden when
      the iPhone is locked
- [ ] Shortcuts and Siri: copy a password or a code after Face ID, sync, lock. The
      entries known by name only, never by their content
- [ ] Spotlight: the names of entries, only if the person turns it on
- [ ] Import from Apple Passwords and other managers without a CSV file in clear:
      the system's credential exchange (iOS 26), passkeys included; export the same way

### Phase 6: what the Mac does, on the iPhone

- [ ] Health, with the button that settles each point
- [ ] Import a CSV (Apple Passwords, Bitwarden, 1Password, Chrome, Firefox), the file
      erased after
- [ ] Sharing a folder: who can decrypt it, add a person by fingerprint, take one off
      (accepting a request to read a space is done)
- [ ] Dev secrets: list, copy, a notification before a key expires
- [ ] The assistant: Anthropic as on the Mac, and Apple's on-device model, where
      nothing leaves the iPhone
- [ ] Settings: appearance and colour, clipboard and lock delays, sync, keys, about

### Phase 7: shipping

- [x] TestFlight, for the team: one command, `scripts/testflight.sh`
- [ ] Checked on a real iPhone: Git over SSH, Face ID, AutoFill in Safari, the camera
- [ ] The App Store: the encryption declaration in France, the licences of the
      libraries in the app, screenshots in English and French
- [ ] An Apple Watch app for 2FA codes only, an entry at a time, chosen by the person

## Later

- [ ] Android: Kotlin and Jetpack Compose on the same core (UniFFI writes the Kotlin
      side), the Android AutoFill service and Credential Manager for passkeys
- [ ] Intel Macs
- [x] Signed and notarized builds: Developer ID of Mindlet, accepted by Apple
- [x] Updates from the app: Sparkle, the appcast on GitHub Releases, signed with EdDSA,
      installed when the app quits
- [ ] Before the next Mac version: a real update from 0.6.0, whose identifier was
      `app.mindlet.chjave`, to one named `app.chjave`
