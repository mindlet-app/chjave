# The iPhone app

The same store as on the Mac, opened with Face ID.

It is not on the App Store yet: you build it with Xcode. It has been tested in the iPhone
simulator, not on a physical iPhone so far.

## What it does

| | |
| --- | --- |
| **Entries** | Search by letters, most used first; folders and shared spaces. Copy, reveal, open the site, see the 2FA code. |
| **Changes** | Create, edit, rename and delete, with the password generator. Offline too: a change is sent when the network is back. |
| **2FA codes** | Scan the QR code with the camera, read it from a picture, or paste the secret key. |
| **History** | Every version of an entry, and a way back. |
| **Conflicts** | When two devices changed the same entry, choose field by field. |
| **Spaces** | Join a shared folder, check the key of someone who asks to read it. |
| **AutoFill** | In Safari and other apps: *Passwords* above the keyboard, then Chjave, after Face ID. |

Health, import, dev secrets and favorites are on the Mac only for now. See the
[roadmap](../ROADMAP.md).

## Build it

You need Xcode 26.2 or later, Rust, XcodeGen (`brew install xcodegen`), and iOS 26.2 on the
iPhone.

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
./scripts/build-core.sh
cd app && xcodegen generate && open Chjave.xcodeproj
```

Choose the scheme `ChjaveMobile` and a simulator, then Run. For your own iPhone, choose your
team in *Signing & Capabilities*, for the app and for the AutoFill extension:
[the identifiers they need](ios.md#to-do-once-on-the-apple-account).

## Set it up

The first launch asks for three things.

1. **The address of your store**, the one Git uses on the Mac. Over SSH, the iPhone makes its
   own key and shows it: add it to the repository as a deploy key, with write access. Over
   HTTPS, give a token.
2. **Your key.** On the Mac, export it, then send the file with AirDrop:

   ```bash
   gpg --armor --export-secret-keys YOUR-KEY > key.asc
   ```

   The file is still protected by your passphrase. Delete it from the Mac and from the
   iPhone once it is imported.
3. **The passphrase**, once. Face ID can then stand in for it.

The key stays in the keychain of that iPhone: it is neither in iCloud nor in a backup that
another device could open. A new face enrolled in iOS makes Chjave ask for the passphrase
again.

## AutoFill

In Chjave, *Settings* leads to the page of iOS where Chjave is turned on. An entry is offered
on its own site: the one of its `url:` line, or its name when it is an address, such as
`home/example.com`.
