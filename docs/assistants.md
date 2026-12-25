# Assistants

Two different things, both optional.

## The one in the app

Describe a new account in a sentence: a model suggests its name and fills in the fields,
and you check them before anything is created. `⌘⇧T` proposes a tidier order for the store,
move by move, and each move waits for your `↵`.

It is off until you save the API key of a model provider in Settings › Assistant, where you
also choose what it is sent: the sentence alone, the names of your folders, or the name of
every entry. Never a password, a 2FA code, a note or a file.

## The one you already use, through MCP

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
