# Changelog

What changed in each version of Chjave, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- **On the iPhone, the start of the repository's address is a menu**: GitHub, GitLab,
  Codeberg, or any other address. A full address pasted there chooses its host.
- **Erasing the vault from the iPhone can keep its access to the repositories**, address and
  SSH key or token, for the next setup: nothing to add again on GitHub, for the store or
  for its spaces.

### Changed

- **Chjave has its own domain, chjave.app, and is now `app.chjave` for macOS and iOS**, no
  longer `app.mindlet.chjave`. The Mac app updates itself as before, and keeps its settings
  and the browsers set up. macOS asks once before giving it the key of the assistant, and
  *Open at login* and the notices are to allow again: macOS ties them to the former name.
- **The Mac app says less.** The sentences under the settings, the fields and the titles are
  gone or shorter. What still needs explaining waits behind an « i », and `ESC` closes it
  without closing the form behind. What warns of a loss stays in plain sight.
- **The iPhone app says less.** The sentences under the fields and the titles are gone, those
  that prevent a loss are shorter, and three explanations wait behind an « i ».

### Fixed

- **On the iPhone, the question before erasing the vault or leaving a space** opens from the
  button that asks it.

## [0.6.0] - 2026-12-25

A version to make what exists quicker and safer: no new screen, but the menu, the quick
search and the shared spaces answer faster, and a failed write no longer costs anything.

### Fixed

- **The menu under the icon follows the pointer.** Over a title, a rule or the edge, another
  line stayed lit, so a click seemed to act beside the pointer. One place now follows the
  pointer for the whole menu, and moving over it draws two lines, not the menu.
- **A full disk or a failed commit loses nothing.** The list of the readers of a folder, an
  entry being moved, the favorites and the usage notes are replaced in one step, or left as
  they were. A usage file that cannot be read is set aside instead of being written over.
- **The commands Chjave shows can be pasted** when a folder or an entry has a space or an
  apostrophe in its name.
- **A key that comes with a space is never taken for one you know** because it carries the
  same address: it stays a request until you check it.
- **`⌘1` to `⌘5` work however the digits are typed**, and the menu bar writes them that way:
  on a French keyboard, macOS had turned them into `⌘&` to `⌘(`.
- **On the iPhone**, renaming and editing an entry at once can no longer half succeed, a name
  already taken is refused before anything is written, a repository that does not answer
  says so, the 2FA marks appear as soon as they are known, the passphrase can be typed when
  Face ID fails, and the state of the sync stays inside its button.

### Changed

- **The quick search answers faster** in a large store: only the lines in sight exist, an
  arrow draws a few of them, and a search finds its entries up to five times faster.
- **Shared spaces open and sync faster.** The spaces are synced side by side, and Chjave
  starts GnuPG and Git far less often. Opening the menu or the quick search starts no GnuPG
  at all.
- **Chjave no longer wakes at every move of the mouse.** The island watches the pointer only
  while a click on it does something.
- **Decrypted text is wiped from memory** once an entry is encrypted, imported or copied.
- **One code for the Mac and the iPhone.** The rules both apps had each written are now in
  one package, `ChjaveKit`, above the Rust core.
- **The documentation**: a short README with the app in pictures, one page per subject in
  `docs/`, and the conventions of the code in `CONTRIBUTING.md`.
- **The sources moved** to `github.com/mindlet-org/chjave`. The previous address leads there,
  so a Chjave already installed keeps finding its updates.

## [0.5.0] - 2026-12-24

Passwords for a team: a folder shared in a repository of its own, files kept with an entry,
and sign-in pages filled in the browser.

Version 0.4.0 was never published by itself, so this one brings it too: a search by several
words, folders as a tree, and a window that fits small screens.

The iPhone app described here is in the sources, not in a store yet.

### Added

- **Spaces.** A folder can have its own Git repository inside your store: the people you
  share it with see that folder, never the names of the rest. The sidebar shows
  *Personal*, then one block per space, each with its folders and its state. `⌥Space`
  searches them all. It is what `pass` allows, so `pass` reads it too.
- **Sharing from start to end, in the app.** *Add a space* makes a private repository on
  GitHub, with the account of the `gh` program, and invites someone. They choose the
  invitation in their Chjave and join: they see the names. Their public key comes with
  the space, you check its fingerprint aloud, and they can read. An address you already
  have works too, on GitHub or elsewhere.
- **What the others do.** The journal says who changed what, in which space, and who
  joined. If you ask for it, a notification says it when the window is closed, and when
  someone asks to read. With a shared space, Chjave looks every ten minutes.
- **A clean departure.** Taking a person off a space can also take their GitHub account
  off the repository, with the passwords to change listed as before. The person sees
  why the entries no longer open. Leaving a space asks its repository first whether it
  has everything: the copy on this Mac may be the last one.
- **Undo a deletion.** In the journal, `↵` on "You deleted…" puts the entry back, or the
  folder with all it had.
- **Favorites.** `⌘D` pins the entries of every day, in the window and in the quick
  search. They come first in *All*, in the quick search and in the menu under the icon;
  in a search, a favorite wins a tie, never a better match. They stay on this Mac, never
  in the store, and follow an entry that is renamed, by you or by someone else.
- **A folder shows what it holds.** Its dev secrets with their variable and expiry, the
  first to expire on top; its accounts by subfolder, with their 2FA and website; its last
  change and who made it. Then who can decrypt it. Every line opens with the keyboard,
  and nothing is decrypted to show it.
- **Files kept with an entry.** A contract, a `.p8` key, recovery codes: drop them on the
  entry, or `⌘⇧F`. They are encrypted for the same people, and follow the entry when it is
  renamed, shared, deleted or brought back. `␣` shows one, and the copy in clear is erased
  when it closes; `⌘⇧S` writes it where you choose. The name can be read in the repository,
  the content cannot: the sheet says it before. 25 MB at most, since Git keeps everything.
  A file deleted by mistake comes back from the journal with `↵`. In the terminal,
  `chjave file ls`, `add`, `get` and `rm`.
- **Fill in the browser, on the Mac.** A small extension for Chrome, Brave, Edge, Arc and
  Chromium writes the username, the password or the 2FA code in the page. `⌥⇧Space` opens
  the entries of the site, `↵` fills. It only works on the right site, over HTTPS, and
  never sends the form. `chjave browser install`, `status` and `uninstall` let the
  browsers of this Mac ask Chjave, or stop it.
- **The command and the extension come with the app.** Settings › Terminal & browser
  installs `chjave` for the terminal, as a link that follows the updates of the app, and
  sets up each browser, then shows the extension to load. Nothing is installed without a
  click, no administrator password is asked, and a `chjave` you already have is never
  replaced. When the app moves, what it had set up is put right at the next start.
- **The whole store from the terminal.** `edit` changes an entry on a card or with
  options; `mv` renames or moves an entry or a folder, and says when other people will
  read it; `rm` deletes after a yes, or after the name of the folder.
- **Spaces from the terminal.** `chjave space` lists the shared folders, what is left to
  send and who asks to read. `space share` gives a folder its private repository on
  GitHub, or an empty one elsewhere, and invites someone; `space join` answers the
  invitation and shows the fingerprint to read aloud; `space accept` lets them read once
  it was compared, never with `--yes` alone; `space leave` asks the repository first, and
  `--force` is the way out when it is gone. `chjave doctor` checks each space.
- **Every command knows the spaces.** `log`, `status`, `sync` and `show` say which
  repository a change belongs to. `mv` between two of them says who will read, and that
  the old name stays in the first history. `rm -r` never deletes a space.
- **The past of an entry, in the terminal.** `log` says what happened; `restore` brings
  back a version, an entry that was deleted, or a whole folder: `chjave restore clients`.
- **Sharing from the terminal.** `share` says who reads a folder, adds a person once their
  fingerprint was read aloud, takes one off with the passwords to change, and gives your
  public key.
- **Completion in bash and fish**, as in zsh. `restore --to` offers the versions, `share
  --revoke` the people, `space leave` the spaces.
- **Variables in `.env.chjave`.** A value can be made of others:
  `DATABASE_URL=postgres://app:${DB_PASSWORD}@localhost/app`. `${NAME}` is a line above,
  else the environment; `${NAME:-default}` gives a default. A missing variable is an error
  that names it. Nothing in the file is ever run.
- **`chjave hook direnv`.** Write `use chjave` in a project's `.envrc`: its secrets are
  loaded when you enter it, again when the file changes, and removed when you leave.
- **Keys that expire, without opening the window.** A line in the menu bar with the first
  one, a small mark on the icon when one has expired or has 7 days left, and the list in
  `chjave status` (`expiring` with `--json`).
- **A reminder before a key expires.** A notification once a day during its last week.
  Off by default, in Settings › General. It gives the name of the entry, never its content.
- **Chjave on the iPhone, reading.** A first iOS app (iOS 26.2 and later) on the same
  core: clone the store from its Git address with an SSH key made on the iPhone (its
  public half goes to the repository as a deploy key) or an HTTPS token; import the
  private key exported from the Mac; open with Face ID. Then the entries, most used
  first, searched by their letters, by folder; an entry's password, username, address,
  2FA code and notes; copies kept off Universal Clipboard and emptied by iOS itself.
  Sync on opening, on return and by pulling the list. In English and French.
- **Chjave on the iPhone, writing.** Create an entry, edit it, move or rename it,
  delete it; generate its password (random, or a PIN) and keep the recipe. Each change
  is a commit, sent at once or when the network comes back, and finished when the app
  is left; a fetch now and then in the background. A 2FA code is added by scanning the
  site's QR code, reading it from a screenshot, or typing the key. When the same entry
  changed on both sides, the two versions are shown field by field and you choose what
  stays. The history of each entry, with its old versions to read and restore field by
  field, and a journal of every change, yours and your other devices'.
- **A core that needs neither `gpg` nor `git`.** With the `native` feature, `chjave-core`
  decrypts and encrypts with rPGP and syncs with libgit2, in its own process: what iOS
  requires. It reads what GnuPG writes, OCB packets included. The Mac and the command
  line keep the programs.
- **Spaces on the iPhone.** The home screen shows *Personal*, then each space with its
  state, and the search covers them all. Join one from its Git address, with an SSH key
  made for it or a token, then read your fingerprint aloud. You can also check who asks to
  read, and leave a space: its repository is asked first whether it has everything.
- **AutoFill on the iPhone.** Chjave fills passwords and 2FA codes in Safari and the apps,
  after Face ID. It lists the entries of the site and searches the whole store. An entry of
  another site is refused, one without an address asks first, and a page without encryption
  gets nothing. iOS learns the names and the sites, never a password or a username.
- **The iPhone's folders, one level at a time.** Short names, subfolders first, and a
  search that looks in all of them, with the several words and the forgiven slips of the
  Mac.

### Changed

- In `.env.chjave`, `${NAME}` is now replaced. To keep the text as it is, write
  `'${NAME}'` or `\${NAME}`. `$NAME`, `$(…)` and backticks are still plain text.
- `chjave env` refuses variables that a shell runs by itself, such as `PROMPT_COMMAND`.
- `chjave sync` syncs every space.
- On the iPhone, the store moves to a folder shared with the AutoFill extension. It is
  copied and compared first; the old one goes once the store opened from the new place.
- Chjave remembers the site of an entry once it was decrypted, to find it without
  decrypting it again: the host only, never the full address.

### Fixed

- Names with accents, or with a space, were not read back from the history.
- Removing or renaming an entry named like a pattern (`wifi?`) could take others with it.
- Completion could offer the same folder twice.
- The sync state, in the quick search and under the sidebar, and the count above a list
  are no longer cut.

## [0.4.0] - 2026-12-24

Finding an entry by a few letters, folders as a tree, and a folder shared with someone
works from both sides.

### Added

- **Search by several words.** A few letters of the service, a few of the client, in any
  order: `letter indi` gives `clients/indigo/prod/lettermint`. The words can be glued
  (`letterindi`), and a slip of the fingers is forgiven (`lettremint`). An exact match
  hides the approximate ones. Same search in the panel, the window and the terminal.
- **Folders as a tree** in the sidebar. Each one unfolds, by its arrow, a second click or
  `→` and `←`. A folder shows everything under it, one block per subfolder. What was
  unfolded stays so at the next launch.
- **Move or rename a folder** (`⌘E` on a folder), with all it holds: one commit, histories
  followed. If other people read the new place, the entries are encrypted again for them.
- **Your public key** can be saved to a file (Settings › Keys), to give to whoever shares a
  folder with you.

### Changed

- **The window fits small screens.** It can be made much lower and narrower. The sheets are
  never taller than the window: their buttons stay in sight, their fields scroll.
- **Panel lines say the whole folder**, beside the name, with the letters found in it:
  entries of the same name are told apart at a glance.

### Fixed

- Someone a folder was shared with could not get past the first launch: their key opens a
  folder, not the whole store. It is accepted now.
- They could not write in that folder either, without the public keys of the others. The
  folder says so, and adding the missing key no longer encrypts anything again.
- In the sync journal, a change already sent could keep its "waiting" label.

## [0.3.1] - 2026-12-06

Creating entries, reordered, and completion in zsh. Chjave 0.3.0 offers this version by
itself: Settings › About.

### Added

- **Completion in zsh** (`chjave completion zsh`). `Tab` completes the commands and their
  options, each with what it does, and the values they take: entries, folders, fields,
  dev secrets, the program after `run --`. Entries are found by their letters, as the
  selector finds them (`gthb` gives `perso/github`), the most used first, with what is
  known beside them: a 2FA code, a variable, an expiry, the last use. Options that cannot
  go together are not offered together. Nothing is decrypted to complete a word.

### Changed

- **Creating an entry, reordered.** The sheet has the fields of an entry being edited, in
  the same order and the same shapes. The password is one wide field, empty at first:
  paste it, type it, or `⌘G` to make one. The recipe of the generator (random or PIN,
  length, digits, symbols) is folded under it and kept from one launch to the next, for
  new and edited entries alike.
- **Several dev secrets in a row.** After creating one from Dev secrets, the list stays
  there, on the new secret. `⌃⇥` switches the sheet between an account and a dev secret.
- **The folder, completed as it is typed.** The name starts empty, except in a folder;
  typing "mi" offers `mindlet/`, "dev" offers `mindlet/dev/`, and `⇥` takes the first.
  With an empty name, the folder of the last entry created comes first, and the folders
  of dev secrets for a secret. A folder that does not exist yet is said so.
- **All, easier to read.** Each line says whether it is an account or a dev secret, and
  the folder titles sit on a grey band.

## [0.3.0] - 2026-12-06

History and restore, conflicts settled field by field, health, import, sharing a folder,
tidying with the assistant, colours, and 2FA codes from a QR code. Chjave 0.2.0 offers
this version by itself: Settings › About.

### Added

- **A 2FA code from its QR code or its key alone.** In a new or edited entry, capture the
  QR code a site shows (`⌃⇧⌘4`) and paste it with `⌘V`, or drop the picture on the field:
  it is read on the Mac by Vision, without any permission to record the screen. The secret
  key printed under the QR code works too, in the app and in `chjave add`: Chjave builds
  the `otpauth://` address, named after the entry. The field then shows the code of the
  moment, the one the site asks for to finish turning 2FA on.
- **`chjave mcp`**: an assistant that speaks the Model Context Protocol (Claude Code,
  Claude Desktop) can find, create, change, move and delete entries, copy a password or a
  2FA code to the clipboard, and sync. Passwords and 2FA secrets are used on the Mac and
  never sent to the assistant.
- **History of an entry** (`⌘Y`, or the version count under an entry): every version, who
  made it and what it changed, compared with today field by field. An old password
  stays masked until revealed or copied. **Restore** brings back the fields you tick as a
  new version: history is never rewritten.
- **The island speaks for the sync and the lock.** Changes received from another Mac, a
  conflict, a failed sync, changes waiting while offline, the lock: each takes the island
  for a moment, and a click opens the sync when there is something to settle. A click on
  the island while it counts down clears the clipboard now.
- **Health** (`⌘5`): one screen answers "is everything fine?". Each line is a point to
  look at, the most serious first, with the button that settles it: a key without a
  backup, changes not sent, passwords shared by several entries, weak or more than two
  years old, websites without a 2FA code, secrets and keys that expire. The entries are
  decrypted in memory for the analysis; nothing is written or sent. The sidebar counts
  what is left to do.
- **Settle a sync conflict in the app.** When this Mac and another one changed the same
  entry, Chjave shows both versions side by side and you choose, field by field, which
  one is true (`↑↓` a field, `←→` a version, `⌘R` shows the secrets). A field only one
  side changed is already chosen. The choice is saved as one change that joins both
  histories, then sent: nothing is lost, both versions stay in the history.
- **Import** (File › Import…, `⌘⇧I`): the CSV export of Apple Passwords, Bitwarden,
  1Password, Chrome or Firefox. Chjave recognises the columns, names each account after
  its website and proposes a folder from its username; you tick, change a folder
  (`⌘1…4`), then import in one commit. Accounts already in the store, notes and
  unreadable lines are shown and left out. Afterwards Chjave offers to erase the file in
  clear, without going through the Trash.
- **Sharing a folder.** Select a folder to see who can decrypt its entries, whether each
  key was checked, and what sharing means with `pass`. **Add a person** (`⌘⇧A`): their
  public key, then its fingerprint read aloud by them, then every entry encrypted again
  in one commit. **Take someone off** (`⌘⌫`): Chjave says plainly that what they read
  stays readable, lists the passwords to change on their websites, and Health follows
  them until they are changed. The sidebar shows how many people share a folder.
- **Tidy the store** (Store › Tidy the Store…, `⌘⇧T`): the assistant reads the names of
  the entries, and which folders are shared, then proposes a plan of moves, each with its
  reason. You accept (`↵`) or skip (`⌫`) each one; each move is a commit, sent at once.
  Passwords, usernames and notes never leave the Mac. A move that would change who can
  read an entry says so first.
- **A choice of colours** (Settings › General › Colour): violet, blue, green or graphite
  for the selection and the actions, in light and dark. Each keeps the contrast of the
  violet (at least 8.6:1). Every window follows at once.

### Changed

- **Reminders in the sidebar say what they count.** Secrets to renew and points of the
  health show as a small badge, ink on orange with a clock or a warning sign, beside the
  shortcut, which stays. Orange digits alone were too pale to read (2.3:1); the badge
  reaches 6.9:1. Hover says it in full: "2 secrets à renouveler".

## [0.2.0] - 2026-12-05

Chjave now updates itself. Install this version by hand once; the next ones come on their own.

### Added

- **Updates**, by [Sparkle](https://sparkle-project.org): once a day Chjave looks for a new
  version, downloads it in the background, checks its signatures and installs it when it
  quits. The menu bar says when one is ready, with a button to restart now. Settings ›
  About shows the state and turns the checks or the automatic install off.
- **Secrets for developers.** An entry can name its variable (`env: STRIPE_SECRET_KEY`)
  and its expiry (`expires: 2027-03-01`), two lines `pass` keeps as they are.
- **`chjave run`** starts a program with the secrets a project's `.env.chjave` names
  (`STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test`), or those of a folder with
  `--with`. Nothing is written to disk; a `?file` reference becomes a private file, removed
  when the program ends. The exit code is the program's, 127 if it could not start.
- **`chjave env`** prints the same variables as `export` lines, for `eval` or direnv.
- **`chjave add`** takes `--env`, `--expires`, and `--from-file` for a key file kept byte
  for byte. `show` displays the variable and how many days are left.
- **Dev secrets in the window** (`⌘2`): sorted by expiry, tagged when expired or due within
  30 days, counted in the sidebar. A "Dev secret" kind in the new-entry sheet; `⌘⇧E` copies
  `export NAME='value'`, `⌘⇧C` the `.env.chjave` line. The assistant suggests the path
  `<owner>/dev/<service>-<env>` and the variable name.
- **The assistant**, optional: in the new-entry sheet, describe the account in a sentence
  ("le compte Qonto de Mindlet, avec mon mail pro") and press `↵`. A model suggests where
  to file it (`mindlet/qonto.com`), fills in the username, the address and the notes, says
  why, and warns when the name is taken or the account may already be there. Nothing is
  created until you check and press `⌘↵`.
- **Settings › Assistant**: the provider (Anthropic for now), the model (Haiku 5.5 by
  default), the API key, saved in the keychain of the Mac, and what is sent with the
  sentence: nothing more, the names of the folders, or the name of every entry.
  Passwords, 2FA codes, notes and the encrypted files are never sent.

## [0.1.0] - 2026-12-05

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
- **Notes when creating an entry**: the new-entry sheet has a Notes field, so recovery
  codes or a security question go in at once instead of through Edit afterwards.
- **Rename or move an entry**, as `pass mv` does: Edit has a Name field. Typing
  `perso/github` instead of `github` moves the entry to the `perso` folder. If the new
  folder is encrypted for other people, the entry is encrypted again for them. Its history
  and what Chjave knows of its use follow it, and the sync journal says who moved what.
- **An installation window**: the disk image opens on the app, Applications and a path
  of squares between them, on the paper of the app, with one line: drag Chjave into
  Applications.

### Known limits

- Apple silicon only.
- No history and restore, sharing or import in the app yet. See [ROADMAP.md](ROADMAP.md).
