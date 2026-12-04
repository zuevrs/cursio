//! The reader of the words in OpenCode's box (`draft_frame::Edge::Bar`, b4734): a box with a bar at its left and no rule, the row of the mode and the model
//! inside it, and an edge of half blocks under it. OpenCode 1.19.0's own screens are read row for row in `draft_frame_real_tests`; here are the screens that no
//! capture has, built from the same rows, and every way that a screen can look like the box and not be it: a wrong word in a Thread's field is worse than none.

use super::draft_frame::{self, Cursor, DraftFrame, Edge, Held, look, look_at, prompt_row, read, read_at};
use super::opencode::DRAFT_FRAME as FRAME;
use super::real_screens_tests::{SCREENS, screens_of};
use unicode_width::UnicodeWidthStr;

/// The row of the mode, the model and its provider, as OpenCode 1.19.0 draws it inside the bars.
const MODE: &str = "Build \u{b7} glm-5.3-flash router";
/// What stands under the box on the start screen, and under it on a screen that is in a session.
const HINT_ROW: &str = "                                                                  tab agents  ctrl+p commands";
const FOOT_ROW: &str = "  /work/app                                                                                            1.19.0";

/// One row of the box as OpenCode draws it: `margin` spaces, the bar, two spaces and the words (a blank row is the bar alone).
fn bar(margin: usize, words: &str) -> String {
    let pad = " ".repeat(margin);
    if words.is_empty() { format!("{pad}\u{2503}") } else { format!("{pad}\u{2503}  {words}") }
}

/// The row that shuts the box: the foot of the bar and `glyphs` half blocks.
fn edge(margin: usize, glyphs: usize) -> String {
    format!("{}\u{2579}{}", " ".repeat(margin), "\u{2580}".repeat(glyphs))
}

/// The rows of a box, from its blank first row to its edge: the rows of the words, a blank row, the mode row.
fn the_box(margin: usize, glyphs: usize, words: &[&str]) -> Vec<String> {
    let mut rows = vec![bar(margin, "")];
    rows.extend(words.iter().map(|row| bar(margin, row)));
    rows.push(bar(margin, ""));
    rows.push(bar(margin, MODE));
    rows.push(edge(margin, glyphs));
    rows
}

/// The rows of the window that these screens are of. The text of a screen has a line for each row of the pane, the blank ones at its foot too, and the box grows to a third of that (`draft_frame::bar_rows_cap`).
const WINDOW: usize = 40;

/// A screen: what is above, the box, and the rows under it, and blank rows under that to the foot of a window of `WINDOW` rows (a screen that is taller has no more). The text of a screen is what
/// `Terminal::screen_text` gives: rows, trailing spaces cut.
fn screen(above: &[&str], box_rows: &[String], under: &[&str]) -> String {
    let mut rows: Vec<String> = above.iter().map(|row| row.to_string()).collect();
    rows.extend(box_rows.iter().cloned());
    rows.extend(under.iter().map(|row| row.to_string()));
    // Mended to the new fact (b4828): these screens were as tall as their rows, which was all the reader asked; it now asks how tall the window is.
    rows.resize(rows.len().max(WINDOW), String::new());
    rows.join("\n") + "\n"
}

/// The box with the given words, at a margin and width, on a screen with one row of transcript above it and the hint row under it.
fn simple(margin: usize, glyphs: usize, words: &[&str]) -> String {
    screen(&["  some transcript"], &the_box(margin, glyphs, words), &[HINT_ROW])
}

fn found(text: &str) -> Option<String> {
    read(&FRAME, text, 110)
}

// ---- the box as it is drawn ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_box_built_like_the_real_one_is_read_at_each_margin_and_width_with_and_without_the_cursor() {
    for (margin, glyphs) in [(2, 105), (18, 74), (0, 40), (7, 30)] {
        for (words, said) in [
            (vec!["fix the parser"], "fix the parser"),
            (vec!["first", "second"], "first\nsecond"),
            (vec!["first", "", "third"], "first\n\nthird"),
            (vec!["one row ", "and a row"], "one row\nand a row"),
        ] {
            let text = simple(margin, glyphs, &words);
            assert_eq!(found(&text).as_deref(), Some(said), "margin {margin}, {glyphs} half blocks, {words:?}");
            // The window reads it with the cursor, which stands where the last row of the words ends: the same words.
            let last = words.len() - 1;
            let cursor = Cursor { column: margin + 3 + words[last].width(), row: 2 + last };
            assert_eq!(read_at(&FRAME, &text, 110, Some(cursor)).as_deref(), Some(said), "margin {margin}, {glyphs} half blocks, {words:?}, cursor {cursor:?}");
        }
    }
}

#[test]
fn an_empty_box_and_the_words_that_stand_in_it_are_nothing_and_words_that_only_begin_like_them_are_words() {
    for words in [
        vec![""],
        vec!["Ask anything\u{2026} \"Fix a TODO in the codebase\""],
        vec!["Ask anything\u{2026} \"What does this function do?\""],
        vec!["Run a command\u{2026} \"ls -la\""],
    ] {
        let text = simple(18, 74, &words);
        assert_eq!(look(&FRAME, &text, 110), Held::Nothing, "{words:?}");
        assert_eq!(found(&text), None, "{words:?}");
    }
    for words in ["Ask anything\u{2026} \"Fix it\" please", "Ask anything", "ask anything\u{2026} \"x\"", "Run a command"] {
        let text = simple(18, 74, &[words]);
        assert_eq!(look(&FRAME, &text, 110), Held::Words(words.to_string()), "{words:?}");
    }
}

#[test]
fn the_mode_row_is_the_row_of_the_mode_and_is_never_words() {
    // An empty box says nothing: its last row is not words.
    let empty = simple(2, 105, &[""]);
    assert_eq!(look(&FRAME, &empty, 110), Held::Nothing);
    // Without the row of the mode (no padding row and no mode row), or with a last row that is not one, it is no box.
    let no_mode = screen(&[], &[bar(2, ""), bar(2, "words"), bar(2, ""), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &no_mode, 110), Held::Unknown);
    let not_a_mode = screen(&[], &[bar(2, ""), bar(2, "words"), bar(2, ""), bar(2, "just some more words"), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &not_a_mode, 110), Held::Unknown);
    // The padding rows are blank: a box whose first row says something, or whose row before the mode does, is another thing.
    let words_on_top = screen(&[], &[bar(2, "not blank"), bar(2, "words"), bar(2, ""), bar(2, MODE), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &words_on_top, 110), Held::Unknown);
    let no_bottom_padding = screen(&[], &[bar(2, ""), bar(2, "words"), bar(2, MODE), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &no_bottom_padding, 110), Held::Unknown);
    let too_few = screen(&[], &[bar(2, ""), bar(2, MODE), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &too_few, 110), Held::Unknown);
    // The mode row is not words even when a person's words look like one: it is the LAST row of the box, whatever stands above it.
    let looks_like_a_mode = simple(2, 105, &["Plan \u{b7} some model"]);
    assert_eq!(found(&looks_like_a_mode).as_deref(), Some("Plan \u{b7} some model"));
}

#[test]
fn a_message_that_was_sent_has_the_same_bar_and_is_not_the_box_where_it_stands_right_on_it() {
    let sent = [bar(2, ""), bar(2, "Reply with the single word PONG and nothing else."), bar(2, "")];
    // The transcript puts a blank row between a message and what comes after it: the box is alone, and its words are read.
    let mut rows = sent.to_vec();
    rows.push(String::new());
    rows.extend(the_box(2, 105, &["half typed again"]));
    let apart = screen(&[], &rows, &[FOOT_ROW]);
    assert_eq!(found(&apart).as_deref(), Some("half typed again"));
    // With no row between, the blank row that shuts the message and the one that opens the box would be read for two Returns of a person, and the
    // words of the message for the first of the box's: nothing is taken.
    let mut rows = sent.to_vec();
    rows.extend(the_box(2, 105, &["half typed again"]));
    let on_it = screen(&[], &rows, &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &on_it, 110), Held::Unknown);
    // The same over an empty box: the message is not words.
    let mut rows = sent.to_vec();
    rows.extend(the_box(2, 105, &[""]));
    let empty_on_it = screen(&[], &rows, &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &empty_on_it, 110), Held::Unknown);
    // Two messages, one on the other and on the box.
    let mut rows = sent.to_vec();
    rows.extend(sent.iter().cloned());
    rows.extend(the_box(2, 105, &["x"]));
    assert_eq!(look(&FRAME, &screen(&[], &rows, &[FOOT_ROW]), 110), Held::Unknown);
    // A person who pressed Return twice in a row inside the words is not read either: it cannot be told from the above.
    assert_eq!(look(&FRAME, &simple(2, 105, &["first", "", "", "fourth"]), 110), Held::Unknown);
    assert_eq!(look(&FRAME, &simple(2, 105, &["first", "", ""]), 110), Held::Unknown);
    // One blank row inside, and one at the end, are words.
    assert_eq!(found(&simple(2, 105, &["first", "", "third"])).as_deref(), Some("first\n\nthird"));
    assert_eq!(found(&simple(2, 105, &["first", ""])).as_deref(), Some("first"));
}

// ---- the rows that are not the box's -----------------------------------------------------------------------------------------------------

#[test]
fn a_row_that_has_one_space_after_the_bar_or_another_margin_or_runs_past_the_edge_is_no_row_of_the_box() {
    let one_space = screen(&[], &[bar(2, ""), "  \u{2503} words".to_string(), bar(2, ""), bar(2, MODE), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &one_space, 110), Held::Unknown);
    let other_margin = screen(&[], &[bar(2, ""), bar(3, "words"), bar(2, ""), bar(2, MODE), edge(2, 105)], &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &other_margin, 110), Held::Unknown);
    // A row that is wider than the edge is a row of a screen that has something beside the box (a sidebar): the box is not read.
    let wide = "w".repeat(104);
    let beyond = screen(&[], &the_box(2, 105, &[wide.as_str()]), &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &beyond, 110), Held::Unknown);
    let fits = "w".repeat(102);
    assert_eq!(found(&screen(&[], &the_box(2, 105, &[fits.as_str()]), &[FOOT_ROW])), Some(fits.clone()));
}

#[test]
fn an_edge_that_is_too_short_or_has_other_glyphs_or_words_after_it_is_no_edge() {
    // No row of the box may run past the edge, so each of these has a row of the mode as short as the edge's least width allows: it is the edge that is under test, never the width.
    let with_edge = |edge: String| screen(&["  some transcript"], &[bar(2, ""), bar(2, "words"), bar(2, ""), bar(2, "a \u{b7} b"), edge], &[FOOT_ROW]);
    assert_eq!(found(&with_edge(edge(2, 8))).as_deref(), Some("words"), "eight half blocks is the least");
    assert_eq!(look(&FRAME, &with_edge(edge(2, 7)), 110), Held::Unknown, "seven are not an edge");
    assert_eq!(look(&FRAME, &with_edge(format!("{} x", edge(2, 20))), 110), Held::Unknown, "a word after the edge");
    assert_eq!(look(&FRAME, &with_edge(format!("  \u{2514}{}", "\u{2580}".repeat(20))), 110), Held::Unknown, "another foot");
    assert_eq!(look(&FRAME, &with_edge(format!("  \u{2579}{}", "\u{2500}".repeat(20))), 110), Held::Unknown, "a rule is not the edge");
    assert_eq!(look(&FRAME, &with_edge(format!("  \u{2579}{}x{}", "\u{2580}".repeat(9), "\u{2580}".repeat(9))), 110), Held::Unknown, "a glyph in the middle");
    assert_eq!(look(&FRAME, &with_edge("  \u{2579}".to_string()), 110), Held::Unknown, "the foot alone");
}

#[test]
fn what_stands_under_the_edge_is_the_agent_s_own_rows_a_few_of_them_and_no_bar() {
    let under = |rows: &[&str]| screen(&["  some transcript"], &the_box(2, 105, &["words"]), rows);
    assert_eq!(found(&under(&[])).as_deref(), Some("words"), "a screen that ends at the edge");
    assert_eq!(found(&under(&["a", "b", "c", "d"])).as_deref(), Some("words"), "four rows is the most");
    assert_eq!(look(&FRAME, &under(&["a", "b", "c", "d", "e"]), 110), Held::Unknown, "five are too many");
    // The start screen leaves any number of blank rows between the hint and the foot of a tall screen: they are not counted.
    let mut tall = vec![HINT_ROW];
    tall.extend(std::iter::repeat_n("", 40));
    tall.push(FOOT_ROW);
    assert_eq!(found(&under(&tall)).as_deref(), Some("words"));
    // A box under the edge is a box that was not shut: the one above is not the live one.
    assert_eq!(look(&FRAME, &under(&[bar(2, "other").as_str()]), 110), Held::Unknown);
    assert_eq!(look(&FRAME, &under(&[HINT_ROW, bar(18, "").as_str()]), 110), Held::Unknown);
    // Two edges: the one nearest the foot is the box's, and a box above it is another's.
    let mut rows = the_box(2, 105, &["old words"]);
    rows.push(String::new());
    rows.extend(the_box(2, 105, &["live words"]));
    assert_eq!(found(&screen(&[], &rows, &[FOOT_ROW])).as_deref(), Some("live words"));
}

#[test]
fn a_box_of_as_many_rows_as_the_agent_shows_before_it_scrolls_is_not_read_and_a_text_longer_than_a_person_writes_is_occupied() {
    // Mended to the new fact (b4828, measured on OpenCode 1.19.6; the whole table is `draft_frame_bar_cap_tests`): this said that the field stops growing near six rows, and read five and refused six
    // in a window of any height. It grows to a third of the window's rows, so in the 40 rows of these screens twelve rows of words are read and thirteen may be a field that scrolled.
    let rows: Vec<String> = (0..45).map(|n| format!("row {n}")).collect();
    let words: Vec<&str> = rows.iter().map(String::as_str).collect();
    assert_eq!(look(&FRAME, &simple(2, 105, &words), 110), Held::Unknown);
    assert_eq!(look(&FRAME, &simple(2, 105, &words[..13]), 110), Held::Unknown, "thirteen rows are a third of the window: the field may have scrolled");
    assert_eq!(found(&simple(2, 105, &words[..12])).as_deref(), Some(words[..12].join("\n").as_str()));
    let long = "w".repeat(8_100);
    assert_eq!(look(&FRAME, &simple(2, 9_000, &[long.as_str()]), 110), Held::Occupied, "more than a person writes holds something that cannot be read");
}

// ---- the cursor, the characters and the words that stand for others -----------------------------------------------------------------------

#[test]
fn the_cursor_ends_the_words_where_it_stands_and_is_not_believed_outside_the_words() {
    let text = simple(18, 74, &["alpha bravo charlie", "delta echo"]);
    let words = |column: usize, row: usize| read_at(&FRAME, &text, 110, Some(Cursor { column, row }));
    // The first row of words is the row 2, the second the row 3; the words begin at the column 21.
    assert_eq!(words(21 + 19, 2).as_deref(), Some("alpha bravo charlie"), "at the end of the first row, the second is not words");
    assert_eq!(words(21 + 5, 2).as_deref(), Some("alpha"), "in the middle of the row, the rest is cut");
    assert_eq!(words(21, 2), None, "at the very start of the words nothing was typed (an empty box that shows something)");
    assert_eq!(words(21 + 10, 3).as_deref(), Some("alpha bravo charlie\ndelta echo"), "the end of the second row");
    assert_eq!(words(21 + 99, 3).as_deref(), Some("alpha bravo charlie\ndelta echo"), "a column past the row is the end of it");
    // Not believed: left of the words, on the padding rows, on the mode row, under the box, over the screen. The reading of the text stands.
    for (column, row) in [(3, 2), (20, 3), (30, 1), (30, 4), (30, 5), (30, 40), (500, 500)] {
        assert_eq!(words(column, row).as_deref(), Some("alpha bravo charlie\ndelta echo"), "{column}, {row}");
    }
}

#[test]
fn words_that_are_wide_are_cut_by_the_cells_they_take() {
    let text = simple(2, 105, &["\u{65e5}\u{672c}\u{8a9e} ok"]);
    // Three letters of two cells each begin at the column 5.
    for (column, said) in [(5 + 2, "\u{65e5}"), (5 + 4, "\u{65e5}\u{672c}"), (5 + 6, "\u{65e5}\u{672c}\u{8a9e}"), (5 + 3, "\u{65e5}")] {
        assert_eq!(read_at(&FRAME, &text, 110, Some(Cursor { column, row: 2 })).as_deref(), Some(said), "{column}");
    }
}

#[test]
fn a_frame_with_ghost_words_is_read_only_where_the_cursor_is_believed() {
    let ghost = DraftFrame { ghost: true, ..FRAME };
    let text = simple(2, 105, &["half typed against"]);
    assert_eq!(look(&ghost, &text, 110), Held::Unknown);
    assert_eq!(look_at(&ghost, &text, 110, Some(Cursor { column: 5 + 16, row: 2 })), Held::Words("half typed again".to_string()));
    assert_eq!(look_at(&ghost, &text, 110, Some(Cursor { column: 0, row: 40 })), Held::Unknown);
}

#[test]
fn what_stands_for_words_that_the_screen_does_not_show_is_occupied() {
    for words in ["[Pasted ~4 lines]", "see [Pasted ~120 lines] here", "[Image 1]"] {
        assert_eq!(look(&FRAME, &simple(2, 105, &[words]), 110), Held::Occupied, "{words}");
        assert_eq!(found(&simple(2, 105, &[words])), None, "{words}");
    }
}

#[test]
fn control_characters_and_marks_that_turn_the_text_round_are_taken_out_of_the_words() {
    let text = simple(2, 105, &["fix\u{7} the\u{202e} par\u{200b}ser\u{1b}[31m"]);
    assert_eq!(found(&text).as_deref(), Some("fix the parser[31m"));
    assert_eq!(look(&FRAME, &simple(2, 105, &["\u{7}\u{202e}"]), 110), Held::Occupied, "only what cannot be shown");
}

#[test]
fn a_row_that_is_only_the_end_of_a_wrapped_line_is_joined_and_a_return_stays_a_return() {
    // OpenCode 1.19.0 wraps at the width of its box less a margin at the right: 72 columns of words at 74 half blocks, and a row that stops short of 69
    // (three columns of slack) could have taken the next word.
    let long = "x".repeat(65);
    assert_eq!(found(&simple(18, 74, &[long.as_str(), "word"])), Some(format!("{long} word")), "the next word would not have fitted");
    assert_eq!(found(&simple(18, 74, &["short one", "next"])).as_deref(), Some("short one\nnext"), "a person pressed Return");
    assert_eq!(found(&simple(18, 74, &[long.as_str(), " indented"])), Some(format!("{long}\n indented")), "a row that begins with a space is a row");
}

// ---- screens that are not at the box -----------------------------------------------------------------------------------------------------

#[test]
fn a_screen_at_work_or_at_a_question_is_not_at_its_box_though_the_box_is_there() {
    let at_work = screen(&["  some transcript"], &the_box(2, 105, &["half typed"]), &["   \u{25a0}\u{25a0}\u{2b1d}\u{2b1d}  esc interrupt                      tab agents  ctrl+p commands"]);
    assert_eq!(look(&FRAME, &at_work, 110), Held::Unknown);
    let asking = screen(&["  Permission required", "  Allow once   Allow always   Reject"], &the_box(2, 105, &["half typed"]), &[FOOT_ROW]);
    assert_eq!(look(&FRAME, &asking, 110), Held::Unknown);
    let real_at_work = screens_of("opencode").find(|screen| screen.state == "working").expect("a capture of it at work");
    assert_eq!(look(&FRAME, real_at_work.text, real_at_work.columns), Held::Unknown);
}

#[test]
fn no_other_agent_s_screen_is_read_by_this_card_and_no_row_of_it_is_a_prompt_for_the_diagnostic() {
    for screen in SCREENS.iter().filter(|screen| screen.key != "opencode") {
        assert_eq!(look(&FRAME, screen.text, screen.columns), Held::Unknown, "{}", screen.label());
    }
    // The card has no mark that begins its box: nothing that the readers of marks take for a prompt, and the diagnostic's row is not made of it.
    assert!(FRAME.marks.is_empty());
    assert!(!draft_frame::marks().contains(&"\u{2503}"));
    for screen in screens_of("opencode") {
        assert_eq!(prompt_row(screen.text, screen.columns), None, "{}", screen.label());
    }
}

#[test]
fn a_question_typed_in_the_box_is_words_and_not_a_menu_to_the_reader_of_the_whole_screen() {
    for screen in screens_of("opencode").filter(|screen| matches!(screen.state, "typed" | "typed_after_answer")) {
        let typed = screen.typed.expect("typed words");
        for question in ["Continue? (y/n)", "Overwrite the file (yes/no)?", "Remove it? [y/N]", "Apply the patch [yes/no]:"] {
            let text = screen.text.replace(typed, question);
            assert!(crate::menu::find(&text).is_none(), "{} with {question:?}", screen.label());
            assert_eq!(read(&FRAME, &text, screen.columns).as_deref(), Some(question), "{} with {question:?}", screen.label());
        }
    }
}

// ---- the card ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_frame_of_opencode_is_the_one_that_has_a_bar_and_no_mark() {
    let DraftFrame { edge, marks, indent, foot, foot_rows, ghost, placeholders, stands_for, elsewhere, status_row } = FRAME;
    assert_eq!(edge, Edge::Bar);
    assert!(marks.is_empty(), "a bar is no mark: `draft_frame::marks` feeds the readers of prompts and of questions");
    assert_eq!(indent, 0);
    assert!(foot.is_empty() && !status_row);
    assert!(foot_rows >= 2, "the start screen has a hint row and a foot row under its box");
    assert!(!ghost, "OpenCode 1.19.0 adds no words of its own after a person's");
    assert_eq!(placeholders.len(), 2);
    for words in foot.iter().chain(elsewhere) {
        assert_eq!(*words, words.to_lowercase(), "words that are looked for in lower case");
    }
    assert!(stands_for.iter().all(|words| words.starts_with('[')), "the words that stand for a paste or a picture begin with a bracket");
}

// ---- hostile input -----------------------------------------------------------------------------------------------------------------------

#[test]
fn no_cut_of_a_real_screen_and_no_row_taken_out_of_it_gives_a_panic_or_words_that_were_not_typed() {
    for real in screens_of("opencode").filter(|screen| screen.typed.is_some()) {
        let typed = real.typed.expect("typed words");
        let rows: Vec<&str> = real.text.lines().collect();
        let cursor = real.cursor();
        // Every cut of the text, at every place that is a whole character.
        for (at, _) in real.text.char_indices() {
            if let Held::Words(words) = look_at(&FRAME, &real.text[..at], real.columns, cursor) {
                assert!(typed.contains(&words) || words.split_whitespace().all(|word| typed.contains(word)), "{}: cut at {at} gave {words:?}", real.label());
            }
        }
        // Every row left out in turn.
        for skip in 0..rows.len() {
            let text: String = rows.iter().enumerate().filter(|(at, _)| *at != skip).map(|(_, row)| format!("{row}\n")).collect();
            if let Held::Words(words) = look_at(&FRAME, &text, real.columns, cursor) {
                assert!(typed.contains(&words) || words.split_whitespace().all(|word| typed.contains(word)), "{}: row {skip} left out gave {words:?}", real.label());
            }
        }
        // Every cursor of the screen.
        for row in 0..real.rows + 2 {
            for column in (0..real.columns + 2).step_by(7) {
                let _ = look_at(&FRAME, real.text, real.columns, Some(Cursor { column, row }));
            }
        }
    }
}
