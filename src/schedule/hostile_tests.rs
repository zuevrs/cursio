//! The language of a schedule is typed by a person who writes Russian, and a glob names files that may be written in any script:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::hostile;
use crate::testkit::mutate::{Rng, thread_cpu_time};
use std::time::Duration;

fn said(spec: &str) {
    if let Err(error) = Spec::parse(spec) {
        assert!(error.at <= spec.chars().count() + 1, "{spec:?}: column {}", error.at);
        let _ = (error.pointed(spec), error.to_string());
    }
}

#[test]
fn a_spec_in_any_script_is_a_spec_or_an_error_that_points_into_it() {
    hostile::each_cut(0, |text, _| said(text));
    for base in [
        "every 30m",
        "daily 09:00,17:30",
        "weekdays 18:30",
        "weekly mon,thu 10:00",
        "at 2026-11-06 09:00",
        "*/15 9-17 * * mon-fri",
        "@daily",
        "on file_changed \"src/**/*.rs\" debounce 30s",
        "on agent_done \"review/builder\"",
        "on agent_failed \"review/builder\"",
    ] {
        hostile::each_splice(base, said);
    }
}

#[test]
fn a_glob_and_a_path_in_any_script_are_matched_or_not_and_the_folder_of_a_glob_is_the_start_of_it() {
    hostile::each_cut(0, |text, _| {
        for glob in [text.to_string(), format!("{text}/**/*.rs"), format!("**/{text}"), format!("src/{text}*")] {
            let _ = glob_matches(&glob, text);
            let _ = glob_matches(&glob, &format!("src/{text}/a.rs"));
            assert!(glob.starts_with(glob_folder(&glob)), "{glob:?}");
        }
    });
}

// ---- a glob of many stars is not a loop inside a loop for each star ---------------------------------------------------------------

/// What `glob_matches` was before the pairs that had failed were remembered, kept here to say what the answers are: a `*` tries every split of
/// the rest of the path, so each star is a loop inside the loop of the star before it, and a glob of n stars against a path of m letters that
/// it does not name is about m^n / n! tries. It reads a character at a time, as the doc of `glob_matches` says (b122: the matcher took a byte
/// for `?` until then, and this one did too, which is the same thing for every path that is ASCII and the one thing the rows below changed).
pub(super) fn by_every_split(glob: &str, path: &str) -> bool {
    // Where a star may stop: before each character of the path, and at its end.
    let places = || path.char_indices().map(|(at, _)| at).chain(std::iter::once(path.len()));
    let mut letters = glob.chars();
    let Some(first) = letters.next() else { return path.is_empty() };
    let rest = letters.as_str();
    match first {
        '*' if rest.starts_with('*') => {
            let rest = &rest[1..];
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            places().any(|n| by_every_split(rest, &path[n..]))
        }
        '*' => places().take_while(|&n| !path[..n].ends_with('/')).any(|n| by_every_split(rest, &path[n..])),
        _ => {
            let mut chars = path.chars();
            let took = chars.next();
            took.is_some_and(|c| (first == '?' && c != '/' || first == c) && by_every_split(rest, chars.as_str()))
        }
    }
}

#[test]
fn a_glob_names_what_it_always_named() {
    // (glob, path, whether the glob names the path). Each is asked of the matcher that tried every split as well, so that the table is what
    // the old one said and not what it was thought to say.
    let table: &[(&str, &str, bool)] = &[
        // Nothing at all.
        ("", "", true),
        ("", "a", false),
        ("a", "", false),
        // `*` is a run of a name, and a name has no slash.
        ("*", "", true),
        ("*", "abc", true),
        ("*", "a/b", false),
        ("*", "/", false),
        ("a*", "a", true),
        ("a*", "abc", true),
        ("a*", "a/b", false),
        ("*.rs", "main.rs", true),
        ("*.rs", ".rs", true),
        ("*.rs", "src/main.rs", false),
        ("*.rs", "main.rs.bak", false),
        ("src/*.rs", "src/main.rs", true),
        ("src/*.rs", "src/a/b.rs", false),
        ("a*b*c", "abc", true),
        ("a*b*c", "aXbYc", true),
        ("a*b*c", "ab", false),
        ("*/", "a/", true),
        ("*/", "/", true),
        ("*/", "a/b", false),
        // `?` is one letter of a name.
        ("?", "a", true),
        ("?", "", false),
        ("?", "/", false),
        ("??", "ab", true),
        ("??", "a", false),
        ("a?c", "abc", true),
        ("a?c", "a/c", false),
        ("*?", "a", true),
        ("*?", "", false),
        ("?*", "", false),
        // `**` is any number of folders, and `**/` none too. What follows it is read from any place of the path, slash or no slash before it.
        ("**", "", true),
        ("**", "a/b/c", true),
        ("src/**", "src/a/b", true),
        ("src/**", "src/", true),
        ("src/**", "src", false),
        ("src/**/*.rs", "src/main.rs", true),
        ("src/**/*.rs", "src/a/b/c.rs", true),
        ("src/**/*.rs", "src/a/b/c.txt", false),
        ("**/*.md", "README.md", true),
        ("**/*.md", "docs/a/README.md", true),
        ("**/", "", true),
        ("**/", "a/b", true),
        ("a**/b", "a/x/b", true),
        ("a**/b", "axb", true),
        ("a**b", "a/x/b", true),
        ("***", "a/b", true),
        ("a***", "a/b", true),
        ("/abs/dir/**", "/abs/dir/x/y", true),
        ("/abs/dir/*", "/abs/other/x", false),
        // A path with a double slash has an empty name in it.
        ("a/*/b", "a//b", true),
        ("a/**/b", "a//b", true),
        ("a//b", "a//b", true),
        ("a/b", "a//b", false),
        ("a/?/b", "a//b", false),
        // A literal that comes again.
        ("aab", "aaab", false),
        ("*aab", "aaab", true),
        ("*abab", "ababab", true),
        ("*a*a*a*b", "aaab", true),
        ("*a*a*a*b", "aaaa", false),
        ("*a*a*a*b", "baaab", true),
        // `?` is one character of the path, whatever its size in bytes. These two rows said the opposite (`?` was one BYTE, so a letter of two bytes was
        // two of them: `?` did not name it and `??` did) until b122, which is the one change of what a glob names, and only for a path that is not ASCII.
        ("?", "\u{44f}", true),
        ("??", "\u{44f}", false),
        ("\u{44f}*", "\u{44f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}", true),
    ];
    assert!(table.len() >= 30);
    for &(glob, path, names) in table {
        assert_eq!(glob_matches(glob, path), names, "{glob:?} against {path:?}");
        assert_eq!(by_every_split(glob, path), names, "the old matcher, {glob:?} against {path:?}");
    }
}

/// Every word of up to `longest` of `letters`, the empty one too.
fn every_word(letters: &[u8], longest: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..longest {
        let mut next = Vec::new();
        for word in &last {
            for &letter in letters {
                next.push(format!("{word}{}", letter as char));
            }
        }
        all.extend(next.iter().cloned());
        last = next;
    }
    all
}

#[test]
fn the_answers_are_those_of_the_matcher_that_tried_every_split_on_every_small_glob_and_path() {
    // Every glob of up to four of a letter, another, the slash and the two wildcards, against every path of up to five of the first three.
    let paths = every_word(b"ab/", 5);
    for glob in every_word(b"ab/*?", 4) {
        for path in &paths {
            assert_eq!(glob_matches(&glob, path), by_every_split(&glob, path), "{glob:?} against {path:?}");
        }
    }
    // Longer globs with more stars, drawn at random (the same ones on every machine).
    let (mut rng, mut named) = (Rng::new(56), 0);
    for _ in 0..60_000 {
        let glob: String = (0..rng.below(11)).map(|_| char::from(b"aab/**?*"[rng.below(8)])).collect();
        let path: String = (0..rng.below(15)).map(|_| char::from(b"aab/"[rng.below(4)])).collect();
        let answer = glob_matches(&glob, &path);
        named += usize::from(answer);
        assert_eq!(answer, by_every_split(&glob, &path), "{glob:?} against {path:?}");
    }
    assert!(named > 3_000 && named < 57_000, "{named} of 60000 are named: the draw has both kinds");
}

/// The seconds of this thread's own CPU that `work` takes: the wall clock of a busy machine says how busy it is and not what the matcher costs.
fn cpu_of<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let begun = thread_cpu_time();
    let out = work();
    (out, thread_cpu_time().saturating_sub(begun))
}

/// What one match may take. The matcher costs about the two lengths multiplied, which is microseconds at these sizes (a quiet machine passes
/// by a hundred times over); the one that tried every split took seconds at 40 to 60 letters and would not end at 600.
const MOST_CPU: Duration = Duration::from_millis(250);

#[test]
fn a_glob_of_many_stars_against_a_long_path_that_it_does_not_name_costs_the_two_lengths_and_not_a_loop_for_each_star() {
    // Seven stars and a last letter that the path never has, against a path of the one letter the stars are looking for: every way of
    // splitting the path in seven is tried and fails. In ascending size, so that a matcher that tries them all is stopped by the first
    // bound it breaks and not by the end of the test.
    let by_name = "*a".repeat(6) + "*b";
    let by_folder = "**/a".repeat(6) + "**/b";
    for n in [20, 40, 60, 80, 600, 4_000] {
        for (glob, path) in [(&by_name, "a".repeat(n)), (&by_folder, "a/".repeat(n / 2))] {
            let (names, took) = cpu_of(|| glob_matches(glob, &path));
            assert!(!names, "{glob:?} against {n} letters");
            assert!(took < MOST_CPU, "{glob:?} against {n} letters took {took:?} of this thread's CPU, and a match may take {MOST_CPU:?}");
        }
    }
    // And the same glob that does name the path says so as fast.
    let (names, took) = cpu_of(|| glob_matches(&"*a".repeat(6), &"a".repeat(4_000)));
    assert!(names && took < MOST_CPU, "named: {names}, {took:?}");
}