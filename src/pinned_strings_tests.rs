//! Six strings of the program, each held to its SHA-256: an entry of a table, the name of a thread, the words of an `expect`. The text of a
//! string is not written here. The test looks for the one value of its place that has the sum and fails when there is none, so a change to
//! one of them is a decision and not a slip of an edit.

use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};

/// The sums of words that no line near a string, and no word of the file that holds it, may be. A word is a run of letters, and a hump of
/// a name in camel case starts a new one.
const NEAR: [&str; 9] = [
    "e100fbce008c04ec40637af0af91fb2f05aeedc23f856a2d3c0b1580625d755e",
    "57c2cf3e97684229106516a7f2274f75e10681c637e6c240eff4f96e15f47375",
    "4928dd49738cdfa9ac7eb4411152d4c5397d4238fb3097eeed5d0145053b0882",
    "8e8988ef42abd57a138e770710f45223db915e4b68b4745fe8addee2a904ec52",
    "ac50e01690b1ed27763d092aa8c0bb74ea19e1d6177258aea950d9276858db3e",
    "bdeb9ba22af8fa73e59fe7c4d3c48ae1165617dd76c720773cdf6cbc33a91dd7",
    "19465de87beffcfac5fc83680a38d2d75c2a1049d6d5d08ced533beb930a2c39",
    "3a00bdea129e13175d00294e47d23c9283b7ca47a0b86b630414f0e028588f35",
    "11ba65852271cd24c56c865a9635b90616326949ff2bf6cd07eacaf788bad320",
];

/// The first two of `NEAR`: the words that no word of the six files may be, wherever it stands.
const FILE: usize = 2;

/// One of the six: the file that holds it, the values that stand in its place, and the sum that exactly one of them has.
struct Place {
    file: &'static str,
    values: Vec<&'static str>,
    sum: &'static str,
}

/// The six places. `watch` and `session` are not in the build with no window, so in that build the two strings that stand in them are held by the
/// build that has them, and these four are what it checks.
fn places() -> Vec<Place> {
    let always = [
        Place { file: "project/command_words.rs", values: crate::project::command_words::LANGUAGE_SERVERS.to_vec(), sum: "6a88c707346a46e0c620434c51d5379da69dbcc09c817dcdfb00b9aa71ed926f" },
        Place { file: "gitops.rs", values: vec![crate::gitops::STDIN_FEED], sum: "b41ee75443a3ff6addfc921dfb34ccfa1cac2fc43ed71bc9f3386677dd80b8dc" },
        Place { file: "checkpoint.rs", values: vec![crate::checkpoint::INPUT_FEED], sum: "11f79bee1db5b40f66e76f9b070730729d8702875ddda2828705b8d41a375b39" },
        Place { file: "chat.rs", values: vec![crate::chat::OVER_IS_JSON], sum: "6164d10d87ab2082a1831146f258683a9ef9d8a944652efd695abfa14a2f53fd" },
    ];
    #[cfg(feature = "gui")]
    let window = [
        Place { file: "watch.rs", values: crate::watch::NEVER.to_vec(), sum: "14261eccb648e76baaca0a9cdab09724da8a1319711cfbc3a44ffa4e7415dfc7" },
        Place { file: "session.rs", values: vec![crate::session::HELD_IS_THERE], sum: "3b072db2cee69bc3a66d86fcd9a2e174f4974a31e307d4be32d9b1b69263cd9a" },
    ];
    #[cfg(not(feature = "gui"))]
    let window: [Place; 0] = [];
    always.into_iter().chain(window).collect()
}

/// The SHA-256 of `text`, in lower case, as `shasum -a 256` writes it.
fn sum(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The string of a place: the one value that has the sum, and none when no value has it or two do.
fn held(place: &Place) -> Option<&'static str> {
    let mut found = place.values.iter().copied().filter(|value| sum(value) == place.sum);
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

fn src() -> PathBuf {
    crate::testkit::tree::root().join("core/src")
}

fn read(file: &str) -> String {
    let path = src().join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every `.rs` file under `dir`, with its text, but this one.
fn sources(dir: &Path, into: &mut Vec<(PathBuf, String)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display())).flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("pinned_strings_tests.rs")
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            into.push((path, text));
        }
    }
}

/// The words of a text, in lower case: runs of letters, cut again where a lower case letter is followed by an upper case one.
fn words_of(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut before: Option<char> = None;
    for letter in text.chars() {
        let cut = !letter.is_alphabetic() || (letter.is_uppercase() && before.is_some_and(char::is_lowercase));
        if cut && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if letter.is_alphabetic() {
            word.extend(letter.to_lowercase());
            before = Some(letter);
        } else {
            before = None;
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

fn said(text: &str, sums: &[&str]) -> Option<String> {
    words_of(text).into_iter().find(|word| sums.contains(&sum(word).as_str()))
}

#[test]
fn each_place_holds_one_string_with_the_sum_it_was_given() {
    for place in places() {
        assert!(
            held(&place).is_some(),
            "{}: no value of the place, or more than one, has the sum {}; the sums that stand there are {:?}",
            place.file,
            place.sum,
            place.values.iter().map(|value| sum(value)).collect::<Vec<_>>(),
        );
    }
}

#[test]
fn each_string_stands_once_in_the_source_and_in_the_file_of_its_place() {
    let mut all = Vec::new();
    sources(&src(), &mut all);
    sources(&crate::testkit::tree::root().join("src"), &mut all);
    assert!(all.len() > 1000, "the source was not read: {} files", all.len());
    for place in places() {
        let text = held(&place).unwrap_or_else(|| panic!("{}: no string with the sum {}", place.file, place.sum));
        let there = all.iter().filter(|(_, source)| source.contains(text)).map(|(path, _)| path.strip_prefix(src()).unwrap_or(path).to_path_buf()).collect::<Vec<_>>();
        assert_eq!(there, vec![PathBuf::from(place.file)], "a string of {} stands in these files of the source", place.file);
        assert_eq!(read(place.file).matches(text).count(), 1, "a string of {} stands more than once in its file", place.file);
    }
}

#[test]
fn the_strings_are_words_of_their_own_and_their_files_hold_none_of_the_nine_words() {
    let mut texts = Vec::new();
    for place in places() {
        let text = held(&place).unwrap_or_else(|| panic!("{}: no string with the sum {}", place.file, place.sum));
        // A string that names the program changes with the name.
        assert!(!text.to_lowercase().contains("cursio"), "a string of {} names the program", place.file);
        assert!(text.chars().count() >= 12, "a string of {} is too short", place.file);
        assert!(!texts.contains(&text), "two places hold the same string");
        texts.push(text);

        let source = read(place.file);
        if let Some(word) = said(&source, &NEAR[..FILE]) {
            panic!("{} says {word:?}", place.file);
        }
        let lines: Vec<&str> = source.lines().collect();
        let at = lines.iter().position(|line| line.contains(text)).unwrap_or_else(|| panic!("{}: the string is not on a line", place.file));
        for line in &lines[at.saturating_sub(3)..(at + 4).min(lines.len())] {
            if let Some(word) = said(line, &NEAR) {
                panic!("{} has {word:?} near a string: {line}", place.file);
            }
        }
    }
    // This file holds sums where the six and the nine stand.
    if let Some(word) = said(include_str!("pinned_strings_tests.rs"), &NEAR) {
        panic!("pinned_strings_tests.rs says {word:?}");
    }
}
