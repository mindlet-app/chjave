//! "Did you mean…": the entries whose name is close to what was typed.
//!
//! A typo must not cost a search. When `chjave show mindlet/githb` finds
//! nothing, the error proposes `mindlet/github` and `mindlet/gitlab` as
//! commands ready to copy. It never runs one in the person's place.
//!
//! Two ways to be close, tried in this order:
//! 1. few keystrokes away: a letter missing, extra, wrong, or two letters
//!    swapped (the "optimal string alignment" distance);
//! 2. found by the same fuzzy search as the selector.

use chjave_core::search;
use chjave_core::store::Entry;

/// Up to `limit` entry paths close to `wanted`, closest first.
pub fn close_entries(entries: &[Entry], wanted: &str, limit: usize) -> Vec<String> {
    let wanted_folded = wanted.to_lowercase();
    // A longer name forgives more typos, a short one at most two.
    let allowed = (wanted_folded.chars().count() / 3).max(2);
    let with_folder = wanted.contains('/');

    let mut near: Vec<(usize, &str)> = entries
        .iter()
        .filter_map(|entry| {
            let mut gap = distance(&wanted_folded, &entry.path.to_lowercase());
            if !with_folder {
                // "github" typed alone is close to "mindlet/github".
                gap = gap.min(distance(&wanted_folded, &entry.name.to_lowercase()));
            }
            (gap <= allowed).then_some((gap, entry.path.as_str()))
        })
        .collect();
    near.sort();

    let mut found: Vec<String> = near.into_iter().map(|(_, path)| path.to_string()).collect();
    for hit in search::search(entries, wanted) {
        if !found.contains(&hit.entry.path) {
            found.push(hit.entry.path);
        }
    }
    found.truncate(limit);
    found
}

/// How many keystrokes separate two words: each letter added, removed or
/// replaced counts for one, and so does swapping two neighbours.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    // `table[i][j]`: the distance between the first `i` letters of `a` and
    // the first `j` letters of `b`.
    let mut table = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let replace = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1)
                .min(table[i - 1][j - 1] + replace);
            let swapped = i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1];
            if swapped {
                best = best.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = best;
        }
    }
    table[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(paths: &[&str]) -> Vec<Entry> {
        paths
            .iter()
            .map(|path| {
                let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
                Entry {
                    path: path.to_string(),
                    folder: folder.to_string(),
                    name: name.to_string(),
                }
            })
            .collect()
    }

    const STORE: &[&str] = &[
        "banque/qonto",
        "mindlet/github",
        "mindlet/gitlab",
        "mindlet/stripe",
        "perso/github",
    ];

    #[test]
    fn counts_keystrokes() {
        assert_eq!(distance("github", "github"), 0);
        assert_eq!(distance("githb", "github"), 1);
        assert_eq!(distance("gihtub", "github"), 1);
        assert_eq!(distance("githb", "gitlab"), 2);
        assert_eq!(distance("", "abc"), 3);
    }

    #[test]
    fn proposes_the_entries_a_typo_away() {
        assert_eq!(
            close_entries(&entries(STORE), "mindlet/githb", 3),
            ["mindlet/github", "mindlet/gitlab"]
        );
    }

    #[test]
    fn a_name_without_its_folder_finds_every_folder() {
        assert_eq!(
            close_entries(&entries(STORE), "github", 3),
            ["mindlet/github", "perso/github", "mindlet/gitlab"]
        );
    }

    #[test]
    fn proposes_nothing_when_nothing_is_close() {
        assert!(close_entries(&entries(STORE), "zzzzzz", 3).is_empty());
    }

    #[test]
    fn falls_back_on_the_fuzzy_search() {
        // "stp" is too far from "stripe" in keystrokes, but its letters are
        // there in order.
        assert_eq!(
            close_entries(&entries(STORE), "mstp", 3),
            ["mindlet/stripe"]
        );
    }
}
