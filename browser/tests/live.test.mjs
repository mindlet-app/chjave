// The extension in a real browser, with the real `chjave`, on invented
// entries. The browser of the person is never used: give one made for tests.
//
//   cargo build -p chjave-cli
//   CHJAVE_TEST_BROWSER="/path/to/Google Chrome for Testing" \
//     node --test browser/tests/live.test.mjs

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

import { makeStore, skip, startBrowser, until, wait } from "./browser.mjs";

const PASSWORD = "correct horse battery";

let store;
let browser;

before(async () => {
  if (skip) return;
  store = makeStore({
    "perso/github.com": `${PASSWORD}\nusername: ada\notpauth://totp/GitHub:ada?secret=JBSWY3DPEHPK3PXP\n`,
    "indigo/forge": "forge-pw\nusername: camille\nurl: https://gitlab.com/\n",
    "vela/forum": "forum-pw\nusername: nour\n",
  });
  browser = await startBrowser(store);
});

after(async () => {
  await browser?.stop();
  store?.remove();
});

const live = (name, work) => test(name, { skip, timeout: 30_000 }, work);

const values = (view) =>
  view.run(`Object.fromEntries([...document.querySelectorAll("input")].map((field, index) =>
    [field.name || field.id || index, field.value]))`);

const title = (popup) =>
  popup.run(`document.querySelector("#message").hidden ? "" : document.querySelector("#message-title").textContent`);
const says = (popup, expected) =>
  until(`“${expected}”`, async () => (await title(popup)) === expected).catch(async (error) => {
    throw new Error(`${error.message}; it says “${await title(popup)}”`);
  });

const names = (popup) =>
  popup.run(`document.querySelector("#list").hidden ? [] : [...document.querySelectorAll("li")].map((line) => line.title)`);
const lists = (popup, ...expected) =>
  until(expected.join(), async () => String(await names(popup)) === String(expected));

/** Opens a page and the window on it. */
async function visit(address) {
  const view = await browser.open(address);
  return { view, popup: await browser.openPopup(view) };
}

/** Closes the window from the keyboard, whatever it shows. */
async function dismiss(popup) {
  while (await popup.isOpen()) {
    await popup.press("Escape");
    await wait(50);
  }
}

live("fills the name and the password, and nothing else", async () => {
  const { view, popup } = await visit("https://github.com/login.html");
  await lists(popup, "perso/github.com");
  assert.equal(await popup.run(`document.querySelector("#host").textContent`), "github.com");
  await popup.press("Enter");
  await popup.isClosed();
  assert.deepEqual(await values(view), {
    q: "",
    newsletter_email: "",
    username_trap: "",
    email_trap: "",
    password_trap: "",
    login: "ada",
    password: PASSWORD,
  });
  // The page heard what it needs, and its form was not sent.
  assert.deepEqual(await view.run("events"), [
    "input:login",
    "change:login",
    "input:password",
    "change:password",
  ]);
});

live("the page cannot see the extension, nor ask it anything", async () => {
  const view = await browser.open("https://github.com/login.html");
  const popup = await browser.openPopup(view);
  await lists(popup, "perso/github.com");
  assert.deepEqual(
    await view.run(`(async () => ({
      code: typeof chjavePage,
      runtime: typeof globalThis.chrome?.runtime?.sendMessage,
      files: await fetch("chrome-extension://niekkmbbhhipcjobfahcnhfgngnclook/popup.html")
        .then(() => "read", () => "refused"),
      traces: document.documentElement.outerHTML.toLowerCase().includes("chjave"),
    }))()`),
    { code: "undefined", runtime: "undefined", files: "refused", traces: false },
  );
  await dismiss(popup);
});

live("a form in two steps", async () => {
  const { view, popup } = await visit("https://github.com/two-steps.html");
  await lists(popup, "perso/github.com");
  await popup.press("Enter");
  await popup.isClosed();
  assert.deepEqual(await values(view), { identifier: "ada" });
  await view.run(`document.querySelector("button").click()`);
  const second = await browser.openPopup(view);
  await lists(second, "perso/github.com");
  await second.press("Enter");
  await second.isClosed();
  assert.deepEqual(await values(view), { password: PASSWORD });
});

live("fields kept by the page, the way of React", async () => {
  const { view, popup } = await visit("https://github.com/controlled.html");
  await lists(popup, "perso/github.com");
  await popup.press("Enter");
  await popup.isClosed();
  await wait(50);
  assert.deepEqual(await view.run("state"), { email: "ada", password: PASSWORD });
  assert.deepEqual(await values(view), { email: "ada", password: PASSWORD });
  assert.equal(await view.run(`document.querySelector("button").disabled`), false);
});

live("a 2FA code, in one field or in six", async () => {
  for (const page of ["code", "code-boxes"]) {
    const { view, popup } = await visit(`https://github.com/${page}.html`);
    await lists(popup, "perso/github.com");
    await popup.press("Enter");
    await popup.isClosed();
    assert.match(Object.values(await values(view)).join(""), /^\d{6}$/, page);
  }
});

live("a form inside a closed component", async () => {
  const { view, popup } = await visit("https://github.com/shadow.html");
  await lists(popup, "perso/github.com");
  await popup.press("Enter");
  await popup.isClosed();
  assert.deepEqual(await view.run("valuesOfComponent()"), ["ada", PASSWORD]);
});

live("the entry of another site is never written, even when insisting", async () => {
  const { view, popup } = await visit("https://github.com/login.html");
  await lists(popup, "perso/github.com");
  await popup.type("forge");
  await lists(popup, "indigo/forge");
  await popup.press("Enter");
  await says(popup, "forge is for gitlab.com.");
  await popup.press("Enter");
  await popup.press("Enter", { shift: true });
  await wait(300);
  assert.equal(await title(popup), "forge is for gitlab.com.");
  assert.equal((await values(view)).password, "");
  await dismiss(popup);
});

live("an entry without address asks once more, with another key", async () => {
  const { view, popup } = await visit("https://github.com/login.html");
  await lists(popup, "perso/github.com");
  // Typed in one go: ↵ waits for the list of these words.
  await popup.type("forum");
  await popup.press("Enter");
  await says(popup, "forum has no address.");
  await popup.press("Enter");
  await wait(300);
  assert.equal((await values(view)).password, "");
  await popup.press("Enter", { shift: true });
  await popup.isClosed();
  assert.equal((await values(view)).password, "forum-pw");
});

live("a site that only looks like it finds nothing", async () => {
  for (const host of ["github.com.evil.example", "xn--gthub-zsa.com", "github.com.evil.example:8443"]) {
    const { popup } = await visit(`https://${host}/login.html`);
    await says(popup, `Nothing for ${host} yet.`);
    await dismiss(popup);
  }
});

live("a long name of site shows its end, which says whose it is", async () => {
  const { popup } = await visit(
    "https://github.com.sign-in.accounts.session.secure.customers.nordlys.evil.example/login.html",
  );
  await until("a message", () => title(popup));
  const [end, edge] = await popup.run(`(() => {
    const host = document.querySelector("#host");
    return [host.firstChild, host].map((one) => Math.round(one.getBoundingClientRect().right));
  })()`);
  assert.equal(end, edge);
  assert.ok(await popup.run(`document.querySelector("#host").classList.contains("cut")`));
  await dismiss(popup);
});

live("a page without HTTPS gets nothing", async () => {
  const { popup } = await visit("http://github.com/login.html");
  await says(popup, "github.com is not a secure page.");
  assert.deepEqual(await names(popup), []);
  await popup.type("forge");
  await wait(200);
  assert.deepEqual(await names(popup), []);
  await dismiss(popup);
});

live("a form that would send the password in clear", async () => {
  const { view, popup } = await visit("https://github.com/clear-form.html");
  await lists(popup, "perso/github.com");
  await popup.press("Enter");
  await says(popup, "This form is not secure.");
  assert.deepEqual(await values(view), { getAttribute: "", username: "", password: "" });
  await dismiss(popup);
});

live("a form in the frame of another site stays empty", async () => {
  const { view, popup } = await visit("https://github.com/framed.html");
  await lists(popup, "perso/github.com");
  await popup.press("Enter");
  await says(popup, "There is no sign-in field here.");
  const frame = (await browser.targets()).find(
    ({ type, url }) => type === "iframe" && url === "https://evil.example/login.html",
  );
  const inside = await browser.attach(frame.targetId);
  const found = await values(inside);
  assert.equal(found.password, "");
  assert.equal(found.login, "");
  await dismiss(popup);
  assert.ok(view);
});

live("a new account is not a sign-in", async () => {
  const { view, popup } = await visit("https://github.com/new-account.html");
  await lists(popup, "perso/github.com");
  await popup.press("Enter");
  await says(popup, "This page asks for a new password.");
  assert.deepEqual(await values(view), { email: "", password: "", confirm: "" });
  await dismiss(popup);
});

live("a page that left in the meantime gets nothing", async () => {
  const { view, popup } = await visit("https://github.com/login.html");
  await lists(popup, "perso/github.com");
  await view.go("https://evil.example/login.html");
  if (await popup.isOpen()) {
    await popup.press("Enter");
    await says(popup, "The page changed in the meantime.");
    await dismiss(popup);
  }
  assert.equal((await values(view)).password, "");
});

live("without chjave, the window says what to run", async () => {
  const alone = await startBrowser(store, { host: false });
  try {
    const view = await alone.open("https://github.com/login.html");
    const popup = await alone.openPopup(view);
    await says(popup, "Chjave does not answer.");
    assert.equal(
      await popup.run(`document.querySelector("#message-command").textContent`),
      "chjave browser install",
    );
  } finally {
    await alone.stop();
  }
});
