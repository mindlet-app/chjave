//! Fuzzy search over the entries of a store.
//!
//! A query is cut into words. Each word must be found in the entry's path,
//! letter by letter and in order, but not necessarily side by side: "gthb"
//! finds "github". Letters found side by side, or at the start of a word,
//! score higher, so the obvious result comes first.

use crate::store::Entry;

/// An entry that matches a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub entry: Entry,
    /// Higher is better. Only compare the scores of one search.
    pub score: i32,
    /// Which characters of `entry.path` were found, in ascending order.
    pub positions: Vec<usize>,
}

impl Hit {
    /// The found characters that fall inside `entry.name`, counted from the
    /// start of the name. This is what a list highlights.
    pub fn name_positions(&self) -> Vec<usize> {
        let name_start = name_start(&self.entry);
        self.positions
            .iter()
            .filter(|&&position| position >= name_start)
            .map(|position| position - name_start)
            .collect()
    }
}

/// Keeps the entries that match `query`, best first.
///
/// An empty query keeps everything, in the order given.
pub fn search(entries: &[Entry], query: &str) -> Vec<Hit> {
    let words: Vec<Vec<char>> = query
        .split_whitespace()
        .map(|word| word.chars().map(fold).collect())
        .collect();

    let mut hits: Vec<Hit> = entries
        .iter()
        .filter_map(|entry| match_entry(entry, &words))
        .collect();
    if !words.is_empty() {
        // Best score first, then the shortest path. The sort is stable:
        // entries that tie on both keep the order they came in.
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then(a.entry.path.len().cmp(&b.entry.path.len()))
        });
    }
    hits
}

// What each found letter is worth.
const LETTER: i32 = 16;
/// The letter follows the one found just before it: "git" in "github".
const SIDE_BY_SIDE: i32 = 16;
/// The letter starts the path or a folder: the "g" of "mindlet/github".
const STARTS_SEGMENT: i32 = 12;
/// The letter starts a word inside a name: the "d" of "apple-developer".
const STARTS_WORD: i32 = 8;
/// The letter is in the name, not in a folder.
const IN_NAME: i32 = 4;
/// Taken away for each letter skipped between two found letters.
const SKIPPED: i32 = 1;

/// Stands for "this cannot match". Far below any real score, and far enough
/// from the minimum that subtracting from it never overflows.
const IMPOSSIBLE: i32 = i32::MIN / 2;

fn match_entry(entry: &Entry, words: &[Vec<char>]) -> Option<Hit> {
    let original: Vec<char> = entry.path.chars().collect();
    let folded: Vec<char> = original.iter().copied().map(fold).collect();
    let bonus = bonuses(&original, name_start(entry));

    let mut score = 0;
    let mut positions = Vec::new();
    for word in words {
        let (word_score, word_positions) = match_word(&folded, &bonus, word)?;
        score += word_score;
        positions.extend(word_positions);
    }
    positions.sort_unstable();
    positions.dedup();

    Some(Hit {
        entry: entry.clone(),
        score,
        positions,
    })
}

/// Finds the best way to place the letters of `word` in `text`, in order.
/// Returns the score and where each letter landed, or `None` if a letter
/// is missing.
///
/// It fills two tables, one row per letter of the word, one column per
/// character of the text:
/// - `placed[i][j]`: the best score with letter `i` placed exactly at `j`.
/// - `before[i][j]`: the best score with letter `i` placed at `j` or earlier,
///   minus the cost of the characters skipped since.
fn match_word(text: &[char], bonus: &[i32], word: &[char]) -> Option<(i32, Vec<usize>)> {
    if word.len() > text.len() {
        return None;
    }
    let mut placed = vec![vec![IMPOSSIBLE; text.len()]; word.len()];
    let mut before = vec![vec![IMPOSSIBLE; text.len()]; word.len()];

    for (i, &letter) in word.iter().enumerate() {
        for j in 0..text.len() {
            if text[j] == letter {
                let here = LETTER + bonus[j];
                if i == 0 {
                    placed[i][j] = here;
                } else if j > 0 {
                    let side_by_side = placed[i - 1][j - 1] + SIDE_BY_SIDE;
                    let after_a_gap = before[i - 1][j - 1];
                    let previous = side_by_side.max(after_a_gap);
                    if previous > IMPOSSIBLE / 2 {
                        placed[i][j] = here + previous;
                    }
                }
            }
            let carried = if j > 0 {
                before[i][j - 1] - SKIPPED
            } else {
                IMPOSSIBLE
            };
            before[i][j] = placed[i][j].max(carried);
        }
    }

    // The last letter decides: take its best place, then walk back.
    let last = word.len().checked_sub(1)?;
    let (mut j, &score) = placed[last]
        .iter()
        .enumerate()
        .rev()
        .max_by_key(|&(_, &score)| score)?;
    if score <= IMPOSSIBLE / 2 {
        return None;
    }

    let mut positions = vec![j];
    for i in (0..last).rev() {
        let side_by_side = placed[i][j - 1] + SIDE_BY_SIDE;
        if side_by_side >= before[i][j - 1] {
            j -= 1;
        } else {
            // The letter before sits further left: find where.
            let target = before[i][j - 1];
            let mut k = j - 1;
            while placed[i][k] - SKIPPED * (j - 1 - k) as i32 != target {
                k -= 1;
            }
            j = k;
        }
        positions.push(j);
    }
    positions.reverse();
    Some((score, positions))
}

/// What a letter found at each position of the path earns on top of `LETTER`.
fn bonuses(path: &[char], name_start: usize) -> Vec<i32> {
    (0..path.len())
        .map(|j| {
            let start = match j.checked_sub(1).map(|before| path[before]) {
                None | Some('/') => STARTS_SEGMENT,
                Some('-' | '_' | '.' | ' ' | '@') => STARTS_WORD,
                Some(_) => 0,
            };
            start + if j >= name_start { IN_NAME } else { 0 }
        })
        .collect()
}

/// Where the name starts in the path, counted in characters.
fn name_start(entry: &Entry) -> usize {
    entry.path.chars().count() - entry.name.chars().count()
}

/// Lower case, so that "GIT" finds "github". One character in, one out,
/// to keep positions aligned with the path.
fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(paths: &[&str]) -> Vec<Entry> {
        paths
            .iter()
            .map(|path| Entry::from_path(path.to_string()))
            .collect()
    }

    fn found(paths: &[&str], query: &str) -> Vec<String> {
        search(&entries(paths), query)
            .into_iter()
            .map(|hit| hit.entry.path)
            .collect()
    }

    const STORE: &[&str] = &[
        "banque/qonto",
        "clients/legit-conseil",
        "mindlet/github",
        "mindlet/gitlab",
        "perso/github",
    ];

    #[test]
    fn an_empty_query_keeps_everything_in_order() {
        assert_eq!(found(STORE, ""), STORE);
        assert_eq!(found(STORE, "   "), STORE);
    }

    #[test]
    fn keeps_only_what_matches() {
        assert_eq!(found(STORE, "qon"), ["banque/qonto"]);
        assert!(found(STORE, "zzz").is_empty());
    }

    #[test]
    fn letters_need_not_be_side_by_side() {
        assert_eq!(found(STORE, "gthb"), ["perso/github", "mindlet/github"]);
    }

    #[test]
    fn ignores_case() {
        assert_eq!(found(STORE, "QONTO"), ["banque/qonto"]);
        assert_eq!(found(&["Perso/GitHub"], "github"), ["Perso/GitHub"]);
    }

    #[test]
    fn the_start_of_a_name_beats_the_middle_of_a_word() {
        // "legit-conseil" contains "git" too, but in the middle of a word.
        let paths = found(STORE, "git");
        assert_eq!(paths.last().unwrap(), "clients/legit-conseil");
        assert_eq!(paths.len(), 4);
    }

    #[test]
    fn every_word_must_match() {
        assert_eq!(
            found(STORE, "min git"),
            ["mindlet/github", "mindlet/gitlab"]
        );
        assert_eq!(found(STORE, "git perso"), ["perso/github"]);
    }

    #[test]
    fn reports_which_characters_were_found() {
        let hits = search(&entries(&["mindlet/github"]), "git");
        assert_eq!(hits[0].positions, [8, 9, 10]);
        assert_eq!(hits[0].name_positions(), [0, 1, 2]);

        let hits = search(&entries(&["mindlet/github"]), "min hub");
        assert_eq!(hits[0].positions, [0, 1, 2, 11, 12, 13]);
        assert_eq!(hits[0].name_positions(), [3, 4, 5]);
    }

    #[test]
    fn counts_characters_not_bytes() {
        let hits = search(&entries(&["santé/sécu"]), "cu");
        assert_eq!(hits[0].positions, [8, 9]);
        assert_eq!(hits[0].name_positions(), [2, 3]);
    }

    #[test]
    fn skips_as_few_letters_as_it_can() {
        // Both "a…b" pairs are possible; the close one wins.
        let hits = search(&entries(&["a-x-ab"]), "ab");
        assert_eq!(hits[0].positions, [4, 5]);
    }
}
