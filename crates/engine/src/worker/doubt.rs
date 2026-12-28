//! Saying so when nothing found seems to answer, and guessing what was meant.

use rustyrag_core::Hit;
use rustyrag_store::{content_words, folded_words};
use std::collections::HashMap;

/// A sorting score under this means the passage hardly answers. Picked from a small measurement with
/// the one sorting model there is: nearly all questions about nothing in the library scored below it.
const WEAK_BELOW: f32 = -2.5;
/// Names of near documents offered at most.
const TOPICS: usize = 3;
/// Question words that search must still see, but that no passage has to repeat.
const ASKING: &[&str] = &["kolko", "preco", "why"];

/// What a question is about: its longer words, or the short ones when it has no longer (DPH, IČO).
fn about(text: &str) -> Vec<String> {
    let all: Vec<String> = content_words(text)
        .filter(|w| !ASKING.contains(&w.as_str()))
        .collect();
    let long: Vec<String> = all
        .iter()
        .filter(|w| w.chars().count() > 3)
        .cloned()
        .collect();
    if long.is_empty() {
        all.into_iter().filter(|w| w.len() > 1).collect()
    } else {
        long
    }
}

/// Whether `there` is the asked word; a short one must match whole.
fn found(asked: &str, there: &str) -> bool {
    if asked.chars().count() > 3 {
        alike(asked, there)
    } else {
        asked == there
    }
}

#[derive(Default)]
pub(super) struct Doubt {
    pub weak: bool,
    /// The question with words no file has put right.
    pub meant: Option<String>,
    /// Names of the nearest files, to look for instead.
    pub topics: Vec<String>,
}

/// `best` is the highest sorting score, `None` when nothing was sorted: then only an empty list
/// says anything. `names` are the names of all documents.
pub(super) fn judge<'a>(
    query: &str,
    best: Option<f32>,
    hits: &'a [Hit],
    names: impl Iterator<Item = &'a str>,
) -> Doubt {
    let low = best.is_some_and(|b| b < WEAK_BELOW);
    if !hits.is_empty() && !low {
        return Doubt::default();
    }
    let asked = about(query);
    let mut known: HashMap<String, &str> = HashMap::new();
    for text in names.chain(hits.iter().map(|h| h.text.as_str())) {
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            for folded in folded_words(word) {
                known.entry(folded).or_insert(word);
            }
        }
    }
    // a passage with all the words asked for is an answer, whatever the model thinks of it
    let has_all = |hit: &Hit| {
        let there: Vec<String> = folded_words(&hit.doc_name)
            .chain(folded_words(&hit.text))
            .collect();
        asked.iter().all(|w| there.iter().any(|t| found(w, t)))
    };
    if !asked.is_empty() && hits.iter().any(has_all) {
        return Doubt::default();
    }
    let mut changed = false;
    let mut lost = false;
    let meant: Vec<String> = query
        .split_whitespace()
        .map(|typed| {
            // in short words a letter off is another word: "kina" is not "koná"
            let Some(word) = content_words(typed)
                .next()
                .filter(|w| w.chars().count() > 4)
            else {
                return typed.to_string();
            };
            if known.contains_key(&word) {
                return typed.to_string();
            }
            // a nearer spelling first: "doskya" starts like "doska" but is not a word
            match closest(&word, &known) {
                Some(other) => {
                    changed = true;
                    other.to_lowercase()
                }
                None => {
                    lost |= !known.keys().any(|k| alike(&word, k));
                    typed.to_string()
                }
            }
        })
        .collect();
    // put right only as a whole: half a correction reads as nonsense
    let meant = (changed && !lost).then(|| meant.join(" "));
    let wanted = about(meant.as_deref().unwrap_or(query));
    // only files with a word of it in their name or closest sentence: somewhere in a long passage
    // nearly any word turns up
    let mut topics = Vec::new();
    for hit in hits {
        let there: Vec<String> = folded_words(&hit.doc_name)
            .chain(folded_words(&hit.focus))
            .collect();
        let title = title(&hit.doc_name);
        let shares = wanted.iter().any(|w| there.iter().any(|t| found(w, t)));
        if shares && !title.is_empty() && !topics.contains(&title) && topics.len() < TOPICS {
            topics.push(title);
        }
    }
    Doubt {
        weak: true,
        meant,
        topics,
    }
}

/// The same word but for its ending.
fn alike(asked: &str, there: &str) -> bool {
    let keep = asked.chars().count().saturating_sub(2).max(4);
    let start: String = asked.chars().take(keep).collect();
    there.starts_with(&start)
}

/// The known word a letter or two away, the shortest way first.
fn closest<'a>(word: &str, known: &HashMap<String, &'a str>) -> Option<&'a str> {
    let limit = if word.chars().count() > 6 { 2 } else { 1 };
    known
        .iter()
        .filter(|(k, _)| k.chars().count().abs_diff(word.chars().count()) <= limit)
        .map(|(k, shown)| (distance(word, k), k, *shown))
        .filter(|(d, ..)| *d <= limit)
        .min_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)))
        .map(|(.., shown)| shown)
}

/// Letters added, dropped, changed or swapped with the next one to get from `a` to `b`.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = d;
        }
    }
    rows[a.len()][b.len()]
}

/// A file name as a thing to look for: no ending, no leading number of a numbered set.
fn title(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let stem = match stem.split_once(' ') {
        Some((n, rest)) if n.starts_with('0') && n.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => stem,
    };
    stem.replace('_', " ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(name: &str, text: &str) -> Hit {
        Hit {
            chunk_id: 1,
            doc_id: 1,
            doc_name: name.into(),
            page: None,
            label: None,
            text: text.into(),
            score: 0.0,
            found_by: Vec::new(),
            focus: String::new(),
            places: Vec::new(),
        }
    }

    #[test]
    fn says_weak_only_when_the_model_and_the_words_agree() {
        let hits = [hit("0001 Účtovná závierka.txt", "Závierka sa zostavuje.")];
        let names = ["0001 Účtovná závierka.txt"];
        let judge = |q: &str, best| judge(q, best, &hits, names.into_iter());
        assert!(!judge("recept na halušky", Some(1.0)).weak);
        assert!(!judge("recept na halušky", None).weak);
        // all the words are there, so a low score does not count
        assert!(!judge("účtovná závierka", Some(-9.0)).weak);
        let off = judge("recept na halušky", Some(-9.0));
        assert!(off.weak && off.meant.is_none() && off.topics.is_empty());
        let typo = judge("zavireka", Some(-9.0));
        assert_eq!(typo.meant.as_deref(), Some("závierka"));
        assert_eq!(typo.topics, ["Účtovná závierka"]);
    }

    #[test]
    fn question_words_are_not_asked_of_a_passage_and_short_terms_count() {
        let hits = [hit("Mzdy.txt", "Babka má narodeniny. Sadzba DPH je 23 %.")];
        let judge = |q: &str| judge(q, Some(-9.0), &hits, std::iter::empty());
        assert!(!judge("kedy má babka narodeniny").weak);
        assert!(!judge("koľko je DPH").weak);
        assert!(!judge("DPH").weak);
        assert!(judge("IČO").weak);
    }

    #[test]
    fn nothing_found_is_always_weak() {
        assert!(judge("čokoľvek", None, &[], std::iter::empty()).weak);
    }
}
