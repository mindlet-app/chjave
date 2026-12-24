<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/chjave-lockup-on-dark.svg">
    <img src="design/brand/chjave-lockup.svg" alt="Chjave" height="40">
  </picture>
</p>

An interface for [`pass`](https://www.passwordstore.org), the standard Unix password manager.
"Chjave" is the Corsican word for "key".

Chjave does not replace `pass`. It reads and writes the same store, with the same tools:
one GnuPG-encrypted file per entry, in `~/.password-store`, synced with Git. Anything
`pass` can read, Chjave can read, and the other way round.

## What is here

| | |
| --- | --- |
| **Floating panel** | `⌥Space` from anywhere. Type a few letters of the service and of the client (`letter indi`), `↵` copies the password, `⌘↵` the 2FA code. |
| **Island** | After a copy, the notch says what was copied and counts down until the clipboard is cleared; a click clears it now. Sync, conflicts and the lock speak there too. |
| **Menu bar item** | Sync state, recent entries, lock. |
| **Window** | Browse the folders as a tree; create, edit, move and delete entries; move or rename a folder; password generator; sync journal; first-launch setup. |
| **Favorites** | `⌘D` pins the entries of every day: first in the list, in the quick search and in the menu. Kept on this Mac. |
| **Folder overview** | What a folder holds without decrypting it: dev secrets and their expiry, accounts and their sites, its last change, its people. |
| **Files** | A contract, a `.p8` key or recovery codes, encrypted and kept with an entry: drop them on it, `␣` to look, `⌘⇧S` to write one out. |
| **2FA codes** | Paste a capture of the QR code a site shows (`⌃⇧⌘4`, then `⌘V`), drop the picture, or paste the secret key: read on the Mac, with the code of the moment shown at once. |
| **History** | Every version of an entry (`⌘Y`), compared with today field by field; restore the fields you choose. |
| **Conflicts** | When two Macs changed the same entry, both versions side by side, chosen field by field. |
| **Health** | `⌘5`: the points to look at, the most serious first, each with the button that settles it. |
| **Import** | `⌘⇧I`: the CSV export of Apple Passwords, Bitwarden, 1Password, Chrome or Firefox, filed and written in one commit. |
| **Spaces** | A folder with its own Git repository: shared with your colleagues, without the rest of your store. Created on GitHub and joined from the window. |
| **Sharing** | Who can decrypt a folder; add a person once their fingerprint is read aloud, take one off with the passwords to change. |
| **Browser** | An extension for Chrome, Brave, Edge, Arc and Chromium: `⌥⇧Space` on a sign-in page, `↵` fills it. |
| **Dev secrets** | API keys and tokens with their variable name and expiry. `chjave run` gives them to a program, never to a `.env` file. |
| **Assistant** | Optional. Describe a new account in a sentence; a model suggests its name and fills in the fields. `⌘⇧T` proposes a tidier order, move by move. You bring the API key. |
| **Updates** | Once a day Chjave looks for a new version, downloads it, checks its signature and installs it when it quits. |
| **Settings** | Appearance and colour, clipboard delay, lock, shortcut, sync, keys, assistant, updates, about. |
| **Command line** | `chjave`: a full-screen selector, plus `show`, `otp`, `ls`, `add`, `edit`, `gen`, `mv`, `rm`, `log`, `restore`, `file`, `share`, `space`, `run`, `env`, `hook`, `browser`, `sync`, `status`, `init`, `doctor`. `Tab` completes in zsh, bash and fish. |

English and French. Light and dark. See [ROADMAP.md](ROADMAP.md) for what is done and what comes next.

## Spaces: sharing a folder

`pass` lets a folder of the store have its own Git repository. Chjave calls it a space:
your colleagues get that folder in their own store, beside their private entries, and
never see the names of yours.

1. **You** select a folder and choose *Make it a space* (`⌘⇧E`). Chjave creates a private
   repository on GitHub, sends the folder there and invites the login you give.
2. **They** choose *Add a space* in their Chjave: the invitation is there. They join, and
   see the names. Their public key goes into the space.
3. **You** see their request. They read their fingerprint to you, on the phone or face to
   face, and the folder is encrypted again for both of you.

It needs the [`gh`](https://cli.github.com) program, signed in (`gh auth login`), on each
Mac. Without it, or for a repository elsewhere, give an address Git can already reach.

Access to the repository shows the names; a checked key opens the secrets. Taking someone
off removes both, and lists the passwords to change: what they already read, they know.

The same from a terminal:

```bash
chjave space share clients --with nour   # you: the repository, and the invitation
chjave space join                        # they: the names, and a fingerprint to read aloud
chjave space accept clients              # you: once you compared it
chjave space                             # the state of each space, and who waits
chjave space leave clients               # takes it off this computer, the others keep it
```

`pass` reads the same thing: a space is a folder with a `.git` and a `.gpg-id` of its
own, that the store around it ignores. The public keys of its people are in `.public-keys/`.

## In the browser

In the app, Settings › Terminal & browser: *Install* next to your browser, then *Show the
Extension in Finder*. In `chrome://extensions`, turn on *Developer mode* and drop that
folder on the page. Chjave keeps it up to date.

The same screen installs the `chjave` command. From the code, `chjave browser install`
does the browser part, and the folder to load is `browser/extension`.

On a sign-in page, `⌥⇧Space` shows the entries of that site and `↵` fills the username,
the password or the 2FA code. Chjave never sends the form. An entry belongs to a site by
its `url:` line, or by its own name (`perso/github.com`); it is never filled on another
site, or over plain HTTP. The rules and the permissions are in
[browser/README.md](browser/README.md).

## Secrets for developers

An API key is an entry like any other, with two more lines that `pass` keeps as they are:

```
sk_test_…
env: STRIPE_SECRET_KEY
expires: 2027-03-01
```

`env:` names the variable the key goes into, `expires:` the day it stops working. Store one
from the command line, or in the window with **New › Dev secret**:

```bash
chjave add mindlet/dev/stripe-test --env STRIPE_SECRET_KEY --expires 2027-03-01
chjave add mindlet/dev/apple-asc --from-file AuthKey_ABC123.p8   # a key file, kept as is
```

A project says what it needs in `.env.chjave`, a file that holds no secret and can be
committed:

```bash
# .env.chjave
STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test
DATABASE_USER=chjave://mindlet/dev/postgres#username
ASC_KEY_PATH=chjave://mindlet/dev/apple-asc?file=AuthKey.p8
NODE_ENV=development
```

A reference is `chjave://PATH`, then `#password` (the default), `#username`, `#url`,
`#notes`, `#otp` (the current code) or `#all`. With `?file`, the value is written to a
private file (mode `0600`, in a folder only you can open) and the variable holds its path.

```bash
chjave run -- npm run dev                 # the variables of .env.chjave, for this program only
chjave run --with mindlet/dev -- cargo run   # every entry of a folder that has an env: line
eval "$(chjave env)"                      # the same variables, in this shell
```

A value can use the lines above it, then the environment:

```bash
DB_PASSWORD=chjave://aurore/dev/postgres
DATABASE_URL=postgres://app:${DB_PASSWORD}@${DB_HOST:-localhost}/app
PRICE='${NOT_A_VARIABLE}'                 # single quotes keep the text
```

`chjave run` decrypts what the file names, starts the program with those variables, and
gives back its exit code. Nothing is written to disk, except the `?file` values, removed
as soon as the program ends, ctrl-c included. `chjave env` prints `export` lines in a pipe
and masks the values on a terminal; it refuses `?file`, since nobody would be left to
remove the file.

With [direnv](https://direnv.net), a project loads its secrets when you enter it. Add
`eval "$(chjave hook direnv)"` to `~/.config/direnv/direnvrc`, and `use chjave` to the
`.envrc` of the project. They are never written to disk, but unlike with `chjave run`
they stay in your shell: everything you start from the project can read them. After
changing a secret in the store, run `direnv reload`.

`chjave status` and the menu bar say which keys have expired or will within 30 days,
among those already opened on this Mac. **Settings › General** can also send a reminder,
once a day during the last week.

In the window, **Dev secrets** (`⌘2`) lists them, the ones expiring soonest first: a red
tag once expired, an orange one within 30 days, and their count in the sidebar. `⌘⇧E`
copies `export NAME='value'`, `⌘⇧C` the line for `.env.chjave`. The assistant knows them
too: describe "la clé Stripe de test de Mindlet" and it suggests `mindlet/dev/stripe-test`
with `STRIPE_SECRET_KEY`.

## Assistants (MCP)

`chjave mcp` serves the store to an assistant that speaks the
[Model Context Protocol](https://modelcontextprotocol.io), Claude Code or Claude Desktop
for instance. The assistant starts it and talks to it on its standard input and output;
nothing listens on the network.

```bash
claude mcp add --scope user chjave -- chjave mcp
```

The assistant can then list and find entries, read an entry's username, address,
variable and expiry, create an entry, change its fields, add lines to its notes, give it a
new password, rename, move or delete it, copy a password, a 2FA code or a username to the
clipboard, list the dev secrets and their expiry, see the state of the sync and sync.
Every change is committed and sent, as in the window.

**A secret never goes to the assistant.** Passwords and 2FA secrets are decrypted on the
Mac and used there: the assistant copies them to the clipboard (concealed, cleared after
45 seconds) and never reads them. A new password is generated on the Mac and only its
length is told. Notes are given only when asked for by name, since people keep recovery
codes in them. Decrypting goes through `gpg-agent`: when the key is locked, its own dialog
asks for the passphrase.

## Requirements

- A Mac with Apple silicon, macOS 15 or later
- GnuPG and Git: `brew install gnupg git`
- An existing `pass` store, or let the first launch create one

## Install

Download `Chjave-<version>.dmg` from the
[latest release](https://github.com/mindlet-app/chjave/releases/latest), open it, and drag
Chjave into Applications. It is signed by Mindlet and notarized by Apple.

To build it yourself instead:

```bash
./scripts/run-app.sh
```

That builds the Rust core, generates the Xcode project, builds the app and opens it.
To make a release build of your own, see [Releasing](#releasing).

The command line alone:

```bash
cargo install --path crates/chjave-cli
```

`Tab` then completes: commands and options with what they do, entries found by
their letters as the selector finds them (`gthb` gives `perso/github`), the most used
first, with their 2FA code, variable and expiry beside them. One line, in the file of your shell:

```bash
eval "$(chjave completion zsh)"      # ~/.zshrc, after compinit
eval "$(chjave completion bash)"     # ~/.bashrc, or ~/.bash_profile on a Mac
chjave completion fish | source      # ~/.config/fish/config.fish
```

The bash of macOS (3.2) is enough. In zsh, it can also be written once in a folder of
your `$fpath`:
`chjave completion zsh > ~/.zfunc/_chjave`.

## Security model

- **Your secrets never leave GnuPG.** Chjave asks `gpg` to decrypt one entry at a time, when
  you ask for it. The private key and its passphrase stay with `gpg-agent`; Chjave never
  sees either.
- **Nothing is kept decrypted.** A password goes to the clipboard, marked as concealed so
  clipboard managers skip it, and is cleared after 45 seconds (the delay is a setting).
- **No server, no account, no telemetry.** The only network traffic is `git` talking to
  the remotes you chose for your store and its spaces, `gh` talking to GitHub when you
  share a space there, the check for a new version on GitHub, and the
  assistant if you turn it on.
- **Updates are signed twice.** Each version is signed with Mindlet's Developer ID and
  notarized by Apple, and the appcast and the disk image are signed with an EdDSA key whose
  public half is inside the app. A version that fails either check is refused. Settings ›
  About turns the checks and the automatic install off.
- **The assistant sends only what you choose.** It is off until you save an API key
  (kept in the Mac's keychain). When you ask it, it sends the sentence you typed and, as
  set in Settings › Assistant, nothing more, the names of your folders, or the name of
  every entry. Passwords, 2FA codes, notes and the encrypted files never leave the Mac.
  It only fills in the fields: you check them before anything is created. To tidy the
  store, it is sent the name of every entry and which folders are shared, as the sheet
  says before asking; each move it proposes waits for your `↵`.
- **`chjave mcp` gives no secret to an assistant.** It uses passwords and 2FA codes on the
  Mac (the clipboard) and never writes them in a reply. Notes are given only when asked
  for. Entry names, usernames, addresses and variable names are told.
- **Dev secrets stay in memory.** `chjave run` hands the values to the program it starts and
  writes nothing, except the `?file` values: private files, removed when the program ends.
  The variable names and expiry dates are remembered in Chjave's usage file, never the
  values.
- **A key is trusted once it was checked.** The public keys a space carries are offers:
  Chjave encrypts for one only after you said its owner read you the same fingerprint.
- **The browser is answered by site.** The extension asks for the page it is on; Chjave
  gives an entry only to its own site, over HTTPS, and one at a time. To find it without
  decrypting, the site of an entry (`github.com`, nothing after it) is remembered in the
  usage file once the entry was opened, beside your favorites.
- **A file of an entry is in clear only while you look at it.** The preview is a copy that
  only you can read, out of the backups and of Spotlight, erased when it closes, when
  Chjave locks or quits, and at the next launch.
- **What Git shows.** The names of the entries, and of the files kept with them, are file
  names: readable by anyone who can read the repository. Their content is not.
- **On the iPhone,** which has no GnuPG, Chjave decrypts by itself. The key you import, still
  under its passphrase, stays in the keychain of that iPhone. AutoFill gives an entry only
  to its own site, after Face ID.
- **The lock.** The window and the panel lock when the Mac sleeps or after a delay, and
  open again with Touch ID. This lock guards the interface. The guard of the secrets
  themselves is your GnuPG key.

Found a weakness? See [SECURITY.md](SECURITY.md).

## How it is built

```
crates/chjave-core   everything Chjave knows how to do: store, search, GnuPG, Git, 2FA, generator
crates/chjave-cli    the `chjave` command
crates/chjave-ffi    the bridge to Swift (UniFFI), kept thin
app/                 the Mac app: Swift 6, SwiftUI and AppKit, described in app/project.yml
app/Sources/ChjaveMobile
                     the iPhone app, on the same core (see docs/ios.md)
app/Packages/ChjaveAssistant
                     the assistant: one interface for every model provider, Anthropic first,
                     and the task of filing an entry, the same for all of them
browser/             the browser extension
design/              the mockups and the design tokens, built by Python scripts
scripts/             build-core.sh, run-app.sh, release.sh
```

One rule: logic needed twice lives in the core. The app and the command line are two
faces of the same Rust code.

Colours, sizes and icons are written once, in `design/kit.py`. The mockups and the app's
asset catalogue are both generated from it, so the code only names roles (`accent`,
`surface`…), never values. See [design/README.md](design/README.md) and, for the logo,
[design/brand/README.md](design/brand/README.md).

## Development

You need Rust (stable), Xcode 26 or later, and XcodeGen (`brew install xcodegen`).

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd app/Packages/ChjaveCore && swift test)
(cd app/Packages/ChjaveAssistant && swift test)
./scripts/run-app.sh
```

The tests never touch your own store: each one builds a throwaway store with a throwaway
key. To run the app on a store of your choice, set `PASSWORD_STORE_DIR` and `GNUPGHOME`.

## Releasing

```bash
./scripts/release.sh
```

builds `dist/Chjave-<version>.dmg`. Without a signing identity the app is signed for this
Mac only. The build people download is signed with the Developer ID of Mindlet and
notarized by Apple, so any Mac opens it:

```bash
CHJAVE_SIGN_IDENTITY="Developer ID Application: Mindlet (H852PCKRZ7)" \
CHJAVE_NOTARY_PROFILE=chjave ./scripts/release.sh
```

The certificate lives in the keychain of the Mac that builds. The notary profile is made
once with `xcrun notarytool store-credentials chjave`. The header of the script explains
each step.

Then, to put it online:

```bash
./scripts/publish.sh
```

It checks that the disk image is notarized, the version has its section in CHANGELOG.md
and the code is pushed, signs the disk image and the appcast with the EdDSA key, shows
what it will publish, and after a yes creates the GitHub release with both files. Installed
copies read `releases/latest/download/appcast.xml` once a day, through
[Sparkle](https://sparkle-project.org): within a day, each one offers the new version.

Before each release, `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` go up in
`app/project.yml`: Sparkle compares the second, a whole number.

The EdDSA key is made once, on the Mac that publishes, by
`app/build-release/SourcePackages/artifacts/sparkle/Sparkle/bin/generate_keys`. The
private half stays in its keychain; the public half goes in `app/project.yml`
(`CHJAVE_UPDATE_KEY`). Keep a copy of the private half somewhere safe (`generate_keys -x`):
without it, installed copies can never be updated again.

The disk image opens on a window that shows the app, Applications and an arrow between
them. Finder lays it out, so the first release on a Mac may ask to let the terminal
control Finder. The background is drawn in `design/board_installation.py`; after a change,
`python3 design/board_installation.py --export` writes it again to `scripts/dmg/`.

## Credits

The interface is set in [Inter](https://rsms.me/inter/) and
[JetBrains Mono](https://www.jetbrains.com/lp/mono/), both under the SIL Open Font
License 1.1. `pass` is the work of Jason A. Donenfeld. Updates are installed by
[Sparkle](https://sparkle-project.org), under the MIT License; its notice ships in the app.

## License

Chjave is free software, under the [GNU General Public License, version 3 or later](LICENSE).
You may use, study, change and share it. Whoever distributes Chjave, changed or not, must
do so under the same license and with its source code.

© 2026 SAS Mindlet.
