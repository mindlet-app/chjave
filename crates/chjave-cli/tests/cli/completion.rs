//! The completion, asked as the shells ask it. bash runs its script for
//! real, whatever its version. fish is seldom there: its questions are
//! asked in its place.

use std::process::{Command, Output};

use super::{Run, Sandbox, finish};

fn is_installed(shell: &str) -> bool {
    Command::new(shell)
        .args(["-c", "exit"])
        .output()
        .is_ok_and(|output: Output| output.status.success())
}

/// What bash gets for a line, with the cursor at its end.
fn bash(sandbox: &Sandbox, line: &str) -> Vec<String> {
    let script = r#"
        PATH=$1:$PATH
        eval "$(chjave completion bash)"
        COMP_LINE=$2
        COMP_POINT=${#2}
        COMP_WORDS=($2)
        COLUMNS=80
        # Before bash 4.3, the cursor is counted in bytes.
        [[ $BASH_VERSION == [1-3].* ]] && COMP_POINT=$(LC_ALL=C; printf %s "${#2}")
        _chjave
        printf '%s\n' "${COMPREPLY[@]}"
    "#;
    let program = std::path::Path::new(env!("CARGO_BIN_EXE_chjave"));
    let run = finish(
        sandbox
            .isolated("bash")
            .args(["--noprofile", "--norc", "-c", script, "bash"])
            .arg(program.parent().unwrap())
            .arg(line),
        None,
    );
    assert!(!run.err.contains("syntax"), "{}", run.err);
    run.out
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn fish(sandbox: &Sandbox, line: &str) -> Run {
    finish(
        sandbox
            .chjave()
            .args(["__complete", "fish"])
            .env("COMP_LINE", line),
        None,
    )
}

#[test]
fn bash_completes_commands_entries_and_folders() {
    if !is_installed("bash") {
        return;
    }
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    for path in [
        "mindlet/github",
        "mindlet/hello@example.org",
        "perso/mon compte",
    ] {
        sandbox.add_entry(path);
    }
    assert_eq!(bash(&sandbox, "chjave stat"), ["status "]);
    assert_eq!(bash(&sandbox, "chjave show gthb"), ["mindlet/github "]);
    assert_eq!(bash(&sandbox, "sudo chjave add pe"), ["perso/"]);
    assert_eq!(
        bash(&sandbox, r"chjave rm perso/mon\ "),
        [r"perso/mon\ compte "]
    );
    assert_eq!(
        bash(&sandbox, "chjave show mindlet/hello@"),
        ["example.org "]
    );
    assert_eq!(bash(&sandbox, "chjave show --field=us"), ["username "]);
    assert!(bash(&sandbox, "chjave show nothing-like-it").is_empty());
    let options = bash(&sandbox, "chjave gen --pin 4 --");
    assert!(options.iter().any(|line| line.starts_with("--clip  ")));
    assert!(!options.iter().any(|line| line.starts_with("--length")));
}

#[test]
fn the_spaces_are_offered_to_the_commands_that_take_one() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("perso/forum");
    sandbox.own_repository("clients");
    let offered = |line: &str| fish(&sandbox, line).out;
    let spaces = offered("chjave space leave ");
    assert_eq!(spaces, "words\nclients\t1 entry\n");
    assert!(offered("chjave space share ").contains("perso\t"));
    assert!(offered("chjave space acc").starts_with("words\naccept\t"));
    let zsh = sandbox.run(&["__complete", "spaces", "--", "cl"]);
    assert_eq!(zsh.out, "spaces\nclients\tclients  1 entry\n");
    if is_installed("bash") {
        assert_eq!(bash(&sandbox, "chjave space inv"), ["invite "]);
        assert_eq!(bash(&sandbox, "chjave space invite cl"), ["clients "]);
    }
}

#[test]
fn versions_and_people_come_from_the_rest_of_the_line() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.shared_folder("clients");
    sandbox.add_entry("clients/ovh");
    let edited = sandbox.run(&["edit", "clients/ovh", "--user", "ada"]);
    assert_eq!(edited.code, 0, "{}", edited.err);

    let versions = fish(&sandbox, "chjave restore clients/ovh --to ").out;
    let lines: Vec<&str> = versions.lines().collect();
    // Not the current one: there is nothing to go back to.
    assert_eq!(lines.len(), 2, "{versions}");
    assert_eq!(lines[0], "words");
    assert!(lines[1].starts_with("v1\t"), "{versions}");
    assert!(lines[1].ends_with("added"), "{versions}");

    let people = fish(&sandbox, "chjave share clients --revoke ").out;
    assert_eq!(people, "words\ncamille@example.com\tCamille Rossi\n");
    // zsh sends the other words after the one being typed.
    let zsh = sandbox.run(&[
        "__complete",
        "people",
        "--",
        "cam",
        "share",
        "clients",
        "--revoke",
    ]);
    assert_eq!(
        zsh.out,
        "people\ncamille@example.com\tcamille@example.com  Camille Rossi\n"
    );
}

#[test]
fn fish_is_told_what_to_complete_itself() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("mindlet/github");
    let answer = |line: &str| fish(&sandbox, line).out;
    assert_eq!(answer("chjave share x --with "), "files\n");
    assert_eq!(
        answer("chjave run -- npm run 'a b"),
        "program npm run 'a b\n"
    );
    assert_eq!(answer("chjave show gthb"), "words\nmindlet/github\t\n");
    assert_eq!(
        answer("chjave show --field=us"),
        "words\n--field=username\tusername\n"
    );
    // The scripts are written without a store, in any language.
    let script = sandbox.run_fr(&["completion", "fish"]);
    assert_eq!(script.code, 0, "{}", script.err);
    assert!(script.out.contains("complete -c chjave"));
}
