//! A command Chjave shows can be copied as it is, whatever the names in it.

use std::fs;

use super::{Sandbox, finish};

/// A name with what a shell reads: an apostrophe, a space.
const ENTRY: &str = "l'équipe/mon site";
const QUOTED: &str = r"'l'\''équipe/mon site'";

#[test]
fn a_shown_command_can_be_copied_whatever_the_name() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    // Two versions, so that there is one to go back to.
    for arguments in [["add", ENTRY, "--gen"], ["edit", ENTRY, "--gen"]] {
        let run = sandbox.run(&arguments);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    for (arguments, command) in [
        (&["otp", ENTRY][..], format!("chjave edit {QUOTED}")),
        (
            &["show", "l'équipe/mon sit"][..],
            format!("chjave show {QUOTED}"),
        ),
        (
            &["show", "l'équipe/x"][..],
            r"chjave ls 'l'\''équipe'".to_string(),
        ),
        (
            &["rm", "l'équipe"][..],
            r"chjave rm -r 'l'\''équipe'".to_string(),
        ),
        (
            &["restore", ENTRY, "--to", "v9"][..],
            format!("chjave log {QUOTED}"),
        ),
    ] {
        let run = sandbox.run(arguments);
        assert_ne!(run.code, 0, "{arguments:?}: {}", run.out);
        assert!(run.err.contains(&command), "{arguments:?}: {}", run.err);
    }
}

#[test]
fn the_folder_of_the_store_is_quoted_too() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    let store = sandbox.path("l'équipe");
    fs::rename(sandbox.path("store"), &store).unwrap();
    let doctor = finish(
        sandbox
            .chjave()
            .env("PASSWORD_STORE_DIR", &store)
            .arg("doctor"),
        None,
    );
    let command = format!(
        r"git -C '{}/l'\''équipe' remote add origin <url>",
        sandbox.path("").display().to_string().trim_end_matches('/')
    );
    assert!(doctor.out.contains(&command), "{}", doctor.out);
}
