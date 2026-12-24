// The small window: the entries of this site, a search, and the keys.
//
// Opening it is the gesture. It is what gives the extension this one tab
// (`activeTab`), and the page can neither open it nor see it. Nothing is
// decrypted until an entry is chosen.

import {
  addressToShow,
  ask,
  fieldsFor,
  move,
  nothingToFill,
  pageOf,
  split,
} from "./logic.js";

const byId = (id) => document.getElementById(id);
const say = (key, ...values) => chrome.i18n.getMessage(key, values);

const query = byId("query");
const list = byId("list");
const message = byId("message");

/** The page: `{ tabId, origin, host, documentId, scan }`. */
let page = null;
let entries = [];
let selection = 0;
/** What a message on screen waits for: `{ confirm }`, or null for the list. */
let asking = null;
let isWorking = false;
/** Answers can come back out of order: only the last question counts. */
let turn = 0;
/** Done once the list on screen is the one of the words typed. */
let listed = Promise.resolve();

async function start() {
  document.documentElement.lang = chrome.i18n.getUILanguage();
  query.placeholder = say("search");
  query.setAttribute("aria-label", say("search"));
  setKeys();

  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  // The browser says where the tab is; the page has no word in it.
  const { origin, host, problem } = pageOf(tab?.url);
  showHost(host ?? "");
  if (problem) return tell(problem, { host });

  page = { tabId: tab.id, origin, host };
  if (!(await look())) return tell("unsupported");
  setKeys();
  listed = showEntries();
}

/** The name of the site, whole or by its end. */
function showHost(host) {
  const shown = byId("host");
  shown.replaceChildren(element("span", "", host));
  shown.title = host;
  shown.classList.toggle("cut", shown.scrollWidth > shown.clientWidth);
}

/**
 * Looks at the fields of the page, and remembers which page it was. False
 * when it cannot be read, or is no longer the one the browser named.
 */
async function look() {
  const target = { tabId: page.tabId, frameIds: [0] };
  try {
    await chrome.scripting.executeScript({ target, files: ["page.js"] });
    const [{ result, documentId }] = await chrome.scripting.executeScript({
      target,
      func: () => globalThis.chjavePage.scan(),
    });
    if (result.origin !== page.origin) return false;
    page = { ...page, documentId, scan: result };
    return true;
  } catch {
    return false;
  }
}

// ------------------------------------------------------------ the entries

/** The entries of the site, or those found by name in the whole store. */
async function showEntries() {
  const words = query.value.trim();
  const mine = ++turn;
  const reply = await ask(
    words
      ? { do: "search", origin: page.origin, query: words }
      : { do: "match", origin: page.origin },
  );
  if (mine !== turn) return;
  if (!reply.ok) return tell(reply.error, { host: page.host });
  entries = reply.entries;
  selection = 0;
  if (entries.length > 0) return draw();
  tell(words ? "nothing_found" : "nothing_here", { host: page.host, words });
}

function draw() {
  asking = null;
  message.hidden = true;
  list.hidden = false;
  list.replaceChildren(...entries.map(line));
  const lines = say(entries.length > 1 ? "entries" : "entry", String(entries.length));
  byId("count").textContent = lines;
  select(selection);
  setKeys();
}

function line(entry, index) {
  const { name, folder } = split(entry.path);
  const item = element("li", entry.fit === "elsewhere" ? "elsewhere" : "");
  item.id = `entry-${index}`;
  item.role = "option";
  item.append(
    element("span", "label number", String(index + 1).padStart(2, "0")),
    element("span", "name", name),
    element("span", "folder", folder),
  );
  const address = addressToShow(entry, page.host);
  if (address) item.append(element("span", "address", address));
  if (entry.otp) item.append(element("span", "label tag", say("tag_code")));
  item.title = entry.path;
  item.addEventListener("click", () => {
    select(index);
    choose();
  });
  return item;
}

/** Text goes in as text: the name of an entry is never read as HTML. */
function element(tag, className, text = "") {
  const made = document.createElement(tag);
  made.className = className;
  made.textContent = text;
  return made;
}

function select(index) {
  selection = index;
  [...list.children].forEach((item, at) => {
    item.setAttribute("aria-selected", String(at === index));
  });
  list.children[index]?.scrollIntoView({ block: "nearest" });
  query.setAttribute("aria-activedescendant", `entry-${index}`);
}

// ------------------------------------------------------------ filling

/**
 * Words and ↵ typed in one go: the entry is the one of these words, not the
 * one that was selected before them.
 */
async function chooseListed(options) {
  const mine = turn;
  await listed;
  if (mine === turn && asking === null) choose(options);
}

/** Fills the page with the selected entry. `code`: its 2FA code alone. */
async function choose({ code = false, withoutAddress = false } = {}) {
  const entry = entries[selection];
  if (!entry || isWorking) return;
  setWorking(true);
  // The page may have drawn its form since the window opened.
  if (!(await look())) return stop("page_changed");
  const fields = fieldsFor(page.scan, { code });
  if (fields.length === 0) return stop(nothingToFill(page.scan, { code }));

  const { tabId, documentId, origin } = page;
  const reply = await chrome.runtime
    .sendMessage({
      do: "fill",
      tabId,
      documentId,
      origin,
      path: entry.path,
      fields,
      withoutAddress,
    })
    .catch(() => null);
  if (reply?.ok) return window.close();

  stop(reply?.error ?? "failed", {
    path: entry.path,
    address: reply?.address,
    confirm:
      reply?.error === "no_address" ? () => choose({ code, withoutAddress: true }) : undefined,
  });
}

function stop(problem, about = {}) {
  setWorking(false);
  tell(problem, { host: page.host, ...about });
}

function setWorking(yes) {
  isWorking = yes;
  byId("working").textContent = yes ? say("working") : "";
}

// ------------------------------------------------------------ messages

/** The messages that ask for attention: red label. */
const ALARMS = new Set(["insecure", "other_site", "no_address", "page_changed", "clear_form"]);
/** Those with a command to run in the terminal. */
const COMMANDS = {
  no_host: "chjave browser install",
  version: "chjave --version",
  no_store: "chjave doctor",
  gpg_missing: "chjave doctor",
  key_missing: "chjave doctor",
  failed: "chjave doctor",
};

/**
 * Says something in place of the list. `problem` names the message; `path`,
 * `host`, `address` and `words` go in its sentences.
 */
function tell(problem, { host = "", path = "", address = "", words = "", confirm } = {}) {
  const known = say(`${problem}_title`) ? problem : "failed";
  const about = [host, split(path).name, address, words];
  asking = { confirm };
  list.hidden = true;
  message.hidden = false;
  message.classList.toggle("alarm", ALARMS.has(known));
  byId("count").textContent = "";
  byId("message-label").textContent = say(ALARMS.has(known) ? "label_check" : "label_note");
  byId("message-title").textContent = say(`${known}_title`, ...about);
  byId("message-detail").textContent = say(`${known}_detail`, ...about);
  byId("message-command").textContent = COMMANDS[known] ?? "";
  byId("message-command").hidden = !COMMANDS[known];
  query.removeAttribute("aria-activedescendant");
  setKeys();
}

// ------------------------------------------------------------ the keys

const isMac = navigator.platform.startsWith("Mac");

function setKeys() {
  const main = byId("main-key");
  const code = byId("code-key");
  const back = byId("back-key");
  const label = (button, key, text) => {
    button.querySelector("kbd").textContent = key;
    button.querySelector(".label").textContent = say(text);
  };
  const isList = asking === null && entries.length > 0;
  const signIn = page?.scan && fieldsFor(page.scan)[0] !== "otp";
  main.hidden = !(isList || asking?.confirm);
  // Another key than the one that chose: a person who types ahead does not
  // say yes to a question they have not read.
  if (asking?.confirm) label(main, "⇧↵", "key_anyway");
  else label(main, "↵", signIn ? "key_fill" : "key_code");
  code.hidden = !(isList && signIn);
  label(code, isMac ? "⌘↵" : "ctrl ↵", "key_code");
  label(back, "esc", canGoBack() ? "key_back" : "key_close");
}

const canGoBack = () => query.value !== "" || (asking !== null && entries.length > 0);

function goBack() {
  if (!canGoBack()) return window.close();
  // From a message to its list, then from a search to the entries of the site.
  if (asking !== null && entries.length > 0) return draw();
  query.value = "";
  listed = showEntries();
}

document.addEventListener("keydown", (event) => {
  // A key held down, or a word being composed, chooses nothing.
  if (event.isComposing) return;
  const { key } = event;
  if (key === "ArrowDown" || key === "ArrowUp") {
    event.preventDefault();
    if (asking === null) select(move(selection, key === "ArrowDown" ? 1 : -1, entries.length));
  } else if (key === "Escape") {
    event.preventDefault();
    goBack();
  } else if (key === "Enter") {
    // A button that has the focus does its own work.
    if (event.target instanceof HTMLButtonElement) return;
    event.preventDefault();
    if (event.repeat || isWorking) return;
    if (asking !== null) {
      if (event.shiftKey) asking.confirm?.();
    } else {
      chooseListed({ code: event.metaKey || event.ctrlKey });
    }
  }
});

query.addEventListener("input", () => {
  if (page?.scan) listed = showEntries();
});

byId("main-key").addEventListener("click", () => (asking ? asking.confirm?.() : choose()));
byId("code-key").addEventListener("click", () => choose({ code: true }));
byId("back-key").addEventListener("click", goBack);

start();
