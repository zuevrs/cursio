//! What Return, Tab and Shift and Tab do to the words of the field inside a block of code, as pure edits of its text: a line begins as the one before it, lines are put in and out by one
//! step, the fences are never code, and no byte outside the lines that were touched is written. What the window does with the edit (one step of undo, the keys that send) is
//! `window_tests/code_keys.rs`.

use crate::chat_ui::prompt_code::{code_enter, code_tab, in_code};
use crate::chat_ui::prompt_marks::Edit;
use std::ops::Range;

const OPEN: char = '«';
const CLOSE: char = '»';
const NOTHING: &str = "nothing";

/// A text with its selection written as `«` and `»`: the text without them, and the bytes that were between them.
fn read(shown: &str) -> (String, Range<usize>) {
    let start = shown.find(OPEN).expect("the selection opens with «");
    let without = shown.replacen(OPEN, "", 1);
    let end = without.find(CLOSE).expect("the selection closes with »");
    (without.replacen(CLOSE, "", 1), start..end)
}

/// The text once the edit is made, with what is selected then written as `«` and `»`.
fn show(text: &str, edit: &Edit) -> String {
    let now = edit.applied(text);
    format!("{}{OPEN}{}{CLOSE}{}", &now[..edit.select.start], &now[edit.select.clone()], &now[edit.select.end..])
}

/// What Return does with the selection where `shown` has it.
fn enter(shown: &str) -> String {
    let (text, selection) = read(shown);
    code_enter(&text, selection).map_or_else(|| NOTHING.to_string(), |edit| show(&text, &edit))
}

/// What Tab (or Shift and Tab, with `outdent`) does with the selection where `shown` has it.
fn tab(shown: &str, outdent: bool) -> String {
    let (text, selection) = read(shown);
    code_tab(&text, selection, outdent).map_or_else(|| NOTHING.to_string(), |edit| show(&text, &edit))
}

#[test]
fn a_line_written_in_code_begins_as_the_line_it_was_written_in() {
    let cases = [
        ("```\nfoo«»\n```", "```\nfoo\n«»\n```"),
        ("```\n    foo«»\n```", "```\n    foo\n    «»\n```"),
        ("```py\n\tbar«»", "```py\n\tbar\n\t«»"),
        ("```\n\t  mixed«»\n```", "```\n\t  mixed\n\t  «»\n```"),
        ("```\n  привет 🦀«»\n```", "```\n  привет 🦀\n  «»\n```"),
        // The block is never closed: it runs to the last line.
        ("intro\n```sh\ncd /tmp\n  ls«»", "intro\n```sh\ncd /tmp\n  ls\n  «»"),
    ];
    for (before, after) in cases {
        assert_eq!(enter(before), after, "{before:?}");
    }
}

#[test]
fn the_line_that_opens_the_block_is_followed_by_a_line_of_the_block() {
    let cases = [("```«»", "```\n«»"), ("```py«»", "```py\n«»"), ("  ```py«»", "  ```py\n  «»"), ("intro\n```«»\nx\n```", "intro\n```\n«»\nx\n```")];
    for (before, after) in cases {
        assert_eq!(enter(before), after, "{before:?}");
    }
}

#[test]
fn a_caret_inside_the_indentation_takes_only_the_indentation_that_stands_before_it() {
    assert_eq!(enter("```\n  «»  foo\n```"), "```\n  \n  «»  foo\n```", "the rest of the line keeps its own indentation and the new line has the part before the caret");
    assert_eq!(enter("```\n«»    foo\n```"), "```\n\n«»    foo\n```", "at the start of the line nothing is carried");
    assert_eq!(enter("```\n    «»foo\n```"), "```\n    \n    «»foo\n```", "after the indentation all of it is");
}

#[test]
fn what_is_selected_is_replaced_by_the_line_as_a_letter_would_replace_it() {
    assert_eq!(enter("```\n  a«b»c\n```"), "```\n  a\n  «»c\n```");
    assert_eq!(enter("```\n  «ab\ncd»ef\n```"), "```\n  \n  «»ef\n```", "the line that the selection begins in gives the indentation");
}

#[test]
fn return_is_the_fields_own_outside_a_block_of_code_and_on_its_fences() {
    let cases = [
        "plain«»",
        "```\ncode\n```«»",
        "```\ncode\n``«»`",
        "``«»`",
        "``` «»inline``` and more",
        // Inside the line of the closing fence, which is no code.
        "```\ncode\n  ```«» ",
        // The selection begins in code and ends beyond it.
        "```\nco«de\n```\nafter»",
        // Or begins before it.
        "be«fore\n```\nco»de\n```",
        // Between two blocks.
        "```\na\n```\nbetween«»\n```\nb\n```",
    ];
    for before in cases {
        assert_eq!(enter(before), NOTHING, "{before:?}");
    }
    assert_eq!(enter("```\na\n```\nbetween\n```\nb«»\n```"), "```\na\n```\nbetween\n```\nb\n«»\n```", "the second block is a block of code as the first is");
}

#[test]
fn a_fence_of_more_ticks_holds_the_shorter_ones_inside_it_as_code() {
    let nested = "````md\n```\n  x«»\n```\n````";
    assert_eq!(enter(nested), "````md\n```\n  x\n  «»\n```\n````");
    assert_eq!(enter("````md\n```\nx\n```\n````«»"), NOTHING, "the long fence closes only at a fence of its own length");
}

#[test]
fn return_in_a_tilde_fence_edits_the_code_and_only_a_matching_fence_ends_it() {
    let (text, selection) = read("~~~rs\n  текст«»\n~~~");
    assert_eq!(enter("~~~rs\n  текст«»\n~~~"), "~~~rs\n  текст\n  «»\n~~~");
    assert!(in_code(&text, selection));
    assert_eq!(enter("~~~~\n~~~\n```\nx«»\n~~~~"), "~~~~\n~~~\n```\nx\n«»\n~~~~");
    assert_eq!(enter("~~~\nx\n~~~~\nout«»"), NOTHING);
    assert_eq!(enter("~~strike~~\nout«»"), NOTHING);
    assert_eq!(enter("```\n~~~\nx«»\n```"), "```\n~~~\nx\n«»\n```");
}

#[test]
fn in_code_says_where_the_keys_are_the_codes() {
    let yes = ["```\n«»\n```", "```\nx«»", "```\n«x»\n```", "```py«»", "intro\n```\n  a«»\n```"];
    for shown in yes {
        let (text, selection) = read(shown);
        assert!(in_code(&text, selection), "{shown:?}");
    }
    let no = ["«»", "plain«»", "`one` and ``two``«»", "```\nx\n```«»", "```\nx\n``«»`", "«```\nx»\n```"];
    for shown in no {
        let (text, selection) = read(shown);
        assert!(!in_code(&text, selection), "{shown:?}");
    }
}

#[test]
fn tab_with_a_caret_goes_on_to_the_next_stop_of_its_line() {
    let cases = [
        ("```\n«»x\n```", "```\n    «»x\n```", "four where no line is indented"),
        ("```\nab«»\n    d\n```", "```\nab  «»\n    d\n```", "up to the stop of the four that the block is indented by"),
        ("```\n«»  a\n  b\n```", "```\n  «»  a\n  b\n```", "the step of two that the block has"),
        ("```\n  a«»\n  b\n```", "```\n  a «»\n  b\n```", "and the next stop of two after three places is the fourth"),
        ("```\n\ta\n\tb«»\n```", "```\n\ta\n\tb\t«»\n```", "a tab where the block has tabs"),
        ("```\nпривет«»\n```", "```\nпривет  «»\n```", "the stop is counted in letters and not in bytes: six letters, so two to go"),
        ("```\n🦀«»\n```", "```\n🦀   «»\n```", "an emoji is one place"),
    ];
    for (before, after, why) in cases {
        assert_eq!(tab(before, false), after, "{why}: {before:?}");
    }
}

#[test]
fn tab_over_lines_puts_each_of_them_in_by_a_step_and_keeps_the_selection_on_the_same_words() {
    let cases = [
        ("```\n«a\nb»\n```", "```\n«    a\n    b»\n```"),
        ("```\n«a\n\nb»\n```", "```\n«    a\n\n    b»\n```"),
        ("```\n  «a\n  b»\n  c\n```", "```\n    «a\n    b»\n  c\n```"),
        ("```\n  a«b»c\n```", "```\n    a«b»c\n```"),
        ("```\nx\n«a\nb\n»c\n```", "```\nx\n«    a\n    b\n»c\n```"),
        ("```\n«привет 🦀»\n```", "```\n«    привет 🦀»\n```"),
    ];
    for (before, after) in cases {
        assert_eq!(tab(before, false), after, "{before:?}");
    }
}

#[test]
fn shift_tab_takes_a_step_off_each_line_and_does_nothing_where_there_is_none_to_take() {
    let cases = [
        ("```\n«    a\n    b»\n```", "```\n«a\nb»\n```"),
        ("```\n«    a\n  b»\n```", "```\n«  a\nb»\n```"),
        ("```\n    a«»\n```", "```\na«»\n```"),
        ("```\n  «»  a\n```", "```\n«»a\n```"),
        ("```\n\ta«»\n```", "```\na«»\n```"),
        ("```\n«\ta\n\t\tb»\n```", "```\n«a\n\tb»\n```"),
        ("```\n«\n    a»\n```", "```\n«\na»\n```"),
    ];
    for (before, after) in cases {
        assert_eq!(tab(before, true), after, "{before:?}");
    }
    // Nothing is indented: the key goes on to what it is otherwise (the keyboard walks on).
    for before in ["```\na«»\n```", "```\n«a\nb»\n```", "```\n«»\n```"] {
        assert_eq!(tab(before, true), NOTHING, "{before:?}");
    }
}

#[test]
fn the_fences_and_the_words_outside_them_are_never_put_in_or_out() {
    let cases = [
        "plain«»",
        "«plain»",
        "```«»\nx\n```",
        "``«»`\nx\n```",
        "```\nx\n```«»",
        "```\nx\n``«»`",
        // A selection that reaches a fence has all of it left alone: a step would put the fence out of its place.
        "```\n«x\n```»",
        "«```\nx»\n```",
        "```\n«x\n```\ny»",
    ];
    for before in cases {
        assert_eq!(tab(before, false), NOTHING, "{before:?}");
        assert_eq!(tab(before, true), NOTHING, "{before:?}");
    }
}

/// Every selection of a small block, by every place of every character: what the keys write stays inside the lines that they touched, so no byte of the rest of the draft is rewritten.
#[test]
fn the_keys_write_only_the_lines_they_touch_and_leave_every_other_byte_as_it_was() {
    let text = "before 🦀\n```rs\nfn a() {\nпривет\n\n  b\n}\n```\nafter";
    let edges: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
    let mut kinds = [0usize; 3];
    for &start in &edges {
        for &end in edges.iter().filter(|&&end| end >= start) {
            let selection = start..end;
            for edit in [code_tab(text, selection.clone(), false), code_tab(text, selection.clone(), true), code_enter(text, selection.clone())].into_iter().enumerate().filter_map(|(kind, edit)| {
                kinds[kind] += usize::from(edit.is_some());
                edit
            }) {
                let now = edit.applied(text);
                let before_range = &text[..edit.range.start];
                let after_range = &text[edit.range.end..];
                assert!(now.starts_with(before_range) && now.ends_with(after_range), "{selection:?}: only {:?} is written", edit.range);
                assert!(text.is_char_boundary(edit.range.start) && text.is_char_boundary(edit.range.end), "{selection:?}: the edit is on the edges of characters");
                assert!(now.is_char_boundary(edit.select.start) && now.is_char_boundary(edit.select.end), "{selection:?}: and the selection after it is too");
                // Nothing of the fences, nor of the words before and after the block, is in what was written.
                let touched = &text[edit.range.clone()];
                assert!(!touched.contains("```") && !touched.contains("before") && !touched.contains("after"), "{selection:?}: {touched:?}");
            }
        }
    }
    assert!(kinds.iter().all(|&found| found > 0), "every key has a selection where it is the code's: {kinds:?}");
}

/// A block of lines with no indentation: Tab and then Shift and Tab over the same selected words are the same words again, whatever was selected, so that a person never loses
/// words to the two keys. (A caret's Tab is spaces to the next stop of its line, which Shift and Tab does not take back from the middle of a line.)
#[test]
fn tab_and_shift_tab_are_each_others_undo_over_lines_that_were_not_indented() {
    let text = "```\nalpha\n\nбета 🦀\ngamma\n```";
    let edges: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
    let mut tried = 0;
    for &start in &edges {
        for &end in edges.iter().filter(|&&end| end > start) {
            let Some(put_in) = code_tab(text, start..end, false) else { continue };
            tried += 1;
            let indented = put_in.applied(text);
            let Some(taken_out) = code_tab(&indented, put_in.select.clone(), true) else { panic!("{start}..{end}: a step that was put in can be taken out: {indented:?}") };
            assert_eq!(taken_out.applied(&indented), text, "{start}..{end}");
        }
    }
    assert!(tried > 50, "a good many selections were tried: {tried}");
}
