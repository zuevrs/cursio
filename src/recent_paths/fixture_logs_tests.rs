//! Histories of commands that a generator makes the way that a person's work makes them: a few folders, several ways to name a place from each (`src/main.rs`, `./Cargo.toml`, `../lib/Cargo.toml`, `~/notes/today.md`, a
//! whole path, a name with a blank in it), each in the quotes that its name needs, in a few kinds of command; the same places come again and again, and some of them are no longer on the disk. What the list of recent paths
//! must hold is worked out here again from what each line was made to name, and set beside what it holds. Then the same history is read with a disk that has everything, so that a word that is read as a path and is none (an
//! option, a bare name, a variable, a pattern, a second command) shows as a path that nobody named. The record is the real one, in memory (`typeahead::Log`), so a line that its rules leave out is not in the history.

use super::*;
use crate::testkit::{spelled_as_unix, whole};
use crate::typeahead::Log;
use std::cell::RefCell;

/// The home folder of the fixtures, written from the root as a Unix writes a path.
pub(super) const HOME: &str = "/Users/me";

/// What is on the disk of the fixtures.
pub(super) const DISK: &[&str] = &[
    "/Users/me",
    "/Users/me/work",
    "/Users/me/work/app",
    "/Users/me/work/app/src",
    "/Users/me/work/app/src/main.rs",
    "/Users/me/work/app/Cargo.toml",
    "/Users/me/work/app/My Docs",
    "/Users/me/work/app/My Docs/plan v2.md",
    "/Users/me/work/lib",
    "/Users/me/work/lib/Cargo.toml",
    "/Users/me/notes",
    "/Users/me/notes/today.md",
    "/tmp",
    "/tmp/out.log",
];

const APP: &str = "/Users/me/work/app";
const SRC: &str = "/Users/me/work/app/src";
const LIB: &str = "/Users/me/work/lib";
const WORK: &str = "/Users/me/work";
const TMP: &str = "/tmp";

/// A way of naming a place, from the folder that the command is run in.
struct Way {
    from: &'static str,
    /// What is typed. A text that begins with `/` is a whole path, spelled for the system that runs the test (`whole`).
    text: &'static str,
    /// The place that it names, written as a Unix writes it; none where the text names no place.
    names: Option<&'static str>,
}

const fn names(from: &'static str, text: &'static str, place: &'static str) -> Way {
    Way { from, text, names: Some(place) }
}

const fn none(from: &'static str, text: &'static str) -> Way {
    Way { from, text, names: None }
}

const WAYS: &[Way] = &[
    names(APP, "src/main.rs", "/Users/me/work/app/src/main.rs"),
    names(APP, "./Cargo.toml", "/Users/me/work/app/Cargo.toml"),
    names(SRC, "../Cargo.toml", "/Users/me/work/app/Cargo.toml"),
    names(APP, "../lib/Cargo.toml", "/Users/me/work/lib/Cargo.toml"),
    names(APP, "My Docs/plan v2.md", "/Users/me/work/app/My Docs/plan v2.md"),
    names(TMP, "~/notes/today.md", "/Users/me/notes/today.md"),
    names(TMP, "~/work/app/src", "/Users/me/work/app/src"),
    names(WORK, "app/src/main.rs", "/Users/me/work/app/src/main.rs"),
    names(LIB, "/tmp/out.log", "/tmp/out.log"),
    names(APP, "Cargo.toml", "/Users/me/work/app/Cargo.toml"),
    names(LIB, ".", "/Users/me/work/lib"),
    names(SRC, "..", "/Users/me/work/app"),
    names(TMP, "~", "/Users/me"),
    names(APP, "../../notes/today.md", "/Users/me/notes/today.md"),
    names(APP, "gone/old.txt", "/Users/me/work/app/gone/old.txt"),
    names(LIB, "/Users/me/work/lib/gone.md", "/Users/me/work/lib/gone.md"),
    // Words that name no place, bare: a program, an option, a bare name, a variable, a pattern, a pipe, a second command.
    none(APP, "build"),
    none(APP, "cargo"),
    none(APP, "--release"),
    none(APP, "-C"),
    none(APP, "-"),
    none(APP, "$HOME/x"),
    none(APP, "$(pwd)/x"),
    none(APP, "*.rs"),
    none(APP, "src/*.rs"),
    none(APP, "x/{a,b}"),
    none(APP, "a|b/c"),
    none(APP, "a;b/c"),
    none(APP, "a/b?"),
    none(APP, "a/[ab]"),
    none(APP, "2>&1"),
    none(APP, "&&"),
    none(APP, "~root/x"),
    none(APP, "--manifest-path"),
    none(APP, "--out="),
];

/// How a text is written in a line.
#[derive(Clone, Copy)]
enum Quotes {
    Bare,
    Single,
    Double,
}

impl Quotes {
    /// The text as a word of a line, or none where a bare word cannot hold it (a blank).
    fn spell(self, text: &str) -> Option<String> {
        let text = if text.starts_with('/') { whole(text) } else { text.to_string() };
        match self {
            Quotes::Bare if text.contains(char::is_whitespace) => None,
            Quotes::Bare => Some(text),
            Quotes::Single => Some(format!("'{text}'")),
            Quotes::Double => Some(format!("\"{text}\"")),
        }
    }
}

/// The commands that a way is put in, and what each names besides it (after it, in the order of the words). `{}` is the word, `{tmp}` a whole path.
const TEMPLATES: &[(&str, &[&str])] = &[
    ("vim {}", &[]),
    ("cat {} > {tmp}", &["/tmp/out.log"]),
    ("cargo test --release --manifest-path={}", &[]),
    ("git -C {} status", &[]),
    ("ls -la {} | head -5", &[]),
    ("echo build {} done", &[]),
];

/// One command of a generated history.
pub(super) struct Made {
    /// The folder it was run in, written as a Unix writes it.
    pub(super) folder: &'static str,
    pub(super) line: String,
    /// The places that the line names, in the order of its words and written as a Unix writes them; the folder is not among them.
    pub(super) names: Vec<String>,
}

/// The items in a fixed order that looks like none, the same on every system: a generator of numbers that is written out here and not asked of the machine.
fn shuffled<T>(mut items: Vec<T>) -> Vec<T> {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    for at in (1..items.len()).rev() {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        items.swap(at, (seed >> 33) as usize % (at + 1));
    }
    items
}

/// Every way in each of the quotes that can hold it, in a command that is taken in turn, and the whole put in an order that follows nothing.
pub(super) fn history() -> Vec<Made> {
    let mut made = Vec::new();
    let mut turn = 0;
    for way in WAYS {
        let styles: &[Quotes] = if way.names.is_some() { &[Quotes::Bare, Quotes::Single, Quotes::Double] } else { &[Quotes::Bare] };
        for style in styles {
            let Some(word) = style.spell(way.text) else { continue };
            let (template, besides) = TEMPLATES[turn % TEMPLATES.len()];
            turn += 1;
            let line = template.replace("{tmp}", &whole("/tmp/out.log")).replace("{}", &word);
            let named = way.names.into_iter().chain(besides.iter().copied()).map(str::to_string).collect();
            made.push(Made { folder: way.from, line, names: named });
        }
    }
    shuffled(made)
}

/// The history as the record of the commands keeps it, the first run the oldest.
pub(super) fn recorded(history: &[Made]) -> Log {
    let log = Log::in_memory();
    for (number, made) in history.iter().enumerate() {
        assert!(log.note(1_000 + number as u64, &whole(made.folder), &made.line, Some(0)), "the record keeps the line {:?}", made.line);
    }
    log
}

/// The paths of a list, said as a Unix says them.
pub(super) fn shown(list: &[PathBuf]) -> Vec<String> {
    list.iter().map(|path| spelled_as_unix(&path.display().to_string())).collect()
}

/// The list that a history must make: the newest run first, for each the places that its line names in the order of its words and then its folder, each once, and those that `there` says are on the disk.
fn expected(history: &[Made], there: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for made in history.iter().rev() {
        for place in made.names.iter().map(String::as_str).chain(std::iter::once(made.folder)) {
            if there(place) && !list.iter().any(|known| known == place) {
                list.push(place.to_string());
            }
        }
    }
    list.truncate(MOST);
    list
}

fn on_the_disk(place: &str) -> bool {
    DISK.contains(&place)
}

#[test]
fn a_generated_history_makes_the_list_that_each_line_was_made_to_name_newest_first_and_only_what_is_on_the_disk() {
    let history = history();
    assert!(history.len() > 60, "the generator makes a history that is long enough to mean something: {}", history.len());
    let log = recorded(&history);
    let (runs, home) = (log.runs(), PathBuf::from(whole(HOME)));
    let there = |path: &Path| on_the_disk(&spelled_as_unix(&path.display().to_string()));
    let found = shown(&recent(&Sources { panes: &[], runs: &runs, home: Some(&home) }, &there));
    assert_eq!(found, expected(&history, &on_the_disk));
    assert!(found.len() > 10, "most of the places of the fixtures are named: {found:?}");
    assert!(!found.iter().any(|place| place.contains("gone")), "a place that is not on the disk is not listed: {found:?}");
}

#[test]
fn the_same_history_with_a_disk_that_has_everything_lists_only_what_a_line_names_and_no_word_that_is_none() {
    let history = history();
    let log = recorded(&history);
    let (runs, home) = (log.runs(), PathBuf::from(whole(HOME)));
    let found = shown(&recent(&Sources { panes: &[], runs: &runs, home: Some(&home) }, &|_| true));
    let want = expected(&history, &|_| true);
    assert_eq!(found, want);
    assert!(found.iter().any(|place| place.contains("gone")), "what is no longer on the disk is listed when the disk says it is there: {found:?}");
}

#[test]
fn the_disk_is_asked_once_for_a_place_and_only_about_what_the_candidates_name_and_the_two_steps_of_the_window_make_the_same_list() {
    let history = history();
    let log = recorded(&history);
    let (runs, home) = (log.runs(), PathBuf::from(whole(HOME)));
    let sources = Sources { panes: &[], runs: &runs, home: Some(&home) };
    let there = |path: &Path| on_the_disk(&spelled_as_unix(&path.display().to_string()));
    let asked = RefCell::new(Vec::new());
    let counting = |path: &Path| {
        asked.borrow_mut().push(path.to_path_buf());
        there(path)
    };
    let direct = recent(&sources, &counting);
    let asked = asked.into_inner();
    let mut once = asked.clone();
    once.sort();
    once.dedup();
    assert_eq!(asked.len(), once.len(), "a place is asked about once however many lines name it: {asked:?}");
    // The window asks the disk about all the candidates together and makes the list from what the disk said (`seen::Seen`): the same list, and nothing asked that the candidates had not named.
    let candidates = candidates(&sources);
    assert!(asked.iter().all(|path| candidates.contains(path)), "every place that the list asks about is a candidate");
    let said: HashSet<PathBuf> = candidates.into_iter().filter(|path| there(path)).collect();
    assert_eq!(shown(&recent(&sources, &|path: &Path| said.contains(path))), shown(&direct));
}

/// What a word is, bare and in quotes, from a folder that is whole: the place it names written as a Unix writes it, or none.
fn named(word: &str, quoted: bool) -> Option<String> {
    let (folder, home) = (PathBuf::from(whole(APP)), PathBuf::from(whole(HOME)));
    path_of(word, quoted, &folder, Some(&home)).map(|path| spelled_as_unix(&path.display().to_string()))
}

#[test]
fn a_word_that_the_quotes_hold_is_a_name_and_the_same_word_bare_is_the_shells() {
    // What the quotes hold: a name with marks of the shell in it, that is a path where it is written like one.
    for (word, place) in [
        ("*.rs", "/Users/me/work/app/*.rs"),
        ("src/*.rs", "/Users/me/work/app/src/*.rs"),
        ("x/{a,b}", "/Users/me/work/app/x/{a,b}"),
        ("a|b/c", "/Users/me/work/app/a|b/c"),
        ("a;b/c", "/Users/me/work/app/a;b/c"),
        ("a/b?", "/Users/me/work/app/a/b?"),
        ("a/[ab]", "/Users/me/work/app/a/[ab]"),
        ("(old)/a.txt", "/Users/me/work/app/(old)/a.txt"),
        ("a & b/c.txt", "/Users/me/work/app/a & b/c.txt"),
    ] {
        assert_eq!(named(word, true).as_deref(), Some(place), "{word:?} held by quotes");
        assert_eq!(named(word, false), None, "{word:?} bare: a mark of the shell, which names no one path");
    }
    // The ordinary names that nothing changes: a path is the same bare and in quotes.
    for (word, place) in [
        ("src/main.rs", "/Users/me/work/app/src/main.rs"),
        ("./Cargo.toml", "/Users/me/work/app/Cargo.toml"),
        ("../lib", "/Users/me/work/lib"),
        ("~/notes/today.md", "/Users/me/notes/today.md"),
        ("~", "/Users/me"),
        ("a//b/./c/../d", "/Users/me/work/app/a/b/d"),
        ("--manifest-path=../lib/Cargo.toml", "/Users/me/work/lib/Cargo.toml"),
        ("--prefix=~/.local/x", "/Users/me/.local/x"),
    ] {
        assert_eq!(named(word, false).as_deref(), Some(place), "{word:?} bare");
        assert_eq!(named(word, true).as_deref(), Some(place), "{word:?} in quotes");
    }
    // What is none, bare and in quotes: an option, a bare name, a name of another person's folder, an option with nothing after its sign.
    for word in ["-C", "--release", "-", "build", "cargo", "~root/x", "--out=", "--out=build", "--manifest-path", ""] {
        assert_eq!(named(word, false), None, "{word:?} bare");
    }
}
