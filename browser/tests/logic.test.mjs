// The choices that need no browser: node --test "browser/tests/*.test.mjs"

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import {
  addressToShow,
  ask,
  fieldsFor,
  hostProblem,
  move,
  nothingToFill,
  pageOf,
  split,
} from "../extension/logic.js";

const extension = new URL("../extension/", import.meta.url);
const read = (name) => readFileSync(new URL(name, extension), "utf8");

test("a page is the origin the browser gives, over HTTPS", () => {
  assert.deepEqual(pageOf("https://github.com/login?next=/#top"), {
    origin: "https://github.com",
    host: "github.com",
  });
  assert.equal(pageOf("https://github.com:8443/").origin, "https://github.com:8443");
  // A name with accents is shown as it travels: "gíthub.com" is not github.com.
  assert.equal(pageOf("https://gíthub.com/").host, "xn--gthub-zsa.com");
  assert.equal(pageOf("https://github.com@evil.example/").origin, "https://evil.example");
  assert.equal(pageOf("http://localhost:3000/").origin, "http://localhost:3000");
  assert.equal(pageOf("http://shop.localhost/").origin, "http://shop.localhost");
  assert.equal(pageOf("http://127.0.0.1:8080/").origin, "http://127.0.0.1:8080");
  assert.equal(pageOf("http://[::1]:8080/").origin, "http://[::1]:8080");
});

test("other pages are refused before asking anything", () => {
  for (const address of [
    "http://github.com/",
    "http://localhost.evil.example/",
    "http://127.0.0.1.evil.example/",
    "http://192.168.1.1/",
  ]) {
    assert.equal(pageOf(address).problem, "insecure", address);
  }
  for (const address of [
    undefined,
    "",
    "about:blank",
    "chrome://settings/",
    "chrome-extension://abc/popup.html",
    "file:///etc/passwd",
    "data:text/html,hi",
    // Its origin reads "https://github.com".
    "blob:https://github.com/1b4e28ba",
    "view-source:https://github.com/",
  ]) {
    assert.equal(pageOf(address).problem, "unsupported", String(address));
  }
});

test("only what the page can hold is asked for", () => {
  const page = (...names) => ({
    username: names.includes("username"),
    password: names.includes("password"),
    otp: names.includes("otp"),
  });
  assert.deepEqual(fieldsFor(page("username", "password")), ["username", "password"]);
  assert.deepEqual(fieldsFor(page("username")), ["username"]);
  assert.deepEqual(fieldsFor(page("password")), ["password"]);
  assert.deepEqual(fieldsFor(page("otp")), ["otp"]);
  assert.deepEqual(fieldsFor(page("username", "password", "otp")), ["username", "password"]);
  assert.deepEqual(fieldsFor(page("username", "password", "otp"), { code: true }), ["otp"]);
  assert.deepEqual(fieldsFor(page("password"), { code: true }), []);
  assert.deepEqual(fieldsFor(page()), []);
});

test("an empty page says why", () => {
  assert.equal(nothingToFill({}, { code: true }), "no_code_field");
  assert.equal(nothingToFill({ newPassword: true }), "new_password_form");
  assert.equal(nothingToFill({ frames: true }), "no_field_frames");
  assert.equal(nothingToFill({}), "no_field");
});

test("chjave is asked with the version, and any strange answer is a failure", async () => {
  const asked = [];
  const answers = (reply) => {
    globalThis.chrome = {
      runtime: {
        sendNativeMessage: async (host, message) => {
          asked.push([host, message]);
          if (reply instanceof Error) throw reply;
          return reply;
        },
      },
    };
    return ask({ do: "match", origin: "https://github.com" });
  };
  const good = { v: 1, ok: true, host: "github.com", entries: [] };
  assert.deepEqual(await answers(good), good);
  assert.deepEqual(asked[0], [
    "app.mindlet.chjave",
    { v: 1, do: "match", origin: "https://github.com" },
  ]);
  const no = { v: 1, ok: false, error: "locked" };
  assert.deepEqual(await answers(no), no);
  for (const strange of [undefined, null, "yes", {}, { ok: true }, { v: 2, ok: true }, { v: 1 }]) {
    assert.deepEqual(await answers(strange), { ok: false, error: "failed" });
  }
  assert.deepEqual(await answers(new Error("Specified native messaging host not found.")), {
    ok: false,
    error: "no_host",
  });
  delete globalThis.chrome;
});

test("a chjave that cannot be reached is told from one that fails", () => {
  for (const said of [
    "Specified native messaging host not found.",
    "Access to the specified native messaging host is forbidden.",
    "Failed to start native messaging host.",
    "Native host has exited.",
  ]) {
    assert.equal(hostProblem(said), "no_host", said);
  }
  assert.equal(hostProblem("Error when communicating with the native messaging host."), "failed");
});

test("names, addresses and moves", () => {
  assert.deepEqual(split("indigo/prod/github"), { name: "github", folder: "indigo / prod" });
  assert.deepEqual(split("github"), { name: "github", folder: "" });
  assert.equal(addressToShow({ address: "github.com" }, "github.com"), "");
  assert.equal(addressToShow({ address: "github.com" }, "gist.github.com"), "github.com");
  assert.equal(addressToShow({}, "github.com"), "");
  assert.equal(move(0, -1, 3), 0);
  assert.equal(move(2, 1, 3), 2);
  assert.equal(move(0, 1, 3), 1);
});

test("both languages say the same things, and everything that is asked", () => {
  const [en, fr] = ["en", "fr"].map((lang) => JSON.parse(read(`_locales/${lang}/messages.json`)));
  assert.deepEqual(Object.keys(en), Object.keys(fr));
  for (const key of Object.keys(en)) {
    const values = (entry) => Object.keys(entry.placeholders ?? {}).sort();
    assert.deepEqual(values(en[key]), values(fr[key]), key);
  }
  // The store cuts a longer one.
  assert.ok(en.description.message.length <= 132 && fr.description.message.length <= 132);

  const popup = read("popup.js");
  const plain = [...popup.matchAll(/\bsay\("(\w+)"/g)].map(([, key]) => key);
  const keys = [...popup.matchAll(/"((?:key|label)_\w+)"/g)].map(([, key]) => key);
  assert.ok(plain.length > 3 && keys.length > 4);
  for (const key of [...plain, ...keys]) assert.ok(en[key], key);

  // Every refusal of host.rs has its sentence, but those only a broken
  // extension can cause: they fall back on "failed".
  const host = readFileSync(
    new URL("../../crates/chjave-cli/src/browser/host.rs", import.meta.url),
    "utf8",
  );
  const [, variants] = host.match(/enum Problem \{([\s\S]*?)\n\}/);
  const problems = [...variants.matchAll(/^ {4}([A-Z]\w+),/gm)].map(([, name]) =>
    name.replace(/(?<!^)([A-Z])/g, "_$1").toLowerCase(),
  );
  assert.ok(problems.includes("other_site"));
  for (const problem of problems) {
    if (["bad_question", "bad_origin"].includes(problem)) continue;
    assert.ok(en[`${problem}_title`] && en[`${problem}_detail`], problem);
  }
});

test("the code keeps to itself", () => {
  // No text read as HTML or as code, no address to send anything to, and
  // nothing kept.
  for (const name of readdirSync(extension).filter((name) => name.endsWith(".js"))) {
    const code = read(name);
    for (const door of [
      /innerHTML|outerHTML|insertAdjacentHTML|document\.write/,
      /\beval\b|new Function/,
      /\bfetch\(|XMLHttpRequest|WebSocket|sendBeacon/,
      /chrome\.storage|localStorage|sessionStorage|indexedDB/,
      /console\./,
      /world: *"MAIN"/,
    ]) {
      assert.doesNotMatch(code, door, name);
    }
  }
  assert.doesNotMatch(read("popup.html"), /https?:|<script(?! type="module" src="popup.js">)/);
});
