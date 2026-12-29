//! The reader of the words in the boxes of the seven agents that were captured for real on 2026-12-04: Droid, Grok, Gemini CLI, Devin, Antigravity, Hermes Agent and pi
//! (`draft_frame`: `Edge::Box`, `Edge::Footed`, `Edge::Spanning`, `Edge::Flush`, and pi's box between two rules with no mark). Their own screens are read row for row here and in
//! `real_screens_tests`; the rest is what no capture has, built from the same rows: every way that a screen can look like the box and not be it. A wrong word in a Thread's field
//! is worse than none, so each of these ends in nothing where the reader is not sure.

use super::draft_frame::{Cursor, Held, look_at, read, read_at};
use super::real_screens_tests::{HALF, SCREENS, Screen, screens_of};

/// The seven agents of this file, as the table keys them.
const NEWER: [&str; 7] = ["droid", "grok", "gemini", "devin", "antigravity", "hermes", "pi"];
/// The two widths at which each was captured.
const WIDTHS: [usize; 2] = [110, 70];

/// The `typed` screen of an agent at a width: the words `half typed words here` in its box and nothing sent.
fn typed_screen(key: &str, columns: usize) -> &'static Screen {
    SCREENS.iter().find(|screen| screen.key == key && screen.state == "typed" && screen.columns == columns).expect("a typed screen of the table")
}

/// What the reader of the card of the screen's agent says of `text`, drawn at the width of that screen.
fn held(screen: &Screen, text: &str, cursor: Option<Cursor>) -> Held {
    look_at(screen.frame().expect("a card with a frame"), text, screen.columns, cursor)
}

fn rows_of(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// The rows as the text of a screen: one row for each line, and the end of the last.
fn text_of(rows: &[String]) -> String {
    let mut text = rows.join("\n");
    text.push('\n');
    text
}

/// The row of the words on a typed screen.
fn row_of_words(rows: &[String]) -> usize {
    rows.iter().position(|row| row.contains(HALF)).expect("the row of the words")
}

/// Whether the agent draws an edge (a rule, a border) on the row above the words and on the row under them. Gemini CLI does not: its box is a mark and a space between
/// blank rows, and the two rows of its foot.
fn has_edges(key: &str) -> bool {
    key != "gemini"
}

/// What begins an item of a list in a reply, in the agent's own marks: the mark of its box where it has one (Droid, Antigravity and Gemini CLI have a plain `>`), and a
/// dash for pi, which has none.
fn item_of_a_reply(key: &str) -> String {
    match key {
        "gemini" => " > an item of the reply".to_string(),
        "droid" | "antigravity" => "  > an item of the reply".to_string(),
        "grok" | "hermes" => "  \u{276f} an item of the reply".to_string(),
        "devin" => "  \u{276d} an item of the reply".to_string(),
        _ => "  - an item of the reply".to_string(),
    }
}

/// Words that are in the box of a screen when `typed` was typed, or parts of them: every word is one of the person's. Nothing is words where nothing was typed.
fn of_the_typed(words: &str, typed: Option<&str>) -> bool {
    typed.is_some_and(|typed| typed.contains(words) || words.split_whitespace().all(|word| typed.contains(word)))
}

// ---- the real screens, row for row ----------------------------------------------------------------------------------------------------------

#[test]
fn every_real_screen_of_the_seven_reads_as_its_state_says_with_the_cursor_and_from_the_text_alone() {
    let mut count = 0;
    let mut wrong = Vec::new();
    for key in NEWER {
        let frame = screens_of(key).next().and_then(Screen::frame).expect("a card with a frame");
        for screen in screens_of(key) {
            count += 1;
            let with = read_at(frame, screen.text, screen.columns, screen.cursor());
            if with.as_deref() != screen.words {
                wrong.push(format!("{}: with the cursor {with:?}, the table says {:?}", screen.label(), screen.words));
            }
            // A card that is `ghost` (Hermes Agent, pi) is read only with the cursor; any other says by the text alone what it says with the cursor.
            let alone = read(frame, screen.text, screen.columns);
            let want = if frame.ghost { None } else { screen.words };
            if alone.as_deref() != want {
                wrong.push(format!("{}: from the text alone {alone:?}, wanted {want:?}", screen.label()));
            }
        }
    }
    assert_eq!(count, 7 * 14, "seven states at two sizes for each of the seven");
    assert!(wrong.is_empty(), "{} readings are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_cards_say_what_each_box_was_read_by() {
    use super::draft_frame::Edge;
    let card = |key: &'static str| screens_of(key).next().and_then(Screen::frame).expect("a card with a frame");
    assert_eq!((card("droid").edge, card("grok").edge), (Edge::Box, Edge::Box));
    assert_eq!(card("gemini").edge, Edge::Footed);
    assert_eq!((card("devin").edge, card("antigravity").edge), (Edge::Spanning, Edge::Spanning));
    assert_eq!(card("hermes").edge, Edge::Flush);
    assert_eq!(card("pi").edge, Edge::Rules);
    // pi alone has no mark, and its box is read by its shape; that and Hermes Agent's example sentence are the two that are read only with the cursor.
    assert!(card("pi").marks.is_empty());
    for key in NEWER {
        assert_eq!(card(key).ghost, matches!(key, "hermes" | "pi"), "{key}");
        assert_eq!(card(key).marks.is_empty(), key == "pi", "{key}");
    }
}

#[test]
fn an_empty_box_and_an_answer_read_as_nothing_and_a_turn_at_work_never_as_words() {
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| NEWER.contains(&screen.key)) {
        let found = held(screen, screen.text, screen.cursor());
        match screen.state {
            // The box is there and holds nothing, or only the agent's own example sentence.
            "empty" | "answered" => {
                assert_eq!(found, Held::Nothing, "{}", screen.label());
                seen += 1;
            }
            // A turn that runs is something else (`Unknown`), or an empty box where the screen was taken before the agent drew its work row (Antigravity at 110 columns).
            "working" => {
                assert!(matches!(found, Held::Unknown | Held::Nothing), "{}: {found:?}", screen.label());
                seen += 1;
            }
            _ => {}
        }
    }
    assert_eq!(seen, 7 * 2 * 3);
}

#[test]
fn a_wrapped_input_of_forty_words_reads_whole_and_in_order_at_both_widths() {
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| NEWER.contains(&screen.key) && screen.state == "wrapped") {
        let typed = screen.typed.expect("the words that were typed");
        // The words of the table, one line of forty or the first 25 where the box kept no more (`real_screens_tests::CUT_SHORT`): every word once, in the order typed.
        assert_eq!(held(screen, screen.text, screen.cursor()), Held::Words(typed.to_string()), "{}", screen.label());
        assert!(typed.split(' ').count() >= 25 && !typed.contains('\n'), "{}", screen.label());
        // The box has more than one row of it: the fixture is a wrapped line and not one that fits.
        let words: Vec<&str> = typed.split(' ').collect();
        let rows_with_words = screen.text.lines().filter(|row| row.split(|glyph: char| !glyph.is_alphanumeric()).any(|piece| words.contains(&piece))).count();
        assert!(rows_with_words >= 2, "{}", screen.label());
        seen += 1;
    }
    assert_eq!(seen, 7 * 2);
}

// ---- a screen that looks like the box and is not it ------------------------------------------------------------------------------------------

#[test]
fn the_mark_of_a_box_with_no_box_round_it_is_a_row_of_a_reply_and_gives_nothing() {
    let mut seen = 0;
    for key in NEWER {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            let mut rows = rows_of(screen.text);
            let at = row_of_words(&rows);
            // With the edge above the words and the edge under them gone, or (Gemini CLI) the two rows of the foot gone, the row of the words has nothing round it.
            if has_edges(key) {
                rows.remove(at + 1);
                rows.remove(at - 1);
            } else {
                rows.truncate(rows.len() - 2);
            }
            for cursor in [screen.cursor(), None] {
                let found = held(screen, &text_of(&rows), cursor);
                assert_eq!(found, Held::Unknown, "{} with no box, cursor {cursor:?}", screen.label());
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 14);
}

#[test]
fn an_item_of_a_list_in_the_reply_with_the_mark_of_the_box_does_not_change_the_words_in_the_box_under_it() {
    let mut seen = 0;
    for key in NEWER {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            let mut rows = rows_of(screen.text);
            let at = row_of_words(&rows);
            // Above the box and the blank row over it.
            rows.insert(at - if has_edges(key) { 2 } else { 3 }, item_of_a_reply(key));
            let cursor = screen.cursor().map(|cursor| Cursor { row: cursor.row + 1, ..cursor });
            assert_eq!(held(screen, &text_of(&rows), cursor), Held::Words(HALF.to_string()), "{}", screen.label());
            seen += 1;
        }
    }
    assert_eq!(seen, 14);
}

#[test]
fn a_whole_box_in_the_reply_above_an_empty_box_is_never_read() {
    let mut seen = 0;
    for key in NEWER {
        for columns in WIDTHS {
            let typed = typed_screen(key, columns);
            let empty = SCREENS.iter().find(|screen| screen.key == key && screen.state == "empty" && screen.columns == columns).expect("an empty screen");
            let rows = rows_of(typed.text);
            let at = row_of_words(&rows);
            // The words of a forged box are as wide as the person's were, so a box with a border keeps its shape.
            let forged = |row: &String| row.replace(HALF, "forged words here    ");
            let mut screen_rows: Vec<String> = if has_edges(key) { rows[at - 1..=at + 1].iter().map(forged).collect() } else { vec![forged(&rows[at])] };
            screen_rows.push(String::new());
            let above = screen_rows.len();
            screen_rows.extend(rows_of(empty.text));
            let cursor = empty.cursor().map(|cursor| Cursor { row: cursor.row + above, ..cursor });
            for cursor in [cursor, None] {
                let found = held(empty, &text_of(&screen_rows), cursor);
                assert!(matches!(found, Held::Nothing | Held::Unknown), "{} with a box above, cursor {cursor:?}: {found:?}", empty.label());
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 14);
}

#[test]
fn a_numbered_first_row_is_a_choice_of_a_menu_and_never_the_words_of_a_box() {
    for key in NEWER {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            let numbered = screen.text.replace(HALF, "1. Yes               ");
            let found = held(screen, &numbered, screen.cursor());
            assert!(!matches!(found, Held::Words(_)), "{}: {found:?}", screen.label());
        }
    }
}

#[test]
fn a_hint_of_a_menu_in_the_foot_means_the_screen_is_at_something_else() {
    for key in NEWER {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            let mut rows = rows_of(screen.text);
            let last = rows.iter().rposition(|row| !row.trim().is_empty()).expect("a foot");
            rows[last] = format!("{}  enter to select", rows[last]);
            assert_eq!(held(screen, &text_of(&rows), screen.cursor()), Held::Unknown, "{}", screen.label());
        }
    }
}

// ---- words that the agent drew and the person did not type -------------------------------------------------------------------------------------

#[test]
fn words_drawn_after_the_persons_are_cut_where_the_cursor_says_they_end_and_a_card_that_needs_the_cursor_is_not_read_without_it() {
    let longer = "half typed words here and a suggestion";
    for key in NEWER {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            let frame = screen.frame().expect("a card with a frame");
            // The agent's own words go where the person's end, and the row keeps its width (a border at the right stays where it was).
            let padded = format!("{HALF}{}", " ".repeat(longer.len() - HALF.len()));
            let drawn = if screen.text.contains(&padded) { screen.text.replace(&padded, longer) } else { screen.text.replace(HALF, longer) };
            let cut = read_at(frame, &drawn, columns, screen.cursor());
            let alone = read_at(frame, &drawn, columns, None);
            if key == "droid" {
                // Droid hides its cursor and parks it at the left of the row under its box, which is not believed: it is read as the text says, and no capture of it
                // shows words of its own after the person's.
                assert_eq!(cut, alone, "{}", screen.label());
                assert_eq!(cut.as_deref(), Some(longer), "{}", screen.label());
            } else {
                assert_eq!(cut.as_deref(), Some(HALF), "{}: cut at the cursor", screen.label());
            }
            if frame.ghost {
                assert_eq!(alone, None, "{}: not read without the cursor", screen.label());
            }
        }
    }
}

#[test]
fn a_card_that_needs_the_cursor_is_not_read_where_the_cursor_is_outside_its_box() {
    for key in ["hermes", "pi"] {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            let rows = screen.text.lines().count();
            for outside in [Cursor { column: 0, row: rows - 1 }, Cursor { column: 0, row: 0 }, Cursor { column: 200, row: rows - 1 }] {
                let found = held(screen, screen.text, Some(outside));
                assert!(!matches!(found, Held::Words(_)), "{} with the cursor at {outside:?}: {found:?}", screen.label());
            }
        }
    }
}

#[test]
fn a_paste_that_pi_shows_as_a_token_is_in_the_box_and_is_not_words() {
    for columns in WIDTHS {
        let screen = typed_screen("pi", columns);
        let pasted = screen.text.replace(HALF, "[paste #1 +20 lines] ");
        assert_eq!(held(screen, &pasted, screen.cursor()), Held::Occupied, "{}", screen.label());
        let image = screen.text.replace(HALF, "[Image #1]            ");
        assert_eq!(held(screen, &image, screen.cursor()), Held::Occupied, "{}", screen.label());
    }
}

// ---- a card that was asked for real ----------------------------------------------------------------------------------------------------------

/// What Antigravity 1.5.14 really drew at 110 columns when it asked leave to run a command (`real_screens_tests::KEPT_FOR_A_TEST`): the turns above, a rule as wide as the screen, the
/// command, and a numbered choice that begins with the same `>` as its box, with its own keys under all that. The folder of the run is in the path of the command.
const ANTIGRAVITY_ASKS: &str = include_str!("real_screens/antigravity-1.5.14_110x34_permission1.txt");

#[test]
fn the_question_about_a_command_that_antigravity_really_drew_is_no_box_and_gives_no_words() {
    let frame = screens_of("antigravity").next().and_then(Screen::frame).expect("a card with a frame");
    let rows = rows_of(ANTIGRAVITY_ASKS);
    let choice = rows.iter().position(|row| row.starts_with("> 1. ")).expect("the first choice");
    assert_eq!(read_at(frame, ANTIGRAVITY_ASKS, 110, None), None);
    // Wherever the cursor stood (it is not known: the capture has no stream), on the choice, under it, in the foot, or at the start of the screen.
    let mut tried = 0;
    for row in (choice.saturating_sub(2)..rows.len()).chain([0]) {
        for column in [0, 2, 3, 20, 80, 109] {
            let at = Some(Cursor { column, row });
            assert_eq!(read_at(frame, ANTIGRAVITY_ASKS, 110, at), None, "cursor at row {row}, column {column}");
            let found = look_at(frame, ANTIGRAVITY_ASKS, 110, at);
            assert!(!matches!(found, Held::Words(_)), "cursor at row {row}, column {column}: {found:?}");
            tried += 1;
        }
    }
    assert!(tried > 40, "{tried}");
    // The same screen in a pane of another width is no better.
    for columns in [70, 100, 120] {
        assert_eq!(read_at(frame, ANTIGRAVITY_ASKS, columns, None), None, "{columns} columns");
    }
}

// ---- rules and widths -------------------------------------------------------------------------------------------------------------------------

#[test]
fn two_rules_that_are_not_as_wide_as_the_pane_are_no_box_for_devin_and_antigravity() {
    for key in ["devin", "antigravity"] {
        for columns in WIDTHS {
            let screen = typed_screen(key, columns);
            // The rules of a turn in the transcript (Antigravity draws one of 60 columns over a message that was sent), or a row that was cut in the middle: both are shorter.
            let shorter = "\u{2500}".repeat(60.min(columns - 10));
            let rows: Vec<String> = rows_of(screen.text).into_iter().map(|row| if !row.is_empty() && row.chars().all(|glyph| glyph == '\u{2500}') { shorter.clone() } else { row }).collect();
            assert_eq!(held(screen, &text_of(&rows), screen.cursor()), Held::Unknown, "{} with short rules", screen.label());
            // The pane is not as wide as the screen that was drawn (it was resized and the agent has not drawn again), or is wider.
            assert_eq!(look_at(screen.frame().expect("a frame"), screen.text, columns + 10, screen.cursor()), Held::Unknown, "{} in a wider pane", screen.label());
            assert_eq!(look_at(screen.frame().expect("a frame"), screen.text, columns - 10, screen.cursor()), Held::Unknown, "{} in a narrower pane", screen.label());
        }
    }
}

// ---- every cut of a screen and every row left out of it ----------------------------------------------------------------------------------------

/// A screen of the table cut at every place in turn, and with each row left out in turn: with the agent's cursor and without it, the reader gives nothing or words that
/// were typed (parts of them where a row is gone), and nothing at all where nothing was typed. This is how a screen that is drawn half way, or a text that was clipped, is met.
fn no_cut_and_no_missing_row_gives_words_that_were_not_typed(key: &'static str) {
    let mut tried = 0;
    let mut wrong = Vec::new();
    for screen in screens_of(key) {
        let frame = screen.frame().expect("a card with a frame");
        let cursor = screen.cursor();
        let mut check = |what: String, text: &str| {
            for with in [cursor, None] {
                tried += 1;
                if let Held::Words(words) = look_at(frame, text, screen.columns, with)
                    && !of_the_typed(&words, screen.typed)
                {
                    wrong.push(format!("{}: {what}, cursor {with:?}: {words:?}", screen.label()));
                }
            }
        };
        for (at, _) in screen.text.char_indices() {
            check(format!("cut at {at}"), &screen.text[..at]);
        }
        let rows: Vec<&str> = screen.text.lines().collect();
        for left_out in 0..rows.len() {
            let text: String = rows.iter().enumerate().filter(|(n, _)| *n != left_out).map(|(_, row)| format!("{row}\n")).collect();
            check(format!("row {left_out} left out"), &text);
        }
    }
    assert!(tried > 5_000, "{key}: only {tried} readings were tried");
    assert!(wrong.is_empty(), "{} readings of {key} gave words that were not typed:\n{}", wrong.len(), wrong[..wrong.len().min(12)].join("\n"));
}

#[test]
fn no_cut_of_a_screen_of_droid_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("droid");
}

#[test]
fn no_cut_of_a_screen_of_grok_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("grok");
}

#[test]
fn no_cut_of_a_screen_of_gemini_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("gemini");
}

#[test]
fn no_cut_of_a_screen_of_devin_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("devin");
}

#[test]
fn no_cut_of_a_screen_of_antigravity_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("antigravity");
}

#[test]
fn no_cut_of_a_screen_of_hermes_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("hermes");
}

#[test]
fn no_cut_of_a_screen_of_pi_gives_words_that_were_not_typed() {
    no_cut_and_no_missing_row_gives_words_that_were_not_typed("pi");
}
