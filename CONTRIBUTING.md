# Contributing to Chjave

How the code is organized, how it is written, how to check it and how to release it.

By contributing, you license your work under the GPL, version 3 or later, and you allow SAS
Mindlet to distribute it in Chjave under other terms too, such as those of the App Store. You
keep your copyright.

## Three layers

Each rule is written once, in the lowest layer that can hold it.

```
crates/chjave-core            the store: GnuPG, Git, search, sharing, import, 2FA
   │
   ├── crates/chjave-cli      the `chjave` command, the MCP server, the browser host
   │
   └── crates/chjave-ffi      the bridge to Swift (UniFFI): types and calls, no rule
         │
         └── app/Packages/ChjaveCore     what UniFFI generates, as a Swift package
               │
               └── app/Packages/ChjaveKit     rules and models of the apps, no interface
                     │
                     ├── app/Sources/Chjave            the Mac app
                     ├── app/Sources/ChjaveMobile      the iPhone app
                     └── app/Sources/ChjaveAutoFill    AutoFill on the iPhone
```

| Question | Where it goes |
| --- | --- |
| Does it read or write the store, or would the command line want it too? | `chjave-core` |
| Is it a rule of the apps: what a conflict proposes, how a fingerprint is read aloud? | `ChjaveKit` |
| Is it drawn the same on the Mac and the iPhone: the sign, the accent, an icon? | `app/Sources/Shared` |
| Is it a screen, a shortcut, a sentence? | the app |

`ChjaveAssistant` (the model providers) and `ChjaveNotices` (the reminders) are packages of
their own: they know nothing of the store. `browser/` is the extension, `design/` the mockups
and the tokens that generate the asset catalogue.

A port to another system starts from `chjave-core`, and from the UniFFI bridge if its
language has bindings.

## How it is written

**For both languages**

- A name says what the thing is for the person: `space`, `entry`, `settle`. No `Manager`,
  `Helper` or `Utils` for a pile of functions.
- A comment says why, or what cannot be seen from the code. It does not repeat the line below.
- Something needed twice is moved down a layer, not copied.
- An enum rather than a string or a number with a meaning: the compiler checks the cases.
- Nothing unused stays: no parameter always given the same value, no function kept "for later".
- Comments, commits and documentation are in English; the interface in English and French.

**Rust**

- Errors are `chjave_core::Error`, with a message a person can act on. No `unwrap` on what
  comes from a file, a program or a person.
- A file is replaced with `files::write_atomically`: a full disk leaves the old one whole.
- A decrypted value is a `Secret` or in `Zeroizing`: it is wiped when dropped.
- A command shown to a person goes through `dev::quote`.
- Programs (`gpg`, `git`, `gh`) are started by their own module and nowhere else.

**Swift**

- A screen is three files at most: `ThingView` draws, `ThingModel` holds the state and the
  actions, `ThingActions` when the window connects several models.
- A model is `@MainActor @Observable final class`; what a screen may not change is
  `private(set)`.
- `VaultModel` is the only door to the store. Everything it calls runs in `offMain`: the main
  thread never waits for Rust, a disk or a program.
- Work that waits and can fail goes through `Work`: one place holds "running" and "failed".
- A secret on screen goes through `Reveal`: it hides by itself, and on lock.
- What is loaded for a screen is cancelled when the screen closes, and dropped if the vault
  locked in the meantime.
- `body` only draws. What needs a sort, a filter or a formatter is computed once in the
  model, when its source changes.
- A row reads the selection itself, so that moving it draws two rows and not the list.
- Strings of the Mac are symbols (`Text(.panelSearchPlaceholder)`): a missing one does not
  compile.

## Checking

You need Rust (stable), Xcode 26 or later, and XcodeGen (`brew install xcodegen`).

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
./scripts/build-core.sh                             # the Rust library, for Swift
for package in ChjaveCore ChjaveKit ChjaveAssistant ChjaveNotices; do
  (cd app/Packages/$package && swift test)
done
node --test browser/tests/logic.test.mjs browser/tests/page.test.mjs
./scripts/run-app.sh                                # builds the Mac app and opens it
```

The tests never touch your own store: each one builds a throwaway store with a throwaway key.
To run the app on a store of your choice, set `PASSWORD_STORE_DIR` and `GNUPGHOME`.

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

### The iPhone app

```bash
./scripts/testflight.sh --upload
```

sends a build to App Store Connect, for the testers of the team in TestFlight. Without
`--upload`, it stops at a signed app in `dist/testflight/`. Before each upload,
`CURRENT_PROJECT_VERSION` goes up by one in `app/project.yml`, for `ChjaveMobile` and
`ChjaveAutoFill`.
