//! The language of the window: where the words a person reads come from.
//!
//! Every sentence of a screen is written in English in the code and asked for through one of four macros, which give it back in the language the
//! person chose (`language` at the top of the settings file: `auto` follows the system, `en` and `ru` are the two the window has). The English
//! text is the key: a text that has no row in a table is shown as it is written, so a screen is never empty or half in a key, and a language with
//! fewer rows than the window has texts is just a language that is not finished.
//!
//! - `tr!("Open")` is the text itself in English and the words of the table in another language. It takes any `&'static str`, so a `const` that
//!   keeps an English text (`const LOOKING: &str = tr_const!("Looking for your agents")`) is asked for where it is used: `tr!(LOOKING)`.
//! - `tr_f!("Open {name}", name = folder)` is `format!` (the same arguments, a `String`): in English it is `format!` itself and the compiler checks
//!   its holes; in another language the words of the table are filled with the values handed over, which is why an inline `{name}` is written
//!   `name = name` (a macro cannot see the variables that a string names). A hole with a format spec (`{x:>3}`, `{:?}`) is not made here: format
//!   the value first and give the finished piece as a hole.
//! - `tr_n!(n, "{n} agent", "{n} agents")` picks the form of a counted noun by the language's own rule (English: 1 is one, any other is many;
//!   Russian has three: 1, 21, 101 are one; 2 to 4, 22 to 24 are few; 0, 5 to 20, 11 to 14, 25 are many). A table row for it has the English
//!   one-form as its key and the three forms after it; the count is the hole `{n}` (written with its thousands told apart, `1,234`, unless the
//!   caller names the number itself: `n = diff::at_least(count, cut)`), and a form may leave it out.
//! - `tr_const!("Text")` is only the text, for a place that cannot call a function (a `const` or a `static`): it marks the text as one the window
//!   says, for the checks that keep the table and the code together, and does nothing else.
//!
//! The language is read ONCE, at the first word that is asked for, and changes only when the window starts again ("restart to apply"): a lookup is
//! a map of the table, kept for as long as the program runs, and English asks no map at all. A test and the session server (which has no screen)
//! are English whatever the system and the file say. A run that a script drives (`CURSIO_SCRIPT`) is English too, unless its own settings file
//! names the language (`language = "ru"`: that is how a script draws Russian), so that no picture, test or script depends on the machine it runs on.
//!
//! A table is a text file, one row on a line, the English text and its words with a tab between them (`i18n/ru.tsv`; a line that is empty or
//! begins with `#` is no row; `\n`, `\t` and `\\` are written so). A row for a counted noun has the three forms after its key, so four columns.
//! The same holes must stand in the words as in the key (`words_test` keeps them), and the window's own names (Thread, Worktree, Automation, Project,
//! Session, Manager, Board, Pane, Computer, Task, Folder, Terminal) are said in the Russian words of the glossary, never in their English ones.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::{Display, Write as _};
use std::sync::OnceLock;

use crate::config::Language;

/// The text itself in English and the words of the table in another language (see the top of the file). Only a screen asks for a plain text, and
/// the session server has none, so a build without the window does not use it.
#[allow(unused_macros)]
#[macro_export]
macro_rules! tr {
    ($text:expr $(,)?) => {
        $crate::i18n::text($text)
    };
}

/// A text kept where a function cannot be called (a `const`, a `static`); `tr!` asks for it where it is used.
#[macro_export]
macro_rules! tr_const {
    ($text:literal $(,)?) => {
        $text
    };
}

/// `format!` with the language's words: the arguments of `format!`, a `String` (see the top of the file).
#[macro_export]
macro_rules! tr_f {
    // The arguments are sorted into those that stand in a place (`{}`, `{0}`) and those that have a name (`{name}`), each evaluated once: in
    // English `format!` makes the text; in another language the table's words are filled from the same values.
    (@done $fmt:literal [$($pos:expr),*] [$($name:ident = $val:expr),*]) => {
        if $crate::i18n::english() {
            format!($fmt $(, $pos)* $(, $name = $val)*)
        } else {
            $crate::i18n::told($fmt, &[$(&$pos as &dyn ::std::fmt::Display),*], &[$((stringify!($name), &$val as &dyn ::std::fmt::Display)),*])
        }
    };
    (@sort $fmt:literal [$($pos:expr),*] [$($name:ident = $val:expr),*] $new:ident = $value:expr $(, $($rest:tt)*)?) => {
        tr_f!(@sort $fmt [$($pos),*] [$($name = $val,)* $new = $value] $($($rest)*)?)
    };
    (@sort $fmt:literal [$($pos:expr),*] [$($name:ident = $val:expr),*] $value:expr $(, $($rest:tt)*)?) => {
        tr_f!(@sort $fmt [$($pos,)* $value] [$($name = $val),*] $($($rest)*)?)
    };
    (@sort $fmt:literal [$($pos:expr),*] [$($name:ident = $val:expr),*]) => {
        tr_f!(@done $fmt [$($pos),*] [$($name = $val),*])
    };
    ($fmt:literal $(, $($args:tt)*)?) => {
        tr_f!(@sort $fmt [] [] $($($args)*)?)
    };
}

/// A counted noun in the form its count takes (see the top of the file): `tr_n!(n, "{n} agent", "{n} agents")`, or with the three forms written,
/// `tr_n!(n, "{n} agent", "{n} agents", "{n} agents")`; the count is the hole `{n}`, and other holes are given as `name = value`.
#[macro_export]
macro_rules! tr_n {
    ($n:expr, $one:literal, $many:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::counted($crate::i18n::count_of($n), $one, $many, $many, &[$((stringify!($name), &$val as &dyn ::std::fmt::Display)),*])
    };
    ($n:expr, $one:literal, $few:literal, $many:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::counted($crate::i18n::count_of($n), $one, $few, $many, &[$((stringify!($name), &$val as &dyn ::std::fmt::Display)),*])
    };
}

/// The Mac app ships the table and artwork beside its executable. Only an unbundled build uses the checkout.
#[cfg(target_os = "macos")]
pub fn resource_path(name: &str) -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS") {
        return Some(dir.parent()?.join("Resources").join(name));
    }
    #[cfg(any(test, test_support))]
    let root = crate::testkit::tree::root();
    #[cfg(not(any(test, test_support)))]
    let root = std::path::Path::new(option_env!("CURSIO_DEV_ROOT")?);
    Some(if name.starts_with("i18n/") { root.join(name) } else { root.join("assets").join(name) })
}

/// The table borrows the text for the lifetime of the process. Missing resources leave the English keys intact.
fn russian() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        static TEXT: OnceLock<String> = OnceLock::new();
        TEXT.get_or_init(|| resource_path("i18n/ru.tsv").and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default())
    }
    // The Linux session server always speaks English. Tests can still force Russian.
    #[cfg(all(target_os = "linux", not(any(test, test_support))))]
    { "" }
    #[cfg(all(not(target_os = "macos"), any(not(target_os = "linux"), any(test, test_support))))]
    { include_str!("../i18n/ru.tsv") }
}

/// A language the window has words for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

/// The language this window speaks, decided once (see the top of the file). A test of one window can ask for another (`forced::speak`).
pub fn lang() -> Lang {
    if let Some(forced) = forced_lang() {
        return forced;
    }
    static LANG: OnceLock<Lang> = OnceLock::new();
    chosen_once(&LANG, start)
}

/// `cell`'s language, which `choose` decides the first time it is asked for. Choosing reads the settings file, and a file that cannot be read (it is shut to the person, it is a folder, it is
/// not text) says why in words, which ask for the language: asked from inside the choosing, a `OnceLock` waits for itself for ever, and the window never opened. A language that is asked for
/// while it is being chosen is English, which is how the line of that one failure is written.
fn chosen_once(cell: &OnceLock<Lang>, choose: impl FnOnce() -> Lang) -> Lang {
    if let Some(lang) = cell.get() {
        return *lang;
    }
    if CHOOSING.with(Cell::get) {
        return Lang::En;
    }
    *cell.get_or_init(|| {
        CHOOSING.with(|choosing| choosing.set(true));
        let _ends = Choosing;
        choose()
    })
}

thread_local! {
    /// Whether this thread is choosing the language (`chosen_once`).
    static CHOOSING: Cell<bool> = const { Cell::new(false) };
}

/// The end of a choice, however it ends.
struct Choosing;

impl Drop for Choosing {
    fn drop(&mut self) {
        CHOOSING.with(|choosing| choosing.set(false));
    }
}

/// The language a test asked one window to speak, and none outside a test.
#[cfg(any(test, test_support))]
fn forced_lang() -> Option<Lang> {
    forced::get()
}

#[cfg(not(any(test, test_support)))]
fn forced_lang() -> Option<Lang> {
    None
}

/// Whether the window speaks English: the check that lets `tr_f!` be `format!` itself.
pub fn english() -> bool {
    lang() == Lang::En
}

/// The language at start: English where nobody reads the words (a test, the session server), and otherwise what the settings file and the system say.
fn start() -> Lang {
    if cfg!(any(test, test_support)) || !crate::flavour::has_window() {
        return Lang::En;
    }
    decide(crate::config::language_chosen(), &system_languages(), std::env::var_os("CURSIO_SCRIPT").is_some())
}

/// What the person chose and what the system prefers, as a language: `en` and `ru` are taken as said, `auto` is the first language of the system's
/// own list (the person's order) that the window has words for, or English when it has none, and for a run that a script drives `auto` is English
/// whatever the system says.
pub fn decide(choice: Language, system: &[String], scripted: bool) -> Lang {
    match choice {
        Language::En => Lang::En,
        Language::Ru => Lang::Ru,
        Language::Auto if scripted => Lang::En,
        Language::Auto => system.iter().find_map(|tag| lang_of(tag)).unwrap_or(Lang::En),
    }
}

/// The language that a tag of the system names (`ru-RU`, `ru_RU`, `en-US`, `zh-Hans-CN`): by its first part, and none for a language that the
/// window has no words for.
fn lang_of(tag: &str) -> Option<Lang> {
    match tag.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
        "en" => Some(Lang::En),
        "ru" => Some(Lang::Ru),
        _ => None,
    }
}

/// The languages the person asked the system for, the most wanted first (none in a program that cannot ask, `host`).
fn system_languages() -> Vec<String> {
    crate::host::system_languages()
}

/// A row of a table, as the file has it (the text is still written with `\n`, `\t` and `\\`).
#[derive(Debug, PartialEq)]
pub enum Row<'a> {
    /// A text and its words.
    Words { key: &'a str, words: &'a str },
    /// A counted noun: the English one-form and the three forms (one, few, many).
    Counted { key: &'a str, forms: [&'a str; 3] },
    /// A line that is neither: not two columns and not four, or a column with nothing in it.
    Bad,
}

/// The rows of a table with the number of the line each stands on: a line that is empty or begins with `#` is no row.
pub fn rows(data: &str) -> Vec<(usize, Row<'_>)> {
    let mut out = Vec::new();
    for (at, text) in data.lines().enumerate() {
        if text.trim().is_empty() || text.starts_with('#') {
            continue;
        }
        let columns: Vec<&str> = text.split('\t').collect();
        let row = match columns[..] {
            _ if columns.iter().any(|column| column.trim().is_empty()) => Row::Bad,
            [key, words] => Row::Words { key, words },
            [key, one, few, many] => Row::Counted { key, forms: [one, few, many] },
            _ => Row::Bad,
        };
        out.push((at + 1, row));
    }
    out
}

/// A text of a table with `\n`, `\t` and `\\` made what they say.
pub fn unescape(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut chars = written.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The texts of one language, kept for as long as the program runs.
struct Table {
    words: HashMap<&'static str, &'static str>,
    counted: HashMap<&'static str, [&'static str; 3]>,
}

impl Table {
    fn of(data: &'static str) -> Table {
        // A text with an escape in it is made once and kept (the table is read once and lives as long as the program does).
        let keep = |written: &'static str| -> &'static str {
            if written.contains('\\') { Box::leak(unescape(written).into_boxed_str()) } else { written }
        };
        let mut table = Table { words: HashMap::new(), counted: HashMap::new() };
        for (_, row) in rows(data) {
            match row {
                Row::Words { key, words } => {
                    table.words.insert(keep(key), keep(words));
                }
                Row::Counted { key, forms: [one, few, many] } => {
                    table.counted.insert(keep(key), [keep(one), keep(few), keep(many)]);
                }
                Row::Bad => {}
            }
        }
        table
    }
}

/// The table of the language this window speaks, or none for English (which is the code's own text).
fn table() -> Option<&'static Table> {
    table_for(lang())
}

fn table_for(language: Lang) -> Option<&'static Table> {
    static RU_TABLE: OnceLock<Table> = OnceLock::new();
    match language {
        Lang::En => None,
        Lang::Ru => Some(RU_TABLE.get_or_init(|| Table::of(russian()))),
    }
}

/// The text in the language of the window: its row of the table, or the text itself when there is none.
pub fn text(key: &'static str) -> &'static str {
    text_for(lang(), key)
}

/// A spoken exchange can use a different language from the window.
pub fn text_for(language: Lang, key: &'static str) -> &'static str {
    text_in(table_for(language), key)
}

fn text_in(table: Option<&Table>, key: &'static str) -> &'static str {
    table.and_then(|table| table.words.get(key)).copied().unwrap_or(key)
}

/// The letters and digits of a text as a name, whatever language the window speaks: the table that `i18n::source` reads the English of a text from is made
/// of these names, and asking `source` for them from there would ask it about itself.
pub fn letters_of(label: &str, instead: impl FnOnce() -> String) -> String {
    let slug: String = label
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '-' })
        .collect();
    let slug = slug.trim_matches('-');
    if slug.is_empty() { instead() } else { slug.to_string() }
}

/// The English that a text on the screen was asked for with, when the window speaks another language and the text is the table's word for it. The names that scripts and tests press a
/// control by are made of the English (`probe::slug`), so they do not change with the language of the window. A text that is no word of the table, or that more than one English text is
/// told by, is its own source, unless those English texts make one name (`Split Down` and `Split down` are told by one Russian text, and the name of both is `split-down`): then the first
/// of them in the order of the letters is the source. In an English window every text is.
pub fn source(shown: &str) -> &str {
    let Some(table) = table() else { return shown };
    if let Some(english) = spoken().lock().ok().and_then(|told| told.get(shown).copied()) {
        return english;
    }
    static BACK: OnceLock<HashMap<&'static str, Option<&'static str>>> = OnceLock::new();
    BACK.get_or_init(|| back_of(table)).get(shown).copied().flatten().unwrap_or(shown)
}

/// A sentence that was made with a value in it (`Rule of composer.line`, from the row `Rule of {place}`) is no word of the table, so `source` cannot find the English of it by its
/// words: the place that makes one says it here, once, with the English that the same sentence is in an English window, and `source` gives that English back.
pub fn spoken_as(shown: &'static str, english: &'static str) {
    if shown != english
        && let Ok(mut told) = spoken().lock()
    {
        told.insert(shown, english);
    }
}

/// What `spoken_as` was told, for the whole run of the program.
fn spoken() -> &'static std::sync::Mutex<HashMap<&'static str, &'static str>> {
    static SPOKEN: OnceLock<std::sync::Mutex<HashMap<&'static str, &'static str>>> = OnceLock::new();
    SPOKEN.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// For each text of a table, the English that it is told by: none where it is the word of more than one English text that do not make one name.
fn back_of(table: &Table) -> HashMap<&'static str, Option<&'static str>> {
    let name = |english: &str| letters_of(english, String::new);
    let mut rows: Vec<(&'static str, &'static str)> = table.words.iter().map(|(&key, &words)| (key, words)).collect();
    // The order of the letters, so that the same English text comes first on every run.
    rows.sort_unstable();
    let mut back: HashMap<&'static str, Option<&'static str>> = HashMap::new();
    for (key, words) in rows {
        back.entry(words)
            .and_modify(|taken| {
                if taken.is_some_and(|first| name(first) != name(key)) {
                    *taken = None;
                }
            })
            .or_insert(Some(key));
    }
    back
}

/// A text with its holes filled, in the words of the table for another language: the values come in the order a `{}` takes them, by their number
/// (`{0}`) or by their name (`{name}`). Where the table's words cannot be filled (a hole with a spec, a value that was not given) the English text is
/// filled in their place, and where that cannot be either the English text is given as it stands: a line is never lost.
pub fn told(key: &'static str, places: &[&dyn Display], names: &[(&str, &dyn Display)]) -> String {
    told_in(table(), key, places, names)
}

/// A spoken reply follows the call language without changing the language of any window.
pub fn spoken_reply(tag: &str, key: &'static str, names: &[(&str, &dyn Display)]) -> String {
    told_in(table_for(lang_of(tag).unwrap_or_else(lang)), key, &[], names)
}

fn told_in(table: Option<&Table>, key: &'static str, places: &[&dyn Display], names: &[(&str, &dyn Display)]) -> String {
    render(text_in(table, key), places, names).or_else(|| render(key, places, names)).unwrap_or_else(|| key.to_string())
}

/// A count as the number that the forms of a counted noun are picked by (a count that is below nothing, as a negative number is, is none).
pub fn count_of(n: impl TryInto<u64>) -> u64 {
    n.try_into().unwrap_or(0)
}

/// A number with its thousands told apart the way a language writes them: `1,234` in English, and in Russian the groups are set apart by a no-break space, so that a count
/// is never broken in two at the end of a line. `diff::thousands` is this for the language of the window, and is the one way the window writes a count.
pub fn grouped(lang: Lang, number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            out.push(match lang {
                Lang::En => ',',
                Lang::Ru => '\u{a0}',
            });
        }
        out.push(digit);
    }
    out
}

/// Which form of a counted noun a count takes in a language: 0 is the first (one), 1 the second (few), 2 the third (many). English has two of
/// them (1 and the rest); Russian three (1, 21, 101 ...; 2 to 4, 22 to 24 ...; 0, 5 to 20, 25 ... and every 11 to 14).
pub fn form(lang: Lang, n: u64) -> usize {
    match lang {
        Lang::En => {
            if n == 1 {
                0
            } else {
                2
            }
        }
        Lang::Ru => {
            let (tens, ones) = (n % 100, n % 10);
            if ones == 1 && tens != 11 {
                0
            } else if (2..=4).contains(&ones) && !(12..=14).contains(&tens) {
                1
            } else {
                2
            }
        }
    }
}

/// A counted noun, with the count as the hole `{n}` and any other holes by name (`tr_n!`).
pub fn counted(n: u64, one: &'static str, few: &'static str, many: &'static str, names: &[(&str, &dyn Display)]) -> String {
    counted_in(table(), lang(), n, [one, few, many], names)
}

fn counted_in(table: Option<&Table>, lang: Lang, n: u64, written: [&'static str; 3], names: &[(&str, &dyn Display)]) -> String {
    // A row of the table is found by the English one-form; the forms the code wrote are English and are read by the English rule.
    let said = table.and_then(|table| table.counted.get(written[0])).map(|forms| forms[form(lang, n)]);
    let template = said.unwrap_or(written[form(Lang::En, n)]);
    // The names the caller gave come first and the plain count last, for `render` takes the first name that matches: a caller that says the number its own way
    // (`n = at_least(count, cut)`: `3,000+ files`) is heard, and the count only picks the form. A count that is not named is said as every count of the window is,
    // with its thousands told apart (`diff::thousands`: `1,234 lines`, `1 234` in Russian), so that a place that forgot to name it does not write `1234`.
    let said = grouped(lang, usize::try_from(n).unwrap_or(usize::MAX));
    let count: &dyn Display = &said;
    let mut all: Vec<(&str, &dyn Display)> = names.to_vec();
    all.push(("n", count));
    render(template, &[], &all).unwrap_or_else(|| template.to_string())
}

/// A format text with its holes filled, or none when it cannot be: a hole that is a spec (`{x:>3}`), a value that was not given, a brace that is
/// none of `{{`, `}}` and a hole. What `format!` does for a hole with no spec, and nothing else.
pub fn render(template: &str, places: &[&dyn Display], names: &[(&str, &dyn Display)]) -> Option<String> {
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        if tail.starts_with('}') {
            return None;
        }
        let close = tail.find('}')?;
        let hole = &tail[1..close];
        let value: &dyn Display = if hole.is_empty() {
            next += 1;
            *places.get(next - 1)?
        } else if hole.chars().all(|ch| ch.is_ascii_digit()) {
            *places.get(hole.parse::<usize>().ok()?)?
        } else if hole.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
            names.iter().find(|(name, _)| *name == hole)?.1
        } else {
            return None;
        };
        write!(out, "{value}").ok()?;
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// The language a test asks one window to speak.
#[cfg(any(test, test_support))]
pub mod forced {
    use super::Lang;
    use std::cell::Cell;

    thread_local! {
        static FORCED: Cell<Option<Lang>> = const { Cell::new(None) };
    }

    pub(super) fn get() -> Option<Lang> {
        FORCED.with(Cell::get)
    }

    /// Gives the language back that was spoken before, also when an assertion fails (a flag that a test leaves turned is a fault of the next one).
    pub struct Speaking(Option<Lang>);

    impl Drop for Speaking {
        fn drop(&mut self) {
            FORCED.with(|forced| forced.set(self.0));
        }
    }

    /// This thread, which is a test's own and the one its windows draw on, speaks `lang` until the guard is dropped.
    pub fn speak(lang: Lang) -> Speaking {
        Speaking(FORCED.with(|forced| forced.replace(Some(lang))))
    }
}

#[cfg(test)]
#[path = "i18n/fold_words_tests.rs"]
mod fold_words_tests;

/// A language that is asked for while it is being chosen, which a settings file that cannot be read does, and the window that did not open then.
#[cfg(test)]
#[path = "i18n/choosing_tests.rs"]
mod choosing_tests;

/// How the count of a counted noun is written when the caller does not name it: with its thousands told apart, in each language.
#[cfg(test)]
#[path = "i18n/count_tests.rs"]
mod count_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A table in the shape of the file, with stand-in words (a bracket and the English text) so that no letter of another alphabet is in the code.
    const DATA: &str = "# a comment\n\nOpen\t[ru] Open\n\
        {n} file\t[one] {n} file\t[few] {n} file\t[many] {n} file\n\
        Back to {name}\t[ru] {name} is where it goes back to\n\
        Two {} and {}\t[ru] {1} then {0}\n\
        A line\\nof two\t[ru] two\\tcolumns\\\\\n";

    fn stand_in() -> Table {
        Table::of(DATA)
    }

    #[test]
    fn a_row_has_two_columns_or_four_and_a_comment_or_a_blank_line_is_none() {
        let read = rows(DATA);
        assert_eq!(read.len(), 5);
        assert_eq!(read[0], (3, Row::Words { key: "Open", words: "[ru] Open" }));
        assert!(matches!(read[1], (4, Row::Counted { key: "{n} file", .. })));
        for bad in ["only one column", "a\tb\tc", "a\t\tc\td", "a\t", "\tb"] {
            assert_eq!(rows(bad), [(1, Row::Bad)], "{bad:?}");
        }
        assert!(rows("  \n# note\n").is_empty());
    }

    #[test]
    fn the_escapes_of_a_table_are_made_what_they_say() {
        assert_eq!(unescape(r"one\ntwo\tthree\\four"), "one\ntwo\tthree\\four");
        assert_eq!(unescape(r"a \q b"), "a \\q b", "an escape that is none is left as written");
        assert_eq!(unescape("end\\"), "end\\");
        let table = stand_in();
        assert_eq!(text_in(Some(&table), "A line\nof two"), "[ru] two\tcolumns\\");
    }

    #[test]
    fn a_text_with_no_row_is_the_text_itself_and_english_asks_no_table() {
        let table = stand_in();
        assert_eq!(text_in(Some(&table), "Open"), "[ru] Open");
        assert_eq!(text_in(Some(&table), "Close"), "Close");
        assert_eq!(text_in(None, "Open"), "Open");
    }

    #[test]
    fn the_holes_of_a_text_are_filled_by_place_by_number_and_by_name() {
        let (a, b): (&dyn Display, &dyn Display) = (&"first", &2);
        let table = stand_in();
        assert_eq!(told_in(Some(&table), "Back to {name}", &[], &[("name", a)]), "[ru] first is where it goes back to");
        assert_eq!(told_in(Some(&table), "Two {} and {}", &[a, b], &[]), "[ru] 2 then first", "{{1}} and {{0}} are the second and the first");
        assert_eq!(told_in(None, "Two {} and {}", &[a, b], &[]), "Two first and 2");
        assert_eq!(told_in(Some(&table), "Open {} now", &[a], &[]), "Open first now", "a text with no row is filled as it is written");
    }

    #[test]
    fn a_text_that_cannot_be_filled_is_given_as_it_stands() {
        let a: &dyn Display = &"x";
        assert_eq!(told_in(None, "Missing {name}", &[], &[]), "Missing {name}");
        assert_eq!(told_in(None, "Spec {:>3}", &[a], &[]), "Spec {:>3}", "a hole with a spec is not made here");
        assert_eq!(told_in(None, "Stray }", &[], &[]), "Stray }");
        assert_eq!(render("Braces {{}} and {}", &[a], &[]).as_deref(), Some("Braces {} and x"));
        assert_eq!(render("Too few {} {}", &[a], &[]), None);
        assert_eq!(render("Named {a_1} {a_1}", &[], &[("a_1", a)]).as_deref(), Some("Named x x"));
    }

    #[test]
    fn a_counted_noun_takes_the_form_of_its_count_in_each_language() {
        let table = stand_in();
        let written = ["{n} file", "{n} files", "{n} files"];
        assert_eq!(counted_in(None, Lang::En, 1, written, &[]), "1 file");
        assert_eq!(counted_in(None, Lang::En, 0, written, &[]), "0 files");
        assert_eq!(counted_in(None, Lang::En, 2, written, &[]), "2 files");
        assert_eq!(counted_in(Some(&table), Lang::Ru, 1, written, &[]), "[one] 1 file");
        assert_eq!(counted_in(Some(&table), Lang::Ru, 3, written, &[]), "[few] 3 file");
        assert_eq!(counted_in(Some(&table), Lang::Ru, 11, written, &[]), "[many] 11 file");
        assert_eq!(counted_in(Some(&table), Lang::Ru, 22, written, &[]), "[few] 22 file");
        // A noun with no row is said in English, by the English rule, whatever the language is.
        let other = ["{n} tab", "{n} tabs", "{n} tabs"];
        assert_eq!(counted_in(Some(&table), Lang::Ru, 3, other, &[]), "3 tabs");
        assert_eq!(counted_in(Some(&table), Lang::Ru, 1, other, &[]), "1 tab");
    }

    #[test]
    fn a_counted_noun_may_have_holes_of_its_own() {
        let name: &dyn Display = &"Codex";
        assert_eq!(counted_in(None, Lang::En, 2, ["{n} of {name}", "{n} of {name}", "{n} of {name}"], &[("name", name)]), "2 of Codex");
    }

    #[test]
    fn a_number_that_the_caller_names_is_said_in_place_of_the_count_and_the_count_only_picks_the_form() {
        let thousands: &dyn Display = &"1,234";
        let written = ["{n} line", "{n} lines", "{n} lines"];
        assert_eq!(counted_in(None, Lang::En, 1234, written, &[("n", thousands)]), "1,234 lines");
        // The count still decides the form, whatever the named number says.
        let word: &dyn Display = &"one";
        assert_eq!(counted_in(None, Lang::En, 1, written, &[("n", word)]), "one line");
        assert_eq!(counted_in(None, Lang::En, 2, written, &[("n", word)]), "one lines");
        // The macro passes the name on in the same way. Mended to the new fact: a count that is not named is said with its thousands told apart, as every count of the window is.
        assert_eq!(tr_n!(1234, "{n} line", "{n} lines", n = "1,234"), "1,234 lines");
        assert_eq!(tr_n!(1234, "{n} line", "{n} lines"), "1,234 lines");
    }

    #[test]
    fn the_russian_forms_of_a_count_are_one_few_and_many() {
        let at = |n: u64| form(Lang::Ru, n);
        for n in [1, 21, 31, 101, 121, 1001] {
            assert_eq!(at(n), 0, "{n}");
        }
        for n in [2, 3, 4, 22, 23, 24, 32, 102, 104, 1002] {
            assert_eq!(at(n), 1, "{n}");
        }
        for n in [0, 5, 6, 9, 10, 11, 12, 13, 14, 15, 19, 20, 25, 30, 100, 111, 112, 113, 114, 211] {
            assert_eq!(at(n), 2, "{n}");
        }
        assert_eq!([0, 1, 2, 5, 21].map(|n| form(Lang::En, n)), [2, 0, 2, 2, 2]);
    }

    #[test]
    fn a_count_that_is_below_nothing_is_none() {
        assert_eq!(count_of(3usize), 3);
        assert_eq!(count_of(-4i32), 0);
        assert_eq!(count_of(7u8), 7);
    }

    #[test]
    fn the_system_languages_are_read_in_the_order_of_the_person_and_by_their_first_part() {
        let tags = |tags: &[&str]| -> Vec<String> { tags.iter().map(|tag| tag.to_string()).collect() };
        assert_eq!(decide(Language::Auto, &tags(&["ru-RU", "en-US"]), false), Lang::Ru);
        assert_eq!(decide(Language::Auto, &tags(&["en-GB", "ru"]), false), Lang::En);
        assert_eq!(decide(Language::Auto, &tags(&["de-DE", "ru_RU"]), false), Lang::Ru, "the first language that the window has words for");
        assert_eq!(decide(Language::Auto, &tags(&["de-DE", "fr"]), false), Lang::En, "none of them is one: English");
        assert_eq!(decide(Language::Auto, &[], false), Lang::En);
        assert_eq!(decide(Language::Auto, &tags(&["RU-ru"]), false), Lang::Ru, "a tag is read in any case");
    }

    #[test]
    fn a_chosen_language_is_taken_as_said_and_a_script_has_english_for_auto() {
        let russian = vec!["ru-RU".to_string()];
        assert_eq!(decide(Language::En, &russian, false), Lang::En);
        assert_eq!(decide(Language::Ru, &[], false), Lang::Ru);
        assert_eq!(decide(Language::Auto, &russian, true), Lang::En, "a scripted run does not follow the system");
        assert_eq!(decide(Language::Ru, &[], true), Lang::Ru, "a script that names the language gets it");
    }

    #[test]
    fn a_test_speaks_english_and_a_guard_gives_the_language_back() {
        assert_eq!(lang(), Lang::En);
        assert!(english());
        {
            let _speaking = forced::speak(Lang::Ru);
            assert_eq!(lang(), Lang::Ru);
            {
                let _again = forced::speak(Lang::En);
                assert_eq!(lang(), Lang::En);
            }
            assert_eq!(lang(), Lang::Ru, "the guard that ends gives back what it found");
        }
        assert_eq!(lang(), Lang::En);
    }

    #[test]
    fn the_macros_are_the_text_in_english_and_make_the_text_that_format_makes() {
        let (name, count) = ("Codex", 3);
        assert_eq!(tr!("Open"), "Open");
        assert_eq!(tr_f!("Open {name}", name = name), "Open Codex");
        assert_eq!(tr_f!("{} of {}", count, name), "3 of Codex");
        assert_eq!(tr_f!("{1} of {0}, {n} left", count, name, n = count + 1), "Codex of 3, 4 left");
        assert_eq!(tr_f!("No holes at all"), "No holes at all");
        assert_eq!(tr_n!(1, "{n} agent", "{n} agents"), "1 agent");
        assert_eq!(tr_n!(count, "{n} agent", "{n} agents"), "3 agents");
        assert_eq!(tr_n!(count, "{n} agent", "{n} agents", "{n} agents"), "3 agents");
        assert_eq!(tr_n!(2usize, "{n} of {name}", "{n} of {name}", name = name), "2 of Codex");
        const KEPT: &str = tr_const!("Kept in a const");
        assert_eq!(tr!(KEPT), "Kept in a const");
    }

    #[cfg(feature = "gui")]
    #[test]
    fn the_source_of_a_shown_word_is_the_english_it_was_asked_for_with_and_a_text_with_no_word_is_its_own() {
        assert_eq!(source("Всегда"), "Всегда", "an English window has no other source than the text");
        let _speaking = forced::speak(Lang::Ru);
        assert_eq!(tr!("Always"), "Всегда");
        assert_eq!(source("Всегда"), "Always", "the Russian word goes back to the English of its row");
        assert_eq!(source("Always"), "Always", "a text that is no word of the table is its own source");
        assert_eq!(source("Left over, with no row"), "Left over, with no row");
    }

    #[cfg(feature = "gui")]
    #[test]
    fn a_sentence_with_a_value_in_it_is_told_back_by_the_place_that_made_it_and_no_other_is() {
        spoken_as("Правило composer.line", "Rule of composer.line");
        assert_eq!(source("Правило composer.line"), "Правило composer.line", "an English window has no other source than the text");
        let _speaking = forced::speak(Lang::Ru);
        assert_eq!(source("Правило composer.line"), "Rule of composer.line");
        assert_eq!(source("Правило pane.chip"), "Правило pane.chip", "a sentence that nobody told is its own source");
    }

    #[cfg(feature = "gui")]
    #[test]
    fn two_english_texts_that_make_one_name_have_one_source_and_two_that_make_two_names_have_none() {
        let table = Table::of("Split Down\tРазделить вниз\nSplit down\tРазделить вниз\nOpen in {}\tОткрыть в {}\nOpen with {}\tОткрыть в {}\nAlways\tВсегда\n");
        let back = back_of(&table);
        assert_eq!(back["Всегда"], Some("Always"));
        assert_eq!(back["Разделить вниз"], Some("Split Down"), "the first in the order of the letters, and either one makes the name `split-down`");
        assert_eq!(back["Открыть в {}"], None, "`open-in` and `open-with` are two names, and neither is the source");
    }

    #[test]
    fn a_value_of_the_macros_is_made_once() {
        let mut made = 0;
        let mut once = || {
            made += 1;
            made
        };
        assert_eq!(tr_f!("{} and {n}", once(), n = once()), "1 and 2");
        assert_eq!(made, 2);
    }

    #[test]
    fn russian_is_read_from_the_file_and_the_macros_follow_it() {
        let _speaking = forced::speak(Lang::Ru);
        // `Continue` and the counted `{n} agent` are rows of the Welcome's words.
        assert_ne!(tr!("Continue"), "Continue");
        assert_eq!(tr!("A text that no table has"), "A text that no table has");
        let (one, few, many) = (tr_n!(1, "{n} agent", "{n} agents"), tr_n!(3, "{n} agent", "{n} agents"), tr_n!(5, "{n} agent", "{n} agents"));
        assert!(one.starts_with("1 ") && few.starts_with("3 ") && many.starts_with("5 "), "{one} {few} {many}");
        assert!(one != few && few != many, "three forms: {one} {few} {many}");
        assert_eq!(tr_n!(21, "{n} agent", "{n} agents"), one.replacen('1', "21", 1));
    }
}
