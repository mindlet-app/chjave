# Spaces: sharing a folder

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
