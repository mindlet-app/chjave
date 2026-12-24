//! `chjave edit`, from options.

use super::{OTP_URI, PASSWORD, Sandbox};
use std::fs;

fn last_message(sandbox: &Sandbox) -> String {
    let log = sandbox.git(&sandbox.path("store"), &["log", "--format=%s", "-1"]);
    log.trim().to_string()
}

#[test]
fn edit_changes_only_what_the_options_name() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    let field = |name: &str| {
        let shown = sandbox.run(&["show", "mindlet/github", "--field", name]);
        shown.out.trim_end().to_string()
    };

    let edited = sandbox.run(&[
        "edit",
        "mindlet/github",
        "--user",
        "ops@example.com",
        "--url",
        "",
    ]);
    assert_eq!(edited.code, 0, "{}", edited.err);
    assert_eq!(edited.out, "");
    assert!(
        edited
            .err
            .contains("mindlet/github edited · username, website"),
        "{}",
        edited.err
    );
    assert_eq!(field("username"), "ops@example.com");
    assert_eq!(field("url"), "");
    assert_eq!(field("password"), PASSWORD);
    // The history names the fields, never their values.
    assert_eq!(last_message(&sandbox), "Edit mindlet/github: username, url");

    // A new password, with a recipe. It is in no message.
    let edited = sandbox.run_fr(&["edit", "mindlet/github", "--gen", "--length", "32", "-c"]);
    assert_eq!(edited.code, 0, "{}", edited.err);
    let password = field("password");
    assert_eq!(password.chars().count(), 32);
    assert!(!edited.err.contains(&password));
    assert!(
        edited.err.contains("mindlet/github modifié · mot de passe"),
        "{}",
        edited.err
    );
    assert!(edited.err.contains("Nouveau mot de passe copié"));
    assert_eq!(
        fs::read_to_string(sandbox.path("clipboard")).unwrap(),
        password
    );
    assert_eq!(last_message(&sandbox), "Edit mindlet/github: password");

    // A secret for developers.
    let edited = sandbox.run(&[
        "edit",
        "mindlet/github",
        "--env",
        "GITHUB_TOKEN",
        "--expires",
        "2030-01-31",
        "--json",
    ]);
    assert_eq!(edited.code, 0, "{}", edited.err);
    let report = edited.json();
    assert_eq!(report["path"], "mindlet/github");
    assert_eq!(report["changed"], serde_json::json!(["env", "expires"]));
    assert_eq!(report["sent"], false);
    assert_eq!(field("env"), "GITHUB_TOKEN");

    // The same value again is not a change: no commit.
    let before = sandbox.git(&sandbox.path("store"), &["rev-parse", "HEAD"]);
    let same = sandbox.run(&["edit", "mindlet/github", "--env", "GITHUB_TOKEN"]);
    assert_eq!(same.code, 0, "{}", same.err);
    assert!(same.err.contains("nothing to save"), "{}", same.err);
    assert_eq!(
        sandbox.git(&sandbox.path("store"), &["rev-parse", "HEAD"]),
        before
    );
}

#[test]
fn edit_reads_secrets_on_the_standard_input_only() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();

    // In order: the password, the two-factor secret alone, the notes.
    let edited = sandbox.run_with_input(
        &[
            "edit",
            "mindlet/github",
            "--password-stdin",
            "--otp-stdin",
            "--notes-stdin",
        ],
        "a brand new one\nJBSW Y3DP EHPK 3PXQ\nrecovery: 1234\nask Camille\n",
    );
    assert_eq!(edited.code, 0, "{}", edited.err);
    assert!(!edited.err.contains("brand new"), "{}", edited.err);
    let card = sandbox
        .run(&["show", "mindlet/github", "--json", "--reveal"])
        .json();
    assert_eq!(card["password"], "a brand new one");
    assert_eq!(card["notes"], "recovery: 1234\nask Camille");
    assert_eq!(card["username"], "ada@example.com");
    assert_eq!(card["otp"], true);
    assert_eq!(
        last_message(&sandbox),
        "Edit mindlet/github: password, otp, notes"
    );

    // The two-factor code goes away.
    let edited = sandbox.run(&["edit", "mindlet/github", "--no-otp"]);
    assert_eq!(edited.code, 0, "{}", edited.err);
    let code = sandbox.run(&["otp", "mindlet/github"]);
    assert_eq!(code.code, 1);
    // Now that a command can give it one, the error says so.
    assert!(
        code.err.contains("chjave edit mindlet/github"),
        "{}",
        code.err
    );

    // Refused, and nothing changes.
    let before = sandbox.git(&sandbox.path("store"), &["rev-parse", "HEAD"]);
    for (arguments, input) in [
        (&["edit", "mindlet/github", "--password-stdin"][..], "\n"),
        (&["edit", "mindlet/github", "--otp-stdin"], "not a secret\n"),
    ] {
        let refused = sandbox.run_with_input(arguments, input);
        assert_ne!(refused.code, 0, "{arguments:?}");
        assert!(!refused.err.contains("not a secret"));
    }
    assert_eq!(
        sandbox.git(&sandbox.path("store"), &["rev-parse", "HEAD"]),
        before
    );
}

#[test]
fn edit_says_what_it_cannot_do() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();

    // Nobody to fill in the card: a clear error, no question.
    let silent = sandbox.run_fr(&["edit", "mindlet/github"]);
    assert_eq!(silent.code, 2);
    assert_eq!(silent.out, "");
    assert!(silent.err.contains("Sans terminal"), "{}", silent.err);

    let unknown = sandbox.run(&["edit", "mindlet/githb", "--gen"]);
    assert_eq!(unknown.code, 3);
    assert!(
        unknown.err.contains("chjave edit mindlet/github"),
        "{}",
        unknown.err
    );

    for arguments in [
        &["edit", "mindlet/github", "--env", "1 bad"][..],
        &["edit", "mindlet/github", "--expires", "tomorrow"],
        &["edit", "mindlet/github", "--password-stdin", "--gen"],
        &["edit", "mindlet/github", "--no-otp", "--otp-stdin"],
        &["edit"],
    ] {
        assert_eq!(sandbox.run(arguments).code, 2, "{arguments:?}");
    }

    // A key file has no fields: a line among its own would break it.
    let key = "-----BEGIN PRIVATE KEY-----\nMIGTAgEAMBMG\n-----END PRIVATE KEY-----\n";
    fs::write(sandbox.path("key.p8"), key).unwrap();
    let file = sandbox.path("key.p8");
    let added = sandbox.run(&["add", "mindlet/asc", "--from-file", file.to_str().unwrap()]);
    assert_eq!(added.code, 0, "{}", added.err);
    let refused = sandbox.run(&["edit", "mindlet/asc", "--env", "ASC_KEY"]);
    assert_eq!(refused.code, 1);
    assert!(refused.err.contains("key file"), "{}", refused.err);
}

#[test]
fn edit_sends_the_change_to_the_remote() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_github();
    let remote = sandbox.add_remote();
    let edited = sandbox.run_with_input(
        &["edit", "mindlet/github", "--otp-stdin", "--user", "nour"],
        &format!("{}\n", OTP_URI.replace("ada", "nour")),
    );
    assert_eq!(edited.code, 0, "{}", edited.err);
    assert!(edited.err.contains("· sent"), "{}", edited.err);
    let log = sandbox.git(&remote, &["log", "--format=%s", "-1"]);
    assert_eq!(log.trim(), "Edit mindlet/github: username, otp");
}
