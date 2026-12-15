//! The copy mode of a pane on a screen with no window: where the cursor goes, what is selected and what is copied.

use super::*;
use crate::lines::testing::{Quiet, feed, terminal};
use alacritty_terminal::term::Config;

fn screen(columns: usize, rows: usize, text: &str) -> Term<Quiet> {
    let mut term = terminal(columns, rows);
    feed(&mut term, text);
    term
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

fn cursor(term: &Term<Quiet>) -> Point {
    term.vi_mode_cursor.point
}

/// A screen with the mode begun on it.
fn begun(columns: usize, rows: usize, text: &str) -> (Term<Quiet>, State) {
    let mut term = screen(columns, rows, text);
    let state = State::begin(&mut term).expect("the mode begins");
    (term, state)
}

/// Presses the keys in the words, apart by blanks: `ctrl-u` holds Control, `escape` and `enter` are keys that are words, anything else is a key that types what it says.
fn press(state: &mut State, term: &mut Term<Quiet>, keys: &str) -> Step {
    let mut last = Step::Stay;
    for token in keys.split_whitespace() {
        let one = match token.strip_prefix("ctrl-") {
            Some(rest) => Press::control(rest),
            None => Press::key(token),
        };
        last = state.press(term, &one);
    }
    last
}

/// Types the characters of `text` one by one, a blank too.
fn typed(state: &mut State, term: &mut Term<Quiet>, text: &str) {
    for letter in text.chars() {
        let key = Press { symbol: letter.to_string(), ctrl: false, other: false, text: Some(letter.to_string()) };
        state.press(term, &key);
    }
}

fn selected(term: &Term<Quiet>) -> Option<String> {
    term.selection_to_string()
}

#[test]
fn the_cursor_begins_where_the_programs_is_and_the_screen_is_given_back() {
    let mut term = screen(20, 5, "abc\r\nde");
    assert_eq!(term.grid().cursor.point, at(1, 2));
    let state = State::begin(&mut term).expect("begins");
    assert!(term.mode().contains(TermMode::VI));
    assert_eq!(cursor(&term), at(1, 2));
    assert!(State::begin(&mut term).is_none(), "a screen that is in the mode already has no second one");
    state.finish(&mut term, false);
    assert!(!term.mode().contains(TermMode::VI));
}

#[test]
fn a_selection_that_the_pointer_made_is_not_pulled_across_the_screen_by_the_first_move() {
    let mut term = screen(20, 5, "abc\r\nde");
    let mut by_hand = Selection::new(SelectionType::Simple, at(0, 0), Side::Left);
    by_hand.update(at(0, 2), Side::Right);
    term.selection = Some(by_hand);
    let _state = State::begin(&mut term).expect("begins");
    assert!(term.selection.is_none());
}

#[test]
fn the_keys_of_a_hand_and_the_arrows_walk_the_cells() {
    let (mut term, mut state) = begun(20, 5, "one two\r\nthree\r\n");
    assert_eq!(cursor(&term), at(2, 0));
    press(&mut state, &mut term, "k");
    assert_eq!(cursor(&term), at(1, 0));
    press(&mut state, &mut term, "up");
    assert_eq!(cursor(&term), at(0, 0));
    press(&mut state, &mut term, "l");
    assert_eq!(cursor(&term), at(0, 1));
    press(&mut state, &mut term, "right");
    assert_eq!(cursor(&term), at(0, 2));
    press(&mut state, &mut term, "j");
    assert_eq!(cursor(&term), at(1, 2));
    press(&mut state, &mut term, "down");
    assert_eq!(cursor(&term), at(2, 2));
    press(&mut state, &mut term, "h");
    press(&mut state, &mut term, "left");
    assert_eq!(cursor(&term), at(2, 0));
    // The edges are edges.
    press(&mut state, &mut term, "h");
    assert_eq!(cursor(&term), at(2, 0));
}

#[test]
fn a_count_in_front_of_a_move_repeats_it_and_zero_is_the_start_of_the_line_when_no_count_is_typed() {
    let (mut term, mut state) = begun(20, 5, "0123456789\r\n");
    press(&mut state, &mut term, "k");
    assert_eq!(cursor(&term), at(0, 0));
    press(&mut state, &mut term, "3 l");
    assert_eq!(cursor(&term), at(0, 3));
    assert_eq!(state.status(&term).count, None, "the count is used up by the move");
    press(&mut state, &mut term, "0");
    assert_eq!(cursor(&term), at(0, 0));
    // Ten is the one and the zero.
    press(&mut state, &mut term, "1");
    assert_eq!(state.status(&term).count, Some(1));
    press(&mut state, &mut term, "0 l");
    assert_eq!(cursor(&term), at(0, 10));
    // A count too large for the line goes as far as the line does and no further.
    press(&mut state, &mut term, "9 9 9 9 9 9 l");
    assert_eq!(cursor(&term), at(0, 19));
    // A count is a number of at most four digits: the rest of the digits are not a larger number.
    press(&mut state, &mut term, "1 2 3 4 5 6 7 8");
    assert_eq!(state.status(&term).count, Some(MOST));
}

#[test]
fn a_word_move_stops_inside_a_run_that_a_bracket_cuts_and_a_big_word_move_does_not() {
    let (mut term, mut state) = begun(30, 5, "foo(bar) baz qux\r\n");
    press(&mut state, &mut term, "k 0");
    assert_eq!(cursor(&term), at(0, 0));
    press(&mut state, &mut term, "w");
    let inside = cursor(&term).column.0;
    assert!(inside > 0 && inside < 9, "w lands inside foo(bar): {inside}");
    press(&mut state, &mut term, "0 W");
    assert_eq!(cursor(&term), at(0, 9), "W lands on baz");
    press(&mut state, &mut term, "W");
    assert_eq!(cursor(&term), at(0, 13), "W lands on qux");
    press(&mut state, &mut term, "B");
    assert_eq!(cursor(&term), at(0, 9));
    press(&mut state, &mut term, "0 E");
    assert_eq!(cursor(&term), at(0, 7), "E lands on the end of foo(bar)");
    press(&mut state, &mut term, "0 e");
    assert!(cursor(&term).column.0 < 7, "e ends at the first word of foo(bar)");
    press(&mut state, &mut term, "$ b");
    assert_eq!(cursor(&term), at(0, 13), "b from the end of qux goes to the start of qux");
    press(&mut state, &mut term, "b");
    assert_eq!(cursor(&term), at(0, 9), "and the next b to baz");
}

#[test]
fn the_ends_of_a_line_and_its_first_letter() {
    let (mut term, mut state) = begun(30, 5, "  indented text   \r\n");
    press(&mut state, &mut term, "k $");
    assert_eq!(cursor(&term), at(0, 14), "the last letter, not the blanks after it");
    press(&mut state, &mut term, "^");
    assert_eq!(cursor(&term), at(0, 2));
    press(&mut state, &mut term, "0");
    assert_eq!(cursor(&term), at(0, 0));
    press(&mut state, &mut term, "end");
    assert_eq!(cursor(&term), at(0, 14));
    press(&mut state, &mut term, "home");
    assert_eq!(cursor(&term), at(0, 0));
}

#[test]
fn the_top_the_middle_and_the_bottom_of_what_the_pane_shows() {
    let (mut term, mut state) = begun(20, 5, "a\r\nb\r\nc\r\nd\r\ne");
    press(&mut state, &mut term, "H");
    assert_eq!(cursor(&term).line, Line(0));
    press(&mut state, &mut term, "M");
    assert_eq!(cursor(&term).line, Line(1));
    press(&mut state, &mut term, "L");
    assert_eq!(cursor(&term).line, Line(4));
}

#[test]
fn the_start_and_the_end_of_the_history() {
    let mut text = String::new();
    for number in 0..30 {
        text.push_str(&format!("line {number}\r\n"));
    }
    let (mut term, mut state) = begun(20, 5, &text);
    let history = term.grid().history_size() as i32;
    assert!(history > 20);
    press(&mut state, &mut term, "g");
    assert!(state.status(&term).top, "the first g waits for the second");
    press(&mut state, &mut term, "g");
    assert_eq!(cursor(&term), at(-history, 0));
    assert_eq!(term.grid().display_offset() as i32, history, "the pane goes with the cursor");
    press(&mut state, &mut term, "G");
    assert_eq!(cursor(&term), at(4, 0));
    assert_eq!(term.grid().display_offset(), 0);
    // A g and a key that is not g is no move, and the key is not done either.
    press(&mut state, &mut term, "g j");
    assert_eq!(cursor(&term), at(4, 0));
    assert!(!state.status(&term).top);
}

#[test]
fn a_page_moves_the_pane_and_the_cursor_by_the_same_rows_and_stops_at_the_ends() {
    let mut text = String::new();
    for number in 0..40 {
        text.push_str(&format!("line {number}\r\n"));
    }
    let (mut term, mut state) = begun(20, 10, &text);
    assert_eq!(cursor(&term), at(9, 0));
    let row = |term: &Term<Quiet>| cursor(term).line.0 + term.grid().display_offset() as i32;
    press(&mut state, &mut term, "ctrl-b");
    assert_eq!(term.grid().display_offset(), 10);
    assert_eq!(row(&term), 9, "the cursor stays on its row of the pane");
    press(&mut state, &mut term, "ctrl-u");
    assert_eq!(term.grid().display_offset(), 15);
    assert_eq!(row(&term), 9);
    press(&mut state, &mut term, "ctrl-d");
    assert_eq!(term.grid().display_offset(), 10);
    press(&mut state, &mut term, "ctrl-f");
    assert_eq!(term.grid().display_offset(), 0);
    assert_eq!(cursor(&term), at(9, 0));
    // At the live end the page goes no further and the cursor is at the foot of the pane.
    press(&mut state, &mut term, "pageup pagedown pagedown");
    assert_eq!(term.grid().display_offset(), 0);
    assert_eq!(cursor(&term).line, Line(9));
}

#[test]
fn v_selects_by_character_as_far_as_the_cursor_goes_and_y_asks_for_the_copy() {
    let (mut term, mut state) = begun(30, 5, "hello world\r\nsecond line");
    press(&mut state, &mut term, "k 0 v");
    assert_eq!(selected(&term).as_deref(), Some("h"), "the cell under the cursor is selected at once");
    press(&mut state, &mut term, "e");
    assert_eq!(selected(&term).as_deref(), Some("hello"));
    assert_eq!(state.status(&term).selecting, Some(Kind::Char));
    press(&mut state, &mut term, "w e");
    assert_eq!(selected(&term).as_deref(), Some("hello world"));
    assert_eq!(press(&mut state, &mut term, "y"), Step::Leave { copy: true });
    state.finish(&mut term, true);
    assert!(!term.mode().contains(TermMode::VI));
    assert!(term.selection.is_some(), "what was copied stays selected, in sight");
}

#[test]
fn shift_v_selects_whole_lines_and_control_v_a_block() {
    let (mut term, mut state) = begun(20, 6, "alpha\r\nbeta\r\ngamma\r\ndelta");
    press(&mut state, &mut term, "H");
    press(&mut state, &mut term, "j V");
    let text = selected(&term).expect("a line");
    assert!(text.starts_with("beta") && !text.contains("alpha") && !text.contains("gamma"), "{text:?}");
    press(&mut state, &mut term, "j");
    let text = selected(&term).expect("two lines");
    assert!(text.starts_with("beta\ngamma"), "{text:?}");
    assert_eq!(state.status(&term).selecting, Some(Kind::Line));

    // A block has the two cells at its corners.
    press(&mut state, &mut term, "escape");
    press(&mut state, &mut term, "H 0 l ctrl-v j j l");
    let text = selected(&term).expect("a block");
    assert_eq!(text.lines().collect::<Vec<_>>(), ["lp", "et", "am"]);
    assert_eq!(state.status(&term).selecting, Some(Kind::Block));
}

#[test]
fn the_same_key_lets_the_selection_go_and_another_changes_its_kind_in_place() {
    let (mut term, mut state) = begun(20, 5, "alpha\r\nbeta\r\n");
    press(&mut state, &mut term, "k v");
    assert_eq!(selecting(&term), Some(Kind::Char));
    press(&mut state, &mut term, "v");
    assert_eq!(selecting(&term), None);
    press(&mut state, &mut term, "v V");
    assert_eq!(selecting(&term), Some(Kind::Line));
    press(&mut state, &mut term, "ctrl-v");
    assert_eq!(selecting(&term), Some(Kind::Block));
    press(&mut state, &mut term, "v");
    assert_eq!(selecting(&term), Some(Kind::Char));
    press(&mut state, &mut term, "v");
    assert_eq!(selecting(&term), None);
}

#[test]
fn o_puts_the_cursor_at_the_other_end_and_keeps_the_end_it_left() {
    let (mut term, mut state) = begun(30, 5, "hello world\r\n");
    press(&mut state, &mut term, "k 0 v e");
    assert_eq!((cursor(&term), selected(&term).as_deref()), (at(0, 4), Some("hello")));
    press(&mut state, &mut term, "o");
    assert_eq!((cursor(&term), selected(&term).as_deref()), (at(0, 0), Some("hello")));
    press(&mut state, &mut term, "l");
    assert_eq!(selected(&term).as_deref(), Some("ello"), "the end that was left stays");
    press(&mut state, &mut term, "o");
    assert_eq!(cursor(&term), at(0, 4));
    press(&mut state, &mut term, "h");
    assert_eq!(selected(&term).as_deref(), Some("ell"));
}

#[test]
fn o_goes_to_the_corner_across_in_a_block_and_to_the_other_row_in_lines() {
    let (mut term, mut state) = begun(20, 6, "abcd\r\nefgh\r\nijkl");
    press(&mut state, &mut term, "H 0 l ctrl-v j j l");
    assert_eq!(cursor(&term), at(2, 2));
    press(&mut state, &mut term, "o");
    assert_eq!(cursor(&term), at(0, 1));
    press(&mut state, &mut term, "j");
    let text = selected(&term).expect("a block");
    assert_eq!(text.lines().collect::<Vec<_>>(), ["fg", "jk"]);

    press(&mut state, &mut term, "escape");
    press(&mut state, &mut term, "H V j");
    assert_eq!(cursor(&term).line, Line(1));
    press(&mut state, &mut term, "o");
    assert_eq!(cursor(&term).line, Line(0));
    press(&mut state, &mut term, "k");
    assert_eq!(cursor(&term).line, Line(0));
    press(&mut state, &mut term, "j j");
    let text = selected(&term).expect("lines");
    assert!(text.starts_with("efgh\nijkl"), "{text:?}");
}

#[test]
fn shift_y_selects_from_the_cursor_to_the_last_letter_of_the_line_and_asks_for_the_copy() {
    let (mut term, mut state) = begun(30, 5, "hello world\r\n");
    press(&mut state, &mut term, "k 0 w");
    assert_eq!(cursor(&term), at(0, 6));
    assert_eq!(press(&mut state, &mut term, "Y"), Step::Leave { copy: true });
    assert_eq!(selected(&term).as_deref(), Some("world"));
}

#[test]
fn shift_y_reads_the_rows_that_a_line_wrapped_over_as_one_line() {
    let (mut term, mut state) = begun(10, 5, "0123456789abcdef\r\n");
    press(&mut state, &mut term, "k k 0 5 l");
    assert_eq!(cursor(&term), at(0, 5));
    assert_eq!(press(&mut state, &mut term, "Y"), Step::Leave { copy: true });
    assert_eq!(selected(&term).as_deref(), Some("56789abcdef"));
}

#[test]
fn a_copy_with_nothing_to_copy_says_so_and_the_mode_goes_on() {
    let (mut term, mut state) = begun(20, 5, "text\r\n\r\n");
    assert_eq!(press(&mut state, &mut term, "y"), Step::Stay);
    assert_eq!(state.status(&term).note, Some(Note::NothingSelected));
    press(&mut state, &mut term, "j");
    assert_eq!(press(&mut state, &mut term, "Y"), Step::Stay);
    assert_eq!(state.status(&term).note, Some(Note::NothingToCopy));
    press(&mut state, &mut term, "j");
    assert_eq!(state.status(&term).note, None, "a note is said once");
}

#[test]
fn escape_lets_go_one_thing_at_a_time_and_q_and_control_c_leave_at_once() {
    let (mut term, mut state) = begun(20, 5, "alpha\r\nbeta\r\n");
    press(&mut state, &mut term, "3");
    assert_eq!(state.status(&term).count, Some(3));
    assert_eq!(press(&mut state, &mut term, "escape"), Step::Stay);
    assert_eq!(state.status(&term).count, None);
    press(&mut state, &mut term, "k v");
    assert!(term.selection.is_some());
    assert_eq!(press(&mut state, &mut term, "escape"), Step::Stay);
    assert!(term.selection.is_none());
    assert_eq!(press(&mut state, &mut term, "escape"), Step::Leave { copy: false });
    assert_eq!(press(&mut state, &mut term, "q"), Step::Leave { copy: false });
    press(&mut state, &mut term, "v");
    assert_eq!(press(&mut state, &mut term, "ctrl-c"), Step::Leave { copy: false });
}

#[test]
fn giving_the_mode_up_puts_the_pane_back_where_it_was_and_copying_leaves_it() {
    let mut text = String::new();
    for number in 0..30 {
        text.push_str(&format!("line {number}\r\n"));
    }
    // From the live screen.
    let (mut term, mut state) = begun(20, 5, &text);
    press(&mut state, &mut term, "g g v");
    assert!(term.grid().display_offset() > 20);
    state.finish(&mut term, false);
    assert_eq!(term.grid().display_offset(), 0);
    assert!(term.selection.is_none());

    // From a pane that was read back in the history.
    let mut term = screen(20, 5, &text);
    term.scroll_display(Scroll::Delta(3));
    let mut state = State::begin(&mut term).expect("begins");
    press(&mut state, &mut term, "G");
    assert_eq!(term.grid().display_offset(), 0);
    state.finish(&mut term, false);
    assert_eq!(term.grid().display_offset(), 3);

    // A copy leaves the pane where the copied text is.
    let mut term = screen(20, 5, &text);
    let mut state = State::begin(&mut term).expect("begins");
    press(&mut state, &mut term, "g g v");
    let offset = term.grid().display_offset();
    state.finish(&mut term, true);
    assert_eq!(term.grid().display_offset(), offset);
    assert!(term.selection.is_some());
}

#[test]
fn f_goes_to_a_letter_in_the_line_and_semicolon_and_comma_go_on_and_back() {
    let (mut term, mut state) = begun(30, 5, "foo bar baz foo\r\n");
    press(&mut state, &mut term, "k 0 f a");
    assert_eq!(cursor(&term), at(0, 5));
    press(&mut state, &mut term, ";");
    assert_eq!(cursor(&term), at(0, 9));
    press(&mut state, &mut term, ",");
    assert_eq!(cursor(&term), at(0, 5));
    press(&mut state, &mut term, "F o");
    assert_eq!(cursor(&term), at(0, 2));
    press(&mut state, &mut term, "0 2 f o");
    assert_eq!(cursor(&term), at(0, 2), "the second o on");
    press(&mut state, &mut term, "f x");
    assert_eq!(cursor(&term), at(0, 2));
    assert_eq!(state.status(&term).note, Some(Note::NotFound('x')));
}

#[test]
fn t_stops_before_the_letter_and_a_second_one_does_not_stand_still() {
    let (mut term, mut state) = begun(30, 5, "foo bar baz foo\r\n");
    press(&mut state, &mut term, "k 0 t a");
    assert_eq!(cursor(&term), at(0, 4));
    press(&mut state, &mut term, ";");
    assert_eq!(cursor(&term), at(0, 8), "the next a is the one in baz");
    press(&mut state, &mut term, "T o");
    assert_eq!(cursor(&term), at(0, 3), "back, to the cell after the o that is on its left");
}

#[test]
fn a_find_goes_over_the_rows_that_a_line_wrapped_over() {
    let (mut term, mut state) = begun(10, 5, "0123456789abcdef\r\n");
    press(&mut state, &mut term, "k k 0 f d");
    assert_eq!(cursor(&term), at(1, 3));
}

#[test]
fn a_find_for_a_letter_of_another_alphabet_takes_what_the_key_types() {
    let (mut term, mut state) = begun(30, 5, "привет мир\r\n");
    press(&mut state, &mut term, "k 0 f");
    // A Russian keyboard: the key that GPUI says is `h` types a letter that is not Latin.
    let key = Press { symbol: "h".to_string(), ctrl: false, other: false, text: Some("р".to_string()) };
    state.press(&mut term, &key);
    assert_eq!(cursor(&term), at(0, 1), "the first р of the line");
}

#[test]
fn a_search_goes_to_the_next_place_and_n_and_shift_n_go_on_and_back() {
    let (mut term, mut state) = begun(40, 5, "Error one\r\nfine\r\nsome ERROR and error\r\n");
    press(&mut state, &mut term, "g g");
    assert_eq!(cursor(&term), at(0, 0));
    press(&mut state, &mut term, "/");
    assert_eq!(state.status(&term).typing, Some((Way::Forward, String::new())));
    typed(&mut state, &mut term, "error");
    assert_eq!(state.status(&term).typing, Some((Way::Forward, "error".to_string())));
    press(&mut state, &mut term, "enter");
    assert_eq!(state.status(&term).typing, None);
    assert_eq!(cursor(&term), at(2, 5), "a search with no capital does not tell one from the other");
    press(&mut state, &mut term, "n");
    assert_eq!(cursor(&term), at(2, 15));
    assert_eq!(state.status(&term).note, None);
    press(&mut state, &mut term, "n");
    assert_eq!(cursor(&term), at(0, 0));
    assert_eq!(state.status(&term).note, Some(Note::Wrapped));
    press(&mut state, &mut term, "N");
    assert_eq!(cursor(&term), at(2, 15));
    assert_eq!(state.status(&term).note, Some(Note::Wrapped));
    press(&mut state, &mut term, "N");
    assert_eq!(cursor(&term), at(2, 5));
    assert_eq!(state.status(&term).note, None);
}

#[test]
fn a_question_mark_searches_backward_and_a_capital_in_the_words_makes_them_exact() {
    let (mut term, mut state) = begun(40, 5, "Error one\r\nfine\r\nsome ERROR and error\r\n");
    press(&mut state, &mut term, "G");
    press(&mut state, &mut term, "?");
    typed(&mut state, &mut term, "error");
    press(&mut state, &mut term, "enter");
    assert_eq!(cursor(&term), at(2, 15));
    press(&mut state, &mut term, "n");
    assert_eq!(cursor(&term), at(2, 5), "n goes the way the search went: backward");
    press(&mut state, &mut term, "N");
    assert_eq!(cursor(&term), at(2, 15));

    press(&mut state, &mut term, "/");
    typed(&mut state, &mut term, "ERROR");
    press(&mut state, &mut term, "enter");
    assert_eq!(cursor(&term), at(2, 5), "only the one in capitals");
    press(&mut state, &mut term, "n");
    assert_eq!(cursor(&term), at(2, 5));
    assert_eq!(state.status(&term).note, Some(Note::Wrapped), "it is the only one, so it comes round to itself");
}

#[test]
fn a_search_that_finds_nothing_says_so_and_leaves_the_cursor() {
    let (mut term, mut state) = begun(40, 5, "alpha\r\nbeta\r\n");
    press(&mut state, &mut term, "k");
    let before = cursor(&term);
    press(&mut state, &mut term, "/");
    typed(&mut state, &mut term, "zzz");
    press(&mut state, &mut term, "enter");
    assert_eq!(cursor(&term), before);
    assert_eq!(state.status(&term).note, Some(Note::NoMatch("zzz".to_string())));
    // n goes on with the same words and finds as little.
    press(&mut state, &mut term, "n");
    assert_eq!(cursor(&term), before);
    assert_eq!(state.status(&term).note, Some(Note::NoMatch("zzz".to_string())));
}

#[test]
fn the_line_of_a_search_takes_back_clears_gives_up_and_runs_the_last_search_when_it_is_empty() {
    let (mut term, mut state) = begun(40, 6, "one\r\ntwo one\r\nthree one\r\n");
    press(&mut state, &mut term, "g g /");
    typed(&mut state, &mut term, "ab");
    press(&mut state, &mut term, "backspace");
    assert_eq!(state.status(&term).typing, Some((Way::Forward, "a".to_string())));
    press(&mut state, &mut term, "ctrl-u");
    assert_eq!(state.status(&term).typing, Some((Way::Forward, String::new())));
    press(&mut state, &mut term, "backspace");
    assert_eq!(state.status(&term).typing, None, "a Backspace on a line with nothing in it closes it");
    press(&mut state, &mut term, "/");
    press(&mut state, &mut term, "escape");
    assert_eq!(state.status(&term).typing, None);
    assert_eq!(cursor(&term), at(0, 0));

    press(&mut state, &mut term, "/");
    typed(&mut state, &mut term, "one");
    press(&mut state, &mut term, "enter");
    assert_eq!(cursor(&term), at(1, 4));
    press(&mut state, &mut term, "/ enter");
    assert_eq!(cursor(&term), at(2, 6), "an empty line runs the last search again");
}

#[test]
fn a_count_in_front_of_a_search_goes_that_many_places_on() {
    let (mut term, mut state) = begun(40, 6, "x\r\nx\r\nx\r\nx\r\n");
    press(&mut state, &mut term, "g g 2 /");
    typed(&mut state, &mut term, "x");
    press(&mut state, &mut term, "enter");
    assert_eq!(cursor(&term), at(2, 0));
}

#[test]
fn a_search_of_the_history_brings_the_pane_to_the_match() {
    let mut text = String::new();
    for number in 0..40 {
        text.push_str(&format!("row {number}\r\n"));
    }
    let (mut term, mut state) = begun(20, 4, &text);
    press(&mut state, &mut term, "?");
    typed(&mut state, &mut term, "row 7");
    press(&mut state, &mut term, "enter");
    let at = cursor(&term);
    assert!(at.line.0 < 0, "{at:?}");
    assert!(at.line.0 >= -(term.grid().display_offset() as i32), "the match is in sight: {at:?}");
    assert_eq!(term.bounds_to_string(at, Point::new(at.line, at.column + 4)), "row 7");
}

#[test]
fn a_key_that_is_nothing_here_is_taken_and_drops_the_count() {
    let (mut term, mut state) = begun(20, 5, "alpha\r\n");
    press(&mut state, &mut term, "k 4");
    assert_eq!(state.status(&term).count, Some(4));
    assert_eq!(press(&mut state, &mut term, "z"), Step::Stay);
    assert_eq!(state.status(&term).count, None);
    assert_eq!(cursor(&term), at(0, 0));
    // Alt or Command held: no key of the table has either.
    let held = Press { symbol: "j".to_string(), ctrl: false, other: true, text: None };
    assert_eq!(state.press(&mut term, &held), Step::Stay);
    assert_eq!(cursor(&term), at(0, 0));
}

#[test]
fn the_table_has_each_key_once_and_every_action_and_every_motion() {
    for (index, bind) in TABLE.iter().enumerate() {
        assert!(!TABLE[..index].iter().any(|other| other.ctrl == bind.ctrl && other.key == bind.key), "{} is bound twice", bind.key);
    }
    let has = |wanted: &dyn Fn(Action) -> bool| TABLE.iter().any(|bind| wanted(bind.action));
    assert!(has(&|action| action == Action::Exit));
    assert!(has(&|action| action == Action::Cancel));
    assert!(has(&|action| matches!(action, Action::Select(Kind::Char))));
    assert!(has(&|action| matches!(action, Action::Select(Kind::Line))));
    assert!(has(&|action| matches!(action, Action::Select(Kind::Block))));
    assert!(has(&|action| action == Action::SwapEnds));
    assert!(has(&|action| action == Action::Yank));
    assert!(has(&|action| action == Action::YankToLineEnd));
    assert!(has(&|action| matches!(action, Action::Count(_))));
    assert!(has(&|action| matches!(action, Action::Find { till: false, .. })));
    assert!(has(&|action| matches!(action, Action::Find { till: true, .. })));
    assert!(has(&|action| matches!(action, Action::FindAgain { opposite: false })));
    assert!(has(&|action| matches!(action, Action::FindAgain { opposite: true })));
    assert!(has(&|action| matches!(action, Action::Search { way: Way::Forward })));
    assert!(has(&|action| matches!(action, Action::Search { way: Way::Backward })));
    assert!(has(&|action| matches!(action, Action::SearchAgain { opposite: false })));
    assert!(has(&|action| matches!(action, Action::SearchAgain { opposite: true })));
    assert!(has(&|action| action == Action::Top));
    for motion in [
        Motion::Left, Motion::Right, Motion::Up, Motion::Down, Motion::ScreenTop, Motion::ScreenMiddle, Motion::ScreenBottom, Motion::LineStart,
        Motion::LineEnd, Motion::LineFirstNonBlank, Motion::WordForward, Motion::WordBackward, Motion::WordEnd, Motion::BigWordForward,
        Motion::BigWordBackward, Motion::BigWordEnd, Motion::ParagraphForward, Motion::ParagraphBackward, Motion::PageUp, Motion::PageDown,
        Motion::HalfPageUp, Motion::HalfPageDown, Motion::HistoryBottom,
    ] {
        assert!(has(&|action| action == Action::Move(motion)), "{motion:?} has no key");
    }
}

#[test]
fn the_badge_knows_where_the_cursor_is_in_the_whole_history() {
    let mut text = String::new();
    for number in 0..30 {
        text.push_str(&format!("line {number}\r\n"));
    }
    let (mut term, mut state) = begun(20, 5, &text);
    let status = state.status(&term);
    assert_eq!(status.rows, term.total_lines());
    assert_eq!(status.row, status.rows, "the cursor is on the last row");
    press(&mut state, &mut term, "g g");
    assert_eq!(state.status(&term).row, 1);
    press(&mut state, &mut term, "j");
    assert_eq!(state.status(&term).row, 2);
}

#[test]
fn a_keystroke_is_read_the_way_the_table_has_it() {
    let read = |text: &'static str| Press::of(&gpui_kit::Keystroke::parse(text).expect("a keystroke"));
    assert_eq!((read("g").symbol.as_str(), read("g").ctrl), ("g", false));
    assert_eq!(read("shift-g").symbol, "G");
    assert_eq!(read("shift-4").symbol, "$");
    assert_eq!(read("$").symbol, "$");
    assert_eq!(read("enter").symbol, "enter");
    let held = read("ctrl-u");
    assert_eq!((held.symbol.as_str(), held.ctrl, held.other), ("u", true, false));
    let alt = read("alt-j");
    assert!(alt.other);
    assert!(read("cmd-j").other);

    // A Russian keyboard: GPUI names the key by the Latin letter of its place and types the Cyrillic one.
    let keystroke = gpui_kit::Keystroke { modifiers: Default::default(), key: "h".into(), key_char: Some("р".into()) };
    let press = Press::of(&keystroke);
    assert_eq!(press.symbol, "h");
    assert_eq!(lookup(&press), Some(Action::Move(Motion::Left)));
    assert_eq!(press.letter(), Some('р'));
}

/// Lines of text, numbered, so that a screen of five rows has a history behind it.
fn numbered(count: usize) -> String {
    (0..count).map(|number| format!("line {number}\r\n")).collect()
}

#[test]
fn a_history_that_is_let_go_of_under_the_cursor_leaves_it_on_the_oldest_line_that_is_kept() {
    let (mut term, mut state) = begun(20, 5, &numbered(60));
    press(&mut state, &mut term, "g g");
    assert!(cursor(&term).line.0 < -50, "the cursor is far back: {:?}", cursor(&term));
    // What a pane in a tab that nobody looks at does (`Terminal::lighten`): the library cuts the history and the pane, and leaves the cursor where it was.
    term.set_options(Config { scrolling_history: 10, ..Config::default() });
    assert_eq!(term.grid().history_size(), 10);
    assert!(cursor(&term).line < term.topmost_line(), "the library does not mend the cursor: {:?}", cursor(&term));
    // The next key reads the cells around the cursor, and it is on the oldest line that is kept.
    press(&mut state, &mut term, "l");
    assert_eq!(cursor(&term), at(-10, 1));
    assert_eq!(term.grid().display_offset(), 10, "and the pane shows it");
}

#[test]
fn a_history_that_is_cleared_under_the_cursor_leaves_it_on_the_first_row_of_the_screen() {
    let (mut term, mut state) = begun(20, 5, &numbered(60));
    press(&mut state, &mut term, "g g 3 l");
    assert_eq!(cursor(&term).column, Column(3));
    // The clear command forgets the history behind the screen (`Terminal::clear_screen`).
    term.grid_mut().clear_history();
    assert!(cursor(&term).line < term.topmost_line(), "the library does not mend the cursor: {:?}", cursor(&term));
    keep_in_grid(&mut term);
    assert_eq!(cursor(&term), at(0, 3), "the row is the first that is left and the column is kept");
    assert_eq!(term.grid().display_offset(), 0);
}

#[test]
fn a_program_that_opens_its_own_screen_leaves_the_cursor_on_it_and_the_first_screen_takes_it_back() {
    let (mut term, mut state) = begun(20, 5, &numbered(60));
    press(&mut state, &mut term, "g g");
    // An editor or a pager opens the other screen, which has no history: the cursor was in the history of the first.
    feed(&mut term, "\x1b[?1049h");
    assert!(cursor(&term).line < term.topmost_line(), "the library does not mend the cursor: {:?}", cursor(&term));
    press(&mut state, &mut term, "j");
    assert_eq!(cursor(&term), at(1, 0));
    press(&mut state, &mut term, "j");
    assert_eq!(cursor(&term), at(2, 0));
    // The program is done, and the first screen is back with its history.
    feed(&mut term, "\x1b[?1049l");
    press(&mut state, &mut term, "k");
    assert!((term.topmost_line().0..=term.bottommost_line().0).contains(&cursor(&term).line.0), "{:?}", cursor(&term));
    assert!(term.mode().contains(TermMode::VI), "the mode is on all the while");
}

/// A screen of four columns and three rows with the mode begun on it, after a program set a scrolling region that begins below the screen (the size that it took
/// the screen to have before the pane was made smaller) and printed thirteen letters: no row is ever scrolled, the printing goes on over the last row, and the
/// mark of a wrapped line stays on the last cell of it. The cursor is put on that cell.
fn on_the_last_cell_of_a_row_marked_as_wrapped() -> (Term<Quiet>, State) {
    let (mut term, state) = begun(4, 3, "\x1b[9;24rabcdefghijklm");
    term.vi_goto_point(at(2, 3));
    (term, state)
}

#[test]
fn the_motion_to_the_end_of_a_line_that_the_library_follows_off_the_bottom_of_the_screen_is_no_move() {
    let (mut term, _state) = on_the_last_cell_of_a_row_marked_as_wrapped();
    // This is the fault that `step` guards against. When the library mends it, this part fails, and the guard can go.
    let own = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| term.vi_motion(ViMotion::Last)));
    assert!(own.is_err(), "the library panics on the motion");
    step(&mut term, Motion::LineEnd);
    assert_eq!(cursor(&term), at(2, 3));
}

#[test]
fn a_step_to_the_right_that_the_library_takes_off_the_bottom_of_the_screen_is_no_move() {
    let (mut own, _) = on_the_last_cell_of_a_row_marked_as_wrapped();
    own.vi_motion(ViMotion::Right);
    assert!(cursor(&own).line > own.bottommost_line(), "the library ends outside the grid: {:?}", cursor(&own));
    let (mut term, mut state) = on_the_last_cell_of_a_row_marked_as_wrapped();
    press(&mut state, &mut term, "v");
    step(&mut term, Motion::Right);
    assert_eq!(cursor(&term), at(2, 3));
    assert_eq!(selected(&term).as_deref(), Some("l"), "the selection ends where the cursor is");
    // A count of steps ends with the first that is no move.
    go(&mut term, Motion::Right, 9);
    assert_eq!(cursor(&term), at(2, 3));
}

#[test]
fn a_cursor_that_is_inside_the_screen_is_not_moved_and_a_screen_that_is_not_in_the_mode_is_left_alone() {
    let (mut term, mut state) = begun(20, 5, &numbered(60));
    press(&mut state, &mut term, "g g j j");
    let before = (cursor(&term), term.grid().display_offset());
    keep_in_grid(&mut term);
    assert_eq!((cursor(&term), term.grid().display_offset()), before);
    state.finish(&mut term, false);
    term.vi_mode_cursor.point = at(-500, 99);
    keep_in_grid(&mut term);
    assert_eq!(cursor(&term), at(-500, 99), "a cursor that nobody uses is not looked at");
}

/// What the AltGr key of a PC keyboard says to the window: Control and Alt held together, and the character that the key makes on the layout in `key_char`.
fn altgr(key: &str, typed: &str) -> gpui_kit::Keystroke {
    gpui_kit::Keystroke { modifiers: gpui_kit::Modifiers { control: true, alt: true, ..Default::default() }, key: key.into(), key_char: Some(typed.into()) }
}

#[test]
fn the_character_that_altgr_types_is_a_letter_of_a_search_and_of_a_find_on_a_pc() {
    // A German keyboard types `{` with AltGr and the 7, and a Polish one types `ł` with AltGr and the L.
    crate::keymap::windows::as_a_pc(|| {
        let (mut term, mut state) = begun(40, 5, "if (a) {\r\nk\u{142}os\r\n");
        press(&mut state, &mut term, "g g /");
        state.press(&mut term, &Press::of(&altgr("7", "{")));
        assert_eq!(state.status(&term).typing, Some((Way::Forward, "{".to_string())), "the line of the search has the character that AltGr typed");
        press(&mut state, &mut term, "enter");
        assert_eq!(cursor(&term), at(0, 7), "the search found the brace");

        press(&mut state, &mut term, "j 0 f");
        state.press(&mut term, &Press::of(&altgr("l", "\u{142}")));
        assert_eq!(cursor(&term), at(1, 1), "a find looks for the character that AltGr typed");
    });
}

#[test]
fn altgr_with_the_c_types_a_letter_in_the_line_of_a_search_and_does_not_give_it_up_on_a_pc() {
    // A Polish keyboard types `ć` with AltGr and the C; Control-C gives the line of a search up, and AltGr is not that Control.
    crate::keymap::windows::as_a_pc(|| {
        let (mut term, mut state) = begun(40, 5, "ma \u{107}a\r\n");
        press(&mut state, &mut term, "g g /");
        state.press(&mut term, &Press::of(&altgr("c", "\u{107}")));
        assert_eq!(state.status(&term).typing, Some((Way::Forward, "\u{107}".to_string())), "the line is still open, with the letter in it");
        press(&mut state, &mut term, "enter");
        assert_eq!(cursor(&term), at(0, 3), "the letter is found");
    });
}

#[test]
fn control_and_alt_that_type_nothing_and_a_macs_control_with_option_are_read_as_they_were() {
    crate::keymap::windows::as_a_pc(|| {
        let chord = gpui_kit::Keystroke { modifiers: gpui_kit::Modifiers { control: true, alt: true, ..Default::default() }, key: "7".into(), key_char: None };
        let press = Press::of(&chord);
        assert_eq!((press.ctrl, press.other), (true, true), "Control and Alt that type nothing are a chord");
        let control = Press::of(&gpui_kit::Keystroke::parse("ctrl-u").expect("a keystroke"));
        assert_eq!((control.ctrl, control.other), (true, false), "Control alone is Control");
    });
    // A Mac says Control with Option for a chord, whatever Option types.
    let press = Press::of(&altgr("7", "{"));
    assert_eq!((press.ctrl, press.other), (true, true));
}

// ---- the ten lines of the palette (b4267): each is done by the function of its key --------------------------------------------------------

/// A screen with the mode begun, a find made (so that `;` has one) and a selection started: the state in which each line is done, once as the line and once as its key.
fn prepared() -> (Term<Quiet>, State) {
    let (mut term, mut state) = begun(30, 5, "banana split\r\nmore banana");
    press(&mut state, &mut term, "g g f a v");
    (term, state)
}

/// What a press or a line came to: where the cursor is, what is selected as text, what the badge says, and what the pane does next.
fn outcome(term: &Term<Quiet>, state: &State, step: Step) -> (Point, Option<String>, Status, Step) {
    (cursor(term), selected(term), state.status(term), step)
}

#[test]
fn each_line_of_the_palette_does_what_its_key_does_by_the_same_function() {
    let pairs = [(PaletteLine::Exit, "q"), (PaletteLine::Search, "/"), (PaletteLine::Find, "f"), (PaletteLine::RepeatFind, ";"), (PaletteLine::Select, "v"), (PaletteLine::SwapEnds, "o"), (PaletteLine::Copy, "y")];
    for (line, key) in pairs {
        let action = line.action().expect("a line that a key does");
        assert!(TABLE.iter().any(|bind| !bind.ctrl && bind.key == key && bind.action == action), "{line:?} is not what {key} does");
        let (mut by_line, mut state) = prepared();
        let step = state.line(&mut by_line, line);
        let from_line = outcome(&by_line, &state, step);
        let (mut by_key, mut state) = prepared();
        let step = press(&mut state, &mut by_key, key);
        assert_eq!(from_line, outcome(&by_key, &state, step), "{line:?} and {key}");
    }
    // The state that they are tried in is one where they do something: a find that goes on moves the cursor, and a copy ends the mode.
    let (mut term, mut state) = prepared();
    assert_eq!(cursor(&term), at(0, 1));
    state.line(&mut term, PaletteLine::RepeatFind);
    assert_eq!(cursor(&term), at(0, 3), "the find that was made goes on to the next `a`");
    assert_eq!(state.line(&mut term, PaletteLine::Copy), Step::Leave { copy: true });
}

#[test]
fn the_line_that_moves_the_cursor_does_the_next_key_as_a_motion_and_gives_up_on_any_other() {
    for keys in ["w", "$", "k", "G", "g g", "ctrl-u"] {
        let (mut by_line, mut state) = prepared();
        state.line(&mut by_line, PaletteLine::Move);
        let step = press(&mut state, &mut by_line, keys);
        let from_line = outcome(&by_line, &state, step);
        let (mut by_key, mut state) = prepared();
        let step = press(&mut state, &mut by_key, keys);
        assert_eq!(from_line, outcome(&by_key, &state, step), "{keys}");
    }
    // Not a motion: nothing is done, and the line is spent, so the key after it is a key of the table as it is.
    let (mut term, mut state) = prepared();
    state.line(&mut term, PaletteLine::Move);
    assert_eq!(press(&mut state, &mut term, "y"), Step::Stay, "a key that is not a motion is not done after the line");
    assert!(selected(&term).is_some(), "and the selection is still there");
    assert_eq!(press(&mut state, &mut term, "y"), Step::Leave { copy: true }, "the line is spent: the next key is its own");
}

#[test]
fn the_line_that_types_a_count_takes_the_next_digits_as_one_and_the_first_other_key_as_its_own() {
    let rows = "abcdefgh\r\nabcdefgh\r\nabcdefgh\r\nabcdefgh\r\nabcdefgh\r\nabcdefgh";
    for keys in ["3 j", "1 2 k", "2 l"] {
        let (mut by_line, mut state) = begun(30, 20, rows);
        press(&mut state, &mut by_line, "g g j j");
        state.line(&mut by_line, PaletteLine::Count);
        let step = press(&mut state, &mut by_line, keys);
        let from_line = outcome(&by_line, &state, step);
        let (mut by_key, mut state) = begun(30, 20, rows);
        press(&mut state, &mut by_key, "g g j j");
        let step = press(&mut state, &mut by_key, keys);
        assert_eq!(from_line, outcome(&by_key, &state, step), "{keys}");
    }
    // The one difference: a `0` that comes first is a digit of the count after the line, and the key of the start of the line without it.
    let walk = |counting: bool| {
        let (mut term, mut state) = begun(30, 20, rows);
        press(&mut state, &mut term, "g g j l l l");
        if counting {
            state.line(&mut term, PaletteLine::Count);
        }
        press(&mut state, &mut term, "0 j");
        cursor(&term)
    };
    assert_eq!(walk(false), at(2, 0), "0 goes to the start of the line, then j goes down");
    assert_eq!(walk(true), at(2, 3), "after the line 0 is a digit, and j goes down once with the column where it was");
}

#[test]
fn the_line_that_enters_has_no_key_and_leaves_a_mode_that_is_on_as_it_is() {
    assert_eq!(PaletteLine::Enter.action(), None, "no key of the mode begins it: the pane's own key does");
    assert_eq!((PaletteLine::Move.action(), PaletteLine::Count.action()), (None, None), "the two that wait for a key have none to name");
    let (mut term, mut state) = prepared();
    let before = outcome(&term, &state, Step::Stay);
    let step = state.line(&mut term, PaletteLine::Enter);
    assert_eq!(outcome(&term, &state, step), before);
}
