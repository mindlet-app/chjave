//! What the other commands do of a store with several repositories: the one
//! of the store, and one per shared folder. `chjave space` itself is tested
//! in `space.rs`.

use super::{Run, Sandbox, finish};
use serde_json::{Value, json};
use std::fs;

/// A store with a remote, and a folder `clients` with another one.
fn with_a_space() -> Option<Sandbox> {
    let sandbox = Sandbox::with_store()?;
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("clients/mon wifi");
    sandbox.add_entry("perso/forum");
    sandbox.own_repository("clients");
    sandbox.add_remote();
    Some(sandbox)
}

/// Runs a command at a second of its own, so that the order of the changes
/// is known: Git keeps no finer time.
fn at(sandbox: &Sandbox, second: usize, arguments: &[&str]) -> Run {
    let date = format!("2040-01-01T00:00:{second:02}Z");
    let mut command = sandbox.chjave();
    command
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .args(arguments);
    finish(&mut command, None)
}

fn paths(list: &Value) -> Vec<&str> {
    let changes = list.as_array().unwrap();
    changes
        .iter()
        .map(|change| change["path"].as_str().unwrap_or("-"))
        .collect()
}

#[test]
fn log_puts_the_repositories_together() {
    let Some(sandbox) = with_a_space() else {
        return;
    };
    for (second, entry) in ["clients/ovh", "perso/forum", "clients/mon wifi"]
        .into_iter()
        .enumerate()
    {
        let edited = at(&sandbox, second, &["edit", entry, "--gen"]);
        assert_eq!(edited.code, 0, "{}", edited.err);
    }

    let all = sandbox.run(&["log", "--json"]).json();
    let changes = &all["changes"];
    assert_eq!(
        paths(changes)[..3],
        ["clients/mon wifi", "perso/forum", "clients/ovh"]
    );
    assert_eq!(changes[0]["space"], "clients");
    assert_eq!(changes[1]["space"], "/");
    // The message stays as Git has it.
    assert_eq!(changes[2]["message"], "Edit ovh: password");

    let folder = sandbox.run(&["log", "clients", "--json"]).json();
    assert_eq!(
        paths(&folder["changes"])[..2],
        ["clients/mon wifi", "clients/ovh"]
    );
    // The day it became a space is told once.
    let told = sandbox.run_fr(&["log"]).out;
    let opened: Vec<&str> = told
        .lines()
        .filter(|line| line.contains("devenu un espace"))
        .collect();
    assert_eq!(opened.len(), 1, "{told}");
    assert!(opened[0].contains("clients"), "{told}");

    let entry = sandbox.run(&["log", "clients/ovh"]);
    assert_eq!(entry.code, 0, "{}", entry.err);
    assert!(entry.out.contains("edited: password"), "{}", entry.out);

    // An old version is found, wherever its history is.
    let restored = sandbox.run(&["restore", "clients/ovh", "--to", "v1", "--yes"]);
    assert_eq!(restored.code, 0, "{}", restored.err);
    let shown = sandbox.run(&["show", "clients/ovh"]);
    assert_eq!(shown.out, "pw-clients/ovh\n");
}

#[test]
fn status_and_sync_go_through_every_space() {
    let Some(sandbox) = with_a_space() else {
        return;
    };
    let status = sandbox.run(&["status", "--json"]).json();
    assert_eq!(status["store"]["entries"], 3);
    let spaces = status["spaces"].as_array().unwrap();
    assert_eq!(spaces.len(), 2);
    assert_eq!(spaces[0]["folder"], "/");
    assert_eq!(spaces[0]["entries"], 1);
    assert_eq!(spaces[0]["remote"], status["remote"]);
    assert_eq!(spaces[1]["folder"], "clients");
    assert_eq!(spaces[1]["entries"], 2);

    // Written with Git alone, so that nothing is sent yet.
    let clients = sandbox.path("store/clients");
    sandbox.git(&clients, &["rm", "-q", "ovh.gpg"]);
    sandbox.git(&clients, &["commit", "-q", "-m", "Remove ovh"]);
    let told = sandbox.run_fr(&["status"]);
    let line = |start: &str| {
        let is_it = |line: &&str| line.trim_start().starts_with(start);
        told.out.lines().find(is_it).unwrap().to_string()
    };
    assert!(line("personnel").contains("à jour"), "{}", told.out);
    assert!(line("clients ").contains("1 à envoyer"), "{}", told.out);
    assert!(line("clients/ovh").contains("supprimé"), "{}", told.out);

    let sent = sandbox.run(&["sync", "--json"]).json();
    assert_eq!(sent["sent"][0]["message"], "Remove ovh");
    assert_eq!(sent["sent"][0]["space"], "clients");

    // One that does not answer does not stop the other, and is named.
    let away = "http://127.0.0.1:1/clients.git";
    sandbox.git(&clients, &["remote", "set-url", "origin", away]);
    let store = sandbox.path("store");
    sandbox.git(&store, &["commit", "-q", "--allow-empty", "-m", "Hello"]);
    let failed = sandbox.run(&["sync"]);
    assert_eq!(failed.code, 5);
    assert!(failed.err.contains("127.0.0.1"), "{}", failed.err);
    assert!(
        failed.err.contains("Not synced: clients. The rest is."),
        "{}",
        failed.err
    );
    let status = sandbox.run(&["status", "--json"]).json();
    assert_eq!(status["ahead"], 0);

    // A change somewhere else still says who does not answer.
    let added = sandbox.run(&["add", "clients/new", "--gen"]);
    assert_eq!(added.code, 0, "{}", added.err);
    assert!(
        added.err.contains("127.0.0.1 is not answering"),
        "{}",
        added.err
    );
}

#[test]
fn doctor_looks_at_every_space() {
    let Some(sandbox) = with_a_space() else {
        return;
    };
    let space = |sandbox: &Sandbox| {
        let checks = sandbox.run(&["doctor", "--json"]).json()["checks"].clone();
        let is_it = |check: &&Value| check["id"] == "space";
        checks.as_array().unwrap().iter().find(is_it).cloned()
    };
    let fine = space(&sandbox).unwrap();
    assert_eq!(fine["folder"], "clients");
    assert_eq!(fine["status"], "ok", "{fine}");

    // The server for assistants tells them too.
    let status = &super::mcp(&sandbox, &[super::tool(1, "status", json!({}))])[0];
    let told = status["result"].to_string();
    assert!(told.contains("clients"), "{told}");

    // Written with Git alone, so that nothing is sent yet.
    let clients = sandbox.path("store/clients");
    sandbox.git(&clients, &["commit", "-q", "--allow-empty", "-m", "Hello"]);
    let waiting = space(&sandbox).unwrap();
    assert_eq!(waiting["status"], "warning");
    assert_eq!(waiting["fix"], "chjave sync");

    sandbox.git(&clients, &["remote", "remove", "origin"]);
    let alone = space(&sandbox).unwrap();
    assert_eq!(alone["status"], "warning");
    assert_eq!(alone["fix"], "chjave space share clients");
    let told = sandbox.run_fr(&["doctor"]);
    assert!(told.out.contains("clients est sur"), "{}", told.out);
}

#[test]
fn mv_says_what_changes_repository() {
    let Some(sandbox) = with_a_space() else {
        return;
    };
    // Same readers on both sides: it is asked all the same.
    let refused = sandbox.run(&["mv", "perso/forum", "clients/"]);
    assert_eq!(refused.code, 2, "{}", refused.err);
    for said in [
        "This entry goes from your own store to the space clients.",
        "Whoever has the repository of clients sees the new name.",
        "The old name and the old versions stay in the history of your own store.",
    ] {
        assert!(refused.err.contains(said), "{said}\n{}", refused.err);
    }
    assert!(sandbox.path("store/perso/forum.gpg").exists());

    let moved = sandbox.run(&["mv", "perso/forum", "clients/", "--yes", "--json"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    let report = moved.json();
    assert_eq!(report["from_space"], "/");
    assert_eq!(report["to_space"], "clients");
    assert_eq!(report["readers_added"], json!([]));
    let told = sandbox.git(&sandbox.path("store/clients"), &["log", "--format=%B"]);
    assert!(!told.contains("perso"), "{told}");

    let back = sandbox.run_fr(&["mv", "clients/forum", "perso/", "--yes"]);
    assert_eq!(back.code, 0, "{}", back.err);
    assert!(
        back.err
            .contains("Cette entrée passe de l'espace clients à ton propre coffre."),
        "{}",
        back.err
    );
    assert!(back.err.contains("dans l'historique de clients, pour qui"));

    // Inside its repository, or the space itself under another name:
    // nothing changes for anybody.
    for (from, to) in [("clients/ovh", "clients/host"), ("clients/", "customers")] {
        let moved = sandbox.run(&["mv", from, to, "--json"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        let report = moved.json();
        assert_eq!(report["from_space"], report["to_space"]);
    }
    assert!(sandbox.path("store/customers/.git").exists());
}

#[test]
fn rm_never_deletes_a_space() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("work/clients/ovh");
    sandbox.own_repository("work/clients");
    let before = sandbox.paths();
    for folder in ["work/clients", "work"] {
        let refused = sandbox.run_fr(&["rm", "-r", folder, "--yes"]);
        assert_eq!(refused.code, 2, "{}", refused.err);
        assert!(refused.err.contains("Rien n'a été supprimé"));
        assert!(
            refused.err.contains("chjave space leave work/clients"),
            "{}",
            refused.err
        );
    }
    assert_eq!(sandbox.paths(), before);

    // What it holds is deleted as anywhere else, for everybody.
    fs::create_dir_all(sandbox.path("store/work/clients/old")).unwrap();
    sandbox.add_entry("work/clients/old/a");
    let deleted = sandbox.run(&["rm", "-r", "work/clients/old", "--yes"]);
    assert_eq!(deleted.code, 0, "{}", deleted.err);
    assert!(deleted.err.contains("The history keeps them"));
}
