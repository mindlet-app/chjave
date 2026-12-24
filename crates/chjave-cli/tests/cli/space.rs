//! `chjave space`, between two people: Ada shares a folder, Camille joins
//! it. GitHub is `gh.sh`, and its repositories are folders next to it.

use super::{Run, Sandbox, finish, people};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

struct World {
    sandbox: Sandbox,
    /// The fingerprint of Camille's key.
    camille: String,
}

impl World {
    /// Ada with a store, Camille with another, and an empty GitHub.
    fn new() -> Option<Self> {
        let sandbox = Sandbox::with_store()?;
        let (camille, _) = sandbox.camille();
        fs::create_dir_all(sandbox.path("hub")).unwrap();
        let gh = sandbox.path("gh");
        fs::write(&gh, include_str!("gh.sh")).unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            sandbox.path("gitconfig"),
            format!(
                "[url \"file://{}/\"]\n\tinsteadOf = https://github.com/\n",
                sandbox.path("hub").display()
            ),
        )
        .unwrap();
        let world = Self { sandbox, camille };
        let init = world.camille(&["init"]);
        assert_eq!(init.code, 0, "{}", init.err);
        Some(world)
    }

    fn ada(&self, arguments: &[&str]) -> Run {
        self.run("ada", &[], arguments)
    }

    fn camille(&self, arguments: &[&str]) -> Run {
        let paths = [
            ("GNUPGHOME", people::HOME),
            ("PASSWORD_STORE_DIR", "camille-store"),
            ("CHJAVE_DATA_DIR", "camille-data"),
        ];
        self.run("camille", &paths, arguments)
    }

    fn run(&self, login: &str, paths: &[(&str, &str)], arguments: &[&str]) -> Run {
        let mut command = self.sandbox.chjave();
        command
            .env("FAKE_LOGIN", login)
            .env("FAKE_HUB", self.sandbox.path("hub"))
            .env("GIT_CONFIG_GLOBAL", self.sandbox.path("gitconfig"));
        for (name, path) in paths {
            command.env(name, self.sandbox.path(path));
        }
        finish(command.args(arguments), None)
    }

    fn hub(&self, repository: &str) -> PathBuf {
        self.sandbox.path("hub").join(format!("{repository}.git"))
    }

    /// What was asked to GitHub.
    fn calls(&self) -> String {
        fs::read_to_string(self.sandbox.path("hub/calls")).unwrap_or_default()
    }

    /// Ada shares `clients` with one entry, and Camille joins it.
    fn with_camille_at_the_door() -> Option<Self> {
        let world = Self::new()?;
        world.sandbox.add_entry("clients/ovh");
        let shared = world.ada(&["space", "share", "clients", "--with", "camille", "--yes"]);
        assert_eq!(shared.code, 0, "{}", shared.err);
        let joined = world.camille(&["space", "join", "ada/pass-clients"]);
        assert_eq!(joined.code, 0, "{}", joined.err);
        Some(world)
    }
}

fn space(list: &Value, folder: &str) -> Value {
    let spaces = list.as_array().unwrap().iter();
    let mut found = spaces.filter(|space| space["folder"] == folder);
    found.next().expect("the space is listed").clone()
}

#[test]
fn space_goes_from_one_person_to_the_other() {
    let Some(world) = World::new() else {
        return;
    };
    let sandbox = &world.sandbox;
    sandbox.add_entry("clients/ovh");
    sandbox.add_entry("clients/mon wifi");
    sandbox.add_entry("perso/forum");

    // Nothing is done without a yes, and the plan is said.
    let plan = world.ada(&["space", "share", "clients", "--with", "@camille"]);
    assert_eq!(plan.code, 2, "{}", plan.err);
    for said in [
        "clients · 2 entries",
        "github.com/ada/pass-clients · private",
        "never the rest of your store",
        "camille sees the names of the entries first",
        "--owner aurore-studio",
        "Add --yes",
    ] {
        assert!(plan.err.contains(said), "{said}\n{}", plan.err);
    }
    assert!(!world.calls().contains("create"), "{}", world.calls());
    assert!(!sandbox.path("store/clients/.git").exists());

    let shared = world.ada(&[
        "space", "share", "clients", "--with", "camille", "--yes", "--json",
    ]);
    assert_eq!(shared.code, 0, "{}", shared.err);
    let report = shared.json();
    assert_eq!(report["repository"], "ada/pass-clients");
    assert_eq!(report["invited"], "camille");
    assert_eq!(report["is_new"], true);
    assert!(
        shared.err.contains("chjave space accept clients"),
        "{}",
        shared.err
    );
    // The shared side never learns what else the store holds.
    let told = sandbox.git(&world.hub("ada/pass-clients"), &["log", "--format=%B"]);
    assert_eq!(told.trim(), "Create the shared folder");

    // Camille has nobody to answer the question: the command is given.
    let invited = world.camille(&["space", "join"]);
    assert_eq!(invited.code, 2);
    assert!(
        invited.err.contains("chjave space join ada/pass-clients"),
        "{}",
        invited.err
    );
    let joined = world.camille(&["space", "join", "ada/pass-clients", "--as", "work/clients"]);
    assert_eq!(joined.code, 0, "{}", joined.err);
    assert!(
        joined
            .err
            .contains("You see the names of work/clients, not the secrets yet."),
        "{}",
        joined.err
    );
    // The fingerprint to read aloud, whole.
    let spoken: String = joined.err.split_whitespace().collect();
    assert!(spoken.contains(&world.camille), "{}", joined.err);
    let names = world.camille(&["ls"]).out;
    assert!(names.contains("work/clients/mon wifi"), "{names}");
    assert_eq!(world.camille(&["show", "work/clients/ovh"]).code, 4);
    let theirs = space(&world.camille(&["space", "--json"]).json(), "work/clients");
    assert_eq!(theirs["waiting"]["fingerprint"], world.camille.as_str());

    // Ada sees the request after a sync, and lets Camille in.
    world.ada(&["sync"]);
    let list = world.ada(&["space", "list", "--json"]).json();
    assert_eq!(list[0]["folder"], "/");
    let ours = space(&list, "clients");
    assert_eq!(ours["requests"][0]["name"], "Camille Rossi");
    assert_eq!(ours["requests"][0]["fingerprint"], world.camille.as_str());
    let told = world.ada(&["space"]);
    assert!(
        told.out
            .contains("Camille Rossi joined clients and asks to read it."),
        "{}",
        told.out
    );
    let share = world.ada(&["share", "clients"]);
    assert!(share.err.contains("chjave space accept clients"));

    let accepted = world.ada(&[
        "space",
        "accept",
        "clients",
        "--fingerprint",
        &world.camille,
        "--yes",
        "--json",
    ]);
    assert_eq!(accepted.code, 0, "{}", accepted.err);
    assert_eq!(accepted.json()["encrypted_again"], 2);
    assert_eq!(accepted.json()["sent"], true);
    world.camille(&["sync"]);
    let shown = world.camille(&["show", "work/clients/ovh"]);
    assert_eq!(shown.out, "pw-clients/ovh\n");

    // To write, Camille checks Ada's key, the same way.
    let refused = world.camille(&["add", "work/clients/new", "--gen"]);
    assert_eq!(refused.code, 4, "{}", refused.err);
    assert!(
        refused.err.contains("chjave space accept work/clients"),
        "{}",
        refused.err
    );
    let ada = sandbox.key.clone();
    let checked = world.camille(&["space", "accept", "work/clients", "--fingerprint", &ada]);
    assert_eq!(checked.code, 0, "{}", checked.err);
    let added = world.camille(&["add", "work/clients/new", "--gen"]);
    assert_eq!(added.code, 0, "{}", added.err);
    world.ada(&["sync"]);
    assert_eq!(world.ada(&["show", "clients/new"]).code, 0);
    let log = world.ada(&["log", "clients", "--json"]).json();
    let actions: Vec<&str> = log["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["action"].as_str().unwrap())
        .collect();
    assert!(actions.contains(&"joined") && actions.contains(&"shared"));
}

#[test]
fn space_accept_never_takes_yes_for_an_answer() {
    let Some(world) = World::with_camille_at_the_door() else {
        return;
    };
    // The request is not here yet: accept goes and gets it.
    let refused = world.ada(&["space", "accept", "clients", "--yes"]);
    assert_eq!(refused.code, 2, "{}", refused.err);
    assert!(
        refused
            .err
            .contains("--yes cannot say that the fingerprint was checked"),
        "{}",
        refused.err
    );
    assert!(
        refused.err.contains("The key in the space clients:"),
        "{}",
        refused.err
    );
    let short = &world.camille[world.camille.len() - 16..];
    let refused = world.ada(&[
        "space",
        "accept",
        "clients",
        "--fingerprint",
        short,
        "--yes",
    ]);
    assert_eq!(refused.code, 2, "{}", refused.err);
    let wrong = "0".repeat(40);
    let refused = world.ada(&[
        "space",
        "accept",
        "clients",
        "--fingerprint",
        &wrong,
        "--yes",
    ]);
    assert_eq!(refused.code, 4, "{}", refused.err);

    let list = world.ada(&["space", "--json"]).json();
    assert_eq!(
        space(&list, "clients")["requests"][0]["name"],
        "Camille Rossi"
    );
    world.camille(&["sync"]);
    assert_eq!(world.camille(&["show", "clients/ovh"]).code, 4);
}

#[test]
fn space_leave_keeps_what_nobody_else_may_have() {
    let Some(world) = World::with_camille_at_the_door() else {
        return;
    };
    let sandbox = &world.sandbox;
    let refused = world.camille(&["space", "leave", "clients"]);
    assert_eq!(refused.code, 2, "{}", refused.err);
    assert!(refused.err.contains("Its entry leaves"), "{}", refused.err);

    // Something in no history: refused, whatever was answered.
    let draft = sandbox.path("camille-store/clients/draft.gpg");
    fs::write(&draft, "x").unwrap();
    let refused = world.camille(&["space", "leave", "clients", "--yes"]);
    assert_eq!(refused.code, 5, "{}", refused.err);
    assert!(refused.err.contains("is in no history"), "{}", refused.err);
    assert!(draft.exists());
    fs::remove_file(&draft).unwrap();

    let left = world.camille(&["space", "leave", "clients", "--yes", "--json"]);
    assert_eq!(left.code, 0, "{}", left.err);
    assert_eq!(left.json()["checked"], true);
    assert_eq!(left.json()["entries"], json!(["clients/ovh"]));
    assert!(!sandbox.path("camille-store/clients").exists());
    let again = "chjave space join ada/pass-clients --as clients";
    assert!(left.err.contains(again), "{}", left.err);
    // Joining again brings it back, without an invitation this time.
    let back = world.camille(&["space", "join", "ada/pass-clients", "--as", "clients"]);
    assert_eq!(back.code, 0, "{}", back.err);

    // The repository is gone: what is here may be the last copy.
    fs::rename(world.hub("ada/pass-clients"), sandbox.path("gone")).unwrap();
    let refused = world.ada(&["space", "leave", "clients", "--yes"]);
    assert_eq!(refused.code, 5, "{}", refused.err);
    for said in [
        "The repository does not let you in.",
        "clients is still here. If nobody else has this space, its entry is lost.",
        "chjave space leave clients --force",
    ] {
        assert!(refused.err.contains(said), "{said}\n{}", refused.err);
    }
    assert!(sandbox.path("store/clients/ovh.gpg").exists());
    // Even then, not without a yes.
    let refused = world.ada(&["space", "leave", "clients", "--force"]);
    assert_eq!(refused.code, 2, "{}", refused.err);
    let dropped = world.ada(&["space", "leave", "clients", "--force", "--yes", "--json"]);
    assert_eq!(dropped.code, 0, "{}", dropped.err);
    assert_eq!(dropped.json()["checked"], false);
    assert!(!sandbox.path("store/clients").exists());
}

#[test]
fn space_share_goes_on_where_it_stopped() {
    let Some(world) = World::new() else {
        return;
    };
    let sandbox = &world.sandbox;
    sandbox.add_entry("clients/ovh");
    // An address that is taken, then one that is free.
    let taken = sandbox.path("taken.git");
    let free = sandbox.path("free.git");
    for bare in [&taken, &free] {
        let bare = bare.to_str().unwrap();
        let here = sandbox.path("");
        sandbox.git(&here, &["init", "-q", "--bare", "-b", "main", bare]);
    }
    let store = sandbox.path("store");
    let taken = taken.to_str().unwrap();
    sandbox.git(&store, &["push", "-q", taken, "main"]);

    let refused = world.ada(&["space", "share", "clients", "--url", taken, "--yes"]);
    assert_eq!(refused.code, 5, "{}", refused.err);
    assert!(refused.err.contains("not empty"), "{}", refused.err);
    assert!(refused.err.contains("Nothing is lost."), "{}", refused.err);
    let list = world.ada(&["space", "--json"]).json();
    assert_eq!(space(&list, "clients")["remote"], Value::Null);
    // On this machine only: leaving would lose it.
    let refused = world.ada(&["space", "leave", "clients", "--yes"]);
    assert_eq!(refused.code, 5, "{}", refused.err);
    assert!(refused.err.contains("would be lost"), "{}", refused.err);

    let free = free.to_str().unwrap();
    let shared = world.ada(&[
        "space", "share", "clients", "--url", free, "--yes", "--json",
    ]);
    assert_eq!(shared.code, 0, "{}", shared.err);
    assert_eq!(shared.json()["is_new"], false);
    assert_eq!(shared.json()["repository"], Value::Null);
    // Elsewhere than GitHub, inviting is not for Chjave to do.
    let refused = world.ada(&["space", "invite", "clients", "camille", "--yes"]);
    assert_eq!(refused.code, 2, "{}", refused.err);
    assert!(refused.err.contains("only GitHub lets me invite"));
    // Asking again changes nothing.
    let again = world.ada(&["space", "share", "clients"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.err.contains("is already shared"), "{}", again.err);
    assert_eq!(world.calls(), "");
}

#[test]
fn space_says_what_it_cannot_do() {
    let Some(world) = World::new() else {
        return;
    };
    let sandbox = &world.sandbox;
    sandbox.add_entry("clients/ovh");
    let empty = world.ada(&["space"]);
    assert_eq!(empty.code, 0);
    assert_eq!(empty.out, "");
    assert!(empty.err.contains("No space yet"), "{}", empty.err);

    for (arguments, code, said) in [
        (&["share", "/"][..], 2, "Choose a folder"),
        (&["share", "clients/ovh"], 2, "is an entry"),
        (&["share", "a//b"], 2, "a//b"),
        (&["share", "日本"], 2, "--name"),
        (
            &["share", "new", "--with", "a b"],
            2,
            "cannot be an account",
        ),
        (
            &["share", "new", "--url", "/srv/x.git", "--with", "nour"],
            2,
            "somewhere else",
        ),
        (&["invite", "clients", "nour"], 3, "clients is not a space."),
        (&["leave", "clients"], 3, "chjave space share clients"),
        (&["accept", "nowhere"], 3, "nowhere is not a space."),
        (&["join"], 3, "no invitation for ada"),
        (
            &["join", "/srv/x.git", "--as", "clients"],
            2,
            "already uses",
        ),
    ] {
        let arguments = [&["space"], arguments].concat();
        let refused = world.ada(&arguments);
        assert_eq!(refused.code, code, "{arguments:?}: {}", refused.err);
        assert!(refused.err.contains(said), "{said}\n{}", refused.err);
    }

    // Not signed in: what to do, or how to do without.
    let signed_out = world.run("", &[], &["space", "share", "clients", "--yes"]);
    assert_eq!(signed_out.code, 5, "{}", signed_out.err);
    assert!(signed_out.err.contains("gh auth login"));
    assert!(signed_out.err.contains("Or give the address"));
    assert!(!sandbox.path("store/clients/.git").exists());

    // Nobody has this name: the folder is shared all the same.
    let alone = world.ada(&["space", "share", "clients", "--with", "nobody", "--yes"]);
    assert_eq!(alone.code, 3, "{}", alone.err);
    assert!(alone.err.contains("clients is shared on"), "{}", alone.err);
    assert!(alone.err.contains("could not invite nobody"));
    let invited = world.ada(&["space", "invite", "clients", "camille", "--yes", "--json"]);
    assert_eq!(invited.code, 0, "{}", invited.err);
    assert_eq!(invited.json()["invited"], "camille");
    // Nobody came: nothing to accept.
    let nobody = world.ada(&["space", "accept", "clients"]);
    assert_eq!(nobody.code, 3, "{}", nobody.err);
    assert!(nobody.err.contains("Nobody asks to read clients."));
    // One space cannot hold another.
    let refused = world.ada(&["space", "share", "clients/ovh2", "--yes"]);
    assert_eq!(refused.code, 1, "{}", refused.err);
}

#[test]
fn space_accept_chooses_among_several_by_the_fingerprint() {
    let Some(world) = World::with_camille_at_the_door() else {
        return;
    };
    let sandbox = &world.sandbox;
    // Nour comes too, and has a folder of that name already.
    let home = sandbox.path("nour");
    fs::create_dir_all(&home).unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let nour = sandbox.make_key(&home, "Nour Vela <nour@example.com>");
    let as_nour = |arguments: &[&str]| {
        let paths = [
            ("GNUPGHOME", "nour"),
            ("PASSWORD_STORE_DIR", "nour-store"),
            ("CHJAVE_DATA_DIR", "nour-data"),
        ];
        world.run("nour", &paths, arguments)
    };
    assert_eq!(as_nour(&["init"]).code, 0);
    assert_eq!(as_nour(&["add", "clients/mine", "--gen"]).code, 0);
    let invited = world.ada(&["space", "invite", "clients", "nour", "--yes"]);
    assert_eq!(invited.code, 0, "{}", invited.err);
    // The name is refused before the invitation is spent.
    let taken = as_nour(&["space", "join", "ada/pass-clients"]);
    assert_eq!(taken.code, 2, "{}", taken.err);
    assert!(taken.err.contains("--as"), "{}", taken.err);
    let calls = world.calls();
    assert!(!calls.contains("nour api --method PATCH"), "{calls}");
    let joined = as_nour(&["space", "join", "ada/pass-clients", "--as", "team"]);
    assert_eq!(joined.code, 0, "{}", joined.err);

    world.ada(&["sync"]);
    let accept = |fingerprint: &str| {
        let arguments = ["space", "accept", "clients", "--yes", "--fingerprint"];
        world.ada(&[&arguments[..], &[fingerprint]].concat())
    };
    let unsure = world.ada(&["space", "accept", "clients", "--yes"]);
    assert_eq!(unsure.code, 2, "{}", unsure.err);
    assert!(unsure.err.contains("Several keys wait"), "{}", unsure.err);
    assert_eq!(accept(&nour[24..]).code, 2);
    assert_eq!(accept(&"0".repeat(40)).code, 4);
    let accepted = accept(&nour);
    assert_eq!(accepted.code, 0, "{}", accepted.err);
    as_nour(&["sync"]);
    world.camille(&["sync"]);
    assert_eq!(as_nour(&["show", "team/ovh"]).out, "pw-clients/ovh\n");
    // The other one still waits.
    assert_eq!(world.camille(&["show", "clients/ovh"]).code, 4);
}
