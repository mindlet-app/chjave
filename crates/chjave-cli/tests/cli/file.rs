//! `chjave file`: what goes in comes out as it was, and nowhere else.

use std::fs;

use serde_json::json;

use super::completion::fish;
use super::{Sandbox, mcp, tool};

/// Bytes no text holds.
const KEY: &[u8] = b"\x00\xff-----\r\n\x1b[2J";

impl Sandbox {
    /// A file on the disk, outside the store.
    fn on_disk(&self, name: &str, content: &[u8]) -> String {
        let file = self.path(name);
        fs::write(&file, content).unwrap();
        file.to_str().unwrap().to_string()
    }
}

#[test]
fn a_file_goes_in_and_comes_out() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("clients/ovh");
    let key = sandbox.on_disk("Clé prod.p8", KEY);

    let added = sandbox.run(&["file", "add", "clients/ovh", &key]);
    assert_eq!(added.code, 0, "{}", added.err);
    assert_eq!(added.out, "");
    for part in ["Clé prod.p8 added to clients/ovh", "not the name"] {
        assert!(added.err.contains(part), "{part}: {}", added.err);
    }
    assert_eq!(
        sandbox.last_message(),
        "Add file to clients/ovh: Clé prod.p8"
    );
    // Not an entry.
    assert_eq!(sandbox.paths(), ["clients/ovh"]);

    // --- listed, by its name alone in a pipe
    assert_eq!(
        sandbox.run(&["file", "ls", "clients/ovh"]).out,
        "Clé prod.p8\n"
    );
    let listed = sandbox.run(&["file", "ls", "clients/ovh", "--json"]).json();
    assert_eq!(listed[0]["name"], "Clé prod.p8");
    assert_eq!(listed[0]["added_by"], "Ada Example");
    assert!(listed[0]["encrypted_size"].as_u64().unwrap() > KEY.len() as u64);
    let shown = sandbox.run(&["show", "clients/ovh", "--json"]).json();
    assert_eq!(shown["files"], json!(["Clé prod.p8"]));

    // --- in a pipe, its bytes and nothing else
    for output in [&[][..], &["-o", "-"]] {
        let got = sandbox
            .chjave()
            .args(["file", "get", "clients/ovh", "Clé prod.p8"])
            .args(output)
            .output()
            .unwrap();
        assert!(got.status.success());
        assert_eq!(got.stdout, KEY);
        assert!(got.stderr.is_empty());
    }

    // --- in a file, never over another one without being told
    let out = sandbox.path("out");
    fs::create_dir(&out).unwrap();
    let folder = out.to_str().unwrap();
    let get = ["file", "get", "clients/ovh", "clé prod.p8", "-o", folder];
    assert_eq!(sandbox.run(&get).code, 0);
    let written = out.join("Clé prod.p8");
    assert_eq!(fs::read(&written).unwrap(), KEY);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&written).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    fs::write(&written, "mine").unwrap();
    let refused = sandbox.run(&get);
    assert_eq!(refused.code, 1);
    assert!(refused.err.contains("--force"), "{}", refused.err);
    assert_eq!(fs::read(&written).unwrap(), b"mine");
    let forced = sandbox.run_fr(&[&get[..], &["--force"]].concat());
    assert_eq!(forced.code, 0, "{}", forced.err);
    assert!(forced.err.contains("plus chiffré"), "{}", forced.err);
    assert_eq!(fs::read(&written).unwrap(), KEY);

    // --- it follows its entry
    let moved = sandbox.run(&["mv", "clients/ovh", "old/ovh"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert_eq!(sandbox.run(&["file", "ls", "old/ovh"]).out, "Clé prod.p8\n");

    // --- deleted, only when told yes
    let rm = ["file", "rm", "old/ovh", "Clé prod.p8"];
    let refused = sandbox.run(&rm);
    assert_eq!(refused.code, 2);
    for part in ["The history keeps it", "--yes"] {
        assert!(refused.err.contains(part), "{part}: {}", refused.err);
    }
    let deleted = sandbox.run(&[&rm[..], &["--yes"]].concat());
    assert_eq!(deleted.code, 0, "{}", deleted.err);
    assert_eq!(sandbox.run(&["file", "ls", "old/ovh"]).out, "");
    assert_eq!(sandbox.run(&rm).code, 3);
    assert_eq!(sandbox.run(&["file", "ls", "old/nobody"]).code, 3);

    let log = sandbox.run_fr(&["log"]);
    for part in ["fichier supprimé : Clé prod.p8", "fichier ajouté : Clé"] {
        assert!(log.out.contains(part), "{part}: {}", log.out);
    }
    let log = sandbox.run(&["log", "--json"]).json();
    assert_eq!(log["changes"][0]["action"], "file_removed");
    assert_eq!(log["changes"][0]["path"], "old/ovh");
}

#[test]
fn a_taken_name_a_bad_name_and_a_big_file_are_refused() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("ovh");
    let one = sandbox.on_disk("codes.txt", b"one");
    let add = ["file", "add", "ovh", one.as_str()];
    assert_eq!(sandbox.run(&add).code, 0);

    fs::write(&one, "two").unwrap();
    let refused = sandbox.run(&add);
    assert_eq!(refused.code, 1);
    for part in ["--replace", "--keep-both"] {
        assert!(refused.err.contains(part), "{part}: {}", refused.err);
    }
    let both = sandbox.run(&[&add[..], &["--keep-both", "--json"]].concat());
    assert_eq!(both.json()["name"], "codes (2).txt");
    let replaced = sandbox.run(&[&add[..], &["--replace", "--json"]].concat());
    assert_eq!(replaced.json()["replaced"], true);
    assert_eq!(
        sandbox.run(&["file", "ls", "ovh"]).out,
        "codes (2).txt\ncodes.txt\n"
    );
    assert_eq!(sandbox.run(&["file", "get", "ovh", "codes.txt"]).out, "two");

    let hidden = sandbox.on_disk(".env", b"x");
    let refused = sandbox.run(&["file", "add", "ovh", &hidden]);
    assert_eq!(refused.code, 2);
    assert!(refused.err.contains("--name"), "{}", refused.err);
    let named = sandbox.run(&["file", "add", "ovh", &hidden, "--name", "env.txt"]);
    assert_eq!(named.code, 0, "{}", named.err);
    let bad = sandbox.run(&["file", "add", "ovh", &hidden, "--name", "../x"]);
    assert_eq!(bad.code, 2);

    let big = sandbox.path("big.iso");
    let file = fs::File::create(&big).unwrap();
    file.set_len(25_000_001).unwrap();
    let refused = sandbox.run_fr(&["file", "add", "ovh", big.to_str().unwrap()]);
    assert_eq!(refused.code, 1);
    for part in ["trop gros", "25 Mo", "pour toujours"] {
        assert!(refused.err.contains(part), "{part}: {}", refused.err);
    }
    // Big, but not too big: said, and done.
    file.set_len(5_000_000).unwrap();
    let warned = sandbox.run(&["file", "add", "ovh", big.to_str().unwrap()]);
    assert_eq!(warned.code, 0, "{}", warned.err);
    assert!(warned.err.contains("This file is big: 5.0 MB."));

    for arguments in [
        &["file", "ls", "ovh", "--replace"][..],
        &["file", "ls", "ovh", "codes.txt"],
        &["file", "get", "ovh", "codes.txt", "--name", "x"],
        &["file", "get", "ovh"],
        &["file", "add", "ovh"],
    ] {
        assert_eq!(sandbox.run(arguments).code, 2, "{arguments:?}");
    }
    let nothing = sandbox.run(&["file", "add", "ovh", "/nowhere"]);
    assert_eq!(nothing.code, 1);
    assert!(nothing.err.contains("cannot be read"), "{}", nothing.err);
}

#[test]
fn files_are_completed_and_named_to_an_assistant() {
    let Some(sandbox) = Sandbox::with_store() else {
        return;
    };
    sandbox.add_entry("ovh");
    let key = sandbox.on_disk("key.p8", KEY);
    assert_eq!(sandbox.run(&["file", "add", "ovh", &key]).code, 0);

    let entries = fish(&sandbox, "chjave file get ").out;
    assert!(entries.starts_with("words\novh\t"), "{entries}");
    let files = fish(&sandbox, "chjave file get ovh ").out;
    assert!(files.starts_with("words\nkey.p8\t"), "{files}");
    assert_eq!(fish(&sandbox, "chjave file add ovh ").out, "files\n");
    let zsh = sandbox.run(&["__complete", "files", "--", "K", "file", "get", "ovh"]);
    assert!(zsh.out.starts_with("files\nkey.p8\t"), "{}", zsh.out);

    let replies = mcp(
        &sandbox,
        &[
            tool(1, "get_entry", json!({ "path": "ovh" })),
            tool(2, "list_entries", json!({})),
            tool(3, "get_entry", json!({ "path": "ovh.files/key.p8" })),
        ],
    );
    assert_eq!(
        replies[0]["result"]["structuredContent"]["files"],
        json!(["key.p8"])
    );
    assert!(!replies[1].to_string().contains("key.p8"));
    assert_eq!(replies[2]["result"]["isError"], true);
}
