//! The words of a message are outside text, and the plain references in them are found by giving them to the Markdown library in the window's own thread (`refs_at` when the Thread
//! rests, `given` at a frame). The library's time grows with the square of the lines of its words (and of their brackets) and with the cube of the containers that open one inside
//! another on a line, so a few hundred kilobytes of short lines, or ten thousand bullets in a row, with one `owner/repo#1` among them, held the window for seconds to minutes.

use super::*;
use crate::chat_ui::code_blocks::MOST_PIECE;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for the most that is read is a fault. The library reads a piece of the Thread in a few milliseconds, and the eight that are the
/// most in a fraction of a second.
const MOST: Duration = Duration::from_millis(1500);

const REF: &str = "plain-r/widgets#1";

/// `refs_at` of `words`, with the CPU time that it took held to `MOST`.
fn read(what: &str, words: &str) -> Vec<(usize, Ref)> {
    let begun = thread_cpu_time();
    let found = refs_at(words);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", words.len());
    found
}

#[test]
fn a_piece_with_a_line_that_opens_thousands_of_containers_is_not_read() {
    for (what, run) in [
        ("bullets", "- "),
        ("plus signs", "+ "),
        ("stars", "* "),
        ("numbers", "1. "),
        ("numbers with a bracket", "12) "),
        ("quotations", "> "),
        ("quotations with no blank", ">"),
        ("quotations and bullets", "> - "),
        ("bullets and numbers", "- 1. "),
    ] {
        let words = format!("{REF}\n{}x", run.repeat((MOST_PIECE - 64) / run.len()));
        assert!(words.len() <= MOST_PIECE, "{what}: one piece");
        assert!(read(what, &words).is_empty(), "{what}: a piece that holds such a line gives no place of plain text");
    }
}

#[test]
fn words_longer_than_the_most_that_is_read_are_not_read_whatever_they_are_made_of() {
    for (what, line) in [
        ("headings", "# a\n"),
        ("blank lines", "\n"),
        ("lines of words", "some words here\n"),
        ("lines that end in a break", "a  \n"),
        ("brackets", "[a](b) "),
        ("openers", "!["),
        ("table rows", "|c|d|\n"),
        ("bullets", "- a\n"),
        ("quotations", "> a\n"),
        ("fences", "```\n"),
        ("lines with a carriage return", "a\r\n"),
    ] {
        let words = format!("{REF}\n{}", line.repeat(MOST_READ / line.len() + 1));
        assert!(words.len() > MOST_READ, "{what}: over the most");
        assert!(read(what, &words).is_empty(), "{what}: not read at all");
        assert!(plain_places(&words).starts.is_empty(), "{what}: no place of plain text");
    }
    for (what, words) in [
        ("a single line of quotation marks", ">".repeat(10 << 20)),
        ("a single line of spaces", " ".repeat(10 << 20)),
        ("a single line of openers", "[".repeat(10 << 20)),
        ("line ends", "\r\n".repeat(5 << 20)),
    ] {
        assert!(read(what, &words).is_empty(), "{what}");
    }
}

#[test]
fn a_long_answer_is_read_a_piece_at_a_time_and_each_reference_in_it_is_found_where_it_stands() {
    let mut words = String::new();
    let mut at = Vec::new();
    for n in 1..=800 {
        let line = format!("Line {n} says that plain-r/widgets#{n} is the one, `run plain-r/code#{n}` is code, and [plain-r/linked#{n}](https://x.example/y) is a link.\n");
        at.push(words.len() + line.find("plain-r/widgets").unwrap());
        words.push_str(&line);
    }
    assert!(words.len() > 4 * MOST_PIECE && words.len() <= MOST_READ, "several pieces, inside the most: {} bytes", words.len());
    let found = read("a long answer", &words);
    assert_eq!(found.len(), 800, "the plain ones, and not the ones in code or in a link");
    for (n, (place, each)) in found.iter().enumerate() {
        assert_eq!((*place, each.number), (at[n], n as u64 + 1), "in the order they stand, each where it stands");
        assert_eq!((each.owner.as_str(), each.repo.as_str()), ("plain-r", "widgets"));
        assert!(words[*place..].starts_with(&format!("plain-r/widgets#{}", n + 1)));
    }
}

#[test]
fn a_piece_that_is_not_read_leaves_the_pieces_round_it_read() {
    let clean = format!("{REF} is the first. {}\n\n", "words ".repeat(2_000));
    let hostile = format!("{}x\n\n", "- ".repeat(MOST_PIECE / 2 - 8));
    let last = "And plain-r/widgets#2 is the last.";
    let words = format!("{clean}{hostile}{last}");
    assert!(words.len() <= MOST_READ);
    let found: Vec<String> = read("a piece between", &words).into_iter().map(|(_, each)| each.key()).collect();
    assert_eq!(found, ["plain-r/widgets#1", "plain-r/widgets#2"], "the first and the last stand in pieces of their own");
}

#[test]
fn the_marks_of_a_line_are_counted_as_markdown_reads_them() {
    for unit in ["> ", ">", "- ", "+ ", "* ", "1. ", "12) ", "123456789. ", "\t- ", "  > ", "-\t", ">\t"] {
        assert!(!too_nested(&unit.repeat(MOST_MARKS)), "{unit:?} {MOST_MARKS} times is what a line may begin with");
        assert!(too_nested(&unit.repeat(MOST_MARKS + 1)), "{unit:?} one more is too many");
        assert!(too_nested(&format!("{}x", unit.repeat(MOST_MARKS + 1))), "{unit:?} with a word at the end");
    }
    // What is not the mark of a container is not counted, however many there are of it.
    for run in ["-", "--- ", "1.5 ", "12345678901. ", "a> ", "x- ", "1 ", "1.", "-a ", "*a ", "1.a ", "$ ", "# ", "· "] {
        let words = run.repeat(1_000);
        assert!(!too_nested(&words), "{run:?} is no mark of a container");
    }
    // A mark of a bullet or a number at the very end of the words is a mark (an empty item), and a number of ten digits is not one.
    assert!(too_nested(&format!("{}-", "> ".repeat(MOST_MARKS))));
    assert!(too_nested(&format!("{}1.", "> ".repeat(MOST_MARKS))));
    assert!(!too_nested(&format!("{}1234567890.", "> ".repeat(MOST_MARKS))));
    // Only the marks that begin a line are counted, and each line has its own.
    assert!(!too_nested(&format!("x {}", "> ".repeat(MOST_MARKS * 10))), "after a word they are words");
    assert!(!too_nested(&format!("{}x {}", "> ".repeat(MOST_MARKS), "> ".repeat(MOST_MARKS))));
    assert!(!too_nested(&"> > > > > > > > - 1. - a\n  - b\n    - c\n".repeat(500)), "a few of them, on a thousand lines");
    assert!(!too_nested(""));
    assert!(!too_nested("\n\r\n\r"));
    // Markdown ends a line at a line feed, at a carriage return with a line feed and at a carriage return alone: the marks that stand after any of the three are a line's own.
    let many = "> ".repeat(MOST_MARKS + 1);
    for end in ["\n", "\r\n", "\r"] {
        assert!(too_nested(&format!("a{end}{many}x")), "after {end:?}");
        assert!(too_nested(&format!("a{end}b{end}{many}")), "after two of {end:?}");
        assert!(!too_nested(&format!("{}{end}{}{end}", "> ".repeat(MOST_MARKS), "- ".repeat(MOST_MARKS))), "{end:?}: each line has its own");
    }
}

#[test]
fn marks_are_looked_for_in_one_pass_over_a_million_lines() {
    let begun = thread_cpu_time();
    let words = "> - 1. text\n".repeat(100_000);
    assert!(!too_nested(&words));
    let words = format!("{}{}", "text\n".repeat(1 << 20), ">".repeat(MOST_MARKS + 1));
    assert!(too_nested(&words), "the marks of the last line");
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST, "{cpu:?}");
}

#[test]
fn a_piece_that_makes_the_library_panic_is_read_for_no_place_and_the_window_goes_on() {
    // Each is a text that the library panics on (`library_safe`), and the words with a plain reference in them are read for places when GitHub has answered for it.
    for (what, hostile) in [
        ("a fence in a bullet, then a numbered item", "- ~~~\n2)"),
        ("a script tag in a bullet, then a numbered item", "* <script src=\"x\">\n1. do it\n"),
        ("a table, then a bullet of dashes", "| a | b |\n|---|---|\n| 1 | 2 |\n* --"),
        ("dashes under dashes", "y\n-\n--\ny\n-"),
    ] {
        let _ = plain_in(hostile);
        let found = read(what, &format!("{REF} is the first.\n\n{hostile}"));
        assert!(found.len() <= 1, "{what}: the reference is found once or not at all");
    }
}
