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

## What Chjave relies on

Chjave does not do cryptography itself. It asks GnuPG to encrypt and decrypt, and Git to
sync. A weakness in those tools should be reported to them. The private key and its
passphrase stay with `gpg-agent`; Chjave never reads either.
