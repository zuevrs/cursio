//! A paragraph that is longer than a row (b476, fix151). A single paragraph of three million bytes, or one line of four, was ONE row of the
//! list, so that every frame laid out and painted all of it: about 97 ms a frame for 3 MB and 270 ms for a line of 4 MB at opt-level 0, against
//! 3 to 17 ms for the same bytes cut into paragraphs, which are a row each and of which only the ones in sight are drawn. Now a paragraph that
//! is longer than a piece (`MOST_PIECE`, the size that the library was already given one at a time) is cut into rows of at most a piece, where
//! the words allow it: not inside a cluster of letters that a person reads as one, not inside a span of code or a link, and not so that a row
//! begins with what makes a block of it (a list, a heading, a quotation, code). The words of a window are in `window_tests/long_line_rows.rs`.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;
use unicode_segmentation::UnicodeSegmentation;

/// A paragraph of words, `n` bytes or a little more, with no line end in it.
fn one_line(n: usize) -> String {
    let mut out = String::with_capacity(n + 16);
    let mut at = 0;
    while out.len() < n {
        out.push_str(&format!("word{} ", at % 997));
        at += 1;
    }
    out.pop();
    out
}

/// `n` bytes of words exactly (the words are ASCII).
fn exactly(n: usize) -> String {
    let mut out = one_line(n + 16);
    out.truncate(n);
    out
}

/// The words of each row that an answer is cut into; a row that is not prose is a failure here.
fn rows_of(text: &str) -> Vec<String> {
    let cache = RefCell::new(HashMap::new());
    let said = ensure_said(&cache, 1, text);
    said.blocks
        .iter()
        .map(|block| match block {
            SharedBlock::Prose(words) => words.to_string(),
            other => panic!("a row that is not prose: {other:?}"),
        })
        .collect()
}

#[test]
fn a_paragraph_of_more_than_a_piece_is_rows_of_at_most_a_piece_and_they_say_all_of_it() {
    let lines = one_line(100_000).replace(" word1", "\nword1");
    assert!(lines.contains('\n') && !lines.contains("\n\n"), "a paragraph of lines, with no blank one");
    for (what, text) in [("one line", one_line(100_000)), ("the lines of a paragraph", lines), ("one line of a million bytes", one_line(1_000_000))] {
        let cache = RefCell::new(HashMap::new());
        let said = ensure_said(&cache, 1, &text);
        assert!(said.split, "{what}: it is cut into rows, one for each piece");
        let rows = rows_of(&text);
        assert!(rows.len() >= text.len() / MOST_PIECE, "{what}: {} rows for {} bytes", rows.len(), text.len());
        assert!(rows.iter().all(|row| row.len() <= MOST_PIECE), "{what}: a row of more than a piece: {:?}", rows.iter().map(String::len).max());
        assert_eq!(rows.concat(), text, "{what}: the rows say all of it, in order");
        assert!(ensure_split_said(&cache, 1, &text).is_some(), "{what}: the list builds a row for each of them");
    }
    // What fits in a piece is the one row that it always was, and the text that is no paragraph at all stays what it is.
    assert!(!ensure_said(&RefCell::new(HashMap::new()), 1, &one_line(MOST_PIECE - 100)).split);
    assert!(ensure_split_said(&RefCell::new(HashMap::new()), 1, &one_line(MOST_PIECE - 100)).is_none());
}

#[test]
fn the_rows_of_a_paragraph_that_grows_are_the_rows_it_had_and_one_more_word() {
    let cache = RefCell::new(HashMap::new());
    let text = one_line(5 * MOST_PIECE);
    let first = ensure_said(&cache, 1, &text);
    assert!(first.blocks.len() >= 5, "{} rows", first.blocks.len());
    let second = ensure_said(&cache, 1, &format!("{text} and one more word"));
    assert_eq!(second.blocks.len(), first.blocks.len(), "a few words more are no new row");
    let kept = first.blocks.len() - 1;
    for at in 0..kept {
        let (SharedBlock::Prose(a), SharedBlock::Prose(b)) = (&first.blocks[at], &second.blocks[at]) else { panic!("prose at {at}") };
        assert_eq!(a.as_ptr(), b.as_ptr(), "row {at} did not change, so the library is not given it to read again");
        assert_eq!(first.block_sigs[at], second.block_sigs[at]);
    }
    assert_ne!(first.block_sigs[kept], second.block_sigs[kept], "the row that grows is a row of another signature");
}

#[test]
fn a_line_with_no_space_in_it_is_cut_at_whole_characters() {
    // A family of emoji is seven chars joined, a flag is two letters, a letter with an accent is two chars: none of them is torn.
    let units = [
        ("a family of emoji", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}"),
        ("a flag", "\u{1f1eb}\u{1f1f7}"),
        ("a letter with its accent", "e\u{301}"),
        ("a letter of Cyrillic", "\u{436}"),
        ("a letter and two marks", "a\u{323}\u{302}"),
    ];
    for (what, unit) in units {
        let text = unit.repeat(1_000_000 / unit.len());
        let rows = rows_of(&text);
        assert!(rows.len() > 1, "{what}: one row of {} bytes", text.len());
        assert_eq!(rows.concat(), text, "{what}: the rows say all of it");
        for (at, row) in rows.iter().enumerate() {
            assert!(row.len() <= MOST_PIECE, "{what}: row {at} has {} bytes", row.len());
            assert!(row.graphemes(true).all(|cluster| cluster == unit), "{what}: row {at} has a cluster that is not whole");
        }
    }
}

#[test]
fn a_cut_is_never_inside_a_span_of_code_or_a_link() {
    // Each stands over the place where a row would end if it were cut at the last space before it.
    let spans = [
        "`a span of words with spaces in it that goes over the end`",
        "``a span with a ` tick in it and words after``",
        "[the words of a link with spaces](https://example.com/a/path)",
        "![a picture with a long alt text](https://example.com/p.png)",
        "[a link with a (bracket) in its words](https://example.com/a_(b))",
    ];
    for span in spans {
        let before = exactly(MOST_PIECE - span.len() / 2);
        let text = format!("{before} {span} {}", one_line(40_000));
        let rows = rows_of(&text);
        assert!(rows.len() > 1, "{span}: one row");
        assert_eq!(rows.concat(), text, "{span}: the rows say all of it");
        assert!(rows.iter().any(|row| row.contains(span)), "{span}: it is whole in one of the rows {:?}", rows.iter().map(|row| row.len()).collect::<Vec<_>>());
    }
}

#[test]
fn a_tick_that_never_pairs_does_not_stop_a_paragraph_from_being_cut_at_a_space() {
    // A span of code is short; a tick with no other tick for a thousand bytes after it is a tick, and the words after it are words.
    let text = format!("a lone ` tick {}", one_line(100_000));
    let rows = rows_of(&text);
    assert!(rows.len() > 1);
    assert_eq!(rows.concat(), text);
    for row in &rows[..rows.len() - 1] {
        assert!(row.ends_with(' '), "a row that ends inside a word: ...{:?}", &row[row.len() - 12..]);
    }
}

#[test]
fn a_row_never_begins_with_what_makes_a_block_of_it() {
    // The mark stands where its first letter is the last byte of the first piece: cut at the space before it, the next row would begin a list,
    // a heading, a quotation, a table or code.
    for mark in ["- ", "+ ", "* ", "1. ", "12) ", "# ", "### ", "> ", "| ", "``` ", "~~~ ", "=== ", "--- ", "*** "] {
        let text = format!("{} {mark}word {}", exactly(MOST_PIECE - 2), one_line(40_000));
        let rows = rows_of(&text);
        assert!(rows.len() > 1, "{mark:?}: one row");
        assert_eq!(rows.concat(), text, "{mark:?}: the rows say all of it");
        for row in &rows[1..] {
            let first = row.chars().next().expect("a row has words");
            assert!(!matches!(first, '-' | '+' | '*' | '#' | '>' | '|' | '`' | '~' | '=') && !first.is_ascii_digit(), "{mark:?}: a row begins with {:?}", &row[..8.min(row.len())]);
        }
    }
    // A line that is cut at its end does not leave the next one standing in, which is code to the library.
    let text = format!("{}\n    indented words that go on {}", exactly(MOST_PIECE - 4), one_line(40_000));
    let rows = rows_of(&text);
    assert!(rows.len() > 1);
    assert_eq!(rows.concat(), text);
    for row in &rows[1..] {
        assert!(!row.starts_with(' ') && !row.starts_with('\t'), "a row that stands in: {:?}", &row[..8.min(row.len())]);
    }
}

/// Each shape of a line of about a million bytes whose marks do not pair, which is where a cut could grow with the square of the line.
fn shapes() -> Vec<(&'static str, String)> {
    let mut ticks = String::new();
    let mut run = 1;
    while ticks.len() < 1_000_000 {
        ticks.push_str(&"`".repeat(run));
        ticks.push(' ');
        run += 1;
    }
    vec![
        ("plain words", one_line(1_000_000)),
        ("letters with no space", "x".repeat(1_000_000)),
        ("Cyrillic words", "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{41c}\u{418}\u{420} ".repeat(60_000)),
        ("Markdown that pairs", "*a* **b** `c` [d](e) _f_ ~~g~~ ".repeat(32_000)),
        ("stars that do not shut", "*a ".repeat(333_000)),
        ("opening brackets", "[a](b ".repeat(166_000)),
        ("runs of ticks that grow", ticks),
        ("one tick and nothing after", format!("`{}", "a ".repeat(499_999))),
        ("escapes", "\\*a ".repeat(250_000)),
        ("a long link", format!("[{}](https://example.com/{})", "words ".repeat(100_000), "p/".repeat(200_000))),
    ]
}

#[test]
fn a_line_of_a_million_bytes_is_cut_in_what_it_is_worth_whatever_its_marks_are() {
    for (what, text) in shapes() {
        let began = thread_cpu_time();
        let pieces = pieces(&text);
        let took = thread_cpu_time().saturating_sub(began);
        // Four seconds of CPU time at opt-level 0 for a million bytes: far more than the cost of a pass, and far less than a pass of the square.
        assert!(took < Duration::from_secs(4), "{what}: the cut took {took:?} of CPU time");
        assert_eq!(pieces.concat(), text, "{what}: the pieces say all of it");
        assert!(pieces.iter().all(|piece| piece.len() <= MOST_PIECE), "{what}: a piece of more than a piece");
        assert!(pieces.len() >= text.len() / MOST_PIECE, "{what}: {} pieces", pieces.len());
    }
}

#[test]
fn the_cut_of_a_line_grows_with_its_length_and_not_faster() {
    // Four times the line is about four times the time: a cut that looks back over a mark that never pairs would cost sixteen times. The least
    // of three passes is taken, the first of which warms what the others find ready.
    let least = |text: &str| (0..3).map(|_| {
        let began = thread_cpu_time();
        let _ = pieces(text);
        thread_cpu_time().saturating_sub(began)
    }).min().expect("a time");
    for (what, small, big) in [
        ("brackets that do not close", "[a](b ".repeat(41_000), "[a](b ".repeat(166_000)),
        ("ticks that do not pair", "`a ".repeat(83_000), "`a ".repeat(333_000)),
        ("words", one_line(250_000), one_line(1_000_000)),
    ] {
        let (small_took, big_took) = (least(&small).max(Duration::from_millis(1)), least(&big));
        assert!(big_took < small_took * 12, "{what}: 250,000 bytes took {small_took:?} and 1,000,000 took {big_took:?}");
    }
}

#[test]
fn a_long_paragraph_is_found_in_the_row_that_says_the_word_and_a_word_across_the_cut_is_not_lost() {
    // The find walks the rows of an answer for the first that says what is asked; a word that stands in the last row is found there.
    let text = format!("{} needle at the end", one_line(5 * MOST_PIECE));
    let cache = RefCell::new(HashMap::new());
    let said = ensure_said(&cache, 1, &text);
    assert!(said.blocks.len() >= 5);
    assert_eq!(first_matching_part(&said.blocks, "needle"), said.blocks.len() - 1, "the row that has the word");
    assert_eq!(first_matching_part(&said.blocks, "Word996"), 0, "the first row that has this one");
    // Each row of the answer asks it in each frame while a find is open: it is read once for a question, and again for another.
    let again = ensure_said(&cache, 1, &text);
    let plain = crate::find_kit::Options::default();
    assert_eq!(again.first_part_with("needle", plain), said.blocks.len() - 1);
    assert_eq!(said.first_part_with("Word996", plain), 0, "another question is answered by what it asks");
    assert_eq!(again.first_part_with("needle", plain), said.blocks.len() - 1, "the cache of the answer is the one of its copies");
    let whole = crate::find_kit::Options { word: true, ..plain };
    assert_eq!(said.first_part_with("needle", whole), said.blocks.len() - 1, "a switch is another question: asked as a whole word it is read again");
}
