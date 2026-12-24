//! `chjave rm`: an entry, a folder, and what a script must say.

use super::Sandbox;

#[test]
fn rm_deletes_an_entry_only_when_told_yes() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("perso/forum");

    let refused = sandbox.run(&["rm", "clients/ovh"]);
    assert_eq!(refused.code, 2);
    for part in [
        "You are about to delete clients/ovh, for you and for Camille Rossi.",
        "chjave restore clients/ovh",
        "by Ada Example",
        "--yes",
    ] {
        assert!(refused.err.contains(part), "{part}: {}", refused.err);
    }
    assert_eq!(sandbox.paths(), ["clients/ovh", "perso/forum"]);

    let deleted = sandbox.run_fr(&["rm", "clients/ovh", "--yes"]);
    assert_eq!(deleted.code, 0, "{}", deleted.err);
    assert_eq!(deleted.out, "");
    assert!(
        deleted.err.contains("clients/ovh supprimé"),
        "{}",
        deleted.err
    );
    assert_eq!(sandbox.last_message(), "Remove clients/ovh");
    assert_eq!(sandbox.paths(), ["perso/forum"]);

    let gone = sandbox.run(&["rm", "clients/ovh", "--yes"]);
    assert_eq!(gone.code, 3);
}

#[test]
fn rm_never_deletes_a_folder_by_surprise() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    for path in [
        "clients/aurore/ovh",
        "clients/aurore/wifi",
        "clients/indigo/stripe",
        "perso/forum",
    ] {
        sandbox.add_entry(path);
    }

    // Even with `--yes`: a folder needs `-r`, and says what it holds.
    let refused = sandbox.run(&["rm", "clients", "--yes"]);
    assert_eq!(refused.code, 2);
    for part in ["3 entries", "clients/aurore/ovh", "chjave rm -r clients"] {
        assert!(refused.err.contains(part), "{part}: {}", refused.err);
    }
    // With `-r`, a script still has to say yes; everything is listed.
    let refused = sandbox.run(&["rm", "-r", "clients"]);
    assert_eq!(refused.code, 2);
    assert!(refused.err.contains("clients/indigo/stripe"));
    assert_eq!(sandbox.paths().len(), 4);

    let deleted = sandbox.run(&["rm", "-r", "clients", "--yes", "--json"]);
    assert_eq!(deleted.code, 0, "{}", deleted.err);
    assert_eq!(
        deleted.json()["deleted"],
        serde_json::json!([
            "clients/aurore/ovh",
            "clients/aurore/wifi",
            "clients/indigo/stripe"
        ])
    );
    assert_eq!(sandbox.last_message(), "Remove clients");
    assert_eq!(sandbox.paths(), ["perso/forum"]);
    assert!(!sandbox.path("store/clients").exists());

    for path in ["/", "..", ".git"] {
        let refused = sandbox.run(&["rm", "-r", path, "--yes"]);
        assert_ne!(refused.code, 0, "{path}");
    }
    assert_eq!(sandbox.paths(), ["perso/forum"]);
}
