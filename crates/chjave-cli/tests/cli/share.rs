//! `chjave share`: two fake people, and every way a key can be wrong.

use super::people::HOME;
use super::{Run, Sandbox, finish};
use std::fs;
use std::path::Path;

/// A fingerprint as it is read aloud: in groups, in small letters.
fn aloud(fingerprint: &str) -> String {
    let letters: Vec<char> = fingerprint.to_lowercase().chars().collect();
    letters
        .chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn share(sandbox: &Sandbox, file: &Path, more: &[&str]) -> Run {
    let mut arguments = vec!["share", "clients", "--with", file.to_str().unwrap()];
    arguments.extend(more);
    sandbox.run(&arguments)
}

#[test]
fn share_adds_someone_only_with_the_fingerprint_they_read() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("clients/aurore/wifi");
    sandbox.add_entry("perso/forum");
    let (camille, file) = sandbox.camille();
    let head = |sandbox: &Sandbox| sandbox.git(&sandbox.path("store"), &["rev-parse", "HEAD"]);
    let before = head(&sandbox);

    // `--yes` does not say that the fingerprint was checked.
    let refused = share(&sandbox, &file, &["--yes"]);
    assert_eq!(refused.code, 2);
    for part in [
        "Camille Rossi <camille@example.com>",
        &aloud(&camille).to_uppercase()[..24],
        "--fingerprint",
    ] {
        assert!(refused.err.contains(part), "{part}: {}", refused.err);
    }
    // Another one, and the end of the right one.
    let wrong = share(&sandbox, &file, &["--yes", "--fingerprint", &sandbox.key]);
    assert_eq!(wrong.code, 4);
    assert!(
        wrong.err.contains("not the key of Camille Rossi"),
        "{}",
        wrong.err
    );
    let short = share(&sandbox, &file, &["--yes", "--fingerprint", &camille[24..]]);
    assert_eq!(short.code, 2);
    // The right one still asks whether to share.
    let unsure = share(&sandbox, &file, &["--fingerprint", &camille]);
    assert_eq!(unsure.code, 2);
    assert!(
        unsure
            .err
            .contains("Ada Example  →  Ada Example, Camille Rossi"),
        "{}",
        unsure.err
    );
    assert_eq!(head(&sandbox), before);
    assert_ne!(sandbox.as_camille(&["show", "clients/ovh"]).code, 0);

    let shared = share(
        &sandbox,
        &file,
        &["--yes", "--fingerprint", &aloud(&camille), "--json"],
    );
    assert_eq!(shared.code, 0, "{}", shared.err);
    let report = shared.json();
    assert_eq!(report["folder"], "clients");
    assert_eq!(report["added"], "Camille Rossi");
    assert_eq!(report["encrypted_again"], 2);
    assert_eq!(report["is_new"], true);
    assert_eq!(sandbox.last_message(), "Share clients with Camille Rossi");
    for path in ["clients/ovh", "clients/aurore/wifi"] {
        let shown = sandbox.as_camille(&["show", path]);
        assert_eq!(shown.out, format!("pw-{path}\n"), "{}", shown.err);
    }
    assert_ne!(sandbox.as_camille(&["show", "perso/forum"]).code, 0);

    // Once more changes nothing, and asks nothing.
    let after = head(&sandbox);
    let again = share(&sandbox, &file, &[]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.err.contains("already reads clients"), "{}", again.err);
    assert_eq!(head(&sandbox), after);
}

#[test]
fn share_says_who_reads_what() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    let camille = sandbox.shared_folder("clients");
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("perso/forum");

    let all = sandbox.run_fr(&["share"]);
    assert_eq!(all.code, 0, "{}", all.err);
    let rows: Vec<&str> = all.out.lines().map(str::trim).collect();
    assert_eq!(rows[0], "tout le coffre   1 entrée   Ada Example");
    assert_eq!(
        rows[1],
        "clients          1 entrée   Ada Example, Camille Rossi"
    );

    let one = sandbox.run(&["share", "clients"]);
    assert_eq!(one.code, 0, "{}", one.err);
    assert!(one.out.contains("Ada Example <ada@example.com> · your key"));
    assert!(
        one.out
            .contains("Camille Rossi <camille@example.com> · checked on")
    );
    assert!(one.out.contains(&aloud(&camille).to_uppercase()[..24]));

    let json = sandbox.run(&["share", "clients", "--json"]).json();
    assert_eq!(json["folder"], "clients");
    assert_eq!(json["entries"], 1);
    assert_eq!(json["people"][1]["fingerprint"], camille.as_str());
    assert_eq!(json["people"][0]["mine"], true);
    let json = sandbox.run(&["share", "perso", "--json"]).json();
    assert_eq!(json["decided_by"], "/");

    // Camille has the folder, not Ada's key: they can learn it.
    let seen = sandbox.as_camille(&["share", "clients"]);
    assert!(seen.out.contains("key unknown here"), "{}", seen.out);
    assert!(seen.err.contains("cannot write"), "{}", seen.err);
    let ada = sandbox.path("ada.asc");
    let exported = sandbox.run(&["share", "--export-key", ada.to_str().unwrap()]);
    assert_eq!(exported.code, 0, "{}", exported.err);
    let learned = sandbox.as_camille(&[
        "share",
        "clients",
        "--with",
        ada.to_str().unwrap(),
        "--fingerprint",
        &sandbox.key,
        "--json",
    ]);
    assert_eq!(learned.code, 0, "{}", learned.err);
    assert_eq!(learned.json()["is_new"], false);
    let written = sandbox.as_camille(&["edit", "clients/ovh", "--user", "camille"]);
    assert_eq!(written.code, 0, "{}", written.err);
    assert_eq!(
        sandbox
            .run(&["show", "clients/ovh", "--field", "username"])
            .out,
        "camille\n"
    );

    for (arguments, code) in [
        (&["share", "nowhere"][..], 3),
        (&["share", "perso/forum"], 2),
        (&["share", "--revoke", "camille"], 2),
        (&["share", "clients", "--fingerprint", "ABCD"], 2),
    ] {
        assert_eq!(sandbox.run(arguments).code, code, "{arguments:?}");
    }
}

#[test]
fn share_takes_someone_off_and_lists_what_to_change() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("clients/aurore/wifi");
    sandbox.add_entry("perso/forum");

    let unsure = sandbox.run_fr(&["share", "clients", "--revoke", "camille"]);
    assert_eq!(unsure.code, 2);
    for part in [
        "Retirer Camille Rossi ne reprend pas",
        "change ces 2 mots de passe",
        "clients/aurore/wifi",
        "--yes",
    ] {
        assert!(unsure.err.contains(part), "{part}: {}", unsure.err);
    }
    assert_eq!(sandbox.as_camille(&["show", "clients/ovh"]).code, 0);

    let nobody = sandbox.run(&["share", "clients", "--revoke", "nour", "--yes"]);
    assert_eq!(nobody.code, 3);
    assert!(nobody.err.contains("Camille Rossi"), "{}", nobody.err);
    // Not yourself: nobody here could read the folder again.
    let myself = sandbox.run(&["share", "clients", "--revoke", "ada@example.com", "--yes"]);
    assert_eq!(myself.code, 4);

    // In a pipe, the passwords to change are the result.
    let removed = sandbox.run(&["share", "clients", "--revoke", "Camille Rossi", "--yes"]);
    assert_eq!(removed.code, 0, "{}", removed.err);
    assert_eq!(removed.out, "clients/aurore/wifi\nclients/ovh\n");
    assert!(
        removed
            .err
            .contains("Camille Rossi no longer reads clients"),
        "{}",
        removed.err
    );
    assert_ne!(sandbox.as_camille(&["show", "clients/ovh"]).code, 0);
    assert_eq!(
        sandbox.run(&["show", "clients/ovh"]).out,
        "pw-clients/ovh\n"
    );
    let body = sandbox.git(&sandbox.path("store"), &["log", "--format=%B", "-1"]);
    assert!(body.contains("Unshare clients from Camille Rossi"));
    assert!(body.contains("Change clients/ovh"));
}

#[test]
fn share_refuses_files_that_are_not_one_public_key() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("clients/ovh");
    let (camille, public) = sandbox.camille();
    let known = || {
        let listed = sandbox
            .isolated("gpg")
            .args(["--batch", "--with-colons", "--list-keys"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&listed.stdout)
            .matches("\npub:")
            .count()
    };
    let before = known();

    // The private half, with or without its text armour.
    for armor in [&["--armor"][..], &[]] {
        let exported = sandbox
            .isolated("gpg")
            .env("GNUPGHOME", sandbox.path(HOME))
            .args(["--batch", "--pinentry-mode", "loopback", "--passphrase", ""])
            .args(armor)
            .args(["--export-secret-keys", &camille])
            .output()
            .unwrap();
        let file = sandbox.path("private");
        fs::write(&file, &exported.stdout).unwrap();
        let refused = share(&sandbox, &file, &["--yes", "--fingerprint", &camille]);
        assert_eq!(refused.code, 4);
        assert!(refused.err.contains("private key"), "{}", refused.err);
    }

    // Two keys in a file: which one was read?
    let ada = sandbox.path("ada.asc");
    sandbox.run(&["share", "--export-key", ada.to_str().unwrap()]);
    let both = sandbox.path("both.asc");
    let joined = [fs::read(&public).unwrap(), fs::read(&ada).unwrap()].concat();
    fs::write(&both, joined).unwrap();
    let refused = share(&sandbox, &both, &["--yes", "--fingerprint", &camille]);
    assert_eq!(refused.code, 4);
    assert!(refused.err.contains("2 keys"), "{}", refused.err);

    let text = sandbox.path("notes.txt");
    fs::write(&text, "hello").unwrap();
    assert_eq!(share(&sandbox, &text, &[]).code, 4);
    assert_eq!(share(&sandbox, &sandbox.path("absent"), &[]).code, 2);

    // Nothing reached GnuPG, nor the store.
    assert_eq!(known(), before);
    assert!(!sandbox.path("store/clients/.gpg-id").exists());
}

#[test]
fn share_exports_your_public_key_even_without_a_store() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let file = sandbox.path("me.asc");
    let path = file.to_str().unwrap();
    let exported = sandbox.run_fr(&["share", "--export-key", path]);
    assert_eq!(exported.code, 0, "{}", exported.err);
    assert!(
        exported
            .err
            .contains(&aloud(&sandbox.key).to_uppercase()[..24]),
        "{}",
        exported.err
    );
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----"));

    // Never over a file that is there.
    let again = sandbox.run(&["share", "--export-key", path]);
    assert_eq!(again.code, 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), text);

    // Two keys: it asks which one, then takes the one named.
    sandbox.make_key(&sandbox.path("gnupg"), "Ada Work <work@example.com>");
    let other = sandbox.path("work.asc");
    let other = other.to_str().unwrap();
    let unsure = sandbox.run(&["share", "--export-key", other]);
    assert_eq!(unsure.code, 2);
    assert!(unsure.err.contains("--key"), "{}", unsure.err);
    let named = finish(
        sandbox
            .chjave()
            .args(["share", "--export-key", other, "--json"])
            .args(["--key", "work@example.com"]),
        None,
    );
    assert_eq!(named.code, 0, "{}", named.err);
    assert_eq!(named.json()["name"], "Ada Work");
}
