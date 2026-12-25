<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/chjave-lockup-on-dark.svg">
    <img src="design/brand/chjave-lockup.svg" alt="Chjave" height="72">
  </picture>
</p>

<p align="center">
  <b>Your passwords, in files you own. Alone or with your team.</b><br>
  An open source password manager for Mac and iPhone, built on
  <a href="https://www.passwordstore.org"><code>pass</code></a>, GnuPG and Git.
</p>

<p align="center">
  <a href="https://github.com/mindlet-org/chjave/releases/latest"><img src="https://img.shields.io/github/v/release/mindlet-org/chjave?label=release&color=422c87" alt="Latest release"></a>
  <a href="https://github.com/mindlet-org/chjave/actions/workflows/ci.yml"><img src="https://github.com/mindlet-org/chjave/actions/workflows/ci.yml/badge.svg?branch=main" alt="Tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-422c87" alt="License: GPL 3.0 or later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#on-the-mac">Mac</a> ·
  <a href="#on-the-iphone">iPhone</a> ·
  <a href="#yours-and-the-ones-you-share">Sharing</a> ·
  <a href="#security">Security</a> ·
  <a href="#documentation">Documentation</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/mac-window-dark.png">
  <img src="docs/images/mac-window-light.png" alt="The window of Chjave on a Mac: personal folders and a shared space on the left, the entries, then one entry with its password, username and 2FA code">
</picture>

"Chjave" is the Corsican word for "key".

## Why Chjave

- **Your files, a format that will last.** One GnuPG-encrypted file per entry, in a folder
  synced with Git. It is the format of `pass`, which many other tools read: you can leave
  any day, with nothing to export.
- **Personal and shared, side by side.** Keep your own passwords to yourself, and share one
  folder with your colleagues through a repository of its own.
- **No server, no account, no telemetry.** Your store travels through the Git host you
  choose. Mindlet never sees it.
- **Made for the keyboard.** `⌥Space` anywhere, a few letters, `↵`: the password is copied,
  and the clipboard is cleared 45 seconds later.
- **One vault everywhere.** Mac, iPhone, browser and terminal open the same files, with the
  same code underneath.

Already using `pass`? Open Chjave: your store is there, and `pass` keeps working on it.

## On the Mac

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/mac-search-dark.png">
  <img align="right" width="420" src="docs/images/mac-search-light.png" alt="The quick search: a few letters, the entries that match, and the keys that copy">
</picture>

- **Quick search** over any app, for passwords and 2FA codes
- **2FA** from a QR code you paste, drop or capture
- **History** of every entry, with what changed and a way back
- **Health**: weak, reused or old passwords, each with the button that settles it
- **Files** kept with an entry: contracts, keys, recovery codes
- **Import** from Apple Passwords, Bitwarden, 1Password, Chrome and Firefox
- **Touch ID**, light and dark, English and French

[Everything it does, and its shortcuts →](docs/mac.md)

<br clear="right">

## Yours, and the ones you share

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/mac-space-dark.png">
  <img src="docs/images/mac-space-light.png" alt="A shared space: its accounts, its last change, and the three people who can decrypt it">
</picture>

A shared folder is a **space**. It has its own Git repository and its own list of people, so
your colleagues never see the rest of your store, not even the names.

1. **You** turn a folder into a space and invite someone.
2. **They** join from their Chjave.
3. They read their key's fingerprint to you, and the folder opens for both of you.

When someone leaves, Chjave encrypts the folder again without them and lists the passwords
to change. [How spaces work →](docs/spaces.md)

## On the iPhone

<p align="center">
  <img src="docs/images/iphone.png" width="780" alt="Chjave on the iPhone: the list of entries, one entry with its 2FA code, and the folders of two spaces">
</p>

The same store, opened with Face ID: search, copy, create, edit, history, shared spaces, and
AutoFill in Safari and other apps. It works offline and sends your changes when the network
is back.

It is **not on the App Store yet**. For now you build it with Xcode, and it has been tested
in the simulator only. [Set it up →](docs/iphone.md)

## In the browser, the terminal and your code

- **Browser**: `⌥⇧Space` on a sign-in page fills it, in Chrome, Brave, Edge, Arc and
  Chromium. [Extension →](browser/README.md)
- **Terminal**: `chjave` searches, shows, edits and syncs, with completion in zsh, bash and
  fish. [Commands →](docs/terminal.md)
- **Developers**: `chjave run -- npm run dev` gives a program its API keys, and no `.env`
  file ever holds them. [Dev secrets →](docs/dev-secrets.md)
- **AI assistants**: Claude and others can file and copy your entries over MCP, without
  ever reading a password. [Assistants →](docs/assistants.md)

## Install

You need a Mac with Apple silicon and macOS 15 or later, with GnuPG and Git:

```bash
brew install gnupg git
```

Then download the disk image from the
[latest release](https://github.com/mindlet-org/chjave/releases/latest) and drag Chjave into
Applications. The first launch finds your `pass` store, or creates one with you. New versions
install themselves.

For the terminal alone, on a Mac or on Linux:

```bash
cargo install --git https://github.com/mindlet-org/chjave chjave-cli
```

## Security

- GnuPG does the encryption. On the Mac, Chjave never sees your private key nor its
  passphrase.
- A password is decrypted only when you ask for it, and Chjave keeps no decrypted copy.
- A person can read a space only once you have checked their fingerprint.
- Each version is signed and notarized, and updates are checked against a second key.
- File names are not encrypted: whoever can read the repository sees the names of the
  entries.

[The whole security model →](docs/security.md) · [Report a weakness →](SECURITY.md)

## Documentation

| Use it | Build it |
| --- | --- |
| [The Mac app](docs/mac.md) | [Contributing](CONTRIBUTING.md): the code, its conventions, the releases |
| [The iPhone app](docs/iphone.md) | [Roadmap](ROADMAP.md) |
| [Shared spaces](docs/spaces.md) | [Changelog](CHANGELOG.md) |
| [The terminal](docs/terminal.md) | [The APIs behind the iPhone app](docs/ios.md) |
| [Secrets for developers](docs/dev-secrets.md) | [Design and tokens](design/README.md) |
| [Assistants](docs/assistants.md) | [The browser extension](browser/README.md) |

To run it from the sources, with Rust, Xcode 26 and XcodeGen:

```bash
./scripts/run-app.sh
```

One Rust core holds every rule of the store. The Mac app, the iPhone app, the terminal and
the browser extension are built on it.

## Credits

[`pass`](https://www.passwordstore.org) is the work of Jason A. Donenfeld. The interface is
set in [Inter](https://rsms.me/inter/) and
[JetBrains Mono](https://www.jetbrains.com/lp/mono/) (SIL Open Font License 1.1). Updates are
installed by [Sparkle](https://sparkle-project.org) (MIT License).

## License

[GNU General Public License, version 3 or later](LICENSE): use it, study it, change it, share
it. © 2026 SAS Mindlet.

On the App Store and TestFlight, only SAS Mindlet publishes Chjave: it holds the rights, and
distributes the iPhone app there under the terms of the store, which the GPL does not allow
others to do. The name Chjave and its logo are not covered by the GPL: a modified version
goes by another name.
