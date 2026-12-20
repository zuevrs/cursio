//! The marks and the lists of the words in the field of a Thread, as pure edits of its text: what each command writes, that the same command twice gives the text
//! back, that nothing is a mark inside a block of code, and that the keys that run the commands are bound to nothing else. What the field does with an edit
//! (one step of undo, the selection kept) is `window_tests/format_keys.rs`.

use crate::chat_ui::format_bar::Action;
use crate::chat_ui::prompt_marks::{Block, Edit, Mark, active, toggle_block, toggle_mark};
use crate::keymap::chord::Chord;
use crate::keymap::edit::same_key;
use gpui_kit::Keystroke;
use std::ops::Range;

const OPEN: char = '«';
const CLOSE: char = '»';
const NOTHING: &str = "nothing";
const BLOCKS: [Block; 4] = [Block::Bullet, Block::Ordered, Block::Quote, Block::Code];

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

/// What `mark` does to the words that are selected in `shown`.
fn marked(shown: &str, mark: Mark) -> String {
    let (text, selection) = read(shown);
    toggle_mark(&text, selection, mark).map_or_else(|| NOTHING.to_string(), |edit| show(&text, &edit))
}

/// What `block` does to the lines that the selection in `shown` covers.
fn blocked(shown: &str, block: Block) -> String {
    let (text, selection) = read(shown);
    toggle_block(&text, selection, block).map_or_else(|| NOTHING.to_string(), |edit| show(&text, &edit))
}

#[test]
fn a_mark_goes_round_the_words_that_are_selected_and_the_spaces_at_their_ends_stay_outside() {
    let cases = [
        (Mark::Bold, "say «hello» now", "say **«hello»** now"),
        (Mark::Italic, "say «hello» now", "say *«hello»* now"),
        (Mark::Underline, "say «hello» now", "say <u>«hello»</u> now"),
        (Mark::Strike, "say «hello» now", "say ~~«hello»~~ now"),
        (Mark::Code, "say «hello» now", "say `«hello»` now"),
        (Mark::Bold, "say« hello »now", "say **«hello»** now"),
        (Mark::Italic, "«two words»", "*«two words»*"),
        (Mark::Bold, "«héllo wörld 🦀»", "**«héllo wörld 🦀»**"),
    ];
    for (mark, before, after) in cases {
        assert_eq!(marked(before, mark), after, "{mark:?} on {before}");
    }
}

#[test]
fn the_same_mark_again_takes_it_off_and_gives_the_text_back() {
    let plain = ["say «hello» now", "«hello»", "a «b c» d", "«one\ntwo»", "- «item»", "> «quoted words»", "x« y »z", "1. «one»\n2. two"];
    for mark in Mark::ALL {
        let texts = plain.iter().copied().chain((mark != Mark::Code).then_some("«a `b` c»"));
        for before in texts {
            let (original, _) = read(before);
            let once = marked(before, mark);
            assert_ne!(once, NOTHING, "{mark:?} on {before} writes something");
            assert_ne!(read(&once).0, original, "{mark:?} on {before} changes the text");
            let twice = marked(&once, mark);
            assert_eq!(read(&twice).0, original, "{mark:?} twice on {before}: {once} then {twice}");
        }
    }
}

#[test]
fn words_taken_out_of_the_middle_of_a_mark_leave_the_rest_in_it_on_both_sides() {
    let cases = [
        (Mark::Bold, "**ab «cd» ef**", "**ab** «cd» **ef**"),
        (Mark::Italic, "*a «b» c*", "*a* «b» *c*"),
        (Mark::Strike, "~~one «two» three~~", "~~one~~ «two» ~~three~~"),
        (Mark::Bold, "**«ab» cd**", "«ab» **cd**"),
        (Mark::Bold, "**ab «cd»**", "**ab** «cd»"),
        (Mark::Underline, "<u>«all»</u>", "«all»"),
    ];
    for (mark, before, after) in cases {
        assert_eq!(marked(before, mark), after, "{mark:?} off on {before}");
    }
}

#[test]
fn words_that_reach_into_a_mark_join_it_and_a_mark_of_another_kind_is_taken_in_whole_so_that_none_cross() {
    let cases = [
        (Mark::Bold, "**a«b** c»", "**«ab c»**"),
        (Mark::Bold, "«a **b**» c", "**«a b»** c"),
        (Mark::Italic, "«**a** b»", "*«**a** b»*"),
        (Mark::Italic, "**a«b** c»", "*«**ab** c»*"),
        (Mark::Strike, "«~~a~~ b ~~c~~»", "~~«a b c»~~"),
    ];
    for (mark, before, after) in cases {
        assert_eq!(marked(before, mark), after, "{mark:?} on {before}");
    }
}

#[test]
fn code_holds_its_words_as_they_are_and_takes_the_marks_inside_them_away() {
    assert_eq!(marked("«**a** b»", Mark::Code), "`«a b»`");
    assert_eq!(marked("«a`b»", Mark::Code), "``«a`b»``");
    assert_eq!(marked("«a`»", Mark::Code), "`` «a`» ``");
    assert_eq!(marked("«`a`»", Mark::Code), "«a»");
    // Code that holds a back tick at its end gives its two spaces back.
    assert_eq!(marked("`` «a`» ``", Mark::Code), "«a`»");
    // A mark is never written inside a run of code: the code is taken in whole.
    assert_eq!(marked("`ab«cd»`", Mark::Bold), "**«`abcd`»**");
}

#[test]
fn a_mark_goes_round_each_line_of_a_selection_and_not_the_breaks_between_them() {
    assert_eq!(marked("«one\ntwo»", Mark::Bold), "**«one**\n**two»**");
    assert_eq!(marked("**«one**\n**two»**", Mark::Bold), "«one\ntwo»");
    assert_eq!(marked("«one\n\ntwo»", Mark::Italic), "*«one*\n\n*two»*");
    assert_eq!(marked("«one\n»two", Mark::Italic), "*«one»*\ntwo");
}

#[test]
fn the_lead_of_a_line_is_never_inside_a_mark() {
    assert_eq!(marked("- «item» one", Mark::Bold), "- **«item»** one");
    assert_eq!(marked("«- item»", Mark::Bold), "- **«item»**");
    assert_eq!(marked("«1. one\n2. two»", Mark::Italic), "1. *«one*\n2. *two»*");
    assert_eq!(marked("> «quoted»", Mark::Strike), "> ~~«quoted»~~");
    assert_eq!(marked("«- »", Mark::Bold), NOTHING);
}

#[test]
fn with_no_words_selected_a_mark_is_a_pair_with_the_caret_between_and_a_caret_inside_one_takes_it_away() {
    assert_eq!(marked("a«»b", Mark::Bold), "a**«»**b");
    assert_eq!(marked("a«»b", Mark::Italic), "a*«»*b");
    assert_eq!(marked("«»", Mark::Code), "`«»`");
    assert_eq!(marked("a**«»**b", Mark::Bold), "a«»b");
    assert_eq!(marked("a*«»*b", Mark::Italic), "a«»b");
    assert_eq!(marked("**a«»b**", Mark::Bold), "a«»b");
    // The pair of a bold is no italic: italic goes in beside it, inside the words.
    assert_eq!(marked("a**«»**b", Mark::Italic), "a***«»***b");
}

#[test]
fn what_is_inside_a_fence_of_code_is_not_given_marks_and_no_list_lead() {
    for mark in Mark::ALL {
        assert_eq!(marked("```\nlet «x»\n```", mark), NOTHING, "{mark:?} inside a fence");
        assert_eq!(marked("```rust\nlet «x»", mark), NOTHING, "{mark:?} in a fence that is never closed");
    }
    assert_eq!(blocked("```\n«x»\n```", Block::Bullet), NOTHING);
    assert_eq!(blocked("```\n«x»\n```", Block::Quote), NOTHING);
    // The words round a fence are the text's own.
    assert_eq!(marked("«before»\n```\nx\n```", Mark::Bold), "**«before»**\n```\nx\n```");
    // Three back ticks and words on one line are code inside a line, not a fence.
    assert_eq!(marked("```inline``` «x»", Mark::Bold), "```inline``` **«x»**");
}

#[test]
fn a_stroke_that_is_escaped_is_not_a_mark_and_the_stars_inside_code_are_code() {
    assert_eq!(marked(r"\*\*«a»\*\*", Mark::Bold), r"\*\***«a»**\*\*");
    assert_eq!(marked("`**«a»**`", Mark::Bold), "**«`**a**`»**");
}

#[test]
fn a_selection_that_is_not_on_a_character_or_not_in_the_text_is_taken_to_the_nearest_one_and_never_panics() {
    let sound = |text: &str, edit: &Edit| {
        let now = edit.applied(text);
        assert!(edit.range.start <= edit.range.end && edit.range.end <= text.len(), "{text:?}: {edit:?}");
        assert!(edit.select.start <= edit.select.end && now.is_char_boundary(edit.select.start) && now.is_char_boundary(edit.select.end), "{text:?}: {edit:?}");
        assert!(edit.select.end <= now.len(), "{text:?}: {edit:?}");
    };
    let text = "héllo wörld 🦀";
    for start in 0..=text.len() + 2 {
        for end in 0..=text.len() + 2 {
            for mark in Mark::ALL {
                if let Some(edit) = toggle_mark(text, start..end, mark) {
                    sound(text, &edit);
                }
            }
            for block in BLOCKS {
                if let Some(edit) = toggle_block(text, start..end, block) {
                    sound(text, &edit);
                }
            }
        }
    }
    for text in ["", " ", "\n", "\n\n", "```", "``", "**", "~~", "<u>", "</u>", "[]()", "- ", "1.", ">", "> > >", "\u{2028}", "\\", "`\\`", "*\\"] {
        for mark in Mark::ALL {
            if let Some(edit) = toggle_mark(text, 0..text.len(), mark) {
                sound(text, &edit);
            }
        }
        for block in BLOCKS {
            if let Some(edit) = toggle_block(text, 0..text.len(), block) {
                sound(text, &edit);
            }
        }
    }
    // A selection that is the wrong way round (a drag from the right to the left, if one is ever handed on so) is the same selection.
    let backwards = Range { start: 9, end: 4 };
    assert_eq!(toggle_mark("say hello now", backwards, Mark::Bold), toggle_mark("say hello now", 4..9, Mark::Bold));
}

#[test]
fn a_bullet_list_is_a_dash_at_the_head_of_each_line_that_is_not_blank() {
    assert_eq!(blocked("«one\ntwo»", Block::Bullet), "- «one\n- two»");
    assert_eq!(blocked("«one\n\ntwo»", Block::Bullet), "- «one\n\n- two»");
    assert_eq!(blocked("a«»b", Block::Bullet), "- a«»b");
    assert_eq!(blocked("«»", Block::Bullet), "- «»");
    assert_eq!(blocked("one\n«two»\nthree", Block::Bullet), "one\n- «two»\nthree");
    // A selection that ends at the very start of a line does not reach that line.
    assert_eq!(blocked("«a\n»b", Block::Bullet), "- «a\n»b");
}

#[test]
fn a_numbered_list_counts_from_one_again_after_a_blank_line() {
    assert_eq!(blocked("«a\nb\nc»", Block::Ordered), "1. «a\n2. b\n3. c»");
    assert_eq!(blocked("«a\n\nb»", Block::Ordered), "1. «a\n\n1. b»");
    assert_eq!(blocked("1. «a\n2. b»", Block::Ordered), "«a\nb»");
    assert_eq!(blocked("1) «a\n2) b»", Block::Ordered), "«a\nb»");
    assert_eq!(blocked("10. «a»", Block::Ordered), "«a»");
}

#[test]
fn a_list_of_the_other_kind_is_turned_into_this_one_and_a_mixed_selection_is_made_all_of_one() {
    assert_eq!(blocked("- «a\n- b»", Block::Ordered), "1. «a\n2. b»");
    assert_eq!(blocked("1. «a\n2. b»", Block::Bullet), "- «a\n- b»");
    assert_eq!(blocked("«- a\nb»", Block::Bullet), "- «a\n- b»");
    assert_eq!(blocked("- «a\n- b»", Block::Bullet), "«a\nb»");
    // A list inside a quote keeps the quote.
    assert_eq!(blocked("> «a»", Block::Bullet), "> - «a»");
    assert_eq!(blocked("> - «a»", Block::Bullet), "> «a»");
}

#[test]
fn a_quote_is_a_greater_than_sign_at_the_head_of_each_line_and_one_more_for_a_list_inside_it() {
    assert_eq!(blocked("«a\nb»", Block::Quote), "> «a\n> b»");
    assert_eq!(blocked("> «a\n> b»", Block::Quote), "«a\nb»");
    assert_eq!(blocked("«- a»", Block::Quote), "> - «a»");
    assert_eq!(blocked("> > «a»", Block::Quote), "> «a»");
    assert_eq!(blocked("«a\n> b»", Block::Quote), "> «a\n> b»");
    assert_eq!(blocked("  «a»", Block::Quote), "  > «a»");
}

#[test]
fn a_block_of_code_is_a_fence_before_the_lines_and_after_them_and_a_longer_one_where_the_words_have_a_fence() {
    assert_eq!(blocked("«a\nb»", Block::Code), "```\n«a\nb»\n```");
    assert_eq!(blocked("x\n«a»\ny", Block::Code), "x\n```\n«a»\n```\ny");
    assert_eq!(blocked("«»", Block::Code), "```\n«»\n```");
    assert_eq!(blocked("«use ```x``` here»", Block::Code), "````\n«use ```x``` here»\n````");
}

#[test]
fn a_selection_inside_a_fenced_block_takes_the_fences_away_and_keeps_what_was_inside() {
    assert_eq!(blocked("```\n«a\nb»\n```", Block::Code), "«a\nb»");
    assert_eq!(blocked("```rust\nfn «x»() {}\n```", Block::Code), "«fn x() {}»");
    assert_eq!(blocked("before\n```\n«a»\n```\nafter", Block::Code), "before\n«a»\nafter");
    // A block that was never closed runs to the end.
    assert_eq!(blocked("```\n«a»", Block::Code), "«a»");
    assert_eq!(blocked("```\n```\n«»", Block::Bullet), "```\n```\n- «»");
}

#[test]
fn words_that_hold_whole_fenced_blocks_are_put_in_a_longer_fence_and_the_command_again_takes_it_off() {
    let cases = [
        ("«intro\n```py\ncode\n```»", "````\n«intro\n```py\ncode\n```»\n````"),
        ("«```\na\n```\nbetween\n```\nb\n```»", "````\n«```\na\n```\nbetween\n```\nb\n```»\n````"),
        // A block that was never closed is whole where the words reach the last line.
        ("«intro\n```\ncode»", "````\n«intro\n```\ncode»\n````"),
        ("«x\n````md\n```\ny\n```\n````»", "`````\n«x\n````md\n```\ny\n```\n````»\n`````"),
    ];
    for (before, after) in cases {
        assert_eq!(blocked(before, Block::Code), after, "{before:?}");
        assert_eq!(blocked(after, Block::Code), before, "and the command again, on the words inside the new fence, gives the words as they were: {before:?}");
    }
}

#[test]
fn words_that_cut_a_fenced_block_in_two_get_no_fence_and_the_bar_has_no_code_lit_for_them() {
    for before in ["```\nin «block\n```\nafter»", "«before\n```\nin» block\n```", "«a\n```\nb»\n```", "```\n«b\n```\nafter»"] {
        assert_eq!(blocked(before, Block::Code), NOTHING, "{before:?}");
        let (text, selection) = read(before);
        assert!(!active(&text, selection).block(Block::Code), "the command would not be a fence for these words, so it is not lit: {before:?}");
    }
    let (text, selection) = read("```\n«a\nb»\n```");
    assert!(active(&text, selection).block(Block::Code), "it is lit for words that are in one block");
}

#[test]
fn a_stroke_that_would_join_a_run_of_the_same_stroke_beside_it_is_not_written() {
    // `2*3*4` and the like are words of arithmetic and globs: a mark at their edge would make `***` of them, which no reader takes as it was written.
    for (before, mark) in [
        ("«snake_case and 2»*3*4", Mark::Italic),
        ("a ~~b~~«c»", Mark::Strike),
        ("`x`«y»", Mark::Code),
        ("«»`x`", Mark::Code),
        ("`x`«»", Mark::Code),
        ("«»**b**", Mark::Bold),
        ("*«»*b*", Mark::Bold),
    ] {
        assert_eq!(marked(before, mark), NOTHING, "{mark:?} on {before}");
    }
    // Bold at the edge of an italic is not refused any more (it was, while a run of three stars that may open or close was always read as an opening): the two strokes
    // of the bold and the first of the italic are a run that closes the bold and opens the italic, as the Thread reads it, so the words are bold, the italic is as
    // it was, and the same command again gives the words back.
    assert_eq!(marked("«snake_case and 2»*3*4", Mark::Bold), "**«snake_case and 2»***3*4");
    assert_eq!(marked("**«snake_case and 2»***3*4", Mark::Bold), "«snake_case and 2»*3*4");
    // Where a space or another stroke stands between, the mark goes in as always, and a mark that is a pair round the words goes in round words that another mark is round too.
    assert_eq!(marked("«snake_case and 2» *3*4", Mark::Bold), "**«snake_case and 2»** *3*4");
    assert_eq!(marked("*«i»*", Mark::Bold), "***«i»***");
    assert_eq!(marked("a*«b»*c", Mark::Strike), "a*~~«b»~~*c");
}

#[test]
fn a_selection_that_is_inside_a_run_of_code_has_the_mark_round_the_whole_of_the_code() {
    assert_eq!(marked("say `«x»`", Mark::Bold), "say **«`x`»**", "the code is taken in whole: no stroke is written inside it");
    assert_eq!(marked("say «`x`»", Mark::Bold), "say **«`x`»**");
}

#[test]
fn the_same_block_twice_gives_the_text_back() {
    let texts = ["«one»", "«one\ntwo»", "«one\n\ntwo»", "a\n«b»\nc", "«»"];
    for block in BLOCKS {
        for before in texts {
            let (original, _) = read(before);
            let once = blocked(before, block);
            assert_ne!(once, NOTHING, "{block:?} on {before}");
            assert_ne!(read(&once).0, original, "{block:?} on {before} changes the text");
            let twice = blocked(&once, block);
            assert_eq!(read(&twice).0, original, "{block:?} twice on {before}: {once} then {twice}");
        }
    }
}

#[test]
fn the_selection_after_a_block_command_is_still_on_the_words_that_were_selected() {
    let cases = [("«one\ntwo»", Block::Bullet), ("«one\ntwo»", Block::Ordered), ("«one\ntwo»", Block::Quote), ("- «a»", Block::Ordered), ("> > «a»", Block::Quote), ("«- a\nb»", Block::Bullet)];
    // The words with the leads of the lines taken off: the dashes, the signs, the numbers and the breaks.
    let words = |text: &str, range: &Range<usize>| text[range.clone()].chars().filter(|c| c.is_alphabetic()).collect::<String>();
    for (before, block) in cases {
        let (text, selection) = read(before);
        let edit = toggle_block(&text, selection.clone(), block).expect("an edit");
        assert_eq!(words(&edit.applied(&text), &edit.select), words(&text, &selection), "{block:?} on {before}: {}", show(&text, &edit));
    }
}

fn press_or_none(text: &'static str, pc: bool) -> Option<Action> {
    Keystroke::parse(text).ok().and_then(|keystroke| Action::for_press(&keystroke, pc))
}

#[test]
fn the_keys_of_the_commands_are_read_for_the_system_the_window_runs_on() {
    // The lists are Shift and a digit: a Mac and a PC send the sign that Shift makes with no Shift held (`cmd-&`), and the table writes the key with Shift (`cmd-shift-7`).
    // It is the one key, and either way of saying it is the command's.
    let mac = [
        ("cmd-i", Action::Italic),
        ("cmd-u", Action::Underline),
        ("cmd-shift-x", Action::Strike),
        ("cmd-shift-7", Action::Ordered),
        ("cmd-&", Action::Ordered),
        ("cmd-shift-8", Action::Bullet),
        ("cmd-*", Action::Bullet),
    ];
    for (keys, action) in mac {
        assert_eq!(press_or_none(keys, false), Some(action), "{keys} on a Mac");
        assert_eq!(press_or_none(keys, true), None, "{keys} is not a PC's key");
    }
    let pc = [("ctrl-i", Action::Italic), ("ctrl-shift-7", Action::Ordered), ("ctrl-&", Action::Ordered), ("ctrl-shift-8", Action::Bullet), ("ctrl-*", Action::Bullet)];
    for (keys, action) in pc {
        assert_eq!(press_or_none(keys, true), Some(action), "{keys} on a PC");
        assert_eq!(press_or_none(keys, false), None, "{keys} is not a Mac's key");
    }
    // The chords that the window has for Files, Changes, finding a file and the Changes tab are not taken, nor is the field's own `Ctrl+U`, nor the window's
    // `Ctrl+Shift+X` for the switch between the Thread and the Terminal.
    for keys in ["cmd-b", "cmd-e", "cmd-shift-b", "cmd-alt-c", "cmd-shift-i", "cmd-alt-i", "cmd-shift-u"] {
        assert_eq!(press_or_none(keys, false), None, "{keys} on a Mac");
    }
    for keys in ["ctrl-u", "ctrl-shift-x", "ctrl-b", "ctrl-e", "ctrl-alt-i", "ctrl-shift-i"] {
        assert_eq!(press_or_none(keys, true), None, "{keys} on a PC");
    }
}

#[test]
fn no_key_of_a_command_is_a_key_that_the_window_has_for_something_else() {
    let mac: Vec<Chord> = crate::keymap::table::ROWS.iter().flat_map(|row| row.binds.iter()).flat_map(|bind| bind.chords.iter()).filter_map(|chord| Chord::parse(chord)).collect();
    let pc: Vec<Chord> = crate::keymap::windows::ENTRIES
        .iter()
        .filter_map(|entry| match &entry.plan {
            crate::keymap::windows::Plan::Keys(binds) => Some(*binds),
            _ => None,
        })
        .flat_map(|binds| binds.iter())
        .flat_map(|bind| bind.chords.iter())
        .filter_map(|chord| Chord::parse(chord))
        .collect();
    assert!(mac.len() > 50 && pc.len() > 50, "both tables are read: {} and {} chords", mac.len(), pc.len());
    // The keys are compared as the keymap compares them: Shift and a digit, and the sign that it makes, are one key (`same_key`).
    let (mac, pc): (Vec<Chord>, Vec<Chord>) = (mac.iter().map(same_key).collect(), pc.iter().map(same_key).collect());
    for action in Action::ALL {
        if let Some(chord) = action.chord(false) {
            assert!(!mac.contains(&same_key(&chord)), "{action:?} on a Mac: {} is a key of the window", chord.unparse());
        }
        if let Some(chord) = action.chord(true) {
            assert!(!pc.contains(&same_key(&chord)), "{action:?} on a PC: {} is a key of the window", chord.unparse());
        }
    }
}
