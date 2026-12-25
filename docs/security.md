# Security model

What Chjave does with your secrets, what it never does, and what others can see.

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

Found a weakness? See [SECURITY.md](../SECURITY.md).
