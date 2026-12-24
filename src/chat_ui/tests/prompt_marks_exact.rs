//! The commands of the bar over words that are hard on a text box (Cyrillic and emoji, a family of emoji joined in one, a letter with a mark that is its own, tabs, quotes, back ticks,
//! spaces at the ends of a line, blank lines, a line break of a PC) and over code that must stay as it was written: a command that only writes bytes is taken back, byte for
//! byte, by the same command again; every edit is on the edges of characters; and no command but the block of code touches a fence, a line inside one, or what a block holds.
//! The marks and the lists one by one are `prompt_marks_edits.rs`; what the window does with an edit is `window_tests/format_exact.rs`.

use crate::chat_ui::format_bar::Action;
use crate::chat_ui::prompt_marks::{Block, Edit, covered, line_ranges, link_at, set_link, toggle_block, toggle_mark, unlink};
use std::ops::Range;

/// The command as the bar runs it (`ChatView::format_field`), with an address for a link.
fn run(action: Action, text: &str, sel: Range<usize>) -> Option<Edit> {
    match (action.mark(), action.block()) {
        (Some(mark), _) => toggle_mark(text, sel, mark),
        (_, Some(block)) => toggle_block(text, sel, block),
        _ if link_at(text, &sel).is_some() => unlink(text, sel),
        _ => set_link(text, sel, "https://example.com/a?b=1&c=2"),
    }
}

/// Whether `new` is `old` with letters written in among them and none taken away or changed.
fn only_adds(old: &str, new: &str) -> bool {
    let mut rest = new.chars();
    old.chars().all(|letter| rest.by_ref().any(|next| next == letter))
}

/// Whether a line that the selection covers already begins as a list or a quote does. A list or a quote command makes such a selection all of one kind, and the same command again takes
/// the kind off all of it: that is the toggle of a mixed selection, and not the way back.
fn has_a_lead_in(text: &str, sel: &Range<usize>) -> bool {
    let lines = line_ranges(text);
    let (first, last) = covered(&lines, sel);
    lines[first..=last].iter().any(|line| {
        let words = text[line.clone()].trim_start();
        let digits = words.chars().take_while(char::is_ascii_digit).count();
        words.starts_with("- ") || words.starts_with("* ") || words.starts_with('>') || (digits > 0 && words[digits..].starts_with(". "))
    })
}

/// Whether an edge of the selection is in the middle of a run of one stroke (`*`, `~`, a back tick): the run is cut in two, and what the strokes of a mark make of such a run is the
/// business of the reader of Markdown and not of a way back.
fn cuts_a_run(text: &str, sel: &Range<usize>) -> bool {
    let inside = |at: usize| {
        let (before, after) = (text[..at].chars().next_back(), text[at..].chars().next());
        before == after && matches!(before, Some('*' | '~' | '`'))
    };
    inside(sel.start) || inside(sel.end)
}

/// Every place a selection may begin or end in `text`: the edge of each character, and the end.
fn edges(text: &str) -> Vec<usize> {
    text.char_indices().map(|(at, _)| at).chain([text.len()]).collect()
}

const WORDS: [&str; 15] = [
    "one two three",
    "  padded words  ",
    "привет, мир 🦀!",
    "👨‍👩‍👧‍👦 family and e\u{301} accent",
    "tab\tinside\tthe line",
    "say \"hi\" and 'bye' `x`",
    "snake_case and 2*3*4",
    "- a\n- b\n\nc",
    "1. a\n2. b\nc",
    "> q\n> r\ns",
    "x   \n\n\ny",
    "[label](https://e.com/a) and https://e.com/a_b",
    "a\r\nb",
    "**b** *i* ~~s~~ <u>u</u> `c`",
    "use ``` in words\nand ```py here",
];

#[test]
fn a_command_that_only_writes_bytes_is_taken_back_by_the_same_command_again_byte_for_byte() {
    let mut broken = Vec::new();
    let mut taken_back = 0;
    for text in WORDS {
        for &start in &edges(text) {
            for &end in edges(text).iter().filter(|&&end| end >= start) {
                for action in Action::ALL {
                    if (action.block().is_some_and(|block| block != Block::Code) && has_a_lead_in(text, &(start..end))) || cuts_a_run(text, &(start..end)) {
                        continue;
                    }
                    let Some(first) = run(action, text, start..end) else { continue };
                    let once = first.applied(text);
                    let ok = |at: usize, text: &str| at <= text.len() && text.is_char_boundary(at);
                    if !(ok(first.range.start, text) && ok(first.range.end, text) && first.range.start <= first.range.end) || !(ok(first.select.start, &once) && ok(first.select.end, &once)) {
                        broken.push(format!("{action:?} on {text:?} {start}..{end}: an edge that is not an edge of a character: {first:?}"));
                        continue;
                    }
                    if !only_adds(text, &once) {
                        continue;
                    }
                    match run(action, &once, first.select.clone()) {
                        Some(second) if second.applied(&once) == text => taken_back += 1,
                        Some(second) => broken.push(format!("{action:?} on {text:?} {start}..{end}: {once:?} and again {:?}", second.applied(&once))),
                        None => broken.push(format!("{action:?} on {text:?} {start}..{end}: {once:?} has no way back")),
                    }
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} of {} did not come back: {:#?}", broken.len(), broken.len() + taken_back, &broken[..broken.len().min(8)]);
    assert!(taken_back > 2000, "a good many selections were tried: {taken_back}");
}

#[test]
fn an_empty_strike_at_the_start_of_a_line_does_not_turn_the_rest_into_code() {
    for spaces in ["", " ", "  ", "   "] {
        let prefix = format!("before\n{spaces}");
        let draft = format!("{prefix}\nafter");
        let at = prefix.len();
        let edit = run(Action::Strike, &draft, at..at).unwrap();
        let mut once = edit.applied(&draft);
        assert!(run(Action::Bold, &once, once.len() - 5..once.len()).is_some());
        assert_eq!(run(Action::Strike, &once, edit.select.clone()).unwrap().applied(&once), draft);
        once.replace_range(edit.select, "word");
        assert_eq!(once, format!("{prefix}~~word~~\nafter"));
    }
    assert!(run(Action::Strike, "~~~~\ncode\n~~~~", 2..2).is_none());
}

/// A block of code with what a program holds: trailing spaces, a tab, a letter of each script, back ticks, a line of nothing.
const CODE: &str = "before\n```rs\nfn  main() {\n\tprintln!(\"привет 🦀\");   \n\n    // ```not a fence```\n}\n```\nafter";

#[test]
fn no_command_but_the_block_of_code_touches_the_words_of_a_block_or_its_fences() {
    let block = CODE.find("```rs").unwrap()..CODE.rfind("```\nafter").unwrap() + 3;
    let mut seen = 0;
    for &start in edges(CODE).iter().filter(|&&at| at >= block.start && at <= block.end) {
        for &end in edges(CODE).iter().filter(|&&at| at >= start && at <= block.end) {
            for action in Action::ALL.into_iter().filter(|action| *action != Action::CodeBlock) {
                assert!(run(action, CODE, start..end).is_none(), "{action:?} inside the block, {start}..{end}");
                seen += 1;
            }
        }
    }
    assert!(seen > 1000, "{seen}");
}

#[test]
fn the_block_of_code_command_keeps_every_byte_a_block_holds_and_the_fences_that_it_holds_are_not_broken() {
    let body = &CODE[CODE.find("fn  main").unwrap()..CODE.rfind("\n```\nafter").unwrap()];
    // Taking the fences away: the words inside are what is left, with the spaces at the ends of their lines.
    let inside = CODE.find("println").unwrap();
    let off = toggle_block(CODE, inside..inside, Block::Code).expect("the fences are taken away");
    assert_eq!(off.applied(CODE), format!("before\n{body}\nafter"));
    // Putting a block of code round words that hold a block: a longer fence, so that the fences inside it stay words of it, and the same command again gives the words back.
    let all = 0..CODE.len();
    let wrapped = toggle_block(CODE, all.clone(), Block::Code).expect("the words are put in a block");
    let once = wrapped.applied(CODE);
    assert_eq!(once, format!("````\n{CODE}\n````"));
    let back = toggle_block(&once, wrapped.select.clone(), Block::Code).expect("and taken out again");
    assert_eq!(back.applied(&once), CODE);
    // Words that cut a block in two are left alone.
    let cut = CODE.find("println").unwrap()..CODE.len();
    assert!(toggle_block(CODE, cut, Block::Code).is_none());
}
