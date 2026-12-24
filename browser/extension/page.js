// What runs in the page: find the fields of a sign-in form, and write in them.
//
// It is added to the page only after a gesture, only in the main frame, and
// in the extension's own world: the page shares the fields, not this code. It
// never receives the name of an entry. Its two functions are called by the
// popup (`scan`) and by the worker (`fill`).
//
// The page may lie about its fields. The worst it wins is a value typed in
// the wrong field of the site the value is for.

(() => {
  "use strict";

  // ------------------------------------------------------------ what a field is for

  const TEXT_TYPES = new Set(["text", "email", "tel", "number", "password", ""]);

  // Said by `autocomplete`, for something that is not a sign-in.
  const OTHER_PURPOSE =
    /^(cc-|bday|street-|address-|postal-|country|given-|additional-|family-|honorific-|organization|name$|nickname$|sex$|url$|photo$|language$|transaction-)/;

  const NOT_A_CODE =
    /\b(promo|coupon|voucher|gift|discount|referral|invite|invitation|postal|zip|country|area|dial|card|cvv|cvc|cvn|iban|swift|sort|qr|bar|cadeau|remise|parrainage|pays|carte|captcha)\b/;
  const CODE =
    /\b(otp|totp|2 ?fa|a2f|mfa|tfa|two (factor|step)|second factor|one time|single use|(verification|authentication|authenticator|security|login|sign in|confirmation|access) code|code (de|d) (verification|securite|validation|connexion|confirmation|authentification)|usage unique|double authentification|passcode)\b/;
  const NEW_PASSWORD =
    /\b(new|confirm|confirmation|repeat|retype|re enter|reenter|again|verify|nouveau|nouvelle|confirmer|confirme|repete|repeter|ressaisir)\b/;
  const USERNAME =
    /\b(user|username|userid|uid|login|log in|sign in|signin|email|e mail|mail|courriel|identifiant|identifier|account|compte|utilisateur|pseudo|pseudonyme|member|membre|customer|client)\b/;
  const NOT_A_USERNAME =
    /\b(search|query|recherche|rechercher|newsletter|subscribe|abonner|first|last|full|prenom|company|societe|phone|city|ville|message|subject|sujet|comment|commentaire|url|domain|domaine)\b/;

  /** "loginEmail_1", "Prénom" → "login email 1", "prenom". */
  function plain(text) {
    return (text ?? "")
      .slice(0, 300)
      .replace(/([a-z])([A-Z])/g, "$1 $2")
      .normalize("NFD")
      .replace(/\p{M}/gu, "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, " ")
      .trim();
  }

  /**
   * What a field is for, from what the page says of it:
   * "password", "new-password", "username", "otp", "digit", "text", or null.
   */
  function purpose({ type = "", autocomplete = "", mode = "", maxLength = -1, words = "" }) {
    if (!TEXT_TYPES.has(type)) return null;
    const hints = autocomplete.toLowerCase().split(/\s+/);
    const says = plain(words);
    // What the site says plainly wins over what the names suggest.
    if (hints.includes("one-time-code")) return maxLength === 1 ? "digit" : "otp";
    if (hints.includes("new-password")) return "new-password";
    if (hints.includes("current-password")) return "password";
    if (hints.includes("username") || hints.includes("webauthn")) {
      return type === "password" ? "password" : "username";
    }
    if (hints.some((hint) => OTHER_PURPOSE.test(hint))) return null;

    const isCode = CODE.test(says) && !NOT_A_CODE.test(says);
    if (type === "password") {
      if (isCode) return "otp";
      return NEW_PASSWORD.test(says) ? "new-password" : "password";
    }
    if (maxLength === 1) return "digit";
    if (isCode) return "otp";
    // "code" alone says little; with a keyboard of digits it says enough.
    const digits = mode === "numeric" || type === "number" || (maxLength >= 4 && maxLength <= 8);
    if (digits && /\b(code|token|pin)\b/.test(says) && !NOT_A_CODE.test(says)) return "otp";
    if (type === "number") return null;
    if (type === "email" || hints.includes("email")) return "username";
    if (NOT_A_USERNAME.test(says)) return null;
    return USERNAME.test(says) ? "username" : "text";
  }

  // ------------------------------------------------------------ the fields of the page

  // `form.getAttribute` can be a field named "getAttribute": the page chooses
  // the names. These always are the real ones.
  const attribute = (element, name) => Element.prototype.getAttribute.call(element, name);
  const formOf = (field) =>
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "form").get.call(field);

  function shadowOf(element) {
    if (element.shadowRoot) return element.shadowRoot;
    // A closed one is only visible to extensions. Only custom elements are
    // asked, to stay quick on a large page.
    if (!element.localName.includes("-")) return null;
    return globalThis.chrome?.dom?.openOrClosedShadowRoot?.(element) ?? null;
  }

  /** Every input, in the order of the page, through the shadow roots. */
  function inputsIn(root, found = []) {
    for (const element of root.querySelectorAll("*")) {
      if (element instanceof HTMLInputElement) found.push(element);
      const shadow = shadowOf(element);
      if (shadow) inputsIn(shadow, found);
    }
    return found;
  }

  /** Whether a person can see it: a trap for robots is out of sight. */
  function isSeen(field, { evenClear = false } = {}) {
    const shown = field.checkVisibility({
      checkOpacity: !evenClear,
      checkVisibilityCSS: true,
    });
    if (!shown) return false;
    const box = field.getBoundingClientRect();
    return (
      box.width >= 8 &&
      box.height >= 8 &&
      box.right + scrollX > 0 &&
      box.bottom + scrollY > 0
    );
  }

  function wordsOf(field) {
    const labels = [...(field.labels ?? [])].map((label) => label.textContent);
    return [
      field.name,
      field.id,
      field.placeholder,
      attribute(field, "aria-label"),
      ...labels,
    ].join(" ");
  }

  function fields() {
    const list = [];
    for (const element of inputsIn(document)) {
      if (element.disabled || element.readOnly) continue;
      const kind = purpose({
        type: element.type,
        autocomplete: element.autocomplete || attribute(element, "autocomplete") || "",
        mode: element.inputMode,
        maxLength: element.maxLength,
        words: wordsOf(element),
      });
      if (!kind) continue;
      // The single field behind drawn boxes is often fully transparent.
      const evenClear = kind === "otp" || kind === "digit";
      if (isSeen(element, { evenClear })) list.push({ element, kind, form: formOf(element) });
    }
    return list;
  }

  function focused() {
    let element = document.activeElement;
    while (element && shadowOf(element)?.activeElement) element = shadowOf(element).activeElement;
    return element;
  }

  /** The fields to fill: one password, the name that goes with it, one code. */
  function choose() {
    const all = fields();
    const here = focused();
    const of = (kind) => all.filter((field) => field.kind === kind);
    const preferred = (list) => list.find((field) => field.element === here) ?? list[0];

    const passwords = of("password");
    const current = passwords.filter((field) =>
      (attribute(field.element, "autocomplete") ?? "").includes("current-password"),
    );
    const password =
      passwords.find((field) => field.element === here) ?? current[0] ?? passwords[0];

    let username;
    if (password) {
      // The nearest one above the password. A nameless text field counts
      // only inside the same form.
      const above = all.slice(0, all.indexOf(password)).reverse();
      const together = above.filter((field) => field.form === password.form);
      username =
        together.find((field) => field.kind === "username") ??
        (password.form && together.find((field) => field.kind === "text")) ??
        undefined;
    } else if (of("new-password").length === 0) {
      // The first step of two: the name alone. A field the person is in
      // counts, even when its name says nothing.
      username =
        all.find((field) => field.element === here && field.kind === "text") ??
        preferred(of("username"));
    }

    // One box for each digit, or one field for all.
    const digits = of("digit");
    const boxes = digits.filter((field) => field.form === digits[0].form);
    const otp = preferred(of("otp"));
    const code = otp ? [otp] : boxes.length >= 4 && boxes.length <= 8 ? boxes : [];

    return { username, password, code, isNew: of("new-password").length > 0 };
  }

  /** What there is to fill. No text of the page is given back. */
  function scan() {
    const { username, password, code, isNew } = choose();
    return {
      origin: self.origin,
      username: Boolean(username),
      password: Boolean(password),
      otp: code.length > 0,
      newPassword: isNew,
      frames: document.querySelector("iframe") !== null,
    };
  }

  // ------------------------------------------------------------ writing

  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;

  /**
   * Writes as a person would, for the page: React and others only listen to
   * these events, and React compares with the value it wrote itself. This
   * code has its own `value` setter, the one of the browser, so React sees a
   * change.
   */
  function write(element, value) {
    element.focus({ preventScroll: true });
    setValue.call(element, value);
    const about = { bubbles: true, composed: true };
    element.dispatchEvent(
      new InputEvent("input", { ...about, inputType: "insertReplacementText", data: value }),
    );
    element.dispatchEvent(new Event("change", about));
    return element.value !== "";
  }

  /** A form that would send the password where others can read it. */
  function leaksInClear(field) {
    if (location.protocol !== "https:" || !field?.form) return false;
    const action = attribute(field.form, "action");
    if (!action) return false;
    try {
      return new URL(action, document.baseURI).protocol === "http:";
    } catch {
      return true;
    }
  }

  /**
   * Writes `values` in the page of `origin`. Gives back the names of what was
   * written, or why nothing was.
   */
  function fill(values, origin) {
    if (self.origin !== origin) return { problem: "page_changed" };
    if (leaksInClear(choose().password)) return { problem: "clear_form" };

    const filled = [];
    // The fields are found again each time: a page may draw its form anew
    // after each change.
    for (const name of ["username", "password"]) {
      const field = values[name] === undefined ? undefined : choose()[name];
      if (field && write(field.element, values[name])) filled.push(name);
    }
    if (values.otp !== undefined) {
      const { code } = choose();
      if (code.length === 1) {
        if (write(code[0].element, values.otp)) filled.push("otp");
      } else if (code.length === values.otp.length) {
        const written = code.map(({ element }, index) => write(element, values.otp[index]));
        if (written.every(Boolean)) filled.push("otp");
      }
    }
    return { filled };
  }

  globalThis.chjavePage = { purpose, scan, fill };
})();
