//! `chjave restore`: an old version, one field, a deleted entry.

use super::Sandbox;

fn field(sandbox: &Sandbox, path: &str, name: &str) -> String {
    let shown = sandbox.run(&["show", path, "--field", name]);
    shown.out.trim_end().to_string()
}

#[test]
fn restore_goes_back_and_can_be_undone() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("mindlet/ovh");
    sandbox.run(&["edit", "mindlet/ovh", "--gen", "--user", "nour"]);
    let newer = field(&sandbox, "mindlet/ovh", "password");

    // A script says which version, and says yes.
    let vague = sandbox.run(&["restore", "mindlet/ovh"]);
    assert_eq!(vague.code, 2);
    assert!(vague.err.contains("--to v1"), "{}", vague.err);
    let unsure = sandbox.run_fr(&["restore", "mindlet/ovh", "--to", "v1"]);
    assert_eq!(unsure.code, 2);
    for part in [
        "Tu remets mindlet/ovh comme le",
        "nour  →  ops@example.com",
        "celui de la v2",
        "celui de la v1",
        "Le site ne change pas",
        "--yes",
    ] {
        assert!(unsure.err.contains(part), "{part}: {}", unsure.err);
    }
    // The preview shows no secret.
    assert!(!unsure.err.contains(&newer) && !unsure.err.contains("pw-mindlet"));
    assert_eq!(field(&sandbox, "mindlet/ovh", "password"), newer);

    // One field only.
    let one = sandbox.run(&[
        "restore",
        "mindlet/ovh",
        "--to",
        "1",
        "--field",
        "username",
        "--yes",
    ]);
    assert_eq!(one.code, 0, "{}", one.err);
    assert_eq!(
        field(&sandbox, "mindlet/ovh", "username"),
        "ops@example.com"
    );
    assert_eq!(field(&sandbox, "mindlet/ovh", "password"), newer);
    assert_eq!(sandbox.last_message(), "Restore mindlet/ovh: username");

    // The whole version, then back.
    let whole = sandbox.run(&["restore", "mindlet/ovh", "--to", "v1", "--yes", "--json"]);
    assert_eq!(whole.code, 0, "{}", whole.err);
    let report = whole.json();
    assert_eq!(report["from_version"], 1);
    assert_eq!(report["version"], 4);
    assert_eq!(report["restored"], serde_json::json!(["password"]));
    assert_eq!(field(&sandbox, "mindlet/ovh", "password"), "pw-mindlet/ovh");
    assert!(
        whole.err.contains("chjave restore mindlet/ovh --to v3"),
        "{}",
        whole.err
    );
    let undone = sandbox.run(&["restore", "mindlet/ovh", "--to", "v3", "--yes"]);
    assert_eq!(undone.code, 0, "{}", undone.err);
    assert_eq!(field(&sandbox, "mindlet/ovh", "password"), newer);

    // The same again changes nothing; a version that does not exist is said.
    let same = sandbox.run(&["restore", "mindlet/ovh", "--to", "v3", "--yes"]);
    assert_eq!(same.code, 0);
    assert!(same.err.contains("nothing to restore"), "{}", same.err);
    let unknown = sandbox.run(&["restore", "mindlet/ovh", "--to", "v12", "--yes"]);
    assert_eq!(unknown.code, 3);
    assert!(unknown.err.contains("from v1 to v5"), "{}", unknown.err);
}

#[test]
fn restore_brings_back_what_was_deleted() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("clients/aurore/ovh");
    sandbox.add_entry("clients/aurore/wifi");
    // A key file comes back to the letter.
    let key = "-----BEGIN PRIVATE KEY-----\nMIGTAgEAMBMG\nurl: not a field\n\n-----END PRIVATE KEY-----\n";
    std::fs::write(sandbox.path("key.p8"), key).unwrap();
    let file = sandbox.path("key.p8");
    let added = sandbox.run(&["add", "perso/key", "--from-file", file.to_str().unwrap()]);
    assert_eq!(added.code, 0, "{}", added.err);

    sandbox.run(&["rm", "perso/key", "--yes"]);
    let back = sandbox.run(&["restore", "perso/key"]);
    assert_eq!(back.code, 0, "{}", back.err);
    assert!(back.err.contains("perso/key is back"), "{}", back.err);
    let decrypted = sandbox
        .isolated("gpg")
        .args(["--batch", "--quiet", "--decrypt"])
        .arg(sandbox.path("store/perso/key.gpg"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&decrypted.stdout), key);

    // A folder comes back with all it had.
    sandbox.run(&["rm", "-r", "clients/aurore", "--yes"]);
    let part = sandbox.run(&["restore", "clients/aurore", "--to", "v1"]);
    assert_eq!(part.code, 2);
    assert!(part.err.contains("it comes back whole"), "{}", part.err);
    let folder = sandbox.run(&["restore", "clients/aurore", "--json"]);
    assert_eq!(folder.code, 0, "{}", folder.err);
    assert_eq!(
        folder.json()["entries"],
        serde_json::json!(["clients/aurore/ovh", "clients/aurore/wifi"])
    );
    assert!(folder.err.contains("clients/aurore is back · 2 entries"));
    let nothing = sandbox.run(&["restore", "clients"]);
    assert_eq!(nothing.code, 2, "{}", nothing.err);

    // Or one entry of it.
    sandbox.run(&["rm", "-r", "clients/aurore", "--yes"]);
    let back = sandbox.run_fr(&["restore", "clients/aurore/ovh", "--json"]);
    assert_eq!(back.code, 0, "{}", back.err);
    // The copy that came back with the folder is a version too.
    assert_eq!(back.json()["from_version"], 2);
    // For the people of the folder, as before.
    assert!(back.err.contains("Camille Rossi"), "{}", back.err);
    assert_eq!(
        sandbox.as_camille(&["show", "clients/aurore/ovh"]).out,
        "pw-clients/aurore/ovh\n"
    );

    // What moved is not deleted.
    sandbox.run(&["mv", "clients/aurore/ovh", "clients/ovh"]);
    let moved = sandbox.run(&["restore", "clients/aurore/ovh"]);
    assert_eq!(moved.code, 3);
    assert!(
        moved.err.contains("now called clients/ovh"),
        "{}",
        moved.err
    );
    let unknown = sandbox.run(&["restore", "clients/nothing-like-it"]);
    assert_eq!(unknown.code, 3);
}

#[test]
fn restore_says_when_a_version_was_not_for_you() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("perso/ovh");
    sandbox.run(&["mv", "perso/ovh", "clients/ovh", "--yes"]);
    // Camille reads the entry, not what it was before it was shared.
    let refused = sandbox.as_camille(&["restore", "clients/ovh", "--to", "v1", "--yes"]);
    assert_eq!(refused.code, 4);
    assert!(
        refused.err.contains("not encrypted for your key"),
        "{}",
        refused.err
    );
}
