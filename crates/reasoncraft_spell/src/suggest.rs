//! One list of suggestions from two dictionaries.

use std::iter::Peekable;

/// The suggestions `a` and `b` for `word` as one list, each once: at every
/// step the next one of the list whose next is nearer to `word`, or of `a`
/// when they are as near. So each dictionary keeps its own order, and what
/// only one of them could make of the word comes before the other's guesses.
pub(crate) fn merge(word: &str, a: Vec<String>, b: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let (mut a, mut b) = (measured(word, a), measured(word, b));
    loop {
        let next = match (a.peek(), b.peek()) {
            (Some(x), Some(y)) if y.0 < x.0 => b.next(),
            (Some(_), _) => a.next(),
            _ => b.next(),
        };
        let Some((_, next)) = next else {
            return out;
        };
        if !out.contains(&next) {
            out.push(next);
        }
    }
}

/// `list`, each with its [`distance`] from `word`.
fn measured(word: &str, list: Vec<String>) -> Peekable<impl Iterator<Item = (usize, String)>> {
    list.into_iter().map(|s| (distance(word, &s), s)).peekable()
}

/// How many letters to add, drop, change or swap with their neighbour to
/// get from `a` to `b`, whatever their case.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    // Rows of the table for the letters of `a` so far; `before` is the one
    // above `above`.
    let mut before = Vec::new();
    let mut above: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let changed = above[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut least = changed.min(above[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(before[j - 2] + 1);
            }
            row.push(least);
        }
        before = std::mem::replace(&mut above, row);
    }
    above[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_counts_letters() {
        for (a, b, n) in [
            ("", "", 0),
            ("", "ab", 2),
            ("ab", "", 2),
            ("coluor", "colour", 1),
            ("coluor", "color", 1),
            ("Orgnaise", "organise", 1),
            ("orgnaise", "Bearnaise", 4),
            ("één", "een", 2),
        ] {
            assert_eq!(distance(a, b), n, "{a} {b}");
        }
    }

    #[test]
    fn the_nearest_comes_first_and_none_twice() {
        let list = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect();
        let merged = |w, a: &[&str], b: &[&str]| merge(w, list(a), list(b));
        assert_eq!(
            merged("orgnaise", &["Bearnaise"], &["organise"]),
            ["organise", "Bearnaise"]
        );
        assert_eq!(
            merged("coluor", &["color"], &["colour"]),
            ["color", "colour"]
        );
        // Each keeps its own order.
        assert_eq!(
            merged("teh", &["the", "tooth", "eh"], &["the", "ten"]),
            ["the", "ten", "tooth", "eh"]
        );
        assert_eq!(merged("x", &[], &["y"]), ["y"]);
        assert!(merged("x", &[], &[]).is_empty());
    }
}
