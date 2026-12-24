// Drives a test Chromium with a throwaway profile, a throwaway key and a
// throwaway store. No dependency: the DevTools protocol, over a pipe.

import { execFileSync, spawn } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));

export const EXTENSION = here("../extension");
export const ID = "niekkmbbhhipcjobfahcnhfgngnclook";
const CHJAVE = process.env.CHJAVE_TEST_BIN ?? here("../../target/debug/chjave");
const BROWSER = process.env.CHJAVE_TEST_BROWSER;

/** Why the live tests cannot run here, or false. */
export const skip = !BROWSER
  ? "set CHJAVE_TEST_BROWSER to a Chromium or Chrome for Testing"
  : !existsSync(CHJAVE) && "build chjave first";

/** A store with a few invented entries, and the environment to reach it alone. */
export function makeStore(entries) {
  // A short path: the socket of gpg-agent has a limit of about 100 letters.
  const folder = mkdtempSync(join(process.env.CHJAVE_TEST_TMP ?? tmpdir(), "chj-"));
  const env = {
    PATH: process.env.PATH,
    HOME: join(folder, "home"),
    PASSWORD_STORE_DIR: join(folder, "store"),
    GNUPGHOME: join(folder, "gnupg"),
    CHJAVE_DATA_DIR: join(folder, "data"),
    GIT_CONFIG_GLOBAL: "/dev/null",
    LC_ALL: "en_US.UTF-8",
  };
  for (const made of [env.HOME, env.GNUPGHOME]) mkdirSync(made, { mode: 0o700 });
  const run = (program, args) => execFileSync(program, args, { env, stdio: "pipe" });
  run("gpg", [
    ...["--batch", "--pinentry-mode", "loopback", "--passphrase", ""],
    ...["--quick-generate-key", "Ada Example <ada@example.com>", "default", "default", "never"],
  ]);
  run(CHJAVE, ["init", "--no-git"]);
  for (const [path, text] of Object.entries(entries)) {
    const file = join(folder, "entry.txt");
    writeFileSync(file, text);
    run(CHJAVE, ["add", path, "--from-file", file]);
    rmSync(file);
  }
  rmSync(join(env.CHJAVE_DATA_DIR, "usage.json"), { force: true });
  const remove = () => {
    run("gpgconf", ["--homedir", env.GNUPGHOME, "--kill", "all"]);
    rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  };
  return { folder, env, remove };
}

/** Starts the browser on this store. `lang`: the language of its windows. */
export async function startBrowser(store, { lang = "en-US", scheme = "light", host = true } = {}) {
  const profile = mkdtempSync(join(store.folder, "profile-"));
  if (host) {
    // `chjave browser install` writes the same file in the folder of a real
    // browser. The script in the middle makes sure that no variable is lost:
    // without them, chjave would open the store of the person.
    const program = join(store.folder, "chjave-of-test");
    const variables = Object.entries(store.env).map(([name, value]) => `${name}='${value}'`);
    writeFileSync(program, `#!/bin/sh\nexec env -i ${variables.join(" ")} '${CHJAVE}' "$@"\n`);
    chmodSync(program, 0o700);
    const hosts = join(profile, "NativeMessagingHosts");
    mkdirSync(hosts, { recursive: true });
    writeFileSync(
      join(hosts, "app.mindlet.chjave.json"),
      JSON.stringify({
        name: "app.mindlet.chjave",
        description: "Chjave",
        path: program,
        type: "stdio",
        allowed_origins: [`chrome-extension://${ID}/`],
      }),
    );
  }
  const child = spawn(
    BROWSER,
    [
      "--headless=new",
      `--user-data-dir=${profile}`,
      "--remote-debugging-pipe",
      "--enable-unsafe-extension-debugging",
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-background-networking",
      "--disable-component-update",
      "--use-mock-keychain",
      "--window-size=1000,800",
      "--screen-info={1600x1200}",
      // Nothing leaves this Mac: the pages come from `pages/`, see open().
      "--host-resolver-rules=MAP * ~NOTFOUND",
      ...(scheme === "dark" ? ["--force-dark-mode"] : []),
      // The way of macOS to choose a language for one program. The second word
      // is also taken for the page to open: it leads nowhere.
      ...(lang === "en-US" ? ["about:blank"] : ["-AppleLanguages", `(${lang})`]),
    ],
    { env: store.env, stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] },
  );
  const browser = new Browser(child);
  const { id } = await browser.send("Extensions.loadUnpacked", { path: EXTENSION });
  if (id !== ID) throw new Error(`the extension got another id: ${id}`);
  return browser;
}

export const wait = (ms) => new Promise((done) => setTimeout(done, ms));

/** Asks again until the answer is something. */
export async function until(what, ask, limit = 10_000) {
  const end = Date.now() + limit;
  for (;;) {
    const answer = await ask();
    if (answer) return answer;
    if (Date.now() > end) throw new Error(`waited too long for ${what}`);
    await wait(50);
  }
}

class Browser {
  #child;
  #next = 1;
  #waiting = new Map();
  #listeners = new Set();

  constructor(child) {
    this.#child = child;
    child.once("exit", (code) => {
      for (const { fail } of this.#waiting.values()) fail(new Error(`the browser ended (${code})`));
      this.#waiting.clear();
      this.isOver = true;
    });
    child.stdio[3].on("error", () => {});
    let kept = "";
    child.stdio[4].setEncoding("utf8").on("data", (data) => {
      const messages = (kept + data).split("\0");
      kept = messages.pop();
      for (const message of messages) this.#receive(JSON.parse(message));
    });
  }

  #receive(message) {
    const waiting = this.#waiting.get(message.id);
    if (!waiting) {
      for (const listener of this.#listeners) listener(message);
      return;
    }
    this.#waiting.delete(message.id);
    if (message.error) waiting.fail(new Error(`${waiting.method}: ${message.error.message}`));
    else waiting.done(message.result);
  }

  send(method, params = {}, sessionId) {
    const id = this.#next++;
    this.#child.stdio[3].write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
    return new Promise((done, fail) => this.#waiting.set(id, { done, fail, method }));
  }

  on(listener) {
    this.#listeners.add(listener);
  }

  async targets() {
    return (await this.send("Target.getTargets", { filter: [{}] })).targetInfos;
  }

  async attach(targetId) {
    const { sessionId } = await this.send("Target.attachToTarget", { targetId, flatten: true });
    return new View(this, targetId, sessionId);
  }

  /** Opens an address. Every page of every site comes from `pages/`. */
  async open(address) {
    const tabs = async () => (await this.targets()).filter(({ type }) => type === "tab");
    const before = new Set((await tabs()).map((tab) => tab.targetId));
    const { targetId } = await this.send("Target.createTarget", { url: "about:blank" });
    const view = await this.attach(targetId);
    // The tab that holds the page is another target: the button is about it.
    view.tab = (await tabs()).find((tab) => !before.has(tab.targetId)).targetId;
    this.on(({ method, params, sessionId }) => {
      if (method !== "Fetch.requestPaused" || sessionId !== view.session) return;
      const file = here(`pages${new URL(params.request.url).pathname}`);
      const found = file.endsWith(".html") && existsSync(file);
      view.send("Fetch.fulfillRequest", {
        requestId: params.requestId,
        responseCode: found ? 200 : 404,
        responseHeaders: [{ name: "content-type", value: "text/html; charset=utf-8" }],
        body: found ? readFileSync(file).toString("base64") : "",
      });
    });
    await view.send("Fetch.enable", { patterns: [{ urlPattern: "http*" }] });
    await view.go(address);
    return view;
  }

  /** What a click on the button of the extension does. */
  async openPopup(view) {
    const isPopup = ({ url }) => url === `chrome-extension://${ID}/popup.html`;
    await this.send("Extensions.triggerAction", { id: ID, targetId: view.tab });
    const { targetId } = await until("the popup", async () => (await this.targets()).find(isPopup));
    const popup = await this.attach(targetId);
    await until("the popup", () => popup.run(`document.readyState === "complete" && document.querySelector("#list") !== null`));
    popup.isOpen = async () => (await this.targets()).some((one) => one.targetId === targetId);
    popup.isClosed = () => until("the popup to close", async () => !(await popup.isOpen()));
    return popup;
  }

  async stop() {
    if (this.isOver) return;
    const ended = new Promise((done) => this.#child.once("exit", done));
    this.send("Browser.close").catch(() => {});
    const timer = setTimeout(() => this.#child.kill("SIGKILL"), 5000);
    await ended;
    clearTimeout(timer);
  }
}

/** A tab, or the popup. */
class View {
  constructor(browser, target, session) {
    Object.assign(this, { browser, target, session });
  }

  send(method, params) {
    return this.browser.send(method, params, this.session);
  }

  async go(url) {
    await this.send("Page.navigate", { url });
    await until("the page", () => this.run(`document.readyState === "complete" && location.href !== "about:blank"`));
  }

  /** Runs code as the page itself would. */
  async run(expression) {
    const answer = await this.send("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (answer.exceptionDetails) throw new Error(answer.exceptionDetails.exception?.description);
    return answer.result.value;
  }

  async type(text) {
    for (const letter of text) {
      await this.send("Input.dispatchKeyEvent", { type: "keyDown", text: letter, key: letter });
      await this.send("Input.dispatchKeyEvent", { type: "keyUp", key: letter });
    }
  }

  async press(key, { shift = false, command = false } = {}) {
    const code = { Enter: 13, Escape: 27, ArrowUp: 38, ArrowDown: 40 }[key];
    const modifiers = (shift ? 8 : 0) + (command ? 4 : 0);
    const about = { key, code: key, windowsVirtualKeyCode: code, modifiers };
    const text = key === "Enter" && !command ? "\r" : undefined;
    // The key may close the popup before the browser answers.
    await this.send("Input.dispatchKeyEvent", { type: "keyDown", text, ...about }).catch(() => {});
  }

  async picture(file) {
    const { data } = await this.send("Page.captureScreenshot", { format: "png" });
    writeFileSync(file, Buffer.from(data, "base64"));
  }
}
