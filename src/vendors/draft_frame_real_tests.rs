//! The reader of the words in an agent's box (`draft_frame`) on the screens the agents REALLY draw (`fix203_real_screens` t2, t3 and t8; the table is
//! `real_screens_tests`). The older tests (`draft_frame_tests`) read screens that were written by hand, and stay as they are: an older look of an agent
//! is still read, and a new fact is a new test beside them.

use super::draft_frame::read;
use super::real_screens_tests::{SCREENS, Screen, screens_of};
use super::{claude as claude_card, codex as codex_card};

/// What the reader finds on a screen of the table: the whole screen as the capture kept it, and the width of the terminal it was drawn on.
fn found(screen: &Screen) -> Option<String> {
    read(screen.frame()?, screen.text, screen.columns)
}

/// Every row of one agent: the reader finds exactly what the table says, or nothing where it says nothing. The failures of all rows are listed at once.
fn every_row_of(key: &'static str) {
    let mut wrong = Vec::new();
    let mut count = 0;
    for screen in screens_of(key) {
        count += 1;
        let got = found(screen);
        if got.as_deref() != screen.words {
            wrong.push(format!("{}: found {:?}, the table says {:?}", screen.label(), got, screen.words));
        }
    }
    assert!(count > 0, "the table has rows of {key}");
    assert!(wrong.is_empty(), "{} of {count} screens of {key} read wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Codex's card on a screen that is 110 columns wide, and Claude Code's.
fn codex(screen: &str) -> Option<String> {
    read(&codex_card::DRAFT_FRAME, screen, 110)
}

fn claude(screen: &str, columns: usize) -> Option<String> {
    read(&claude_card::DRAFT_FRAME, screen, columns)
}

/// The two rows that Codex 0.166.0 draws under its box (read from `real_screens/codex-*`): the model, its effort and the folder, and under it, while
/// the box shows its placeholder, the hint row.
const MODEL_ROW: &str = "  GPT-6.1-Sol ultra \u{b7} /work/app";
const HINT_ROW: &str = "  \u{2190} for agents \u{b7} ? for shortcuts";

/// A screen of Codex as it draws it now: what is above, the rows of the box, ONE blank row, and the foot.
fn codex_screen(above: &str, box_rows: &[&str], foot: &[&str]) -> String {
    format!("{above}\n{}\n\n{}\n", box_rows.join("\n"), foot.join("\n"))
}

// ---- the real screens, row for row ------------------------------------------------------------------------------------------------------

#[test]
fn every_real_screen_of_codex_reads_as_its_state_says() {
    every_row_of("codex");
}

#[test]
fn every_real_screen_of_claude_code_reads_as_its_state_says() {
    every_row_of("claude");
}

#[test]
fn a_card_that_has_a_frame_is_read_on_every_real_screen_of_its_agent_and_the_others_are_left_alone() {
    for screen in SCREENS {
        match screen.frame() {
            Some(_) => assert_eq!(found(screen).as_deref(), screen.words, "{}", screen.label()),
            None => assert_eq!(screen.words, None, "{}: no card, nothing is read", screen.label()),
        }
    }
}

#[test]
fn a_card_does_not_read_the_screen_of_the_other_agent() {
    for screen in screens_of("claude").filter(|screen| screen.typed.is_some()) {
        assert_eq!(read(&codex_card::DRAFT_FRAME, screen.text, screen.columns), None, "Codex's card on {}", screen.label());
    }
    for screen in screens_of("codex").filter(|screen| screen.typed.is_some()) {
        assert_eq!(read(&claude_card::DRAFT_FRAME, screen.text, screen.columns), None, "Claude's card on {}", screen.label());
    }
}

// ---- Codex 0.166.0: the mark and the foot -----------------------------------------------------------------------------------------------

#[test]
fn the_older_mark_of_codex_is_still_read_beside_the_new_one() {
    // The start screen of Codex 0.166.0 (`real_screens/codex-0.166.0_110x34_empty.txt`) has the old `›`, and a Computer over ssh may run a Codex that
    // draws it always: all three marks begin a box, and the same words are read under each (two short rows are two lines: a person pressed Return).
    for mark in ['\u{203a}', '\u{bb}', '\u{258c}'] {
        let screen = codex_screen("\u{2022} done\n", &[&format!("{mark} fix the parser"), "  and then the lexer"], &[MODEL_ROW]);
        assert_eq!(codex(&screen).as_deref(), Some("fix the parser\nand then the lexer"), "{mark}");
    }
}

#[test]
fn the_foot_of_codex_may_carry_the_title_of_the_thread_and_the_hint_row_under_a_box_with_words() {
    let with_title = "  GPT-6.1-Sol ultra \u{b7} /work/app \u{b7} Reply with PONG";
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[with_title])).as_deref(), Some("some words"));
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[with_title, HINT_ROW])).as_deref(), Some("some words"));
    // The hint row alone is a foot too: the older look had no model row at all.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[HINT_ROW])).as_deref(), Some("some words"));
}

#[test]
fn a_choice_that_has_the_mark_of_the_box_is_never_words() {
    // The card of a command, as Codex asks it: the chosen row begins with the mark that the box begins with.
    let ask = "  Would you like to run the following command?\n\n  $ rm -rf build\n";
    assert_eq!(codex(&codex_screen(ask, &["\u{bb} 1. Yes, proceed (y)", "  2. No (esc)"], &[MODEL_ROW])), None);
    // The same with none of the card's own words about a question: the number is what says it is a choice.
    assert_eq!(codex(&codex_screen("\u{2022} Pick one\n", &["\u{bb} 1. first", "  2. second"], &[MODEL_ROW])), None);
    assert_eq!(codex(&codex_screen("", &["\u{bb} 12. twelfth"], &[MODEL_ROW])), None);
    // A number that runs into its words is words.
    assert_eq!(codex(&codex_screen("", &["\u{bb} 1.5 times as fast"], &[MODEL_ROW])).as_deref(), Some("1.5 times as fast"));
}

#[test]
fn a_mark_in_the_middle_of_a_reply_is_not_the_box_the_box_is_the_last_thing() {
    let reply = "\u{2022} The shell printed:\n  \u{bb} old words in a quote\n  and more of the reply\n";
    // The real box under it, with words: the box at the foot is the one.
    assert_eq!(codex(&codex_screen(reply, &["\u{bb} real words"], &[MODEL_ROW])).as_deref(), Some("real words"));
    // The real box is empty: nothing is read, and the quote above it is not taken instead.
    assert_eq!(codex(&codex_screen(reply, &["\u{bb} Ask Codex to do anything"], &[MODEL_ROW, HINT_ROW])), None);
    // There is no box at the foot: the rows of the reply stand between the quote and the foot, and the quote is not the box.
    assert_eq!(codex(&format!("{reply}\n{MODEL_ROW}\n")), None);
    // A sent message with the old mark, higher up, is the same: the live box lies between it and the foot.
    let sent = "\u{203a} Reply with the single word PONG and nothing else.\n\n\u{2022} PONG\n\n  Worked for 3s \u{2022} 08:23\n";
    assert_eq!(codex(&codex_screen(sent, &["\u{bb} half typed again"], &[MODEL_ROW])).as_deref(), Some("half typed again"));
    assert_eq!(codex(&codex_screen(sent, &["\u{bb} Ask Codex to do anything"], &[MODEL_ROW, HINT_ROW])), None);
}

#[test]
fn the_foot_of_claude_code_is_not_the_foot_of_codex() {
    // Claude Code's own foot under a box that Codex's mark begins: a row that begins with a symbol is no model.
    let claude_foot = "  \u{23f5}\u{23f5} auto mode on (shift+tab to cycle) \u{b7} \u{2190} for agents";
    assert_eq!(codex(&codex_screen("", &["\u{bb} half typed words here"], &[claude_foot])), None);
    assert_eq!(codex(&codex_screen("", &["\u{bb} half typed words here"], &["  \u{23f5}\u{23f5} auto mode on (shift+tab to cycle)"])), None);
    // And the whole of Claude Code's real screens, under Codex's card, is read as nothing (`a_card_does_not_read_the_screen_of_the_other_agent`).
}

#[test]
fn a_foot_with_no_blank_row_before_it_is_not_a_foot() {
    assert_eq!(codex(&format!("\u{2022} done\n\n\u{bb} some words\n{MODEL_ROW}\n")), None);
    // Two blank rows are not one: the second belongs to the box, and a blank row is not indented under the mark.
    assert_eq!(codex(&format!("\u{2022} done\n\n\u{bb} some words\n\n\n{MODEL_ROW}\n")), None);
    // One blank row and the foot is the whole of it.
    assert_eq!(codex(&format!("\u{2022} done\n\n\u{bb} some words\n\n{MODEL_ROW}\n")).as_deref(), Some("some words"));
}

#[test]
fn a_model_row_that_has_no_dot_between_its_parts_is_not_a_foot() {
    for row in ["  GPT-6.1-Sol ultra /work/app", "  GPT-6.1-Sol ultra\u{b7}/work/app", "  GPT-6.1-Sol", "  /work/app"] {
        assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[row])), None, "{row:?}");
    }
    // Not indented as the rest of the box is.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &["GPT-6.1-Sol ultra \u{b7} /work/app"])), None);
}

#[test]
fn nothing_but_the_foot_stands_under_the_box_and_it_is_at_most_two_rows() {
    // A third row under the foot, which is no hint.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, HINT_ROW, "  a row of a program"])), None);
    // Three rows that all look like a foot are more than the agent draws.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, MODEL_ROW, HINT_ROW])), None);
    // A row of a program under a foot that is whole.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, "$ ls"])), None);
}

#[test]
fn what_codex_shows_in_an_empty_box_is_the_cards_own_and_never_words() {
    for placeholder in ["Ask Codex to do anything", "Explain this codebase", "Run /review on my current changes"] {
        let screen = codex_screen("", &[&format!("\u{bb} {placeholder}")], &[MODEL_ROW, HINT_ROW]);
        assert_eq!(codex(&screen), None, "{placeholder}");
    }
}

// ---- Claude Code 2.1.295: the hint line above the box ------------------------------------------------------------------------------------

/// A Claude Code screen as it draws it now: a line of hints above the top rule (at the right), the two rules as wide as the screen, the rows of the box
/// between them, one blank row and the foot.
fn claude_screen(columns: usize, hint: &str, box_rows: &[&str]) -> String {
    let rule = "\u{2500}".repeat(columns);
    let hint_row = format!("{hint:>columns$}");
    format!("\u{23fa} done\n\n{hint_row}\n{rule}\n{}\n{rule}\n\n  \u{23f5}\u{23f5} auto mode on (shift+tab to cycle)\n", box_rows.join("\n"))
}

#[test]
fn the_hint_line_above_the_top_rule_is_never_words_and_never_part_of_the_box() {
    for columns in [110, 70] {
        for hint in ["\u{25c8} max \u{b7} /effort", "ctrl+g to edit in Vim", "Ctrl+Y to paste deleted text"] {
            assert_eq!(claude(&claude_screen(columns, hint, &["\u{276f} half typed words here"]), columns).as_deref(), Some("half typed words here"), "{hint} at {columns}");
            let two = claude_screen(columns, hint, &["\u{276f} first line of two", "  second line of two"]);
            assert_eq!(claude(&two, columns).as_deref(), Some("first line of two\nsecond line of two"), "{hint} at {columns}");
            // An empty box under the hint line says nothing, and so does a box that the hint line alone would have filled.
            assert_eq!(claude(&claude_screen(columns, hint, &["\u{276f}"]), columns), None, "{hint} at {columns}");
        }
    }
}

#[test]
fn the_space_after_the_mark_is_a_space_or_a_no_break_space_and_nothing_else() {
    // Claude Code 2.1.295 draws a no-break space there (`real_screens/claude-code-2.1.295_110x34_typed.txt`), the older builds a space.
    for space in [' ', '\u{a0}'] {
        let screen = claude_screen(110, "", &[&format!("\u{276f}{space}half typed words here")]);
        assert_eq!(claude(&screen, 110).as_deref(), Some("half typed words here"), "{space:?}");
    }
    // A tab, an em space, a zero-width space, or no space at all does not make the row the first of a box.
    for space in ["\t", "\u{2003}", "\u{200b}", ""] {
        let screen = claude_screen(110, "", &[&format!("\u{276f}{space}half typed words here")]);
        assert_eq!(claude(&screen, 110), None, "{space:?}");
    }
    // The empty box is the mark alone, or the mark and its space, and says nothing.
    for empty in ["\u{276f}", "\u{276f} ", "\u{276f}\u{a0}"] {
        assert_eq!(claude(&claude_screen(110, "", &[empty]), 110), None, "{empty:?}");
    }
}

#[test]
fn a_line_that_claude_code_wrapped_is_one_line_again_at_both_widths_and_a_short_row_is_not_joined() {
    // The third row of the real screen at 70 columns stops three columns short of the row above it (`real_screens/claude-code-2.1.295_70x30_wrapped.txt`).
    for columns in [110, 70] {
        let words = (0..40).map(|at| format!("word{at:02}")).collect::<Vec<_>>().join(" ");
        let mut rows = Vec::new();
        let mut row = String::from("\u{276f}\u{a0}");
        let room = columns - 2 - 1;
        for word in words.split(' ') {
            if row.chars().count() + 1 + word.len() > room && row.trim_end() != "\u{276f}\u{a0}" {
                rows.push(row);
                row = String::from("  ");
            }
            if !row.ends_with(' ') && !row.ends_with('\u{a0}') {
                row.push(' ');
            }
            row.push_str(word);
        }
        rows.push(row);
        let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
        assert!(refs.len() > 2, "the words are more than a row at {columns}");
        assert_eq!(claude(&claude_screen(columns, "", &refs), columns).as_deref(), Some(words.as_str()), "wrapped at {columns}");
    }
    // Two rows, the first of them short: a person pressed Return, and the rows stay two lines.
    let screen = claude_screen(70, "", &["\u{276f}\u{a0}one two", "  three four"]);
    assert_eq!(claude(&screen, 70).as_deref(), Some("one two\nthree four"));
}
