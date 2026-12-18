//! A draft that holds Windows line breaks (`\r\n`: the field keeps them as it is given them, and words copied from a Windows program or file bring them). The marks, the lists and the keys of a
//! block of code write the edit that they write for the same words with `\n` breaks, to the byte; no edit begins or ends between the `\r` and the `\n` of a break (the kit puts a caret that is asked
//! to stand there before the `\r`, so such an edit would replace one byte less than it says and leave a stray `\r` behind); what the field draws of the words ends before the break; and words that
//! are added to the draft stand apart from it by a blank line, of which as much as the draft ends with already is not made again, whatever its breaks are.

use crate::chat_ui::added;
use crate::chat_ui::draft_styles::{Band, Group, Look, Run, Styled};
use crate::chat_ui::prompt_code::{code_enter, code_tab, in_code};
use crate::chat_ui::prompt_marks::{Block, Edit, Mark, active, continue_list, set_link, toggle_block, toggle_mark, unlink};
use std::ops::Range;

/// Words of the kinds that a paste brings, written with `\n`: each is tried again with `\r\n` for every `\n`.
const TEXTS: [&str; 13] = [
    "a\nb\nc",
    "one\n\ntwo\n",
    "- a\n- b\n-\n- c",
    "1. a\n2. b\n3. ",
    "> q1\n> q2\nplain",
    "**bold** and *it*\n~~gone~~ `code` <u>u</u>\n",
    "see [site](https://x.test)\nnext [a](b)",
    "```rust\nfn f() {\n    1;\n}\n```\nafter",
    "pre\n```\n  a\n\tb\n\n  c\n```\n",
    "```\nnever closed\n  x",
    "  indented\n    more\n",
    "> a\n> b\n\n- **c**\n```\nd\n```",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} e\u{301}\n\u{41A}\u{438}\u{440}\u{438}\u{43B}\u{43B}\n\u{1F1F7}\u{1F1FA}",
];

/// The same words with `\r\n` for every `\n`.
fn windows(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// Where the place `at` of words with `\n` breaks is in the same words with `\r\n` ones: each `\n` before it is a byte more.
fn moved(text: &str, at: usize) -> usize {
    at + text.as_bytes()[..at].iter().filter(|byte| **byte == b'\n').count()
}

/// Whether `at` is between the `\r` and the `\n` of a break, which is no place of the text for a caret or an edit.
fn inside_a_break(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    at > 0 && bytes.get(at - 1) == Some(&b'\r') && bytes.get(at) == Some(&b'\n')
}

/// Every selection that the field can make of the words: both ends on the edge of a character.
fn selections(text: &str) -> Vec<Range<usize>> {
    let edges: Vec<usize> = (0..=text.len()).filter(|at| text.is_char_boundary(*at)).collect();
    let mut out = Vec::new();
    for (row, from) in edges.iter().enumerate() {
        for to in &edges[row..] {
            out.push(*from..*to);
        }
    }
    out
}

/// What a button or a key of the field asks for.
#[derive(Clone, Copy, Debug)]
enum Command {
    Mark(Mark),
    Block(Block),
    Continue,
    Enter,
    Tab { outdent: bool },
    Link,
    Unlink,
}

impl Command {
    fn all() -> Vec<Command> {
        let mut all: Vec<Command> = Mark::ALL.iter().map(|mark| Command::Mark(*mark)).collect();
        all.extend([Block::Bullet, Block::Ordered, Block::Quote, Block::Code].map(Command::Block));
        all.extend([Command::Continue, Command::Enter, Command::Tab { outdent: false }, Command::Tab { outdent: true }, Command::Link, Command::Unlink]);
        all
    }

    fn run(self, text: &str, selection: Range<usize>) -> Option<Edit> {
        match self {
            Command::Mark(mark) => toggle_mark(text, selection, mark),
            Command::Block(block) => toggle_block(text, selection, block),
            Command::Continue => continue_list(text, selection),
            Command::Enter => code_enter(text, selection),
            Command::Tab { outdent } => code_tab(text, selection, outdent),
            Command::Link => set_link(text, selection, "https://x.test"),
            Command::Unlink => unlink(text, selection),
        }
    }

    /// Whether the edit writes no line break of its own, so that every break of its words is one of the words that it was given.
    fn keeps_every_break(self) -> bool {
        !matches!(self, Command::Block(Block::Code) | Command::Continue | Command::Enter)
    }
}

/// The words once `edit` is written the way the window writes it: its range is selected, and the kit puts an end of a selection that is asked to stand between the two bytes of a break before the `\r`.
fn written(text: &str, edit: &Edit) -> String {
    let clip = |at: usize| if inside_a_break(text, at) { at - 1 } else { at };
    format!("{}{}{}", &text[..clip(edit.range.start)], edit.insert, &text[clip(edit.range.end)..])
}

/// The words once the command is run on `selection`, and what is selected then.
fn run(text: &str, selection: Range<usize>, command: Command) -> (String, Range<usize>) {
    let edit = command.run(text, selection.clone()).unwrap_or_else(|| panic!("{command:?} writes an edit for {selection:?} of {text:?}"));
    (written(text, &edit), edit.select)
}

#[test]
fn no_edit_begins_or_ends_between_the_two_bytes_of_a_break() {
    assert!(inside_a_break("a\r\nb", 2) && !inside_a_break("a\r\nb", 1) && !inside_a_break("a\r\nb", 3) && !inside_a_break("a\r\n", 0));
    for lf in TEXTS {
        let text = windows(lf);
        for selection in selections(&text) {
            for command in Command::all() {
                let Some(edit) = command.run(&text, selection.clone()) else { continue };
                let context = format!("{command:?} for {selection:?} of {text:?}: {edit:?}");
                assert!(edit.range.end <= text.len() && !inside_a_break(&text, edit.range.start) && !inside_a_break(&text, edit.range.end), "{context}");
                let now = edit.applied(&text);
                assert!(!inside_a_break(&now, edit.select.start) && !inside_a_break(&now, edit.select.end), "what is selected afterwards: {context}");
            }
        }
    }
}

#[test]
fn a_command_writes_for_words_with_windows_breaks_what_it_writes_for_the_same_words_with_plain_ones() {
    for lf in TEXTS {
        let text = windows(lf);
        for selection in selections(lf) {
            let there = moved(lf, selection.start)..moved(lf, selection.end);
            for command in Command::all() {
                let context = format!("{command:?} for {there:?} of {text:?}");
                match (command.run(lf, selection.clone()), command.run(&text, there.clone())) {
                    (None, None) => {}
                    (Some(plain), Some(edit)) => {
                        let (said, now) = (plain.applied(lf), written(&text, &edit));
                        assert_eq!(now.replace("\r\n", "\n"), said, "{context}");
                        if command.keeps_every_break() {
                            assert_eq!(now, windows(&said), "no break of the words is changed: {context}");
                            assert_eq!(edit.select, moved(&said, plain.select.start)..moved(&said, plain.select.end), "what is selected afterwards: {context}");
                        }
                    }
                    (plain, edit) => panic!("{context}: {} for plain breaks, {} for Windows ones", plain.is_some(), edit.is_some()),
                }
            }
        }
    }
}

#[test]
fn a_list_and_a_quote_are_written_on_lines_with_windows_breaks_and_the_same_command_again_takes_them_off() {
    let text = "one\r\ntwo\r\nthree";
    let cases = [
        (Block::Bullet, "- one\r\n- two\r\nthree"),
        (Block::Ordered, "1. one\r\n2. two\r\nthree"),
        (Block::Quote, "> one\r\n> two\r\nthree"),
    ];
    for (block, written) in cases {
        let (now, selected) = run(text, 0..8, Command::Block(block));
        assert_eq!(now, written, "{block:?}");
        let (back, _) = run(&now, selected, Command::Block(block));
        assert_eq!(back, text, "{block:?} again");
    }
}

#[test]
fn lines_of_code_with_windows_breaks_go_in_and_out_by_a_step_and_a_blank_line_stays_blank() {
    let code = "```\r\n  a\r\n\r\n    b\r\n```";
    let (in_one, _) = run(code, 5..17, Command::Tab { outdent: false });
    assert_eq!(in_one, "```\r\n    a\r\n\r\n      b\r\n```", "the lines go in by the step that the block has, and the blank line is not given one");
    let (out_one, _) = run(code, 5..17, Command::Tab { outdent: true });
    assert_eq!(out_one, "```\r\na\r\n\r\n  b\r\n```", "the lines go out by it");
}

#[test]
fn a_dash_with_nothing_after_it_is_an_empty_item_before_a_windows_break_as_before_a_plain_one() {
    for text in ["-\n- a", "-\r\n- a"] {
        assert!(active(text, 0..0).block(Block::Bullet), "{text:?}");
    }
    let (off, _) = run("-\r\n- a", 0..0, Command::Block(Block::Bullet));
    assert_eq!(off, "\r\n- a", "the mark of the empty item is taken off and its break stays");
}

#[test]
fn a_caret_at_the_end_of_the_line_that_opens_a_block_of_code_is_in_the_block_with_windows_breaks() {
    for text in ["```rust\nfn f() {}\n```", "```rust\r\nfn f() {}\r\n```"] {
        assert!(in_code(text, 7..7), "{text:?}");
        assert!(code_enter(text, 7..7).is_some(), "{text:?}");
    }
}

#[test]
fn a_place_between_the_two_bytes_of_a_break_is_taken_as_the_place_before_the_break() {
    let text = "one\r\ntwo";
    for (between, before) in [(0..4, 0..3), (4..8, 3..8), (4..4, 3..3)] {
        assert_eq!(toggle_block(text, between.clone(), Block::Bullet), toggle_block(text, before.clone(), Block::Bullet), "{between:?}");
        assert_eq!(toggle_mark(text, between.clone(), Mark::Bold), toggle_mark(text, before, Mark::Bold), "{between:?}");
    }
    let list = "- a\r\n- b";
    assert_eq!(continue_list(list, 4..4), continue_list(list, 3..3));
}

/// The drawing of `lf` with each place moved to where it is in the words with `\r\n` breaks.
fn moved_styled(lf: &str, styled: &Styled) -> Styled {
    let range = |at: &Range<usize>| moved(lf, at.start)..moved(lf, at.end);
    Styled {
        runs: styled.runs.iter().map(|run| Run { range: range(&run.range), ink: run.ink }).collect(),
        hidden: styled.hidden.iter().map(range).collect(),
        groups: styled.groups.iter().map(|group| Group { open: range(&group.open), inner: range(&group.inner), close: range(&group.close) }).collect(),
        bands: styled.bands.iter().map(|band| Band { range: range(&band.range), shape: band.shape }).collect(),
    }
}

#[test]
fn what_is_drawn_of_words_with_windows_breaks_is_what_is_drawn_of_the_same_words_with_plain_ones() {
    for lf in TEXTS {
        let text = windows(lf);
        for look in [Look::Formatted, Look::Markdown] {
            assert_eq!(Styled::of(&text, look, &[]), moved_styled(lf, &Styled::of(lf, look, &[])), "{look:?}: {text:?}");
        }
    }
    let quoted = Styled::of("> a\r\n> b", Look::Formatted, &[]);
    let rows: Vec<Range<usize>> = quoted.bands.iter().map(|band| band.range.clone()).collect();
    assert_eq!(rows, [0..3, 5..8], "a quoted line is drawn up to its break, and no band ends between the two bytes of it");
}

#[test]
fn words_added_to_a_draft_that_ends_in_windows_breaks_stand_apart_by_as_much_as_after_plain_breaks() {
    let drafts = [
        "",
        "  \n",
        "why is it slow",
        "why is it slow ",
        "why is it slow\n",
        "why is it slow\n\n",
        "why is it slow\n\n\n",
        "a\n\nb\n\n",
        "- x\n\n",
        "```\nx\n```\n\n",
        "\u{43F}\u{440}\u{438}\u{432}\u{435}\u{442}\n\n",
        "e\u{301}\n \n\n",
    ];
    for draft in drafts {
        for words in ["x", "```\nx\n```\n", "@src/a.rs "] {
            assert_eq!(added(&windows(draft), words), added(draft, words), "{draft:?} and then {words:?}");
        }
    }
    // A blank line that a paste brought is a blank line, and so is one that was typed after it or before it.
    assert_eq!(added("why is it slow\r\n", "x"), "\nx");
    for draft in ["why is it slow\r\n\r\n", "why is it slow\r\n\n", "why is it slow\n\r\n", "why is it slow\r\n\r\n\r\n"] {
        assert_eq!(added(draft, "x"), "x", "{draft:?}");
    }
    // A `\r` that no `\n` follows is a letter at the end of a line and no break: the break that is written ends the line, and one more makes the blank line.
    assert_eq!(added("why is it slow\r", "x"), "\n\nx");
}
