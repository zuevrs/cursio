//! The reader of the words in an agent's box (`draft_frame`) on the screens the agents REALLY draw (`fix203_real_screens` t2, t3 and t8; the table is
//! `real_screens_tests`). The older tests (`draft_frame_tests`) read screens that were written by hand, and stay as they are: an older look of an agent
//! is still read, and a new fact is a new test beside them.

use super::draft_frame::{Cursor, DraftFrame, read, read_at};
use super::real_screens_tests::{AGAIN, HALF, SCREENS, Screen, screens_of};
use super::{claude as claude_card, codex as codex_card, omp as omp_card, opencode as opencode_card};

/// What the reader finds on a screen of the table: the whole screen as the capture kept it, the width of the terminal it was drawn on, and where the
/// cursor of the agent stood (the index of the capture), which only an agent whose card says `ghost` cannot be read without.
fn found(screen: &Screen) -> Option<String> {
    read_at(screen.frame()?, screen.text, screen.columns, screen.cursor())
}

/// The same from the text alone, as a card that is not `ghost` has always been read.
fn found_by_text(screen: &Screen) -> Option<String> {
    read(screen.frame()?, screen.text, screen.columns)
}

/// Every row of one agent: the reader finds exactly what the table says, or nothing where it says nothing. The failures of all rows are listed at once.
fn every_row_of(key: &'static str, reading: fn(&Screen) -> Option<String>) {
    let mut wrong = Vec::new();
    let mut count = 0;
    for screen in screens_of(key) {
        count += 1;
        let got = reading(screen);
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
/// The row that Codex 0.172.0 draws under the others, at the right of a screen 110 columns wide, while it has a warning to show (met by `draft_check.py codex`
/// on 2026-11-27, which is not in the table of real screens).
const NOTICE_ROW: &str = "                                                                                                          \u{26a0} 1 warning \u{b7} f2 to view";

/// A screen of Codex as it draws it now: what is above, the rows of the box, ONE blank row, and the foot.
fn codex_screen(above: &str, box_rows: &[&str], foot: &[&str]) -> String {
    format!("{above}\n{}\n\n{}\n", box_rows.join("\n"), foot.join("\n"))
}

// ---- the real screens, row for row ------------------------------------------------------------------------------------------------------

#[test]
fn every_real_screen_of_codex_reads_as_its_state_says() {
    every_row_of("codex", found_by_text);
}

#[test]
fn every_real_screen_of_claude_code_reads_as_its_state_says() {
    every_row_of("claude", found_by_text);
}

#[test]
fn every_real_screen_of_codex_claude_code_and_omp_reads_as_its_state_says_with_the_cursor_too() {
    for key in ["codex", "claude", "omp"] {
        every_row_of(key, found);
    }
}

#[test]
fn every_real_screen_of_omp_reads_as_its_state_says() {
    every_row_of("omp", found);
}

#[test]
fn every_real_screen_of_opencode_reads_as_its_state_says_with_the_cursor_and_from_the_text_alone() {
    // b4734: its card is not `ghost` (the cursor stands where the words end), so the text alone says what the text with the cursor says.
    every_row_of("opencode", found);
    every_row_of("opencode", found_by_text);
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
fn nothing_but_the_foot_stands_under_the_box_and_it_is_at_most_three_rows() {
    // A third row under the foot, which is no hint.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, HINT_ROW, "  a row of a program"])), None);
    // Four rows that all look like a foot are more than the agent draws. (Mended 2026-11-27 to the new fact: it was three, before Codex 0.172.0 drew its
    // notice row under the others.)
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, MODEL_ROW, HINT_ROW, NOTICE_ROW])), None);
    // A row of a program under a foot that is whole.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, "$ ls"])), None);
}

#[test]
fn the_notice_row_that_codex_draws_while_it_has_a_warning_is_a_foot_row_too() {
    // The screen of 2026-11-27 (Codex 0.172.0): the box, one blank row, the model row and, at the right, the notice row. The words were once not read at all
    // here, because the last row was no foot row and the box was then not found.
    assert_eq!(codex(&codex_screen("", &["\u{bb} draft check 4821"], &[MODEL_ROW, NOTICE_ROW])).as_deref(), Some("draft check 4821"));
    // The same with two warnings, and with the notice row alone.
    let two = NOTICE_ROW.replace("1 warning", "2 warnings");
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, &two])).as_deref(), Some("some words"));
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[NOTICE_ROW])).as_deref(), Some("some words"));
    // An empty box with its hint row and the notice row is three rows, which Codex draws, and the placeholder is still never words.
    assert_eq!(codex(&codex_screen("", &["\u{bb} Ask Codex to do anything"], &[MODEL_ROW, HINT_ROW, NOTICE_ROW])), None);
    // A row of a program that speaks of a warning is no notice row: only Codex's own words, `f2 to view`, make it one.
    assert_eq!(codex(&codex_screen("", &["\u{bb} some words"], &[MODEL_ROW, "  \u{26a0} 1 warning \u{b7} in the build"])), None);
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

// ---- the cursor: where it ends the words, and where it is not believed ---------------------------------------------------------------------

/// The row of the screen that the first row of the box is on in `claude_screen`: the line of the answer, a blank row, the hint row, the top rule.
const BOX_TOP: usize = 4;

fn at(column: usize, row: usize) -> Option<Cursor> {
    Some(Cursor { column, row })
}

/// Claude Code's card, a screen 110 wide with `box_rows` in the box, and the cursor where `cursor` says.
fn claude_cursor(box_rows: &[&str], cursor: Option<Cursor>) -> Option<String> {
    read_at(&claude_card::DRAFT_FRAME, &claude_screen(110, "", box_rows), 110, cursor)
}

#[test]
fn a_cursor_at_the_end_of_the_words_leaves_them_whole() {
    assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(23, BOX_TOP)).as_deref(), Some("half typed words here"));
    let two = ["\u{276f} first line of two", "  second line of two"];
    assert_eq!(claude_cursor(&two, at(20, BOX_TOP + 1)).as_deref(), Some("first line of two\nsecond line of two"));
}

#[test]
fn a_cursor_in_the_middle_of_a_word_ends_the_words_there() {
    // `\u{276f}` and a space, then `half ty` is nine cells: the part of the word before the cursor stays, and no more.
    assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(9, BOX_TOP)).as_deref(), Some("half ty"));
    assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(7, BOX_TOP)).as_deref(), Some("half"));
}

#[test]
fn what_follows_the_cursor_is_a_suggestion_and_not_words() {
    // The dim completion that omp draws (`half typed against` for `half typed again`), read here by Claude Code's card to show the rule alone.
    assert_eq!(claude_cursor(&["\u{276f} half typed against"], at(18, BOX_TOP)).as_deref(), Some("half typed again"));
    // The next message that an agent may show in an empty box: the cursor is at the first column of the words, so there are none.
    assert_eq!(claude_cursor(&["\u{276f} run the tests again"], at(2, BOX_TOP)), None);
    // A suggestion that the box wrapped onto a second row: the row under the cursor's is not words either.
    assert_eq!(claude_cursor(&["\u{276f} run the tests and then fix what fails", "  in the parser"], at(2, BOX_TOP)), None);
    // Without a cursor the text alone stands, which is what `read` always did.
    assert_eq!(claude_cursor(&["\u{276f} half typed against"], None).as_deref(), Some("half typed against"));
}

#[test]
fn a_cursor_left_of_the_words_changes_nothing() {
    // On the mark, or on the space after it: the cursor does not stand where words stand, and the reading of the text stands.
    for column in [0, 1] {
        assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(column, BOX_TOP)).as_deref(), Some("half typed words here"), "{column}");
    }
}

#[test]
fn a_cursor_on_a_foot_row_changes_nothing() {
    // The rows of `claude_screen`: the box is row 4, the lower rule row 5, a blank row 6, the foot row 7, and the hint row above the box is row 2.
    for row in [2, 5, 6, 7] {
        assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(10, row)).as_deref(), Some("half typed words here"), "row {row}");
    }
    // The same for Codex: the foot is the model row under the blank row.
    let screen = codex_screen("", &["\u{bb} half typed words here"], &[MODEL_ROW]);
    assert_eq!(read_at(&codex_card::DRAFT_FRAME, &screen, 110, at(10, 3)).as_deref(), Some("half typed words here"));
    assert_eq!(read_at(&codex_card::DRAFT_FRAME, &screen, 110, at(10, 1)).as_deref(), Some("half typ"), "on the row of the box it is a cut");
}

#[test]
fn a_cursor_on_a_blank_row_of_the_box_ends_the_words_above_it() {
    let rows = ["\u{276f} one", "", "  two"];
    assert_eq!(claude_cursor(&rows, at(2, BOX_TOP + 1)).as_deref(), Some("one"));
    // On the row of the second paragraph the first is whole and the second is cut at the cursor.
    assert_eq!(claude_cursor(&rows, at(4, BOX_TOP + 2)).as_deref(), Some("one\n\ntw"));
    assert_eq!(claude_cursor(&rows, None).as_deref(), Some("one\n\ntwo"));
}

#[test]
fn a_cursor_past_the_end_of_the_line_leaves_the_row_whole_and_drops_the_rows_under_it() {
    let rows = ["\u{276f} first line", "  second line"];
    assert_eq!(claude_cursor(&rows, at(60, BOX_TOP)).as_deref(), Some("first line"));
    assert_eq!(claude_cursor(&rows, at(60, BOX_TOP + 1)).as_deref(), Some("first line\nsecond line"));
    assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(109, BOX_TOP)).as_deref(), Some("half typed words here"));
}

#[test]
fn a_cursor_outside_the_screen_changes_nothing() {
    for cursor in [at(5, 500), at(5, 0), at(5, usize::MAX), at(usize::MAX, 500)] {
        assert_eq!(claude_cursor(&["\u{276f} half typed words here"], cursor).as_deref(), Some("half typed words here"), "{cursor:?}");
    }
    // A column far to the right on the row of the box is past the end of the line, which is the case above and no cut.
    assert_eq!(claude_cursor(&["\u{276f} half typed words here"], at(usize::MAX, BOX_TOP)).as_deref(), Some("half typed words here"));
}

#[test]
fn a_cut_never_splits_a_wide_character_or_a_mark_that_goes_with_a_letter() {
    // Cells: the mark 1, the space 1, then each of these characters 2. A cut at cell 5 would be in the middle of the second.
    assert_eq!(claude_cursor(&["\u{276f} \u{65e5}\u{672c}\u{8a9e}"], at(5, BOX_TOP)).as_deref(), Some("\u{65e5}"));
    assert_eq!(claude_cursor(&["\u{276f} \u{65e5}\u{672c}\u{8a9e}"], at(6, BOX_TOP)).as_deref(), Some("\u{65e5}\u{672c}"));
    // A letter and the accent that goes with it are one: the accent has no cell of its own.
    assert_eq!(claude_cursor(&["\u{276f} e\u{301}x"], at(3, BOX_TOP)).as_deref(), Some("e\u{301}"));
}

#[test]
fn the_cursor_is_not_believed_in_a_box_drawn_with_bars_where_its_columns_are_not_the_screens() {
    // The older look: a bar at each side and a space inside each. The row as the reader holds it has lost four cells at the left of the screen's.
    let rule = |left: char, right: char| format!("{left}{}{right}", "\u{2500}".repeat(60));
    let screen = format!("\u{23fa} done\n{}\n\u{2502} > half typed words here{}\u{2502}\n{}\n", rule('\u{256d}', '\u{256e}'), " ".repeat(38), rule('\u{2570}', '\u{256f}'));
    let words = |cursor| read_at(&claude_card::DRAFT_FRAME, &screen, 62, cursor);
    assert_eq!(words(None).as_deref(), Some("half typed words here"));
    // A cursor at cell 6 would cut `> half typed...` after `> ha` if it were believed against the row that the bars were taken off.
    assert_eq!(words(at(6, 2)).as_deref(), Some("half typed words here"));
}

#[test]
fn a_card_that_says_ghost_is_read_only_where_the_cursor_is_believed() {
    let ghost = DraftFrame { ghost: true, ..claude_card::DRAFT_FRAME };
    let screen = claude_screen(110, "", &["\u{276f} half typed against"]);
    let words = |cursor| read_at(&ghost, &screen, 110, cursor);
    assert_eq!(words(at(18, BOX_TOP)).as_deref(), Some("half typed again"));
    // No cursor, a cursor off the box, and a cursor left of the words: the text cannot say which words are the person's, so none are given.
    assert_eq!(words(None), None);
    assert_eq!(words(at(18, 7)), None);
    assert_eq!(words(at(18, 500)), None);
    assert_eq!(words(at(1, BOX_TOP)), None);
    // At the first column of the words the box has no words of the person's.
    assert_eq!(words(at(2, BOX_TOP)), None);
    // The card of Claude Code itself is not `ghost`: its reading without a cursor is what it was.
    assert!([claude_card::DRAFT_FRAME, codex_card::DRAFT_FRAME].iter().all(|card| !card.ghost));
}

// ---- omp 18.16.0: the word it completes -----------------------------------------------------------------------------------------------------

#[test]
fn omp_is_never_read_by_its_text_alone_and_never_gives_the_word_it_completed() {
    for screen in screens_of("omp").filter(|screen| screen.typed.is_some()) {
        assert_eq!(found_by_text(screen), None, "{}: the text alone cannot say which words were typed", screen.label());
    }
    let screen = screens_of("omp").find(|screen| screen.state == "typed_after_answer").expect("the screen");
    assert!(screen.text.contains("half typed against"), "the screen has the word that omp completed");
    assert_eq!(found(screen).as_deref(), Some("half typed again"));
}

#[test]
fn a_screen_of_omp_whose_cursor_is_not_in_the_box_gives_nothing() {
    let screen = screens_of("omp").find(|screen| screen.state == "typed_after_answer").expect("the screen");
    let cursor = screen.cursor().expect("the index has the cursor");
    // On the row of the status line, on the lower rule, in the answer above the box, left of the words, at the top of the screen, and outside it.
    let places = [
        Cursor { row: cursor.row + 2, ..cursor },
        Cursor { row: cursor.row + 1, ..cursor },
        Cursor { row: cursor.row - 3, ..cursor },
        Cursor { column: 1, ..cursor },
        Cursor { column: 0, row: 0 },
        Cursor { column: 500, row: 500 },
    ];
    for place in places {
        assert_eq!(read_at(&omp_card::DRAFT_FRAME, screen.text, screen.columns, Some(place)), None, "{place:?}");
    }
    assert_eq!(read_at(&omp_card::DRAFT_FRAME, screen.text, screen.columns, None), None);
}

#[test]
fn the_frame_of_omp_is_what_the_screens_show() {
    let frame = &omp_card::DRAFT_FRAME;
    assert_eq!(frame.marks, ["\u{276f}"]);
    assert_eq!((frame.indent, frame.foot_rows, frame.ghost, frame.status_row), (2, 1, true, false));
    // Mended to the new fact: omp draws its box in eight shapes since 19.0.0 and the card tells them by what they draw (`Edge::Composer`, read on omp 19.4.9 in
    // `draft_frame_omp_shapes_tests`). The shape of 18.16.0 is `claude` among them and is read as it was: the screens of this table are the proof.
    assert!(matches!(frame.edge, super::draft_frame::Edge::Composer));
}

// ---- omp 19.0.0: the title of the session in the top rule (b5353) -----------------------------------------------------------------------------

/// The lowest rows of the screen that omp 19.0.0 drew under an answer (the state `typed_after_answer` of the capture of 2026-12-04, kept here in the rows that
/// the reader looks at: the cursor stood at column 18 of row 18): once a session has a title, omp draws it in the TOP rule of the box near its right end, and
/// the captures of 18.16.0 (`real_screens/omp-18.16.0_*`) never had one. The lower rule and the status row are as they were.
fn omp_19_screen(top: &str) -> String {
    let bottom = "\u{2500}".repeat(110);
    format!("{}\n PONG\n\n{top}\n\u{276f} half typed against\n{bottom}\n GLM-5.3-Flash \u{b7} live/work-c103-omp-110 \u{b7} 0.9%/1M\n", "\n".repeat(14))
}

fn omp_19_reads(top: &str) -> Option<String> {
    read_at(&omp_card::DRAFT_FRAME, &omp_19_screen(top), 110, Some(Cursor { column: 18, row: 18 }))
}

#[test]
fn the_box_of_omp_is_read_when_its_top_rule_carries_the_title_of_the_session() {
    let titled = format!("{} PONG \u{2500}", "\u{2500}".repeat(103));
    assert_eq!(titled.chars().count(), 110, "the row of the capture is as wide as the screen");
    assert_eq!(omp_19_reads(&titled).as_deref(), Some("half typed again"), "the words of the box, and not the word that omp completed");
    // A plain rule (omp 18.16.0, and a session that has no title yet) is read as it always was.
    assert_eq!(omp_19_reads(&"\u{2500}".repeat(110)).as_deref(), Some("half typed again"));
}

#[test]
fn a_title_of_wide_characters_in_the_top_rule_is_counted_in_cells_so_that_the_two_rules_are_as_wide_as_each_other() {
    // Three wide characters take six cells: 101 glyphs, a space, the title, a space and one glyph are 110 cells in 107 characters.
    let titled = format!("{} \u{65e5}\u{672c}\u{8a9e} \u{2500}", "\u{2500}".repeat(101));
    assert_eq!(titled.chars().count(), 107);
    assert_eq!(omp_19_reads(&titled).as_deref(), Some("half typed again"));
}

#[test]
fn a_row_with_words_in_it_is_the_top_of_the_box_only_as_a_rule_with_a_title_that_is_as_wide_as_the_lower_rule() {
    let rule = |count: usize| "\u{2500}".repeat(count);
    let others = [
        // A line of the reply, no rule at all.
        "Reply with the single word PONG and nothing else.".to_string(),
        // No glyph closes it, no title, no space before the title, too short a run in front, and one cell too wide for the lower rule.
        format!("{} PONG", rule(104)),
        format!("{} \u{2500}", rule(108)),
        format!("{}PONG \u{2500}", rule(103)),
        format!("{} PONG \u{2500}", rule(5)),
        format!("{} PONG \u{2500}", rule(104)),
    ];
    for top in others {
        assert_eq!(omp_19_reads(&top), None, "{top:?} is not the top rule of this box");
    }
}

// ---- OpenCode 1.19.0: a box of bars (b4734) ----------------------------------------------------------------------------------------------

#[test]
fn the_box_of_opencode_is_read_where_the_start_screen_puts_it_and_where_a_thread_does() {
    // The start screen has the box in the middle with a margin of 18 columns, a Thread has it at the foot with a margin of 2: one box, two places.
    let start = screens_of("opencode").find(|screen| screen.state == "typed").expect("the typed start screen");
    let thread = screens_of("opencode").find(|screen| screen.state == "typed_after_answer").expect("the typed screen of a Thread");
    assert!(start.text.contains(&format!("\n{}\u{2503}  {HALF}", " ".repeat(18))), "the start screen's box stands at column 18");
    assert!(thread.text.contains(&format!("\n  \u{2503}  {AGAIN}")), "a Thread's stands at column 2");
    assert_eq!((found(start).as_deref(), found(thread).as_deref()), (Some(HALF), Some(AGAIN)));
}

#[test]
fn the_card_of_opencode_has_no_mark_and_no_ghost_and_is_a_box_of_bars() {
    let frame = &opencode_card::DRAFT_FRAME;
    assert!(frame.marks.is_empty() && !frame.ghost && !frame.status_row, "no mark to find the box by, and no words of the agent's own after the person's");
    assert_eq!((frame.indent, frame.foot_rows), (0, 4));
    assert!(matches!(frame.edge, super::draft_frame::Edge::Bar));
    // The card carries this frame (a `const` is copied to each place that names it, so the two are compared by what they say and not by where they stand).
    let carried = super::by_key("opencode").expect("the card").spec().draft_frame.expect("a frame");
    assert!(carried.marks.is_empty() && carried.foot_rows == 4 && matches!(carried.edge, super::draft_frame::Edge::Bar), "the card of OpenCode carries the frame of bars");
}
