//! Reading the Git side of the store as a person would say it: a remote
//! address becomes something short enough to read.
//!
//! What a commit did is read by the core (`chjave_core::change`), and said
//! by `commands::log`.
//!
//! This belongs in the core one day: the apps need the same label.

use std::path::PathBuf;

pub use chjave_core::change::Kind;

use crate::context;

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
