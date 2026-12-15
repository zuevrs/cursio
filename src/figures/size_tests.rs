//! A size is said one way wherever it stands: the same ladder of units at the same edges, a tenth only where the figure is under ten, never `1024 KB` or `1024.0 MB` for a size that
//! is a megabyte or a gigabyte, and in a Russian window the units and the decimal comma of Russian.

use super::*;
use crate::i18n::{self, Lang};

const KB: u64 = 1 << 10;
const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;

/// The sizes that tell the ladder apart: nothing, one, the edge of each unit and the sizes on either side of it, and the largest.
const TABLE: &[(u64, &str)] = &[
    (0, "0 B"),
    (1, "1 B"),
    (812, "812 B"),
    (1023, "1023 B"),
    (KB, "1.0 KB"),
    (KB + 1, "1.0 KB"),
    (1536, "1.5 KB"),
    (10_239, "10 KB"),
    (10 * KB, "10 KB"),
    (15 * KB, "15 KB"),
    (150_000, "146 KB"),
    (MB - 513, "1023 KB"),
    (MB - 512, "1.0 MB"),
    (MB - 1, "1.0 MB"),
    (MB, "1.0 MB"),
    (2_000_000, "1.9 MB"),
    (3 * MB + 100_000, "3.1 MB"),
    (10 * MB, "10 MB"),
    (250 * MB, "250 MB"),
    (GB - MB / 2 - 1, "1023 MB"),
    (GB - MB / 2, "1.0 GB"),
    (GB - 1, "1.0 GB"),
    (GB, "1.0 GB"),
    (5 * GB, "5.0 GB"),
    (5 * GB + 100 * MB, "5.1 GB"),
    (500 * GB, "500 GB"),
    (1 << 40, "1024 GB"),
    (u64::MAX, "17179869184 GB"),
];

#[test]
fn a_size_is_said_in_the_unit_that_it_comes_to_and_never_in_one_that_is_a_thousand_and_twenty_four_of_it() {
    for (bytes, said) in TABLE {
        assert_eq!(size_words(*bytes), *said, "{bytes} bytes");
    }
}

#[test]
fn no_size_is_said_as_a_whole_unit_of_the_one_below_it_and_a_tenth_never_says_ten() {
    // Every size from nothing to a terabyte, by steps that land on both sides of each edge: no figure of KB or MB is 1024 or more, and no tenth is `10.0`.
    let mut bytes = 0u64;
    while bytes < 1 << 40 {
        let said = size_words(bytes);
        let (figure, unit) = said.split_once(' ').unwrap();
        assert!(!said.contains("10.0") && !said.starts_with("0."), "{bytes}: {said}");
        let whole: f64 = figure.parse().unwrap();
        assert!(whole < 1024.0 || unit == "GB", "{bytes}: {said}");
        bytes += 1 + bytes / 97;
    }
    for edge in [KB, MB, GB] {
        for near in edge.saturating_sub(1024)..edge + 1024 {
            let said = size_words(near);
            assert!(!said.starts_with("1024 ") || said.ends_with(" GB"), "{near}: {said}");
        }
    }
}

#[test]
fn a_bigger_size_is_never_said_as_a_smaller_figure_of_the_same_unit() {
    let mut last = (0u64, 0.0f64);
    let mut bytes = 0u64;
    while bytes < 1 << 38 {
        let said = size_words(bytes);
        let (figure, unit) = said.split_once(' ').unwrap();
        let rank = ["B", "KB", "MB", "GB"].iter().position(|name| *name == unit).unwrap() as u64;
        let value: f64 = figure.parse().unwrap();
        assert!((rank, value) >= (last.0, last.1), "{bytes}: {said} after a larger size");
        last = (rank, value);
        bytes += 1 + bytes / 211;
    }
}

#[test]
fn a_count_of_any_whole_type_is_a_size_and_what_is_below_zero_is_none() {
    assert_eq!(size_words(2048usize), "2.0 KB");
    assert_eq!(size_words(2048u32), "2.0 KB");
    assert_eq!(size_words(2048i64), "2.0 KB");
    assert_eq!(size_words(-1i64), "0 B");
    assert_eq!(size_words(usize::MAX), size_words(u64::MAX));
}

#[test]
fn the_english_twin_says_every_size_as_an_english_window_does_in_a_window_of_any_language() {
    for (bytes, said) in TABLE {
        assert_eq!(size_words_in_english(*bytes), *said, "{bytes} bytes");
    }
    assert_eq!(size_words_in_english(-1i64), "0 B");
    let _speaking = i18n::forced::speak(Lang::Ru);
    for (bytes, said) in TABLE {
        assert_eq!(size_words_in_english(*bytes), *said, "{bytes} bytes, in a Russian window");
        assert_ne!(size_words(*bytes), *said, "{bytes} bytes: the window's own size is in its language");
    }
}

#[test]
fn a_record_that_is_kept_in_english_says_a_size_in_english_in_a_window_of_any_language() {
    // What an English window says, at the edges of the table and at sizes all the way up, is what the twin says in a Russian one.
    let mut in_english = Vec::new();
    let mut bytes = 0u64;
    while bytes < 1 << 40 {
        in_english.push((bytes, size_words(bytes)));
        bytes += 1 + bytes / 97;
    }
    in_english.extend(TABLE.iter().map(|(bytes, said)| (*bytes, said.to_string())));
    let _speaking = i18n::forced::speak(Lang::Ru);
    for (bytes, said) in &in_english {
        assert_eq!(&size_words_in_english(*bytes), said, "{bytes} bytes in a Russian window");
    }
    assert_eq!(size_words_in_english(2048usize), "2.0 KB");
    assert_eq!(size_words_in_english(-1i64), "0 B");
    assert_ne!(size_words(5 * GB), size_words_in_english(5 * GB), "the window's own words stay the window's");
}

#[test]
fn a_russian_window_has_the_units_and_the_decimal_comma_of_russian() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let said: Vec<String> = [0, 812, KB, 1536, 15 * KB, 2_000_000, 5 * GB, u64::MAX].into_iter().map(size_words).collect();
    assert_eq!(said, ["0 \u{411}", "812 \u{411}", "1,0 \u{41a}\u{411}", "1,5 \u{41a}\u{411}", "15 \u{41a}\u{411}", "1,9 \u{41c}\u{411}", "5,0 \u{413}\u{411}", "17179869184 \u{413}\u{411}"]);
    for (bytes, _) in TABLE {
        let said = size_words(*bytes);
        assert!(!said.chars().any(|c| c.is_ascii_alphabetic()) && !said.contains('.'), "{bytes}: {said}");
    }
}
