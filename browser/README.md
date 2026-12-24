# Chjave in the browser

A small window that writes the username, the password or the 2FA code of an
entry in the page, for Chrome, Brave, Edge, Arc and Chromium on a Mac.

- `extension/`: the Manifest V3 extension. No dependency, no build: the folder
  is loaded as it is.
- `tests/`: its tests, and pages to try it on.
- The other half is `chjave` itself (`crates/chjave-cli/src/browser`): the
  browser starts it for each question, and it holds the rules.

## Install it

With Chjave.app, nothing to build: Settings › Terminal & browser sets a
browser up, then shows the folder to load. The app carries `chjave` and this
extension, copies the extension to
`~/Library/Application Support/Chjave/browser-extension`, and keeps that copy
up to date.

## Try it from the code

```sh
cargo install --path crates/chjave-cli
chjave browser install      # lets the browsers of this Mac start chjave
```

Then, once in the browser: open `chrome://extensions`, turn on Developer mode,
choose Load unpacked and the folder `browser/extension`. On a sign-in page,
press ⌥⇧Space. The shortcut can be changed in `chrome://extensions/shortcuts`.

`chjave browser status` says what is set up, `chjave browser uninstall` takes
it away.

An entry belongs to a site by its address (`url: https://github.com`) or by
its own name (`perso/github.com`). An address is only known once the entry was
decrypted a first time; until then, search the entry by name.

## What each permission is for

| Permission | Why |
| --- | --- |
| `activeTab` | To see the address of this tab, and write in it, after a click or the shortcut. Not the other tabs, and not all sites. |
| `scripting` | To add `page.js` to that tab at that moment. Nothing runs in a page before. |
| `nativeMessaging` | To ask `chjave`. |

There is no content script, no access to all sites, no storage, no network
call, and no file a page could load to learn that the extension is here.

## The rules

- The site is what the browser says of the tab, never what the page says. Two
  hosts are the same site when they share a registrable domain, with the
  public suffix list: not `github.com.evil.example`, nor another customer of
  `vercel.app`.
- HTTPS only, but for `localhost`. A form that would send the password without
  HTTPS is refused too.
- Only the main page is filled, never a frame inside it.
- Names come first. One entry is decrypted, the one chosen, and `chjave` reads
  its address again before it answers. Another site: no, and no way around it.
  No address: a warning, then another key (⇧↵) to go on.
- The form is never sent for the person.
- Nothing is kept: no secret in a storage, a log, an argument or an error.

What it does not protect from: a site that is itself compromised reads what is
written in its own form, as it would if the person typed it. Neither does it
protect from another program running as the same person on this Mac: such a
program can already ask `gpg`.

## Tests

```sh
node --test browser/tests/logic.test.mjs browser/tests/page.test.mjs
```

The whole path, with a real browser and the real `chjave`, on a throwaway
profile, key and store. It needs a browser made for tests, such as Chrome for
Testing, never the one of a person:

```sh
cargo build -p chjave-cli
CHJAVE_TEST_BROWSER="/path/to/Google Chrome for Testing" \
  node --test browser/tests/live.test.mjs
```

The version in `extension/manifest.json` is the one of the workspace: a test of
`chjave-cli` fails when they differ. `tokens.css` and the icons come from
`design/kit.py`, through `design/export_browser_assets.py`.
