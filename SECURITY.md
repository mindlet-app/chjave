# Security

Chjave handles passwords. A weakness here matters more than a bug elsewhere.

## Reporting a weakness

Please do not open a public issue. Use GitHub's private report instead: on the repository
page, **Security** → **Report a vulnerability**. You will get an answer within a few days.

Say what you did, what you expected, and what happened. A way to reproduce it on a
throwaway store helps most. Never include a real password, key or passphrase in a report.

## What counts

- A secret that ends up somewhere it should not: a log, a file, the clipboard past its
  delay, a crash report, the Git history in clear.
- A way to make Chjave decrypt, copy or send something the person did not ask for.
- A way past the lock of the window or the panel.
- A command built from an entry name or a file content that runs something else than
  intended.
- A secret given by `chjave run` that outlives the program: a `?file` value left on
  disk, readable by another user, or a value written anywhere else.
- An update Chjave installs without a valid signature, or from somewhere other than
  the appcast of the latest release.
- The assistant sending more than Settings › Assistant allows, or its API key ending up
  anywhere but the keychain and the request to the provider chosen.
- A reply of `chjave mcp` that carries a password, a 2FA secret or code, or notes not
  asked for.
- A web page that gets an entry of another site, or an entry nobody chose; another
  extension or program that the browser part of Chjave answers.
- A file of an entry left in clear after its preview, or shown while Chjave is locked.
- A folder encrypted for a key whose fingerprint nobody confirmed, or a person taken off
  a shared folder who can still read what is written after.
- A shared space that tells its people what else is in the store of one of them.

## What Chjave relies on

On the Mac, Chjave does not do cryptography itself. It asks GnuPG to encrypt and decrypt,
and Git to sync. A weakness in those tools should be reported to them. The private key and
its passphrase stay with `gpg-agent`; Chjave never reads either.

iOS starts no other program. There, Chjave uses libraries: [rPGP](https://github.com/rpgp/rpgp)
for OpenPGP and [libgit2](https://libgit2.org) for Git. The private key you import, still
protected by its passphrase, is in the keychain of the iPhone, and so is the passphrase if
you turn on Face ID: neither leaves the device, nor goes into a backup that another device
could read. The AutoFill extension reads the same store and these two items, through an App
Group only Chjave can use. SSH keys and tokens stay with the app alone.
