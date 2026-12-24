// What the popup and the worker share: talking to `chjave`, and the choices
// that need no page and no window. Tested by browser/tests/logic.test.mjs.

/** The name `chjave browser install` gives to the browser. */
export const HOST = "app.mindlet.chjave";

/** The version of the messages. It goes with `PROTOCOL` in host.rs. */
export const PROTOCOL = 1;

/**
 * The origin of a tab, from the address the browser gives, or why this page
 * cannot be filled. The page itself is never asked.
 */
export function pageOf(address) {
  let url;
  try {
    url = new URL(address);
  } catch {
    return { problem: "unsupported" };
  }
  // Checked by name: the origin of `blob:https://…` looks like a real one.
  if (url.protocol === "https:") return { origin: url.origin, host: url.host };
  if (url.protocol !== "http:") return { problem: "unsupported" };
  return isLoopback(url.hostname)
    ? { origin: url.origin, host: url.host }
    : { problem: "insecure", host: url.host };
}

function isLoopback(name) {
  return (
    name === "localhost" ||
    name.endsWith(".localhost") ||
    name === "[::1]" ||
    /^127\.\d+\.\d+\.\d+$/.test(name)
  );
}

/** Asks `chjave` one question. Always answers: `{ ok: true, … }` or `{ ok: false, error }`. */
export async function ask(question) {
  let reply;
  try {
    reply = await chrome.runtime.sendNativeMessage(HOST, { v: PROTOCOL, ...question });
  } catch (error) {
    return { ok: false, error: hostProblem(String(error?.message ?? "")) };
  }
  return isReply(reply) ? reply : { ok: false, error: "failed" };
}

/** The sentences of Chromium, when it could not talk to `chjave`. */
export function hostProblem(message) {
  // "Specified native messaging host not found.", "Access to the specified
  // native messaging host is forbidden.", "Failed to start native messaging
  // host.", "Native host has exited."
  return /not found|forbidden|failed to start|has exited/i.test(message) ? "no_host" : "failed";
}

function isReply(reply) {
  if (typeof reply !== "object" || reply === null || reply.v !== PROTOCOL) return false;
  return reply.ok === true || (reply.ok === false && typeof reply.error === "string");
}

/**
 * The fields to ask for, given what the page has. Nothing more is asked than
 * what can be written: a page with a name alone never gets the password.
 *
 * `code` is for the shortcut of the 2FA code; without it, the sign-in comes
 * first, and the code when there is nothing else.
 */
export function fieldsFor(scan, { code = false } = {}) {
  if (!code) {
    const signIn = ["username", "password"].filter((name) => scan[name]);
    if (signIn.length > 0) return signIn;
  }
  return scan.otp ? ["otp"] : [];
}

/** Why there is nothing to fill, as the name of a message. */
export function nothingToFill(scan, { code = false } = {}) {
  if (code) return "no_code_field";
  if (scan.newPassword) return "new_password_form";
  return scan.frames ? "no_field_frames" : "no_field";
}

/** "perso/dev/github" → { name: "github", folder: "perso / dev" }. */
export function split(path) {
  const parts = path.split("/");
  return { name: parts.pop(), folder: parts.join(" / ") };
}

/**
 * The address to show beside a name: only when it is not the page itself,
 * since that is when it deserves a look.
 */
export function addressToShow(entry, host) {
  return entry.address && entry.address !== host ? entry.address : "";
}

/** The line to select after moving by `step`, kept inside the list. */
export function move(selection, step, count) {
  return Math.max(0, Math.min(count - 1, selection + step));
}
