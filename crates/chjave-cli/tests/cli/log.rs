//! `chjave log`: an entry, a folder, the whole store.

use super::Sandbox;

#[test]
fn log_numbers_the_versions_of_an_entry() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("perso/café");
    sandbox.run(&["edit", "perso/café", "--user", "nour", "--url", "x.com"]);
    sandbox.run(&["edit", "perso/café", "--gen"]);

    let log = sandbox.run_fr(&["log", "perso/café"]);
    assert_eq!(log.code, 0, "{}", log.err);
    let lines: Vec<&str> = log.out.lines().collect();
    assert_eq!(lines[0], "perso/café · 3 versions");
    assert!(lines[2].contains("v3") && lines[2].contains("modifié : mot de passe"));
    assert!(lines[2].ends_with("actuelle "), "{}", lines[2]);
    assert!(lines[3].contains("modifié : identifiant, site web"));
    assert!(lines[4].contains("v1") && lines[4].contains("ajouté"));
    assert!(log.err.contains("chjave restore perso/café --to v2"));
    // Neither a value nor an escape sequence, away from a terminal.
    assert!(!log.out.contains("nour") && !super::has_escape(&log.out));

    let json = sandbox.run(&["log", "perso/café", "--json"]).json();
    assert_eq!(json["path"], "perso/café");
    assert_eq!(json["deleted"], serde_json::Value::Null);
    let versions = json["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[0]["version"], 3);
    assert_eq!(versions[0]["current"], true);
    assert_eq!(versions[0]["action"], "edited");
    assert_eq!(
        versions[1]["fields"],
        serde_json::json!(["username", "url"])
    );
    assert_eq!(versions[2]["action"], "added");
    assert_eq!(versions[2]["author"], "Ada Example");

    let last = sandbox.run(&["log", "perso/café", "-n", "1"]);
    assert!(last.out.contains("v3") && !last.out.contains("v2 "));
    assert!(last.out.contains("chjave log perso/café -n 3"));
}

#[test]
fn log_follows_an_entry_that_changed_readers() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("perso/ovh");
    sandbox.run(&["edit", "perso/ovh", "--gen"]);
    // Encrypted again for Camille: Git alone loses its past here.
    let moved = sandbox.run(&["mv", "perso/ovh", "clients/", "--yes"]);
    assert_eq!(moved.code, 0, "{}", moved.err);

    let json = sandbox.run(&["log", "clients/ovh", "--json"]).json();
    let versions = json["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 3, "{json}");
    assert_eq!(versions[0]["action"], "renamed");
    assert_eq!(versions[0]["from"], "perso/ovh");
    assert_eq!(versions[2]["path"], "perso/ovh");

    // The old name says where it went.
    let old = sandbox.run(&["log", "perso/ovh"]);
    assert_eq!(old.code, 3);
    assert!(old.err.contains("chjave log clients/ovh"), "{}", old.err);
}

#[test]
fn log_shows_the_changes_of_a_folder_or_the_store() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("clients/wifi");
    sandbox.add_entry("perso/mon compte");
    sandbox.run(&["rm", "clients/wifi", "--yes"]);

    let all = sandbox.run(&["log"]);
    assert_eq!(all.code, 0, "{}", all.err);
    let lines: Vec<&str> = all.out.lines().collect();
    assert!(lines[0].contains("clients/wifi") && lines[0].contains("removed"));
    assert!(lines[1].contains("perso/mon compte") && lines[1].contains("added"));
    assert!(
        lines[4].contains("Create the password store"),
        "{}",
        all.out
    );

    let folder = sandbox.run(&["log", "clients", "--json"]).json();
    assert_eq!(folder["path"], "clients");
    let paths: Vec<&str> = folder["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["clients/wifi", "clients/wifi", "clients/ovh"]);

    let two = sandbox.run(&["log", "-n", "2"]);
    assert!(two.out.contains("chjave log -n 4"), "{}", two.out);

    // An entry that was deleted still has its past.
    let gone = sandbox.run(&["log", "clients/wifi"]);
    assert_eq!(gone.code, 0, "{}", gone.err);
    assert!(gone.out.contains("deleted"), "{}", gone.out);
    assert!(gone.err.contains("chjave restore clients/wifi"));

    let unknown = sandbox.run(&["log", "clients/ohv"]);
    assert_eq!(unknown.code, 3);
    assert!(unknown.err.contains("chjave log clients/ovh"));
}

#[test]
fn log_needs_git() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("perso/forum");
    std::fs::remove_dir_all(sandbox.path("store/.git")).unwrap();
    for command in [&["log"][..], &["restore", "perso/forum", "--to", "v1"]] {
        let failed = sandbox.run_fr(command);
        assert_eq!(failed.code, 1);
        assert!(failed.err.contains("pas d'historique"), "{}", failed.err);
    }
    // Deleting then says there is no way back.
    let warned = sandbox.run(&["rm", "perso/forum"]);
    assert_eq!(warned.code, 2);
    assert!(warned.err.contains("nothing will bring it back"));
}
