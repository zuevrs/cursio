//! How many lines and letters of what a command has printed are kept as its tail (`fix186` t3, b765): the end of the print, five lines and two thousand letters at
//! most, and nothing that is not a line of it. The rule is `chat::tail_of`; the engine that tells it is `command_tail.rs` and the row that shows it is
//! `window_tests/command_tail.rs`.

use super::hostile::at_work;
use super::*;

#[test]
fn the_tail_is_bounded_by_lines_and_by_letters_and_is_the_end_of_what_was_printed() {
    let lines = |texts: &[&str]| -> Vec<chat::Detail> { texts.iter().map(|text| chat::Detail::Output((*text).to_string())).collect() };
    let words = |tail: &[chat::Detail]| -> Vec<String> {
        tail.iter()
            .map(|detail| match detail {
                chat::Detail::Output(text) => text.clone(),
                other => format!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(words(&chat::tail_of(&lines(&["a", "b", "c"]))), ["a", "b", "c"], "fewer than five are all kept");
    assert_eq!(words(&chat::tail_of(&lines(&["a", "b", "c", "d", "e", "f", "g"]))), ["c", "d", "e", "f", "g"], "the last five of seven");
    // Lines that are not a line of the print are not part of it.
    let mixed = vec![chat::Detail::Output("x".into()), chat::Detail::Left(40), chat::Detail::Output("y".into()), chat::Detail::Exit(2)];
    assert_eq!(words(&chat::tail_of(&mixed)), ["x", "y"]);
    // Two thousand letters is the other bound: the lines that would pass it are left out whole, from the front.
    let long = "z".repeat(900);
    let three = lines(&["first", &long, &long, &long]);
    let kept = chat::tail_of(&three);
    assert_eq!(kept.len(), 2, "two of the long lines fit in 2000 letters and the third does not: {kept:?}");
    assert!(words(&kept).iter().all(|line| line.len() == 900));
    // A line that is alone is kept, however long: the card cuts it.
    let alone = chat::tail_of(&lines(&[&"q".repeat(3000)]));
    assert_eq!(alone.len(), 1);
}

// ---- a picture that a command printed is not part of its tail (`fix197` t2, b825) ------------------------------------------------------------------
//
// `golden_ask_pictures_perm` drew the link of a picture, `![image](file:///...)`, as text under `Running cargo test` while the permission's card, further down,
// already shows the picture. The rule of what is a picture is the card's own (`chat::picture_address`, which `chat_ui::pictures::picture_line` asks): a line
// that is only a link of a `file:` address with no space or bracket in it. A line that has words with a link, and a link that the card draws as words, are what
// the command printed and stay in the tail. The engine tells the tail (`Tool::tail_to_tell`) and the window keeps it as the call's `whole`: with the link out of
// it a call whose permission is open has nothing to show and no row (`PermissionPairs::tool_hidden`; the picture `golden_ask_pictures_perm` shows it), and the
// last test here is the engine's half: a print that is only a picture tells no tail.

/// The lines that a command printed, as the engine tells them.
fn printed(texts: &[&str]) -> Vec<chat::Detail> {
    texts.iter().map(|text| chat::Detail::Output((*text).to_string())).collect()
}

/// The words of the lines of a tail.
fn said(tail: &[chat::Detail]) -> Vec<String> {
    tail.iter()
        .map(|detail| match detail {
            chat::Detail::Output(text) => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// How the engine writes a picture that a tool sent (`acp::transcript::picture_text`): the path is percent-encoded, so the address is one word.
const SHOT: &str = "![image](file:///var/folders/ab/cd_ef/T/cursio-images/image-0123456789abcdef.png)";

#[test]
fn a_line_that_is_only_a_picture_is_not_in_the_tail_because_the_card_above_it_draws_it() {
    assert_eq!(said(&chat::tail_of(&printed(&["compiling", SHOT, "done"]))), ["compiling", "done"], "a link in the middle");
    assert_eq!(said(&chat::tail_of(&printed(&["compiling", "done", SHOT]))), ["compiling", "done"], "the link alone as the last line of the output");
    assert_eq!(said(&chat::tail_of(&printed(&["compiling", SHOT, SHOT]))), ["compiling"], "two links in a row");
    assert!(chat::tail_of(&printed(&[SHOT, SHOT])).is_empty(), "a print that is only pictures has no tail");
    // The room round the link does not make it words, and another word for the picture is the same picture.
    assert_eq!(said(&chat::tail_of(&printed(&["a", &format!("  {SHOT}\t"), "b"]))), ["a", "b"]);
    assert_eq!(said(&chat::tail_of(&printed(&["a", "![Calculator](file:///tmp/a.png)", "![](file:///tmp/b.png)", "b"]))), ["a", "b"]);
    // A path with spaces and brackets as the engine writes it, percent-encoded, is one word too.
    assert_eq!(said(&chat::tail_of(&printed(&["a", "![image](file:///tmp/My%20Shots%20%282%29/a%20b.png)", "b"]))), ["a", "b"]);
}

#[test]
fn a_line_that_has_words_with_a_link_keeps_its_words_and_so_does_a_link_that_the_card_draws_as_words() {
    let kept = |line: &str| said(&chat::tail_of(&printed(&["before", line, "after"])));
    for line in [
        "saved ![image](file:///tmp/a.png)",
        "![image](file:///tmp/a.png) saved",
        "![image](file:///tmp/a.png) ![image](file:///tmp/b.png)",
        // What the card draws as words (`chat_ui::pictures::picture_line` says None for each) is a line of what the command printed.
        "![image](file:///tmp/My Shots (2)/a b.png)",
        "![image](file:///tmp/a.png \"a title\")",
        "![image](https://example.com/a.png)",
        "![image](/tmp/a.png)",
        "![image]()",
    ] {
        assert_eq!(kept(line), ["before", line, "after"], "{line:?} is words");
    }
}

#[test]
fn a_picture_costs_the_tail_neither_a_line_nor_a_letter() {
    // Five lines are five lines with a picture between them.
    let seven = printed(&["a", "b", "c", SHOT, "d", "e", "f"]);
    assert_eq!(said(&chat::tail_of(&seven)), ["b", "c", "d", "e", "f"]);
    // And the address of a long path does not push the words out of the 2000 letters.
    let long = format!("![image](file:///{})", "p".repeat(3000));
    assert_eq!(said(&chat::tail_of(&printed(&["first", &long, "last"]))), ["first", "last"]);
}

/// What the window was told of what call `c1` has printed, one list of lines for each telling (`command_tail.rs` has the same for the rest of the tail).
fn told_tails(told: &[chat::Event]) -> Vec<Vec<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Output { id, lines } if id == "c1" => Some(said(lines)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_command_that_has_printed_only_a_picture_tells_no_tail_and_one_that_goes_on_with_words_tells_the_words() {
    let mut talk = at_work();
    let print = |lines: &[&str]| json!([{"type": "content", "content": {"type": "text", "text": lines.join("\n")}}]);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "cargo test", "kind": "execute", "status": "in_progress", "content": []}));
    talk.heard();
    // Only the link of a picture so far: nothing is told, so the window keeps nothing of the call and, while its permission is open, shows no row of it.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": print(&[SHOT])}));
    assert!(told_tails(&talk.heard()).is_empty(), "a print that is only a picture has no tail to tell");
    // Words after it are told, and the link is not among them.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": print(&[SHOT, "   Compiling a v1.0.0"])}));
    assert_eq!(told_tails(&talk.heard()), [["   Compiling a v1.0.0"]]);
}
