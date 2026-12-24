//! `chjave mv`: entries, folders, and who can read them afterwards.

use super::Sandbox;

#[test]
fn mv_renames_and_moves_an_entry_without_a_question() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("mindlet/gh");
    sandbox.add_entry("perso/notion");
    sandbox.run(&["show", "mindlet/gh"]);

    let renamed = sandbox.run(&["mv", "mindlet/gh", "mindlet/github"]);
    assert_eq!(renamed.code, 0, "{}", renamed.err);
    assert_eq!(renamed.out, "");
    assert!(
        renamed.err.contains("mindlet/gh renamed to mindlet/github"),
        "{}",
        renamed.err
    );
    assert_eq!(
        sandbox.last_message(),
        "Rename mindlet/gh to mindlet/github"
    );
    // The usage notes follow the entry.
    let usage = std::fs::read_to_string(sandbox.path("data/usage.json")).unwrap();
    assert!(usage.contains("mindlet/github") && !usage.contains("mindlet/gh\""));

    // A folder that exists receives the entry, as with `pass mv`.
    let moved = sandbox.run_fr(&["mv", "perso/notion", "mindlet"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert!(
        moved
            .err
            .contains("perso/notion déplacé vers mindlet/notion"),
        "{}",
        moved.err
    );
    assert_eq!(sandbox.paths(), ["mindlet/github", "mindlet/notion"]);

    // Out of every folder, then into one that does not exist yet.
    for (to, path) in [("/", "notion"), ("tools/", "tools/notion")] {
        let from = sandbox.paths().last().unwrap().clone();
        let moved = sandbox.run(&["mv", &from, to, "--json"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        let report = moved.json();
        assert_eq!(report["to"], path);
        assert_eq!(report["entries"][0]["from"], from.as_str());
        assert_eq!(report["readers_added"], serde_json::json!([]));
    }
    let shown = sandbox.run(&["show", "tools/notion"]);
    assert_eq!(shown.out, "pw-perso/notion\n");
}

#[test]
fn mv_says_what_it_cannot_do() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("mindlet/github");
    sandbox.add_entry("perso/github");

    let taken = sandbox.run(&["mv", "perso/github", "mindlet/"]);
    assert_eq!(taken.code, 1);
    assert!(taken.err.contains("mindlet/github"), "{}", taken.err);
    let unknown = sandbox.run(&["mv", "mindlet/githb", "mindlet/x"]);
    assert_eq!(unknown.code, 3);
    assert!(
        unknown.err.contains("chjave mv mindlet/github"),
        "{}",
        unknown.err
    );
    let inside = sandbox.run(&["mv", "mindlet", "mindlet/old"]);
    assert_eq!(inside.code, 2);
    assert!(inside.err.contains("inside itself"), "{}", inside.err);
    assert_eq!(sandbox.run(&["mv", "mindlet/github", "../out"]).code, 2);
    let same = sandbox.run(&["mv", "mindlet/github", "mindlet/github"]);
    assert_eq!(same.code, 0);
    assert_eq!(sandbox.paths(), ["mindlet/github", "perso/github"]);
}

#[test]
fn mv_asks_when_other_people_will_read_the_entry() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("perso/ovh");
    assert_ne!(sandbox.as_camille(&["show", "perso/ovh"]).code, 0);

    // Nobody to answer: it says who would read it, and does nothing.
    let refused = sandbox.run(&["mv", "perso/ovh", "clients/"]);
    assert_eq!(refused.code, 2);
    assert!(
        refused
            .err
            .contains("Camille Rossi will be able to read this entry."),
        "{}",
        refused.err
    );
    assert!(refused.err.contains("--yes"), "{}", refused.err);
    assert_eq!(sandbox.paths(), ["perso/ovh"]);

    let moved = sandbox.run(&["mv", "perso/ovh", "clients/", "--yes", "--json"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert!(
        moved.err.contains("encrypted for 2 people"),
        "{}",
        moved.err
    );
    assert_eq!(
        moved.json()["readers_added"],
        serde_json::json!(["Camille Rossi"])
    );
    assert_eq!(
        sandbox.as_camille(&["show", "clients/ovh"]).out,
        "pw-perso/ovh\n"
    );

    // Back to a folder of one's own: Camille cannot open it any more.
    let back = sandbox.run_fr(&["mv", "clients/ovh", "perso/ovh", "--yes"]);
    assert_eq!(back.code, 0, "{}", back.err);
    assert!(
        back.err
            .contains("Camille Rossi ne pourra plus lire cette entrée."),
        "{}",
        back.err
    );
    assert_ne!(sandbox.as_camille(&["show", "perso/ovh"]).code, 0);
}

#[test]
fn mv_moves_a_whole_folder() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("clients/aurore/ovh");
    sandbox.add_entry("clients/aurore/wifi");
    sandbox.add_entry("perso/forum");

    // Its own list of readers goes with it: nobody gains or loses.
    let moved = sandbox.run(&["mv", "clients", "archive/clients"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert!(moved.err.contains("2 entries"), "{}", moved.err);
    assert_eq!(
        sandbox.paths(),
        [
            "archive/clients/aurore/ovh",
            "archive/clients/aurore/wifi",
            "perso/forum"
        ]
    );
    assert_eq!(
        sandbox
            .as_camille(&["show", "archive/clients/aurore/ovh"])
            .code,
        0
    );

    // Out of the shared folder, its entries change hands.
    let refused = sandbox.run(&["mv", "archive/clients/aurore", "perso"]);
    assert_eq!(refused.code, 2);
    assert!(
        refused
            .err
            .contains("Camille Rossi will no longer be able to read these 2 entries."),
        "{}",
        refused.err
    );
    let moved = sandbox.run(&["mv", "archive/clients/aurore", "perso", "--yes", "--json"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    let report = moved.json();
    assert_eq!(report["to"], "perso/aurore");
    assert_eq!(report["entries"].as_array().unwrap().len(), 2);
    assert_eq!(
        report["readers_removed"],
        serde_json::json!(["Camille Rossi"])
    );
    assert_ne!(sandbox.as_camille(&["show", "perso/aurore/ovh"]).code, 0);
}
