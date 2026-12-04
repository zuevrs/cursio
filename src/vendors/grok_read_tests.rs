//! What Grok's card leaves out of the answer of a read (b5361): the number and the arrow that the program puts before the first line of the file. The words are the real ones (Grok Build 1.0.89 read a
//! three-line `notes.txt`: `1→alpha line`, `beta line`, `gamma line`; the whole wire is `traces/grok/grok_read.jsonl`, which `acp::trace_tests` replays and `acp::tests::grok_read_real` reads line by
//! line); the rest are the hostile cases of a text that is not that.

use super::VendorId;

fn without(text: &str) -> Option<String> {
    VendorId::Grok.spec().acp_quirks.read_result_without_numbers(text)
}

#[test]
fn the_real_answer_of_a_read_loses_the_number_of_its_first_line_and_keeps_the_rest_to_the_byte() {
    assert_eq!(without("1\u{2192}alpha line\nbeta line\ngamma line\n").as_deref(), Some("alpha line\nbeta line\ngamma line\n"));
    // No line break at the end, one more at the end, and the line breaks of a file written on Windows are kept as they were.
    assert_eq!(without("1\u{2192}alpha line\nbeta line").as_deref(), Some("alpha line\nbeta line"));
    assert_eq!(without("1\u{2192}alpha\n\n\n").as_deref(), Some("alpha\n\n\n"));
    assert_eq!(without("1\u{2192}alpha\r\nbeta\r\n").as_deref(), Some("alpha\r\nbeta\r\n"));
    // A file of one line and a file with nothing but the number.
    assert_eq!(without("1\u{2192}only").as_deref(), Some("only"));
    assert_eq!(without("1\u{2192}").as_deref(), Some(""));
}

#[test]
fn a_file_whose_lines_are_all_numbered_is_stripped_to_its_end_and_a_line_that_only_looks_numbered_is_left_alone() {
    // A read that begins at line 9 (the number of the first line is the file's own), with the padding that a program puts before a number.
    assert_eq!(without("   9\u{2192}nine\n  10\u{2192}ten\n  11\u{2192}eleven\n").as_deref(), Some("nine\nten\neleven\n"));
    assert_eq!(without("1\u{2192}a\n2\u{2192}b\n3\u{2192}c").as_deref(), Some("a\nb\nc"));
    // A line that begins with a digit and an arrow but is not the next number is the file's own words, and so is every line after it, even one that has the number that would have followed.
    assert_eq!(without("1\u{2192}a\n7\u{2192}b\n3\u{2192}c").as_deref(), Some("a\n7\u{2192}b\n3\u{2192}c"));
    assert_eq!(without("1\u{2192}a\n2\u{2192}b\n2\u{2192}b again\n4\u{2192}d").as_deref(), Some("a\nb\n2\u{2192}b again\n4\u{2192}d"));
    assert_eq!(without("1\u{2192}a\n7\u{2192}b\n2\u{2192}c").as_deref(), Some("a\n7\u{2192}b\n2\u{2192}c"));
    // The shape of the real answer (the first line only) with a line of the file that has the number that would follow.
    assert_eq!(without("1\u{2192}alpha line\nbeta line\n2\u{2192}gamma line\n").as_deref(), Some("alpha line\nbeta line\n2\u{2192}gamma line\n"));
    // A number that came before is not the next one.
    assert_eq!(without("1\u{2192}a\n1\u{2192}the file's own\n").as_deref(), Some("a\n1\u{2192}the file's own\n"));
}

#[test]
fn a_text_that_does_not_begin_with_a_number_and_an_arrow_is_not_touched() {
    for text in [
        "",
        "alpha line\nbeta line\n",
        "File not found: notes.txt",
        "\n1\u{2192}alpha",
        "a\u{2192}b",
        "1 \u{2192}alpha",
        "1.\u{2192}alpha",
        "1->alpha",
        "\u{2192}alpha",
        "-1\u{2192}alpha",
        "\u{661}\u{2192}alpha",
        "1\t\u{2192}alpha",
        "1:alpha",
        " ",
        "\u{2192}",
    ] {
        assert_eq!(without(text), None, "{text:?}");
    }
    // A run of digits that no file has lines for is somebody's text.
    assert_eq!(without("1234567890\u{2192}alpha"), None);
    assert_eq!(without(&format!("{}\u{2192}alpha", "9".repeat(40))), None);
    assert_eq!(without("123456789\u{2192}alpha").as_deref(), Some("alpha"));
}

#[test]
fn what_follows_the_arrow_is_kept_whole_whatever_it_is() {
    assert_eq!(without("1\u{2192}\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}, h\u{e9}llo, \u{4e16}\u{754c}\n2\u{2192}\u{1f600}").as_deref(), Some("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}, h\u{e9}llo, \u{4e16}\u{754c}\n\u{1f600}"));
    // An arrow inside the line, a second arrow right after the first, and a line that is only the number and its arrow.
    assert_eq!(without("1\u{2192}a\u{2192}b\n2\u{2192}\u{2192}c\n3\u{2192}\n4\u{2192}d").as_deref(), Some("a\u{2192}b\n\u{2192}c\n\nd"));
    // The highest number that the program writes is the last of a run: the one after it has ten digits, which is no number of the program's, and the work does not overflow.
    assert_eq!(without("999999999\u{2192}last\n1000000000\u{2192}x").as_deref(), Some("last\n1000000000\u{2192}x"));
    // A long file is read to its end and the work is the size of the text.
    let long: String = (1..=20_000).map(|n| format!("{n}\u{2192}line {n}\n")).collect();
    let want: String = (1..=20_000).map(|n| format!("line {n}\n")).collect();
    assert_eq!(without(&long), Some(want));
}
