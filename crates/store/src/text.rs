//! Turning what a person typed into a safe FTS5 query, and telling near-copies apart.

/// Common Slovak and English words that say nothing about a passage (without diacritics).
const STOP: &[&str] = &[
    // Slovak
    "a", "aby", "aj", "ak", "ako", "aky", "aka", "ake", "ale", "alebo", "ani", "az", "bez", "bol",
    "bola", "boli", "bolo", "bude", "budu", "by", "co", "do", "ho", "i", "ich", "im", "ja", "je",
    "jeho", "jej", "ju", "k", "kde", "kedy", "ked", "ktora", "ktore", "ktori", "ktory", "ktoru",
    "ku", "ma", "mam", "mi", "mna", "mu", "na", "nad", "nam", "nas", "nie", "o", "od", "po", "pod",
    "pre", "pred", "pri", "s", "sa", "si", "so", "som", "su", "ta", "tak", "tam", "tato", "ten",
    "tento", "tie", "tieto", "to", "toho", "tom", "tomu", "tu", "tuto", "ty", "u", "uz", "v",
    "vam", "vas", "vo", "z", "za", "ze", "zo", // English
    "an", "and", "are", "as", "at", "be", "been", "but", "for", "from", "has", "have", "how", "in",
    "is", "it", "its", "near", "not", "of", "on", "or", "that", "the", "their", "there", "these",
    "this", "was", "we", "were", "what", "when", "where", "which", "who", "will", "with", "you",
    "your",
];

/// Longer questions than this add nothing.
const MAX_WORDS: usize = 32;

/// Marks that a decomposed letter (macOS file names, some PDFs) carries after it.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// A lower case letter without its Slovak (or common European) diacritics.
fn plain(c: char) -> char {
    match c {
        'á' | 'ä' | 'à' | 'â' | 'ą' => 'a',
        'č' | 'ć' | 'ç' => 'c',
        'ď' => 'd',
        'é' | 'ě' | 'è' | 'ë' | 'ê' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ĺ' | 'ľ' | 'ł' => 'l',
        'ň' | 'ń' => 'n',
        'ó' | 'ô' | 'ö' | 'ő' | 'ò' => 'o',
        'ŕ' | 'ř' => 'r',
        'š' | 'ś' => 's',
        'ť' => 't',
        'ú' | 'ů' | 'ü' | 'ű' | 'ù' | 'û' => 'u',
        'ý' | 'ÿ' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        c => c,
    }
}

/// The words of a text: lower case, no diacritics.
pub fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || is_mark(c)))
        .map(|w| {
            w.chars()
                .filter(|c| !is_mark(*c))
                .flat_map(char::to_lowercase)
                .filter(|c| !is_mark(*c))
                .map(plain)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
}

/// The words that say something about a passage.
pub fn content_words(text: &str) -> impl Iterator<Item = String> + '_ {
    words(text).filter(|w| !STOP.contains(&w.as_str()))
}

/// Longer endings of nouns and adjectives (without diacritics), longest first.
const ENDINGS: &[&str] = &[
    "eho", "emu", "ych", "ich", "ymi", "imi", "ami", "ach", "iam", "ou",
];

/// Forms of a three letter word (daň): a prefix that short would find anything (Daniel).
const SHORT_FORMS: &[&str] = &["e", "i", "ou", "ami", "iam"];

fn vowel(c: char) -> bool {
    "aeiouy".contains(c)
}

/// Slovak has no stemmer here: cut what is likely the ending and match what starts the same.
/// `None` for words that must match whole (short ones, numbers).
fn stem(word: &str) -> Option<&str> {
    let n = word.chars().count();
    if n < 4 || word.chars().any(char::is_numeric) {
        return None;
    }
    let long = ENDINGS
        .iter()
        .find_map(|e| word.strip_suffix(e).filter(|s| s.chars().count() >= 3));
    if long.is_some() {
        return long;
    }
    let cut = match n {
        // suma, sumu, mzda, mzdy: only a final vowel is an ending
        4 if !word.ends_with(vowel) => 0,
        4..=6 => 1,
        _ => 2,
    };
    let end = word
        .char_indices()
        .nth(n - cut)
        .map_or(word.len(), |(i, _)| i);
    Some(&word[..end])
}

/// How many of the words asked for stand in `line`, in whatever form and with or without accents.
pub(crate) fn matching(asked: &str, line: &str) -> usize {
    let line: Vec<String> = words(line).collect();
    let mut asked: Vec<String> = words(asked)
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect();
    asked.sort();
    asked.dedup();
    asked
        .iter()
        .filter(|a| {
            line.iter()
                .any(|w| w == *a || stem(a).is_some_and(|s| w.starts_with(s)))
        })
        .count()
}

/// Everything that counts as `word`, as FTS5 terms.
fn terms(word: &str) -> String {
    // the whole word too, so that the exact form ranks higher
    let mut out = format!("\"{word}\"");
    let letters: Vec<char> = word.chars().collect();
    if let Some(s) = stem(word) {
        out += &format!(" OR \"{s}\"*");
    } else if letters.len() == 3 && !STOP.contains(&word) && !word.chars().any(char::is_numeric) {
        for end in SHORT_FORMS {
            out += &format!(" OR \"{word}{end}\"");
        }
    }
    // the "e" that comes and goes: účet, účtu
    if let (4..=6, [.., a, 'e', z]) = (letters.len(), letters.as_slice()) {
        if !vowel(*a) && !vowel(*z) && !word.chars().any(char::is_numeric) {
            let rest: String = letters[..letters.len() - 2].iter().chain([z]).collect();
            out += &format!(" OR \"{rest}\"*");
        }
    }
    out
}

/// An FTS5 expression matching any of the words of `input`, or `None` when it holds no word.
/// Every term is quoted, so nothing the user types is read as FTS syntax.
pub(crate) fn fts_query(input: &str) -> Option<String> {
    let mut all: Vec<String> = Vec::new();
    for w in words(input) {
        if !all.contains(&w) {
            all.push(w);
        }
    }
    if all.iter().any(|w| !STOP.contains(&w.as_str())) {
        all.retain(|w| !STOP.contains(&w.as_str()));
    }
    all.truncate(MAX_WORDS);
    let terms: Vec<String> = all.iter().map(|w| terms(w)).collect();
    (!terms.is_empty()).then(|| terms.join(" OR "))
}

/// Runs of this many words are compared to find copies.
const RUN: usize = 5;

/// The word runs of a passage, for [`near_copy`].
pub(crate) fn runs(text: &str) -> std::collections::HashSet<Vec<String>> {
    let w: Vec<String> = words(text).collect();
    if w.len() < RUN {
        return std::iter::once(w).collect();
    }
    w.windows(RUN).map(<[String]>::to_vec).collect()
}

/// Whether most of the shorter passage is in the other one too.
pub(crate) fn near_copy(
    a: &std::collections::HashSet<Vec<String>>,
    b: &std::collections::HashSet<Vec<String>>,
) -> bool {
    let (small, big) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let same = small.iter().filter(|r| big.contains(*r)).count();
    same * 10 >= small.len() * 6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endings_are_cut_and_nothing_is_syntax() {
        assert_eq!(fts_query("Faktúry").unwrap(), "\"faktury\" OR \"faktu\"*");
        assert_eq!(
            fts_query("suma 2026001").unwrap(),
            "\"suma\" OR \"sum\"* OR \"2026001\""
        );
        // stop words go, unless there is nothing else
        assert!(fts_query("kedy je DPH")
            .unwrap()
            .starts_with("\"dph\" OR \"dphe\""));
        assert_eq!(fts_query("to je").unwrap(), "\"to\" OR \"je\"");
        assert_eq!(fts_query("\"*()- "), None);
        // decomposed letters stay one word
        assert_eq!(fts_query("u\u{301}hrada"), fts_query("úhrada"));
    }
}
