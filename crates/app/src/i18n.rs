//! Translations. English is the source language: the English text itself is the key.
//! Every other language lives in its own file in `lang/` (`English text => translation`,
//! one per line). To add a language, drop a new file there and add one line to `LANGS`.
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

pub struct Lang {
    pub code: &'static str,
    /// Shown in the language picker, always in the language itself.
    pub name: &'static str,
    text: &'static str,
}

#[cfg(test)]
impl Lang {
    pub fn text(&self) -> &'static str {
        self.text
    }
}

pub const LANGS: [Lang; 2] = [
    Lang {
        code: "sk",
        name: "Slovenčina",
        text: include_str!("../../../lang/sk.txt"),
    },
    Lang {
        code: "en",
        name: "English",
        text: "",
    },
];

#[cfg(not(test))]
static CURRENT: AtomicUsize = AtomicUsize::new(0);
// tests run side by side in threads: a test that changes the language must not disturb the others
#[cfg(test)]
thread_local!(static CURRENT: AtomicUsize = const { AtomicUsize::new(0) });
static TABLES: OnceLock<Vec<HashMap<&'static str, &'static str>>> = OnceLock::new();

/// Parse one language file. Lines starting with `#` and blank lines are ignored.
pub fn parse(text: &'static str) -> Vec<(&'static str, &'static str)> {
    text.lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once(" => "))
        .collect()
}

fn tables() -> &'static Vec<HashMap<&'static str, &'static str>> {
    TABLES.get_or_init(|| {
        LANGS
            .iter()
            .map(|l| parse(l.text).into_iter().collect())
            .collect()
    })
}

pub fn set(index: usize) {
    let index = index.min(LANGS.len() - 1);
    #[cfg(not(test))]
    CURRENT.store(index, Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|c| c.store(index, Ordering::Relaxed));
}

pub fn current() -> usize {
    #[cfg(not(test))]
    return CURRENT.load(Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|c| c.load(Ordering::Relaxed))
}

fn lookup(key: &str) -> Option<&'static str> {
    let i = current();
    let found = tables()[i].get(key).copied();
    #[cfg(test)]
    if found.is_none() && LANGS[i].code != "en" {
        MISSING.with(|m| m.borrow_mut().insert(key.into()));
    }
    found
}

/// Every text this thread asked for and did not find, for the tests.
#[cfg(test)]
pub fn missing() -> std::collections::BTreeSet<String> {
    MISSING.with(|m| m.take())
}

#[cfg(test)]
thread_local!(static MISSING: std::cell::RefCell<std::collections::BTreeSet<String>> = Default::default());

/// Translate a fixed text. Unknown text comes back unchanged.
pub fn tr(key: &str) -> String {
    lookup(key).unwrap_or(key).to_string()
}

/// Translate a template with `{}` holes and fill the holes in order.
pub fn trf(key: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut it = args.iter();
    let mut rest = lookup(key).unwrap_or(key);
    while let Some(p) = rest.find("{}") {
        out.push_str(&rest[..p]);
        out.push_str(it.next().copied().unwrap_or(""));
        rest = &rest[p + 2..];
    }
    out.push_str(rest);
    out
}

/// Choose by the code kept in the settings.
pub fn set_code(code: &str) {
    set(LANGS.iter().position(|l| l.code == code).unwrap_or(0));
}
