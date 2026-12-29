//! What Grok's card leaves out of the answer of a read (b5361): the number and the arrow that the program puts before the first line of the file, and before every tenth line of a longer read. The words are
//! the real ones (Grok Build 1.0.89 read a three-line `notes.txt`: `1→alpha line`, `beta line`, `gamma line`; the whole wire is `traces/grok/grok_read.jsonl`, which `acp::trace_tests` replays and
//! `acp::tests::grok_read_real` reads line by line); the rest are the hostile cases of a text that is not that. The same read titled its call ``Read `notes.txt` `` (the file in code marks), which
//! `reword_call` says without them: the tests of that are at the end.

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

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

/// The answer that Grok Build 1.0.89 gives for the lines `from..=to` of a file: the number and the arrow before the first line and before every line whose number is a multiple of ten (SEEN: a read of a file
/// of thirty lines, `1→`, `10→` (a line with nothing in it) and `20→`; and a read of twenty lines from the 220th, `220→` and `230→`), and the lines as they are, one line break at the end.
fn seen_read(from: u64, to: u64, line: impl Fn(u64) -> String) -> (String, String) {
    let marked: String = (from..=to).map(|n| if n == from || n % 10 == 0 { format!("{n}\u{2192}{}\n", line(n)) } else { format!("{}\n", line(n)) }).collect();
    let plain: String = (from..=to).map(|n| format!("{}\n", line(n))).collect();
    (marked, plain)
}

#[test]
fn a_longer_read_has_the_number_of_every_tenth_line_as_well_and_none_of_them_is_left_in_the_row() {
    let words = |n: u64| if n == 10 { String::new() } else { format!("## Step {n}") };
    let (given, want) = seen_read(1, 30, words);
    assert_eq!(without(&given), Some(want));
    // A read that begins at the 220th line has the number of that line first, and the tenth line from it is a multiple of ten.
    let (given, want) = seen_read(220, 239, |n| format!("line {n}"));
    assert_eq!(without(&given), Some(want));
    // From a line that is not a multiple of ten the first mark stands at the first line, and the next at the first multiple of ten after it.
    let (given, want) = seen_read(5, 25, |n| format!("row {n}"));
    assert_eq!(without(&given), Some(want));
    // The padding of a number and the lines of a file written on Windows: only the number and the arrow go.
    assert_eq!(without("1\u{2192}a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\nh\r\ni\r\n  10\u{2192}j\r\n").as_deref(), Some("a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\nh\r\ni\r\nj\r\n"));
}

#[test]
fn a_line_that_carries_a_multiple_of_ten_in_a_place_that_is_not_its_own_is_the_files_and_the_mark_of_a_tenth_line_does_not_begin_a_run() {
    // The tenth line of the text is the line after the ninth: a number in any other place, or a number that is no multiple of ten, is the file's own words.
    let nine = "a\nb\nc\nd\ne\nf\ng\nh\ni";
    assert_eq!(without(&format!("1\u{2192}{nine}\n10\u{2192}j")).as_deref(), Some(&format!("{nine}\nj")[..]));
    assert_eq!(without("1\u{2192}a\nb\n10\u{2192}c").as_deref(), Some("a\nb\n10\u{2192}c"), "the third line is no tenth");
    assert_eq!(without(&format!("1\u{2192}{nine}\n11\u{2192}j")).as_deref(), Some(&format!("{nine}\n11\u{2192}j")[..]), "the tenth line has the number 10");
    assert_eq!(without(&format!("1\u{2192}{nine}\n20\u{2192}j")).as_deref(), Some(&format!("{nine}\n20\u{2192}j")[..]), "and no other multiple of ten");
    assert_eq!(without("1\u{2192}a\n20\u{2192}b").as_deref(), Some("a\n20\u{2192}b"));
    // The mark of a tenth line goes alone: the line after it, with the number that would follow, is the file's own, as any line after a line that broke a run is.
    assert_eq!(without(&format!("1\u{2192}{nine}\n10\u{2192}j\n11\u{2192}k")).as_deref(), Some(&format!("{nine}\nj\n11\u{2192}k")[..]));
    // A line of the file that itself begins with a number and an arrow has the mark of its place before it, and keeps its own.
    assert_eq!(without(&format!("1\u{2192}{nine}\n10\u{2192}10\u{2192}ten")).as_deref(), Some(&format!("{nine}\n10\u{2192}ten")[..]));
    // The numbers never run past what a number can be.
    assert_eq!(without("999999999\u{2192}a\nb\nc\nd\ne\nf\ng\nh\ni\n1000000000\u{2192}j").as_deref(), Some("a\nb\nc\nd\ne\nf\ng\nh\ni\n1000000000\u{2192}j"));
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

fn places(path: &str) -> Value {
    json!({"locations": [{"path": path}]})
}

fn said(title: &str, kind: &str, places: Option<&Value>) -> Option<Reworded> {
    VendorId::Grok.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input: None, places })
}

#[test]
fn the_real_title_of_the_read_is_said_without_the_code_marks_round_the_file() {
    // The update that followed the first mention of the real call: kind `read`, the title with the file in code marks, and the place that it named (the frames of `traces/grok/grok_read.jsonl`).
    assert_eq!(said("Read `notes.txt`", "read", Some(&places("notes.txt"))), Some(Reworded::titled("Read notes.txt")));
    // A file in a folder, a file with a space in its name and a path that has a code mark of its own in it are the file as the call named it.
    assert_eq!(said("Read `src/a b.rs`", "read", Some(&places("src/a b.rs"))), Some(Reworded::titled("Read src/a b.rs")));
    assert_eq!(said("Read `a`b.txt`", "read", Some(&places("a`b.txt"))), Some(Reworded::titled("Read a`b.txt")));
}

#[test]
fn a_title_that_is_not_that_shape_is_the_agents_own_words_and_is_let_be() {
    let notes = places("notes.txt");
    let cases: [(&str, &str, Option<&Value>); 12] = [
        ("Read notes.txt", "read", Some(&notes)),
        ("Read `notes.txt", "read", Some(&notes)),
        ("Read notes.txt`", "read", Some(&notes)),
        ("Read ``notes.txt``", "read", Some(&notes)),
        ("Read `other.txt`", "read", Some(&notes)),
        ("Read `notes.txt` (lines 1 to 3)", "read", Some(&notes)),
        ("read `notes.txt`", "read", Some(&notes)),
        (" Read `notes.txt`", "read", Some(&notes)),
        ("Edit `notes.txt`", "read", Some(&notes)),
        ("Read `notes.txt`", "other", Some(&notes)),
        ("Read `notes.txt`", "edit", Some(&notes)),
        ("Read `notes.txt`", "read", None),
    ];
    for (title, kind, at) in cases {
        assert_eq!(said(title, kind, at), None, "{title:?} of kind {kind:?}");
    }
    // A call that named no place, or a place that is blank or is no word, is no file to name, whatever the title says.
    for place in [json!({"locations": []}), json!({"locations": [{"path": "  "}]}), json!({"locations": [{"line": 3}]}), json!({"locations": [{"path": 7}]}), json!({"locations": "notes.txt"}), json!({"locations": null}), json!({})] {
        assert_eq!(said("Read `notes.txt`", "read", Some(&place)), None, "{place}");
    }
    assert_eq!(said("Read `  `", "read", Some(&places("  "))), None);
    assert_eq!(said("Read ``", "read", Some(&places(""))), None);
    // A place with a line break in it would end the title in the middle: it is no file to name, though the title says exactly it.
    assert_eq!(said("Read `a\nb`", "read", Some(&places("a\nb"))), None);
    assert_eq!(said("Read `a\u{7}b`", "read", Some(&places("a\u{7}b"))), None);
}

#[test]
fn a_call_of_a_tool_of_a_server_through_use_tool_is_still_said_as_one_and_a_read_has_no_such_input() {
    let input = json!({"tool_name": "cursio__pane_list", "tool_input": {}});
    let call = |title: &str, kind: &str, input: Option<&Value>, places: Option<&Value>| VendorId::Grok.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input, places });
    assert_eq!(call("use_tool", "other", Some(&input), None), Some(Reworded::titled("mcp__cursio__pane_list").with_given(json!({}))));
    // The first mention of the read has the tool's name and the file in its input and no kind: nothing to say for it, as before.
    let read_input = json!({"target_file": "notes.txt"});
    assert_eq!(call("read_file", "other", Some(&read_input), None), None);
    // The read after it, whose input is the file's: said without the marks, and its input is left as it was.
    assert_eq!(call("Read `notes.txt`", "read", Some(&json!({"variant": "ReadFile", "target_file": "notes.txt"})), Some(&places("notes.txt"))), Some(Reworded::titled("Read notes.txt")));
}
