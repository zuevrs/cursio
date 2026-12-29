//! `?` in a glob is one character of a name, as the doc of `glob_matches` says, and not one byte of it: the matcher took a byte, so a letter of two
//! bytes was two names for `?` (`on file_changed "src/?.rs"` did not name `src/é.rs`, and `??` named `é`, b122). A character here is a code
//! point (`char`), as the `?` of a shell is: a cluster of several is several.

use super::hostile_tests::by_every_split;
use super::*;
use crate::testkit::mutate::{Rng, thread_cpu_time};
use std::time::Duration;

/// One character of each size in UTF-8 (one byte, two, three, four: a letter outside the first plane), and a Cyrillic letter, which is what a
/// person who writes Russian names a file with.
const ONE_OF_EACH: [(&str, &str); 5] = [
    ("one byte", "a"),
    ("two bytes", "\u{e9}"),
    ("two bytes, Cyrillic", "\u{44f}"),
    ("three bytes", "\u{20ac}"),
    ("four bytes", "\u{1F600}"),
];

#[test]
fn a_question_mark_is_one_character_whatever_its_size_and_two_of_them_are_two() {
    for (size, one) in ONE_OF_EACH {
        assert!(glob_matches("?", one), "? names a character of {size}");
        assert!(!glob_matches("??", one), "?? is not named by one character of {size}");
        assert!(glob_matches("src/?.rs", &format!("src/{one}.rs")), "src/?.rs names src/{one}.rs ({size})");
        assert!(!glob_matches("src/??.rs", &format!("src/{one}.rs")), "src/??.rs does not name src/{one}.rs ({size})");
        assert!(glob_matches("src/?/mod.rs", &format!("src/{one}/mod.rs")), "a folder of one character of {size}");
        for (then_size, then) in ONE_OF_EACH {
            let two = format!("{one}{then}");
            assert!(glob_matches("??", &two), "?? names {size} and then {then_size}");
            assert!(!glob_matches("?", &two), "? does not name {size} and then {then_size}");
            assert!(!glob_matches("???", &two), "??? does not name {size} and then {then_size}");
            assert!(glob_matches("a??b", &format!("a{two}b")), "a??b names a, {size}, {then_size}, b");
            assert!(!glob_matches("a?b", &format!("a{two}b")), "a?b does not name a, {size}, {then_size}, b");
        }
    }
}

#[test]
fn a_question_mark_is_never_a_slash_and_a_star_that_steps_over_a_character_does_not_leave_half_of_it_to_it() {
    assert!(!glob_matches("?", "/") && !glob_matches("a?b", "a/b") && !glob_matches("?", ""));
    for (size, one) in ONE_OF_EACH {
        assert!(!glob_matches(&format!("{one}?{one}"), &format!("{one}/{one}")), "no slash between two characters of {size}");
        for (between_size, between) in ONE_OF_EACH {
            assert!(glob_matches(&format!("{one}?{one}"), &format!("{one}{between}{one}")), "{size} around {between_size}");
        }
        // The star goes a byte at a time through the path, and a place in the middle of a character is no place for `?` to begin.
        assert!(glob_matches("*?", one) && glob_matches("?*", one) && glob_matches("*?*", one), "a star and a ?: {size}");
        assert!(!glob_matches("*??", one) && !glob_matches("??*", one) && !glob_matches("*?*?*", one), "two ? and one character of {size}");
        assert!(glob_matches("*??", &format!("{one}{one}")) && glob_matches("*?*?*", &format!("{one}{one}")), "two ? and two of {size}");
        assert!(!glob_matches("*?", &format!("{one}/")) && glob_matches("**?", &format!("{one}/{one}")), "a star stays in its name, two do not: {size}");
    }
    // A name in Russian, as a person types it into a schedule.
    assert!(glob_matches("src/??.rs", "src/\u{434}\u{43e}.rs") && !glob_matches("src/?.rs", "src/\u{434}\u{43e}.rs"));
    assert!(glob_matches("**/?.md", "docs/\u{434}\u{43e}\u{43c}/\u{44f}.md"));
}

/// Every word of up to `longest` of `symbols`, the empty one too.
fn words_of(symbols: &[&str], longest: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..longest {
        last = last.iter().flat_map(|word| symbols.iter().map(move |symbol| format!("{word}{symbol}"))).collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn every_small_glob_and_path_with_letters_of_every_size_is_named_as_the_matcher_that_reads_a_character_at_a_time_says() {
    let letters = ["a", "\u{e9}", "\u{20ac}", "\u{1F600}", "/"];
    let globs = words_of(&["a", "\u{e9}", "/", "*", "?"], 3);
    let paths = words_of(&letters, 4);
    let mut named = 0;
    for glob in &globs {
        for path in &paths {
            let answer = glob_matches(glob, path);
            named += usize::from(answer);
            assert_eq!(answer, by_every_split(glob, path), "{glob:?} against {path:?}");
        }
    }
    assert!(named > 5_000 && named < globs.len() * paths.len() - 5_000, "{named} of {} are named: the draw has both kinds", globs.len() * paths.len());
    // Longer ones, with more stars and `**`, drawn at random (the same ones on every machine).
    let (mut rng, mut named) = (Rng::new(122), 0);
    for _ in 0..40_000 {
        let glob: String = (0..rng.below(9)).map(|_| ["a", "\u{e9}", "/", "*", "**", "?", "?", "\u{20ac}"][rng.below(8)]).collect();
        let path: String = (0..rng.below(9)).map(|_| letters[rng.below(letters.len())]).collect();
        let answer = glob_matches(&glob, &path);
        named += usize::from(answer);
        assert_eq!(answer, by_every_split(&glob, &path), "{glob:?} against {path:?}");
    }
    assert!(named > 2_000 && named < 38_000, "{named} of 40000 are named: the draw has both kinds");
}

/// The seconds of this thread's own CPU that `work` takes (the wall clock of a busy machine says how busy it is).
fn cpu_of<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let begun = thread_cpu_time();
    let out = work();
    (out, thread_cpu_time().saturating_sub(begun))
}

/// A star goes a byte at a time and a `?` a character, so a path of letters of two to four bytes has places that no `?` can begin at: they are
/// failed pairs like any other, and a glob of many stars and `?` against a long path of them still costs what the two lengths make it.
#[test]
fn a_glob_of_many_stars_and_question_marks_against_a_long_path_of_wide_letters_costs_the_two_lengths() {
    const MOST_CPU: Duration = Duration::from_millis(250);
    let glob = "*?".repeat(6) + "*b";
    for wide in ["\u{e9}", "\u{20ac}", "\u{1F600}", "\u{e9}\u{20ac}\u{1F600}"] {
        for n in [20, 200, 1_000] {
            let path = wide.repeat(n);
            let (names, took) = cpu_of(|| glob_matches(&glob, &path));
            assert!(!names, "{glob:?} against {n} of {wide:?}");
            assert!(took < MOST_CPU, "{glob:?} against {n} of {wide:?} took {took:?} of this thread's CPU, and a match may take {MOST_CPU:?}");
        }
    }
    let (names, took) = cpu_of(|| glob_matches(&"*?".repeat(6), &"\u{20ac}".repeat(1_000)));
    assert!(names && took < MOST_CPU, "named: {names}, {took:?}");
}
