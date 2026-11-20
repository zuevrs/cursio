//! The cuts of `wrap`, which tells what a helper said in lines of at most `LINE` letters. It counted the letters that were left of a word for each cut, so a word of
//! 2 MiB took 1.2 s (a model's word of 100 KB, 10 to 30 ms): the cost grew with the SQUARE of the word. The cut is one pass now, and these tests hold both halves of that:
//! the lines are the lines that were made before (`before` is the old function, word for word, kept here as the yardstick), and the cost of a long word grows with its
//! length, read on the thread's own CPU clock and never on the wall clock.

use super::*;
use crate::testkit::mutate::{Rng, thread_cpu_time};
use std::time::Duration;

/// `wrap` as it was before the cut was made in one pass: it counts what is left of the word for each cut. Kept as it was written, for the tests below to compare with.
fn before(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let raw = crate::wire::without_turning(raw);
        let line: String = raw.chars().map(|c| if c.is_control() || c == CONTINUES || c == CONTINUES_IN_WORD { ' ' } else { c }).collect();
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if line.chars().count() <= LINE {
            lines.push(line.to_string());
            continue;
        }
        let mut current = String::new();
        for word in line.split_whitespace() {
            let mut rest = word;
            while rest.chars().count() > LINE {
                if !current.is_empty() {
                    lines.push(format!("{current}{CONTINUES}"));
                    current.clear();
                }
                let mut head = crate::graphemes::head(rest, LINE);
                if head.is_empty() {
                    head = &rest[..rest.chars().next().map_or(0, char::len_utf8)];
                }
                lines.push(format!("{head}{CONTINUES_IN_WORD}"));
                rest = &rest[head.len()..];
            }
            if rest.is_empty() {
                continue;
            }
            let needed = if current.is_empty() { rest.chars().count() } else { current.chars().count() + 1 + rest.chars().count() };
            if needed > LINE {
                lines.push(format!("{current}{CONTINUES}"));
                current = rest.to_string();
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(rest);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

/// The words of a person's text that are not plain: letters with accents, a letter and its accent as two `char`s, an emoji, a family of emoji joined into one, a flag,
/// a script that has no spaces, and the Cyrillic that people write in.
const PLAIN_AND_NOT: &str = "Caf\u{e9} d\u{e9}j\u{e0} vu, na\u{ef}ve fa\u{e7}ade, Zo\u{eb}, \u{c5}ngstr\u{f6}m, e\u{301}t\u{e9}, \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}, \u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8}, \u{1F600} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} \u{1F1F7}\u{1F1FA}";

#[test]
fn ordinary_text_is_cut_in_the_lines_that_it_was_with_accents_and_an_emoji() {
    let mut texts: Vec<String> = vec![
        String::new(),
        "one short line".into(),
        "two\nlines\r\n\nand a blank one\n   \nand a line of blanks above".into(),
        "the loaders read a line and a word ".repeat(30),
        "the loaders read a line and a word ".repeat(170),
        format!("{PLAIN_AND_NOT} "),
        PLAIN_AND_NOT.repeat(12),
        format!("{} {}", PLAIN_AND_NOT.repeat(6), "supercalifragilisticexpialidocious ".repeat(8)),
        // What the cut does not keep: a control character, a mark of ours and a letter that turns the line round are each a blank or nothing.
        format!("{}\u{7} {CONTINUES} {CONTINUES_IN_WORD} \u{202e}a{}", "word ".repeat(40), "b ".repeat(80)),
    ];
    // The paragraphs of one text, long and short, in one message.
    texts.push(texts[3..8].join("\n\n"));
    for text in &texts {
        assert_eq!(wrap(text), before(text), "{text:?}");
    }
    // The cuts of the text with the accents and the emoji are made at the end of a whole cluster, never inside one, as they were.
    let lines = wrap(&PLAIN_AND_NOT.repeat(12));
    assert!(lines.len() > 3, "{} lines", lines.len());
    assert!(lines.iter().all(|line| line.trim_end_matches([CONTINUES, CONTINUES_IN_WORD]).chars().count() <= LINE), "no line is longer than {LINE} letters");
}

#[test]
fn the_places_where_a_cut_falls_are_the_places_that_they_were() {
    // A paragraph and a word of a length at either side of the line, so that the cut falls at the last letter, the first one after it, and a whole line further.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    for size in [LINE - 2, LINE - 1, LINE, LINE + 1, LINE + 2, 2 * LINE - 1, 2 * LINE, 2 * LINE + 1, 5 * LINE + 3] {
        let word = "x".repeat(size);
        for text in [
            word.clone(),
            format!("{word} {word}"),
            format!("a {word} b"),
            format!("{} {word}", "ab ".repeat(40)),
            // A family of seven `char`s that begins before the cut and ends after it, in every place that it can begin at.
            format!("{}{family}{}", "e".repeat(size.saturating_sub(5)), "e".repeat(20)),
            format!("{}{family} {}", "\u{e9}".repeat(size), "w ".repeat(60)),
            // A letter with more marks than a line holds is no cluster that can be kept whole: the cut is one letter, as it was.
            format!("a{}b {word}", "\u{301}".repeat(size + 40)),
        ] {
            assert_eq!(wrap(&text), before(&text), "{text:?}");
        }
    }
}

/// A text made of the pieces that the cuts are most likely to meet, put together by a generator that begins the same every time, so that the text that fails is in the message.
fn text_of(rng: &mut Rng) -> String {
    const PIECES: &[&str] = &[
        "a", "word", "longer", "\u{e9}t\u{e9}", "e\u{301}", "\u{1F600}", "\u{1F1F7}\u{1F1FA}", "\u{65e5}\u{672c}", "\u{43f}\u{440}\u{438}", "x\u{301}\u{302}\u{303}",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}",
    ];
    // What a line makes a blank of or takes out, and what a word may have in it all the same: a control character, the letter that turns a line round, our two marks.
    const ODD: &[&str] = &["\u{7}", "\u{202e}", "\u{e000}", "\u{e001}", "\u{1b}"];
    const BREAKS: &[&str] = &[" ", " ", " ", "  ", "\t", "\u{3000}", "\n", "\n\n", "\r\n"];
    let mut text = String::new();
    for _ in 0..rng.below(60) {
        // A word is some of the pieces, one time in five many of them, which makes a word that is longer than a line.
        let pieces = 1 + if rng.below(5) == 0 { rng.below(300) } else { rng.below(5) };
        for _ in 0..pieces {
            text.push_str(PIECES[rng.below(PIECES.len())]);
            if rng.below(40) == 0 {
                text.push_str(ODD[rng.below(ODD.len())]);
            }
        }
        text.push_str(BREAKS[rng.below(BREAKS.len())]);
    }
    text
}

#[test]
fn a_thousand_texts_that_a_generator_makes_are_cut_in_the_lines_that_they_were() {
    let mut rng = Rng::new(0x0b2834);
    let (mut longest, mut cut_in_word) = (0, 0);
    for _ in 0..1000 {
        let text = text_of(&mut rng);
        let lines = wrap(&text);
        assert_eq!(lines, before(&text), "{text:?}");
        longest = longest.max(lines.len());
        cut_in_word += lines.iter().filter(|line| line.ends_with(CONTINUES_IN_WORD)).count();
    }
    // The generator reaches what it is for: texts of many lines, and words that a line cannot hold.
    assert!(longest > 10 && cut_in_word > 100, "the longest text has {longest} lines and {cut_in_word} cuts fell inside a word");
}

/// The CPU time that the thread used to cut `text` once, on the thread's own clock.
fn cpu_of(text: &str) -> Duration {
    let began = thread_cpu_time();
    let lines = wrap(text);
    std::hint::black_box(&lines);
    thread_cpu_time().saturating_sub(began)
}

/// The least CPU time that cutting `short` took and the least that cutting `long` took, and how many times as long the second is. The two words are cut in turn,
/// five times each, and not three of the one and then three of the other: a thread that the system has put on a slow core, or on one that a busy machine shares
/// with others, is charged more CPU time for the same work (half again as much, for as long as it stays there), and only ever more, so the least of the cuts is the
/// work itself, and it is the same sort of time for both words only if a stretch of slow time falls on both (12.3 for the 8 that eight times the letters cost, with the
/// short word cut three times in its first tenth of a second and the long one three times in the next second, on a machine that other programs kept busy).
fn growth_of(short: &str, long: &str) -> (Duration, Duration, f64) {
    let (mut less, mut more) = (Duration::MAX, Duration::MAX);
    for _ in 0..5 {
        less = less.min(cpu_of(short));
        more = more.min(cpu_of(long));
    }
    (less, more, more.as_secs_f64() / less.as_secs_f64().max(1e-9))
}

#[test]
fn a_word_of_a_megabyte_is_cut_in_time_that_grows_with_its_length_and_not_with_its_square() {
    // The same word, eight times as long: a cut in one pass takes about eight times as long for it, and one that costs the letters that are left for each cut a good
    // deal more than that (15.8 on 2026-11-19: 984 ms of CPU for the word of 2 MiB and 62 ms for its eighth), so the bound is between the two.
    let (short, long) = ("a".repeat(256 << 10), "a".repeat(2 << 20));
    let (less, more, growth) = growth_of(&short, &long);
    // The two numbers that a person who runs the test with `--nocapture` reads.
    eprintln!("a word of 2 MiB: {more:?} of CPU, one of 256 KiB: {less:?}, {growth:.1} times as long");
    assert!(growth < 12.0, "a word of 2 MiB took {more:?} of CPU and one of 256 KiB {less:?}: {growth:.1} times as long for eight times the letters");
    // What it cut is the word, whole, in lines of the size of a line, and the same lines on a second reading.
    let lines = wrap(&long);
    assert_eq!(lines.len(), (2 << 20) / LINE + 1, "a line for each {LINE} letters, and the few that are left");
    assert!(lines[..lines.len() - 1].iter().all(|line| line.ends_with(CONTINUES_IN_WORD)), "each line but the last goes on in the word");
    assert_eq!(lines.concat().replace(CONTINUES_IN_WORD, ""), long, "no letter is lost or made twice");
}

/// A word of text with accents and an emoji, as long as the megabyte that is meant: the cut is as quick for letters of more than one byte, which a count of the letters
/// that are left reads more slowly, and which a model's long answer in another script is made of.
#[test]
fn a_long_word_of_letters_of_many_bytes_is_cut_in_time_that_grows_with_its_length_too() {
    let unit = "\u{43f}\u{1F600}\u{e9}\u{65e5}";
    let (short, long) = (unit.repeat(16 << 10), unit.repeat(128 << 10));
    let (less, more, growth) = growth_of(&short, &long);
    assert!(growth < 12.0, "{} letters took {more:?} of CPU and an eighth of them {less:?}: {growth:.1} times as long", long.chars().count());
    assert_eq!(wrap(&unit.repeat(200)), before(&unit.repeat(200)));
}
