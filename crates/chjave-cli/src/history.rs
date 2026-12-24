//! Reading the Git side of the store as a person would say it.
//!
//! The core writes one commit per change, with a message such as
//! "Add mindlet/github", and knows how to read it back
//! (`chjave_core::change`). Here a commit becomes one row to show: which
//! entry, what happened, by whom, when. And a remote address becomes
//! something short enough to read.
//!
//! Shortening a remote address belongs in the core one day: the apps need
//! the same label.

use std::path::PathBuf;

use chjave_core::change;
pub use chjave_core::change::Kind;
use chjave_core::git::Commit;

use crate::context;

/// One change of the history, ready to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    /// The entry, or the raw message of a commit Chjave did not write.
    pub subject: String,
    pub author: String,
    /// Unix time.
    pub date: u64,
}

impl Change {
    pub fn read(commit: &Commit) -> Self {
        let (kind, subject) = understand(&commit.message);
        Self {
            kind,
            subject,
            author: commit.author.clone(),
            date: commit.date,
        }
    }
}

fn understand(message: &str) -> (Kind, String) {
    let change = change::Change::read(message);
    match change.kind {
        // Not about one entry: the message says it best.
        Kind::Other
        | Kind::Imported
        | Kind::Shared
        | Kind::Unshared
        | Kind::Opened
        | Kind::Joined
        | Kind::Left => (
            Kind::Other,
            message.lines().next().unwrap_or_default().to_string(),
        ),
        kind => (kind, change.path),
    }
}

/// A remote address without what a person does not read:
/// "https://github.com/ada/store.git" and "git@github.com:ada/store.git"
/// both become "github.com/ada/store". A folder on this machine keeps its
/// path, with `~` for the home folder.
pub fn remote_label(url: &str) -> String {
    match split_remote(url) {
        Some((host, path)) => {
            let path = path.trim_matches('/').trim_end_matches(".git");
            if path.is_empty() {
                host
            } else {
                format!("{host}/{path}")
            }
        }
        None => context::tilde(&PathBuf::from(url.trim_start_matches("file://"))),
    }
}

/// The machine a remote address points to. `None` for a folder on this
/// machine.
pub fn remote_host(url: &str) -> Option<String> {
    split_remote(url).map(|(host, _)| host)
}

/// Splits an address into its host and its path.
fn split_remote(url: &str) -> Option<(String, &str)> {
    if url.starts_with("file://") || url.starts_with('/') || url.starts_with('.') {
        return None;
    }
    let host_only = |authority: &str| {
        // Drop "user@" in front and ":port" behind.
        let host = authority.rsplit('@').next().unwrap_or(authority);
        host.split(':').next().unwrap_or(host).to_string()
    };
    if let Some((_, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        return Some((host_only(authority), path));
    }
    // The short SSH form: "git@host:path".
    let (authority, path) = url.split_once(':')?;
    (!authority.contains('/')).then(|| (host_only(authority), path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(message: &str) -> (Kind, String) {
        understand(message)
    }

    #[test]
    fn reads_the_messages_the_core_writes() {
        assert_eq!(
            change("Add mindlet/github"),
            (Kind::Added, "mindlet/github".to_string())
        );
        assert_eq!(
            change("Edit mindlet/github: password, otp"),
            (Kind::Edited, "mindlet/github".to_string())
        );
        assert_eq!(
            change("Edit mindlet/github"),
            (Kind::Edited, "mindlet/github".to_string())
        );
        assert_eq!(
            change("Remove banque/qonto"),
            (Kind::Removed, "banque/qonto".to_string())
        );
    }

    #[test]
    fn keeps_a_message_it_does_not_know() {
        assert_eq!(
            change("Merge branch 'main'"),
            (Kind::Other, "Merge branch 'main'".to_string())
        );
    }

    #[test]
    fn shortens_a_remote_address() {
        assert_eq!(
            remote_label("https://github.com/ada/store.git"),
            "github.com/ada/store"
        );
        assert_eq!(
            remote_label("git@github.com:ada/store.git"),
            "github.com/ada/store"
        );
        assert_eq!(
            remote_label("ssh://git@example.com:2222/ada/store"),
            "example.com/ada/store"
        );
        assert_eq!(remote_label("/srv/git/store.git"), "/srv/git/store.git");
    }

    #[test]
    fn finds_the_host_of_a_remote() {
        assert_eq!(
            remote_host("https://github.com/ada/store.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            remote_host("git@github.com:ada/store.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            remote_host("http://127.0.0.1:1/x.git").as_deref(),
            Some("127.0.0.1")
        );
        assert_eq!(remote_host("/srv/git/store.git"), None);
        assert_eq!(remote_host("file:///srv/git/store.git"), None);
    }
}
