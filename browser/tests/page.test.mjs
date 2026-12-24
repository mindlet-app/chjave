// What a field is for, from the words around it. The rest of page.js needs a
// real page: see live.test.mjs.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const code = readFileSync(new URL("../extension/page.js", import.meta.url), "utf8");
const world = vm.createContext({
  Element: class {},
  HTMLInputElement: class {
    get value() {}
    set value(value) {}
    get form() {}
  },
});
vm.runInContext(code, world);
const { purpose } = world.chjavePage;

const check = (cases) => {
  for (const [field, expected] of cases) {
    assert.equal(purpose(field), expected, JSON.stringify(field));
  }
};

test("what the site says plainly is believed", () => {
  check([
    [{ type: "text", autocomplete: "username" }, "username"],
    [{ type: "email", autocomplete: "username webauthn" }, "username"],
    [{ type: "text", autocomplete: "section-a username", words: "search" }, "username"],
    [{ type: "password", autocomplete: "current-password", words: "new" }, "password"],
    [{ type: "password", autocomplete: "new-password" }, "new-password"],
    [{ type: "text", autocomplete: "one-time-code" }, "otp"],
    [{ type: "password", autocomplete: "one-time-code" }, "otp"],
    [{ type: "text", autocomplete: "one-time-code", maxLength: 1 }, "digit"],
    [{ type: "text", autocomplete: "cc-number", words: "account" }, null],
    [{ type: "text", autocomplete: "given-name", words: "user name" }, null],
    [{ type: "password", autocomplete: "cc-csc" }, null],
  ]);
});

test("otherwise the names of the field tell", () => {
  check([
    [{ type: "text", words: "loginField" }, "username"],
    [{ type: "text", words: "user[login]" }, "username"],
    [{ type: "text", words: "Identifiant" }, "username"],
    [{ type: "email", words: "" }, "username"],
    [{ type: "text", words: "Adresse e-mail" }, "username"],
    [{ type: "password", words: "passwd" }, "password"],
    [{ type: "password", words: "newPassword" }, "new-password"],
    [{ type: "password", words: "Répéter le mot de passe" }, "new-password"],
    [{ type: "password", words: "Confirmer" }, "new-password"],
    [{ type: "tel", words: "totpPin" }, "otp"],
    [{ type: "text", words: "app_otp" }, "otp"],
    [{ type: "text", words: "Verification code" }, "otp"],
    [{ type: "text", words: "Code de vérification" }, "otp"],
    [{ type: "password", words: "one-time password" }, "otp"],
    [{ type: "text", mode: "numeric", words: "code" }, "otp"],
    [{ type: "number", words: "token" }, "otp"],
    [{ type: "tel", maxLength: 1, words: "digit-1" }, "digit"],
  ]);
});

test("what only looks like a sign-in is left alone", () => {
  check([
    [{ type: "search", words: "username" }, null],
    [{ type: "text", words: "q search" }, null],
    [{ type: "text", words: "newsletter email" }, null],
    [{ type: "text", words: "first name" }, null],
    [{ type: "text", words: "Promo code", maxLength: 8 }, "text"],
    [{ type: "text", words: "zip code", mode: "numeric" }, "text"],
    [{ type: "text", words: "card security code" }, "text"],
    [{ type: "number", words: "quantity" }, null],
    [{ type: "checkbox", words: "login" }, null],
    [{ type: "hidden", words: "password" }, null],
    [{ type: "file", words: "password" }, null],
  ]);
});
