//! The reader of the words that a person half typed on an agent's own screen (`draft_frame`, `build140` t1).
//!
//! The screens are plain text files in `fixtures/draft_*.txt`: what Claude Code and Codex draw, written by hand (no real agent was started), 76 columns
//! wide. A screen that is not at its box, or whose frame is not there whole, gives nothing: each such shape has a test, and so has each hostile one.

use super::draft_frame::{DraftFrame, Edge, joined, read};
use super::{VendorId, claude as claude_card, codex as codex_card, omp as omp_card};

const COLUMNS: usize = 76;

const CLAUDE_WORDS: &str = include_str!("fixtures/draft_claude_words.txt");
const CLAUDE_WRAPPED: &str = include_str!("fixtures/draft_claude_wrapped.txt");
const CLAUDE_PLACEHOLDER: &str = include_str!("fixtures/draft_claude_placeholder.txt");
const CLAUDE_MENU: &str = include_str!("fixtures/draft_claude_menu.txt");
const CLAUDE_PERMISSION: &str = include_str!("fixtures/draft_claude_permission.txt");
const CLAUDE_WORKING: &str = include_str!("fixtures/draft_claude_working.txt");
const CLAUDE_EMOJI: &str = include_str!("fixtures/draft_claude_emoji.txt");
const CLAUDE_BARRED: &str = include_str!("fixtures/draft_claude_barred.txt");
const CLAUDE_HARD_LINES: &str = include_str!("fixtures/draft_claude_hardlines.txt");
const CLAUDE_PASTED: &str = include_str!("fixtures/draft_claude_pasted.txt");
const CLAUDE_EMPTY: &str = include_str!("fixtures/draft_claude_empty.txt");

const CODEX_WORDS: &str = include_str!("fixtures/draft_codex_words.txt");
const CODEX_WRAPPED: &str = include_str!("fixtures/draft_codex_wrapped.txt");
const CODEX_PLACEHOLDER: &str = include_str!("fixtures/draft_codex_placeholder.txt");
const CODEX_MENU: &str = include_str!("fixtures/draft_codex_menu.txt");
const CODEX_WORKING: &str = include_str!("fixtures/draft_codex_working.txt");
const CODEX_APPROVAL: &str = include_str!("fixtures/draft_codex_approval.txt");
const CODEX_EMOJI: &str = include_str!("fixtures/draft_codex_emoji.txt");
const CODEX_PASTED: &str = include_str!("fixtures/draft_codex_pasted.txt");

/// What the wrapped fixtures say, as one line.
const LONG: &str = "now fix the tokenizer so an empty input gives an empty list and add a test for it, then run the whole parser suite again and tell me what is left";

fn claude(screen: &str) -> Option<String> {
    read(&claude_card::DRAFT_FRAME, screen, COLUMNS)
}

fn codex(screen: &str) -> Option<String> {
    read(&codex_card::DRAFT_FRAME, screen, COLUMNS)
}

/// A rule as wide as the fixtures' screens.
fn rule() -> String {
    "\u{2500}".repeat(COLUMNS)
}

/// A Claude Code screen with `rows` in the box.
fn boxed(rows: &[&str]) -> String {
    format!("\u{25cf} done\n\n{rule}\n{}\n{rule}\n  ? for shortcuts\n", rows.join("\n"), rule = rule())
}

// ---- what is read ---------------------------------------------------------------------------------------------------------------------

#[test]
fn the_words_in_claude_codes_box_are_read() {
    assert_eq!(claude(CLAUDE_WORDS).as_deref(), Some("now fix the tokenizer so an empty input gives an empty list"));
}

#[test]
fn the_words_in_codexs_box_are_read() {
    assert_eq!(codex(CODEX_WORDS).as_deref(), Some("now fix the tokenizer so an empty input gives an empty list"));
}

#[test]
fn a_line_that_the_agent_wrapped_is_one_line_again() {
    assert_eq!(claude(CLAUDE_WRAPPED).as_deref(), Some(LONG));
    assert_eq!(codex(CODEX_WRAPPED).as_deref(), Some(LONG));
}

#[test]
fn rows_that_a_person_began_with_return_stay_rows() {
    assert_eq!(
        claude(CLAUDE_HARD_LINES).as_deref(),
        Some("first, list the failing tests\nthen fix the first one\n\nand stop before the second"),
        "the rows are short: none of them was cut by the width of the box"
    );
}

#[test]
fn where_the_width_is_not_known_no_row_is_taken_for_the_end_of_a_wrapped_line() {
    let screen = read(&codex_card::DRAFT_FRAME, CODEX_WRAPPED, 0);
    let lines: Vec<&str> = LONG.split(' ').collect();
    let text = screen.expect("the box is there");
    assert_eq!(text.lines().count(), 3, "three rows stay three rows: {text:?}");
    assert_eq!(text.split_whitespace().collect::<Vec<_>>(), lines, "and no word was lost");
}

#[test]
fn the_box_that_the_older_builds_drew_with_bars_is_read() {
    assert_eq!(claude(CLAUDE_BARRED).as_deref(), Some("fix the tokenizer so an empty input gives an empty list"));
}

#[test]
fn words_with_other_scripts_and_emoji_are_read_whole() {
    let said = "把这个函数改成异步的 \u{1f642} and keep the tests green \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} café";
    assert_eq!(claude(CLAUDE_EMOJI).as_deref(), Some(said));
    assert_eq!(codex(CODEX_EMOJI).as_deref(), Some(said));
}

#[test]
fn a_word_of_the_agent_that_looks_like_a_mark_inside_the_words_stays() {
    let screen = boxed(&["> compare a > b and c \u{276f} d"]);
    assert_eq!(claude(&screen).as_deref(), Some("compare a > b and c \u{276f} d"));
}

// ---- what is not words ------------------------------------------------------------------------------------------------------------------

#[test]
fn what_an_empty_box_shows_is_no_words() {
    assert_eq!(claude(CLAUDE_PLACEHOLDER), None);
    assert_eq!(claude(CLAUDE_EMPTY), None);
    assert_eq!(codex(CODEX_PLACEHOLDER), None);
    // Claude Code changes the example at each start: any `Try "..."` is one.
    assert_eq!(claude(&boxed(&["> Try \"how does <filepath> work?\""])), None);
    // Words that only begin like one are a person's.
    assert_eq!(claude(&boxed(&["> Try \"it\" first and then the rest"])).as_deref(), Some("Try \"it\" first and then the rest"));
}

#[test]
fn every_placeholder_of_codex_is_no_words_even_where_the_screen_wrapped_it() {
    let Edge::Plain = codex_card::DRAFT_FRAME.edge else { panic!("Codex has no rule") };
    for line in ["Explain this codebase", "Summarize recent commits", "Implement {feature}", "Find and fix a bug in @filename", "Run /review on my current changes"] {
        let screen = format!("\u{25cf} done\n\n\u{203a} {line}\n\n  ? for shortcuts    100% context left\n");
        assert_eq!(codex(&screen), None, "{line}");
        // A pane so narrow that the line is wrapped in two rows.
        let (head, tail) = line.split_at(line.find(' ').expect("a placeholder of words"));
        let wrapped = format!("\u{25cf} done\n\n\u{203a} {head}\n  {}\n\n  ? for shortcuts    100% context left\n", tail.trim());
        assert_eq!(read(&codex_card::DRAFT_FRAME, &wrapped, 12), None, "{line} wrapped");
    }
}

#[test]
fn a_text_that_was_pasted_is_not_the_whole_of_what_was_typed_and_none_is_taken() {
    assert_eq!(claude(CLAUDE_PASTED), None);
    assert_eq!(codex(CODEX_PASTED), None);
    assert_eq!(claude(&boxed(&["> and this [Image #1]"])), None);
}

// ---- a screen that is not at its box ------------------------------------------------------------------------------------------------------

#[test]
fn a_menu_under_the_box_is_a_screen_that_is_not_at_its_box() {
    assert_eq!(claude(CLAUDE_MENU), None);
    assert_eq!(codex(CODEX_MENU), None);
}

#[test]
fn a_permission_card_is_not_the_box_though_it_has_a_mark_and_a_frame() {
    assert_eq!(claude(CLAUDE_PERMISSION), None);
    assert_eq!(codex(CODEX_APPROVAL), None);
}

#[test]
fn a_turn_that_runs_is_a_screen_that_is_not_at_its_box() {
    assert_eq!(claude(CLAUDE_WORKING), None);
    assert_eq!(codex(CODEX_WORKING), None);
}

#[test]
fn the_cards_own_words_for_a_screen_that_is_elsewhere_are_looked_for_in_the_foot_of_the_screen() {
    let screen = format!("\u{25cf} done\n\n{rule}\n> words\n{rule}\n  Select model  \u{2191}/\u{2193} to navigate\n", rule = rule());
    assert_eq!(claude(&screen), None);
    assert_eq!(claude(&screen.replace("Select model  \u{2191}/\u{2193} to navigate", "? for shortcuts")).as_deref(), Some("words"));
}

#[test]
fn a_choice_of_a_menu_is_never_taken_for_words() {
    assert_eq!(claude(&boxed(&["> 1. Yes", "  2. No"])), None);
    assert_eq!(claude(&boxed(&["> 12. twelve"])), None);
    assert_eq!(claude(&boxed(&["> 1.5 times as fast"])).as_deref(), Some("1.5 times as fast"), "a number in words is words");
}

// ---- a frame that is not there whole ------------------------------------------------------------------------------------------------------

#[test]
fn a_box_in_the_middle_of_the_screen_is_not_the_box() {
    let lines = (0..6).map(|n| format!("  row {n} of what the agent printed after it")).collect::<Vec<_>>().join("\n");
    let screen = format!("{rule}\n> old words\n{rule}\n{lines}\n", rule = rule());
    assert_eq!(claude(&screen), None, "more rows than the agent's hint lines stand under it");
    // The same text of a lookalike above the real box: the box at the foot is the one.
    let both = format!("{rule}\n> old words\n{rule}\n\n{rule}\n> real words\n{rule}\n  ? for shortcuts\n", rule = rule());
    assert_eq!(claude(&both).as_deref(), Some("real words"));
}

#[test]
fn rules_of_two_widths_do_not_shut_a_box() {
    let screen = format!("{}\n> words\n{}\n  ? for shortcuts\n", rule(), "\u{2500}".repeat(COLUMNS - 3));
    assert_eq!(claude(&screen), None);
}

#[test]
fn a_box_that_has_no_mark_in_its_first_row_is_not_the_box() {
    // A table that a command printed, drawn with the same rules.
    let table = boxed(&["name   size", "  a.rs   12", "  b.rs   40"]);
    assert_eq!(claude(&table), None);
    assert_eq!(claude(&boxed(&[">no space after the mark"])), None);
    assert_eq!(claude(&boxed(&["> first", "> quoted line of a text that is not indented under the mark"])), None);
}

#[test]
fn rows_with_bars_at_some_sides_only_are_not_a_box() {
    let top = format!("\u{256d}{}\u{256e}", "\u{2500}".repeat(COLUMNS - 2));
    let bottom = format!("\u{2570}{}\u{256f}", "\u{2500}".repeat(COLUMNS - 2));
    let screen = format!("{top}\n\u{2502} > one row                                                              \u{2502}\n  > another with no bars\n{bottom}\n  ? for shortcuts\n");
    assert_eq!(claude(&screen), None);
    // A row that lost its bar at the right.
    let screen = format!("{top}\n\u{2502} > one row\n{bottom}\n  ? for shortcuts\n");
    assert_eq!(claude(&screen), None);
}

#[test]
fn codex_wants_its_hint_line_under_the_blank_row_and_nothing_else_under_it() {
    let box_rows = "\u{25cf} done\n\n\u{203a} some words\n";
    assert_eq!(codex(&format!("{box_rows}\n  ? for shortcuts\n")).as_deref(), Some("some words"));
    // No blank row between them.
    assert_eq!(codex(&format!("{box_rows}  ? for shortcuts\n")), None);
    // A row under the hint line that is not a hint.
    assert_eq!(codex(&format!("{box_rows}\n  ? for shortcuts\n  a line of a program\n")), None);
    // No hint at all: the last row of the screen is the answer of a short reply that follows a message.
    assert_eq!(codex("\u{203a} hi\n\n\u{2022} Hello. How can I help?\n"), None);
    // A text of two paragraphs: the blank row ends the box, and what follows is no hint.
    assert_eq!(codex("\u{203a} one\n\n  two\n\n  ? for shortcuts\n"), None);
}

// ---- what a screen can be made to say -------------------------------------------------------------------------------------------------

#[test]
fn control_characters_and_marks_that_turn_the_text_around_are_taken_out() {
    let hostile = "go\u{7} on\u{1b}[31m \u{202e}drow\u{2066}\u{200b} \u{feff}\u{85}end\r";
    let said = claude(&boxed(&[&format!("> {hostile}")])).expect("the box is there");
    assert!(said.chars().all(|ch| ch == '\n' || !ch.is_control()), "{said:?}");
    for bad in ['\u{202e}', '\u{2066}', '\u{200b}', '\u{feff}'] {
        assert!(!said.contains(bad), "{bad:?} in {said:?}");
    }
    assert!(said.starts_with("go on") || said.starts_with("go"), "{said:?}");
}

#[test]
fn a_text_longer_than_a_person_writes_is_refused_and_a_box_taller_than_the_screen_too() {
    let long = "w ".repeat(6_000);
    assert_eq!(claude(&boxed(&[&format!("> {long}")])), None);
    let rows: Vec<String> = (0..200).map(|n| format!("  row {n}")).collect();
    let mut all = vec!["> first".to_string()];
    all.extend(rows);
    let refs: Vec<&str> = all.iter().map(String::as_str).collect();
    assert_eq!(claude(&boxed(&refs)), None, "the nearest rule above is further than a box may be");
}

#[test]
fn an_empty_screen_a_blank_screen_and_rows_of_one_glyph_give_nothing_and_do_not_panic() {
    for screen in ["", "\n\n\n", "   \n  \n", "\u{2500}\n\u{2500}", &rule(), &format!("{}\n{}", rule(), rule()), "\u{203a}", "\u{203a} \n\n"] {
        assert_eq!(claude(screen), None, "{screen:?}");
        assert_eq!(codex(screen), None, "{screen:?}");
    }
}

#[test]
fn no_screen_of_any_shape_panics_the_reader() {
    // Rows cut in the middle of a character's bytes cannot be made from a `&str`; these are the shapes that cut a row short or draw it wide.
    let glyphs = ["\u{2500}", "\u{203a}", ">", " ", "\u{2502}", "\u{1f642}", "\u{200d}", "x", "\n", "  ", "\u{276f}"];
    let mut state = 0x9e37_79b9_u32;
    for _ in 0..300 {
        let mut screen = String::new();
        for _ in 0..40 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            screen.push_str(glyphs[(state >> 16) as usize % glyphs.len()]);
        }
        let _ = claude(&screen);
        let _ = codex(&screen);
        let _ = read(&claude_card::DRAFT_FRAME, &screen, 3);
        let _ = read(&codex_card::DRAFT_FRAME, &screen, 0);
    }
}

// ---- the field -----------------------------------------------------------------------------------------------------------------------

#[test]
fn an_empty_field_is_filled_and_a_field_with_words_keeps_them_and_has_the_screens_after_them_on_a_new_line() {
    assert_eq!(joined("", "from the screen"), "from the screen");
    assert_eq!(joined("  \n", "from the screen"), "from the screen");
    assert_eq!(joined("what was here", "from the screen"), "what was here\nfrom the screen");
    assert_eq!(joined("what was here\n", "from the screen"), "what was here\nfrom the screen");
    assert_eq!(joined("a\nb", "c"), "a\nb\nc");
}

#[test]
fn the_same_words_are_not_added_twice() {
    assert_eq!(joined("first\nfrom the screen", "from the screen"), "first\nfrom the screen");
    assert_eq!(joined("from the screen", "from the screen"), "from the screen");
}

#[test]
fn words_that_only_end_in_the_letters_of_the_fields_last_word_are_still_added() {
    // The end of a word is not the word: the field's last word ends in the letters of the screen's, and the screen's must not be dropped for it.
    let import = "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{44c} \u{438}\u{43c}\u{43f}\u{43e}\u{440}\u{442}"; // "Проверь импорт"
    let port = "\u{43f}\u{43e}\u{440}\u{442}"; // "порт"
    assert_eq!(joined(import, port), format!("{import}\n{port}"));
    assert_eq!(joined("metadata", "data"), "metadata\ndata");
    assert_eq!(joined("see the metadata", "data"), "see the metadata\ndata");
    assert_eq!(joined("a-b", "b"), "a-b\nb", "a hyphen is no break between lines");
    // Not even a whole last word is a repeated line: only a line is.
    assert_eq!(joined("fix it", "it"), "fix it\nit");
}

#[test]
fn only_whole_lines_that_the_field_ends_with_are_not_added_again() {
    assert_eq!(joined("x\na\nb", "a\nb"), "x\na\nb", "both lines of a screen of two are there");
    assert_eq!(joined("one\n\ntwo", "one\n\ntwo"), "one\n\ntwo", "and a blank line between them is a line of theirs");
    assert_eq!(joined("x\na\nb\n\n", "a\nb"), "x\na\nb\n\n", "the blank lines that end the field are not its lines");
    assert_eq!(joined("x\na  \nb ", "a\nb"), "x\na  \nb ", "the spaces that end a line are not words");
    assert_eq!(joined("x\r\na\r\nb\r\n", "a\nb"), "x\r\na\r\nb\r\n", "a line that a Windows break ends is that line");
    // Each of these has the screen's last line and not the whole of what comes before it, so the screen is added.
    assert_eq!(joined("xa\nb", "a\nb"), "xa\nb\na\nb", "the first line of the screen is only the end of a longer line");
    assert_eq!(joined("a\nxb", "a\nb"), "a\nxb\na\nb", "the last line of the screen is only the end of a longer line");
    assert_eq!(joined("b", "a\nb"), "b\na\nb", "the field has one line where the screen has two");
    assert_eq!(joined("a\n\nb", "a\nb"), "a\n\nb\na\nb", "a blank line stands between them in the field and not in the screen");
}

#[test]
fn the_same_trip_made_again_changes_nothing_after_the_first() {
    let import = "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{44c} \u{438}\u{43c}\u{43f}\u{43e}\u{440}\u{442}"; // "Проверь импорт"
    let port = "\u{43f}\u{43e}\u{440}\u{442}"; // "порт"
    for (field, screen) in [
        ("", "from the screen"),
        ("what was here", "from the screen"),
        ("metadata", "data"),
        (import, port),
        ("x\na", "a\nb"),
        ("a", "a\na"),
        ("see\n", "one\n\ntwo"),
        ("\n\nlate\n", "line one\nline two"),
    ] {
        let once = joined(field, screen);
        assert!(once.ends_with(screen), "what the field says ends with the screen's words: {field:?} then {screen:?}");
        assert_eq!(joined(&once, screen), once, "a second trip with the same words is no new words: {field:?} then {screen:?}");
        assert_eq!(joined(&joined(&once, screen), screen), once, "nor is a third: {field:?} then {screen:?}");
    }
}

#[test]
fn no_field_and_screen_lose_words_or_have_them_twice() {
    // Pieces that make the end of one word the other's, whole lines, blank lines and spaces and breaks at the end of a line turn up often.
    let pieces = ["a", "b", "ab", "\u{43f}\u{43e}\u{440}\u{442}", "\u{438}\u{43c}\u{43f}\u{43e}\u{440}\u{442}", " ", "  ", "\n", "\n\n", "\r\n"];
    let mut state = 0x2545_f491_u32;
    let text = |state: &mut u32, most: usize| {
        let mut made = String::new();
        for _ in 0..(1 + *state as usize % most) {
            *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            made.push_str(pieces[(*state >> 16) as usize % pieces.len()]);
        }
        made
    };
    for _ in 0..3000 {
        let field = text(&mut state, 8);
        // The words of a screen come trimmed (`look_at`).
        let screen = text(&mut state, 6).trim().to_string();
        let once = joined(&field, &screen);
        if field.trim().is_empty() {
            assert_eq!(once, screen, "an empty field takes the screen as it is: {field:?} then {screen:?}");
        } else {
            assert!(once.starts_with(&field), "what the field held is never changed: {field:?} then {screen:?} gave {once:?}");
        }
        let wanted: Vec<&str> = screen.lines().map(str::trim_end).collect();
        let said: Vec<&str> = once.trim_end().lines().map(str::trim_end).collect();
        assert!(said.ends_with(&wanted), "every line of the screen is there, whole, at the end: {field:?} then {screen:?} gave {once:?}");
        assert_eq!(joined(&once, &screen), once, "a second trip with the same words is no new words: {field:?} then {screen:?}");
    }
}

// ---- the cards -----------------------------------------------------------------------------------------------------------------------

#[test]
fn every_card_has_a_frame_but_cursor_agents_and_dsh_and_claude_code_and_codex_read_only_their_own_screens() {
    // Mended to the new fact (fix203 t8c): omp is the third. Mended again to the new fact of b4734: OpenCode is the fourth, a box of bars with no mark (`draft_frame_bar_tests`).
    // Mended again to the new fact of 2026-12-04: the seven agents captured that day have one each (`draft_frame_newer_tests`). Cursor Agent has none, for the reason in
    // `real_screens_tests`, and dsh's screen is a profile that only exists where a person made it: none was captured.
    for id in VendorId::ALL {
        let has = id.spec().draft_frame.is_some();
        assert_eq!(has, !matches!(id, VendorId::Cursor | VendorId::Dsh), "{}", id.spec().key);
    }
    // Each reads its own screen and not the other's.
    assert!(claude(CODEX_WORDS).is_none() && codex(CLAUDE_WORDS).is_none());
}

#[test]
fn a_frame_is_one_that_can_be_read_in_both_forms_of_its_data() {
    for frame in [&claude_card::DRAFT_FRAME, &codex_card::DRAFT_FRAME, &omp_card::DRAFT_FRAME] {
        let DraftFrame { marks, indent, foot_rows, .. } = *frame;
        assert!(!marks.is_empty() && marks.iter().all(|mark| !mark.is_empty() && !mark.contains(' ')));
        assert_eq!(indent, 2, "the mark and its space");
        assert!(foot_rows >= 1);
        // Words are looked for in lower case.
        for words in frame.foot.iter().chain(frame.elsewhere) {
            assert_eq!(*words, words.to_lowercase(), "{words}");
        }
    }
    assert!(!codex_card::DRAFT_FRAME.foot.is_empty(), "a box that no rule shuts is known by the hint lines under it");
}
