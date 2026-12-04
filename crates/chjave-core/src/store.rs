use std::fs;
use std::io;
use std::path::Path;

/// One entry of the store, such as "mindlet/github".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Full path inside the store: "mindlet/github".
    pub path: String,
    /// Folder part: "mindlet". Empty for an entry at the root.
    pub folder: String,
    /// Last part: "github".
    pub name: String,
}

impl Entry {
    pub(crate) fn from_path(path: String) -> Self {
        let (folder, name) = match path.rsplit_once('/') {
            Some((folder, name)) => (folder.to_string(), name.to_string()),
            None => (String::new(), path.clone()),
        };
        Self { path, folder, name }
    }
}

/// Lists every entry of a password store, sorted by path.
pub fn list_entries(root: &Path) -> io::Result<Vec<Entry>> {
    let mut paths = Vec::new();
    walk(root, root, &mut paths)?;
    paths.sort();
    Ok(paths.into_iter().map(Entry::from_path).collect())
}

fn walk(root: &Path, dir: &Path, entries: &mut Vec<String>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();

        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }

        if path.is_dir() {
            walk(root, &path, entries)?;
        } else if path.extension().is_some_and(|ext| ext == "gpg")
            && let Ok(relative) = path.strip_prefix(root)
        {
            entries.push(relative.with_extension("").display().to_string());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_gpg_files_recursively() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("mindlet")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join("mindlet/github.gpg"), "").unwrap();
        fs::write(root.join("qonto.gpg"), "").unwrap();
        fs::write(root.join(".gpg-id"), "").unwrap();
        fs::write(root.join(".git/config.gpg"), "").unwrap();
        fs::write(root.join("notes.txt"), "").unwrap();

        let entries = list_entries(root).unwrap();
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["mindlet/github", "qonto"]);
    }
}
