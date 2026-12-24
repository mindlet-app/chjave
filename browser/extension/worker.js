// Fills one page with one entry, when the popup says so.
//
// Why not in the popup: when the key is locked, GnuPG opens its own window to
// ask for the passphrase, and a popup may close as soon as another window
// comes in front. This goes on, and the page is filled once the key is open.
//
// The values are asked, written in the page, and forgotten. They never go to
// the popup, a storage or a log.

import { ask } from "./logic.js";

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (!isOurPopup(sender) || message?.do !== "fill") return false;
  fill(message).then(reply, () => reply({ ok: false, error: "failed" }));
  // The answer comes later.
  return true;
});

/**
 * Only the popup may ask. A page that took control of its own process could
 * speak in the name of the code we added to it: the browser would then say
 * its real origin here.
 */
function isOurPopup(sender) {
  return (
    sender.id === chrome.runtime.id &&
    sender.tab === undefined &&
    sender.url === chrome.runtime.getURL("popup.html")
  );
}

async function fill({ tabId, documentId, origin, path, fields, withoutAddress }) {
  const answer = await ask({
    do: "fill",
    origin,
    path,
    fields,
    without_address: withoutAddress === true,
  });
  if (!answer.ok) return { ok: false, error: answer.error, address: answer.address };

  const values = Object.fromEntries(
    fields.filter((name) => typeof answer[name] === "string").map((name) => [name, answer[name]]),
  );
  if (Object.keys(values).length === 0) return { ok: false, error: "empty_entry" };

  let result;
  try {
    // `documentId` is the very page the popup looked at. If the tab went
    // elsewhere since, that page is gone and this fails.
    [{ result }] = await chrome.scripting.executeScript({
      target: { tabId, documentIds: [documentId] },
      func: (values, origin) => globalThis.chjavePage?.fill(values, origin),
      args: [values, origin],
    });
  } catch {
    return { ok: false, error: "page_changed" };
  }
  if (result?.problem) return { ok: false, error: result.problem };
  if (!result?.filled?.length) return { ok: false, error: "no_field" };
  return { ok: true, filled: result.filled };
}
