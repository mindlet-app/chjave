use std::fs;
use std::io;
use std::path::Path;

/// Lists every entry of a password store, as "folder/name".
pub fn list_entries(root: &Path) -> io::Result<Vec<String>> {
    let mut entries = Vec::new();
    walk(root, root, &mut entries)?;
    entries.sort();
    Ok(entries)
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
        assert_eq!(entries, ["mindlet/github", "qonto"]);
    }
}
