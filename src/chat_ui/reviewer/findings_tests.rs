//! What the reader makes of a reviewer's answer: the shapes of a finding that it takes, the lines that it leaves where they are, hostile input, which file of a review a path names and which
//! line of its change a finding stands on.

use super::findings::{Finding, MOST_FINDINGS, MOST_TEXT_CHARS, NEAR, Stand, code_spans, file_of, fix_message, read, stand_on};
use crate::diff::{Diff, Hunk, Line, Side};

fn found(path: &str, line: usize, text: &str) -> Finding {
    Finding { path: path.into(), line, text: text.into() }
}

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_line_of_path_line_and_words_is_a_finding() {
    assert_eq!(read("src/lexer.rs:106: the loop never reads list[i]"), vec![found("src/lexer.rs", 106, "the loop never reads list[i]")]);
    assert_eq!(read("Fine overall.\n\nsrc/a.rs:3: one\nsrc/b.rs:4: two\n"), vec![found("src/a.rs", 3, "one"), found("src/b.rs", 4, "two")], "words around the lines are left alone");
}

#[test]
fn the_ways_that_agents_write_a_place_are_read() {
    let answer = "- `src/lexer.rs:120` \u{2014} unwrap() panics on an empty file\n\
                  * **src/main.rs:44**: no error path\n\
                  1. src/a.rs:3-9: the block is copied twice\n\
                  2) src/b.rs:12:5: column form\n\
                  [src/c.rs:7] bracketed\n\
                  src/d.rs#L15 anchor form\n\
                  src/e.rs (line 21): spelt out\n\
                  src/f.rs line 30: spelt without brackets\n\
                  > src/g.rs:2: quoted\n\
                  C:\\work\\h.rs:9: a windows path\n\
                  app/[id]/page.tsx:5: a bracket that is the path's own\n";
    let got = read(answer);
    let want = [
        ("src/lexer.rs", 120, "unwrap() panics on an empty file"),
        ("src/main.rs", 44, "no error path"),
        ("src/a.rs", 3, "the block is copied twice"),
        ("src/b.rs", 12, "column form"),
        ("src/c.rs", 7, "bracketed"),
        ("src/d.rs", 15, "anchor form"),
        ("src/e.rs", 21, "spelt out"),
        ("src/f.rs", 30, "spelt without brackets"),
        ("src/g.rs", 2, "quoted"),
        ("C:\\work\\h.rs", 9, "a windows path"),
        ("app/[id]/page.tsx", 5, "a bracket that is the path's own"),
    ];
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for (got, (path, line, text)) in got.iter().zip(want) {
        assert_eq!(got, &found(path, line, text));
    }
}

#[test]
fn a_sentence_that_begins_with_a_code_span_keeps_its_marks_and_the_marks_that_close_the_place_do_not_stay() {
    let answer = "src/a.rs:3: `unwrap` panics here\n- `src/b.rs:4`: `x` is read before it is set\n- **src/c.rs:5**: `y` leaks\n- `src/d.rs` (line 6): `z` is never closed\n";
    let texts: Vec<String> = read(answer).into_iter().map(|finding| finding.text).collect();
    assert_eq!(texts, ["`unwrap` panics here", "`x` is read before it is set", "`y` leaks", "`z` is never closed"]);
}

#[test]
fn the_marks_of_a_code_span_are_taken_out_of_the_words_and_where_the_span_is_is_told() {
    assert_eq!(code_spans("`a` and `bc` end"), ("a and bc end".to_string(), vec![0..1, 6..8]));
    assert_eq!(code_spans("no marks"), ("no marks".to_string(), vec![]));
    // A mark with no mate, and a pair with nothing between the two, are letters of the words.
    assert_eq!(code_spans("lone ` mark"), ("lone ` mark".to_string(), vec![]));
    let (shown, spans) = code_spans("empty `` pair `x`");
    assert_eq!((shown.as_str(), spans.len(), spans.first()), ("empty `` pair x", 1, Some(&(14..15))));
    // The places are bytes, so a letter of two bytes before a span moves it by two.
    let (shown, spans) = code_spans("\u{e9}`\u{e9}\u{e9}` after");
    assert_eq!((shown.as_str(), spans.len(), spans.first()), ("\u{e9}\u{e9}\u{e9} after", 1, Some(&(2..6))));
}

#[test]
fn words_written_under_a_place_go_on_its_words_and_a_place_with_none_is_no_finding() {
    let answer = "- src/lexer.rs:106\n  The loop never reads list[i],\n  so the last tab is dropped.\n- src/lexer.rs:200\n- src/x.rs:1: first\n    second\n    - a list under it\nsrc/y.rs:2: next";
    assert_eq!(
        read(answer),
        vec![
            found("src/lexer.rs", 106, "The loop never reads list[i], so the last tab is dropped."),
            found("src/x.rs", 1, "first second"),
            found("src/y.rs", 2, "next"),
        ],
        "a place with no words has no finding, and a list or a finding under another is not its words"
    );
}

#[test]
fn a_sentence_a_quoted_block_a_time_or_an_address_is_no_finding() {
    let answer = "Checked src/a.rs:3 and found it fine.\nNote: 3 files changed\nAt 10:30: lunch\nhttp://localhost:8080/ is up\nv1.2.3 is out\nLine 12: not a place\n```\nsrc/in_a_block.rs:4: quoted code is not a finding\n```\nsrc/after.rs:5: this one is\n";
    assert_eq!(read(answer), vec![found("src/after.rs", 5, "this one is")]);
}

#[test]
fn a_line_that_is_not_a_line_of_a_file_is_not_a_finding() {
    for line in [
        "src/a.rs:0: line zero",
        "src/a.rs:99999999999999999999: too big to be a line",
        "src/a.rs:12abc: letters in the number",
        "src/a\u{0}b.rs:3: a control letter in the path",
        ":12: no path",
        "src/a.rs:",
        "src/a.rs:12:",
        "   ",
        "",
    ] {
        assert_eq!(read(line), Vec::<Finding>::new(), "{line:?}");
    }
}

#[test]
fn the_same_finding_twice_is_one_and_an_answer_gives_at_most_so_many() {
    assert_eq!(read("src/a.rs:3: boom\nsrc/a.rs:3: boom\nsrc/a.rs:3: boom again").len(), 2);
    let many: String = (1..=MOST_FINDINGS + 40).map(|n| format!("src/a.rs:{n}: word{n}\n")).collect();
    let got = read(&many);
    assert_eq!(got.len(), MOST_FINDINGS);
    assert_eq!(got.last().map(|finding| finding.line), Some(MOST_FINDINGS), "the first ones are kept");
}

#[test]
fn hostile_answers_give_findings_that_are_short_clean_and_whole() {
    // A line of two million letters is cut before it is read, and its words are cut at the most.
    let long = read(&format!("src/a.rs:5: {}", "x".repeat(2_000_000)));
    assert_eq!(long.len(), 1);
    assert_eq!(long[0].text.chars().count(), MOST_TEXT_CHARS + 1, "the most, and the mark of the cut");
    // A cut never goes through a cluster: a family of four, joined, stands over the place of the cut.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let cut = read(&format!("src/a.rs:5: {}{family}tail", "a".repeat(MOST_TEXT_CHARS - 2)));
    assert!(!cut[0].text.contains('\u{1F468}') && !cut[0].text.contains("tail") && cut[0].text.ends_with('\u{2026}'), "{:?}", cut[0].text.chars().rev().take(4).collect::<String>());
    // Lines end as Windows ends them, and a control letter or a bidirectional mark in the words is not kept.
    let mixed = read("src/a.rs:3: x\r\nsrc/b.rs:4: y\u{0}z\u{202E}evil\u{7}\r\n");
    assert_eq!(mixed, vec![found("src/a.rs", 3, "x"), found("src/b.rs", 4, "y z evil")]);
    // Marks and nothing else, a thousand colons, and a long run of lines are read without a stop.
    assert!(read(&":".repeat(100_000)).is_empty());
    assert!(read(&"*".repeat(100_000)).is_empty());
    assert!(read(&"src/a.rs:1:".repeat(10_000)).is_empty(), "one long word of places is a word and not a finding");
    assert_eq!(read(&"\n".repeat(200_000)), Vec::<Finding>::new());
    assert_eq!(read(&"src/a.rs:7: same\n".repeat(50_000)).len(), 1);
}

#[test]
fn a_finding_is_told_from_another_by_its_file_its_line_and_its_words_alone() {
    let base = found("src/a.rs", 3, "The loop never reads list[i]");
    assert_eq!(base.key(), found("src/a.rs", 3, "  the LOOP never   reads\nlist[i] ").key(), "case and spacing are not what a finding says");
    assert_ne!(base.key(), found("src/a.rs", 4, "The loop never reads list[i]").key());
    assert_ne!(base.key(), found("src/b.rs", 3, "The loop never reads list[i]").key());
    assert_ne!(base.key(), found("src/a.rs", 3, "The loop reads list[i]").key());
    assert_ne!(found("src/a.rs", 12, "x").key(), found("src/a.rs", 1, "2x").key(), "the line and the words are not run together");
}

#[test]
fn fix_with_agent_says_the_file_the_line_and_what_was_found() {
    assert_eq!(fix_message(&found("src/lexer.rs", 120, "unwrap() panics on an empty file")), "Fix this in src/lexer.rs at line 120: unwrap() panics on an empty file");
}

#[test]
fn a_path_names_the_file_of_the_review_that_it_ends_like() {
    let review = files(&["src/lexer.rs", "src/ui/lexer.rs", "README.md", "docs/guide/README.md"]);
    let at = |path: &str, root: &str| file_of(&review, path, root);
    assert_eq!(at("src/lexer.rs", "/work/proj"), Some(0));
    assert_eq!(at("./src/lexer.rs", "/work/proj"), Some(0));
    assert_eq!(at("b/src/lexer.rs", "/work/proj"), Some(0));
    assert_eq!(at("a/README.md", "/work/proj"), Some(2));
    assert_eq!(at("/work/proj/src/lexer.rs", "/work/proj"), Some(0), "the folder of the project is taken off");
    assert_eq!(at("/work/proj/src/lexer.rs", "/work/proj/"), Some(0));
    assert_eq!(at("src\\lexer.rs", "C:\\work\\proj"), Some(0));
    assert_eq!(at("C:\\work\\proj\\README.md", "C:\\work\\proj"), Some(2));
    assert_eq!(at("ui/lexer.rs", "/work/proj"), Some(1), "by its ending, when only one file ends so");
    assert_eq!(at("guide/README.md", "/work/proj"), Some(3));
    assert_eq!(at("app/src/lexer.rs", "/work/proj"), Some(0), "a folder of the monorepo above the project");
    assert_eq!(at("lexer.rs", "/work/proj"), None, "two files end so");
    assert_eq!(at("nope.rs", "/work/proj"), None);
    assert_eq!(at("", "/work/proj"), None);
    assert_eq!(at("/", ""), None);
}

fn line(side: Side, old: Option<usize>, new: Option<usize>) -> Line {
    Line { side, text: String::new(), old, new }
}

fn change() -> Diff {
    Diff {
        binary: false,
        hunks: vec![
            Hunk {
                head: "@@ -8,3 +8,4 @@".into(),
                lines: vec![
                    line(Side::Context, Some(8), Some(8)),
                    line(Side::Removed, Some(9), None),
                    line(Side::Added, None, Some(9)),
                    line(Side::Added, None, Some(10)),
                    line(Side::Context, Some(10), Some(11)),
                    line(Side::Note, None, None),
                ],
            },
            Hunk {
                head: "@@ -48,5 +49,2 @@".into(),
                lines: vec![
                    line(Side::Context, Some(48), Some(49)),
                    line(Side::Removed, Some(49), None),
                    line(Side::Removed, Some(50), None),
                    line(Side::Removed, Some(51), None),
                    line(Side::Context, Some(52), Some(50)),
                ],
            },
        ],
    }
}

#[test]
fn a_finding_stands_on_the_line_it_names_whatever_kind_of_line_that_is() {
    let diff = change();
    assert_eq!(stand_on(&diff, 10), Stand::On { hunk: 0, line: 3 }, "a line that was put in");
    assert_eq!(stand_on(&diff, 8), Stand::On { hunk: 0, line: 0 }, "a line that did not change");
    assert_eq!(stand_on(&diff, 9), Stand::On { hunk: 0, line: 2 }, "the file after the change wins over the file before it");
    assert_eq!(stand_on(&diff, 51), Stand::On { hunk: 1, line: 3 }, "a line that was taken away is found by the number it had");
    assert_eq!(stand_on(&diff, 50), Stand::On { hunk: 1, line: 4 }, "and a number that both have is the line after the change");
}

#[test]
fn a_line_that_the_change_does_not_show_stands_by_the_nearest_or_at_the_head() {
    let diff = change();
    assert_eq!(stand_on(&diff, 11 + NEAR), Stand::On { hunk: 0, line: 4 }, "as near as NEAR lines");
    assert_eq!(stand_on(&diff, 11 + NEAR + 1), Stand::Head, "one more is another stretch of the file");
    assert_eq!(stand_on(&diff, 300), Stand::Head);
    assert_eq!(stand_on(&Diff { hunks: Vec::new(), binary: false }, 3), Stand::Head, "a file that only moved has no line of its own");
    assert_eq!(stand_on(&Diff { hunks: Vec::new(), binary: true }, 3), Stand::Head, "nor has a file that is not text");
}

#[test]
fn a_column_after_the_line_of_a_hash_place_is_part_of_the_place() {
    // GitHub names a column too: `#L12C5`, and a range `#L7C1-L9C2`.
    let got = read("src/a.rs#L12C5 the column form\nsrc/b.rs#L7C1-L9C2: a range with columns\n");
    assert_eq!(got, vec![found("src/a.rs", 12, "the column form"), found("src/b.rs", 7, "a range with columns")]);
}
