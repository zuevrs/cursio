use super::*;
use crate::theme::{Appearance, Theme};

fn palette() -> TermPalette {
    Theme::new(Appearance::Dark).term
}

fn tape(reach_ms: u64, bursts: &[u64]) -> Told {
    Told { reach_ms: Some(reach_ms), bursts: bursts.to_vec(), ..Told::default() }
}

fn picture(ago_ms: u64, screen: &str) -> Told {
    Told { reach_ms: Some(600_000), moment: Some(Moment { ago_ms, cols: 20, rows: 3, screen: screen.into() }), ..Told::default() }
}

fn ask(pane: u32, ago_ms: Option<u64>) -> Option<Request> {
    Some(Request::TapeAt { pane, ago_ms })
}

/// A bar that has heard that the tape goes back ten minutes.
fn open(t0: Instant) -> Replay {
    let mut replay = Replay::new(7);
    assert_eq!(replay.ask_reach(t0), ask(7, None));
    assert_eq!(replay.told(tape(600_000, &[]), &palette(), t0), None);
    replay
}

#[test]
fn one_question_is_out_at_a_time_and_the_place_that_the_pointer_stands_at_when_the_answer_comes_is_the_one_asked() {
    let t0 = Instant::now();
    let mut replay = Replay::new(7);
    assert_eq!(replay.ask_reach(t0), ask(7, None));
    assert_eq!(replay.drag_to(0.5, t0), None, "the first question has no answer yet");
    assert_eq!(replay.drag_to(0.25, t0), None, "the places between are not asked");

    let next = replay.told(tape(600_000, &[]), &palette(), t0);
    assert_eq!(next, ask(7, Some(450_000)), "three quarters of ten minutes back, not the place before it");

    assert_eq!(replay.drag_to(0.9, t0), None);
    assert_eq!(replay.drag_to(0.6, t0), None);
    let next = replay.told(picture(450_000, ""), &palette(), t0);
    assert_eq!(next, ask(7, Some(240_000)));

    assert_eq!(replay.told(picture(240_000, ""), &palette(), t0), None, "the pointer has not moved since");
}

#[test]
fn a_second_ask_for_the_reach_while_a_question_is_out_is_asked_when_the_place_has_its_picture() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert_eq!(replay.drag_to(0.5, t0), ask(7, Some(300_000)));
    replay.refresh_reach();
    assert_eq!(replay.ask_reach(t0), None, "a question is out");
    assert_eq!(replay.told(picture(300_000, ""), &palette(), t0), ask(7, None), "how far the tape goes is asked once the place has its picture");
    assert_eq!(replay.told(tape(600_000, &[]), &palette(), t0), None);
}

#[test]
fn a_place_dragged_to_before_the_length_of_the_tape_is_known_waits_for_it() {
    let t0 = Instant::now();
    let mut replay = Replay::new(7);
    assert_eq!(replay.drag_to(0.5, t0), ask(7, None), "how far the tape goes is asked first");
    let next = replay.told(tape(600_000, &[]), &palette(), t0);
    assert_eq!(next, ask(7, Some(300_000)));
}

#[test]
fn the_tape_grows_while_the_bar_is_open_so_a_place_is_measured_against_its_length_now() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    let later = t0 + Duration::from_secs(60);
    assert_eq!(replay.drag_to(0.0, later), ask(7, Some(660_000)));
}

#[test]
fn the_oldest_the_tape_holds_is_never_asked_for_further_back_than_an_hour() {
    let t0 = Instant::now();
    let mut replay = Replay::new(7);
    replay.ask_reach(t0);
    replay.told(tape(crate::pane_tape::Limits::DEFAULT.keep_ms, &[]), &palette(), t0);
    let later = t0 + Duration::from_secs(300);
    assert_eq!(replay.drag_to(0.0, later), ask(7, Some(crate::pane_tape::Limits::DEFAULT.keep_ms)));
}

#[test]
fn the_right_end_is_now_and_asks_nothing() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert!(replay.drag_to(0.4, t0).is_some());
    assert!(replay.back());
    assert_eq!(replay.drag_to(1.0, t0), None);
    assert!(!replay.back());
    assert_eq!(replay.handle(), 1.0);

    assert_eq!(replay.drag_to(0.995, t0), None, "the last hundredth of the track is Now too");
    assert!(!replay.back());
    assert_eq!(replay.drag_to(f32::NAN, t0), None, "a place that is no number is Now");
    assert!(!replay.back());
}

#[test]
fn the_first_place_of_the_last_hundredth_is_now_and_the_place_just_before_it_is_not() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert_eq!(replay.drag_to(NOW_EDGE, t0), None, "the edge itself is Now");
    assert!(!replay.back());
    assert!(replay.drag_to(NOW_EDGE - 0.005, t0).is_some(), "a place before the edge is a place in the past");
    assert!(replay.back());
}

#[test]
fn a_picture_that_comes_after_the_return_to_now_is_not_kept() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert!(replay.drag_to(0.5, t0).is_some());
    replay.go_now();
    assert_eq!(replay.told(picture(300_000, "late"), &palette(), t0), None);
    assert!(!replay.back());
    assert!(replay.past().is_none());
    assert!(replay.head_words().is_none());
}

#[test]
fn the_picture_that_comes_stands_over_the_pane_and_one_that_says_why_it_has_none_is_the_word_that_nothing_was_kept() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert!(replay.drag_to(0.5, t0).is_some());
    assert!(replay.past().is_none(), "nothing stands over the pane until a picture is known");
    replay.told(picture(300_000, "hello"), &palette(), t0);
    assert!(matches!(replay.past(), Some(Past::Picture(screen, 300_000)) if screen.rows[0].text == "hello"), "the picture is of the time that was asked for: {:?}", replay.past());

    assert!(replay.drag_to(0.2, t0).is_some());
    let said = Told { reach_ms: Some(600_000), said: Some("nothing for that time".into()), ..Told::default() };
    replay.told(said, &palette(), t0);
    assert_eq!(replay.past(), Some(&Past::Nothing));
    assert!(replay.back(), "the handle stays where it was put");
}

#[test]
fn a_question_that_nothing_answered_is_asked_again_after_five_seconds() {
    let t0 = Instant::now();
    let mut replay = Replay::new(7);
    assert_eq!(replay.ask_reach(t0), ask(7, None));
    assert_eq!(replay.ask_reach(t0 + Duration::from_secs(4)), None);
    assert_eq!(replay.ask_reach(t0 + Duration::from_secs(5)), ask(7, None));
}

#[test]
fn a_pane_with_no_tape_has_nothing_to_go_back_over() {
    let t0 = Instant::now();
    let mut replay = Replay::new(7);
    assert_eq!(replay.has_no_tape(), None, "nothing is known before the server answers");
    replay.ask_reach(t0);
    let none = Told { said: Some("no tape for this pane".into()), ..Told::default() };
    assert_eq!(replay.told(none, &palette(), t0), None);
    assert_eq!(replay.has_no_tape(), Some(true));
    assert_eq!(replay.drag_to(0.5, t0), None);
    assert!(!replay.back());
}

#[test]
fn a_tape_that_is_gone_while_the_pane_stands_back_brings_it_to_now() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert!(replay.drag_to(0.5, t0).is_some());
    assert!(replay.back());
    replay.told(Told { said: Some("gone".into()), ..Told::default() }, &palette(), t0);
    assert!(!replay.back());
}

#[test]
fn the_starts_of_output_stand_on_the_track_as_far_from_its_right_end_as_they_were_from_now_and_none_is_drawn_past_the_tape() {
    let t0 = Instant::now();
    let mut replay = Replay::new(7);
    replay.ask_reach(t0);
    replay.told(tape(600_000, &[0, 60_000, 300_000, 700_000]), &palette(), t0);
    let ticks = replay.ticks();
    assert_eq!(ticks.len(), 3);
    for (got, want) in ticks.iter().zip([1.0_f32, 0.9, 0.5]) {
        assert!((got - want).abs() < 1e-4, "{got} is not {want}");
    }
}

#[test]
fn the_clock_counts_minutes_and_seconds_and_hours_from_the_hour() {
    assert_eq!(clock(0), "0:00");
    assert_eq!(clock(65_000), "1:05");
    assert_eq!(clock(59_600), "1:00");
    assert_eq!(clock(3_725_000), "1:02:05");
}

#[test]
fn the_head_has_words_only_while_the_pane_stands_back_and_the_label_follows_the_handle() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    assert!(replay.head_words().is_none());
    assert_eq!(replay.label(), tr!("Now"));
    assert!(replay.drag_to(0.5, t0).is_some());
    let words = replay.head_words().expect("it stands back");
    assert!(words.contains('5'), "{words}");
    assert!(replay.label().contains("5:00"), "{}", replay.label());
    replay.go_now();
    assert!(replay.head_words().is_none());
    assert_eq!(replay.label(), tr!("Now"));
}

#[test]
fn the_bar_says_the_time_of_the_picture_that_stands_over_the_pane_and_not_the_place_the_handle_has_gone_on_to() {
    let t0 = Instant::now();
    let mut replay = open(t0);
    // The pane goes back five minutes, and the picture of that time is asked for.
    assert_eq!(replay.drag_to(0.5, t0), ask(7, Some(300_000)));
    // The pointer goes on before it comes: the handle is at seven and a half minutes, and nothing is asked until the answer is heard.
    assert_eq!(replay.drag_to(0.25, t0), None);
    assert!(replay.label().contains("7:30"), "no picture stands there yet, so the time is the handle's: {}", replay.label());
    // The answer is of five minutes back, and it is shown (a late picture is still a picture, and scrubbing goes on): the bar says the time that it shows.
    assert_eq!(replay.told(picture(300_000, "five"), &palette(), t0), ask(7, Some(450_000)));
    assert!(matches!(replay.past(), Some(Past::Picture(screen, ..)) if screen.rows[0].text == "five"), "the late picture is kept: {:?}", replay.past());
    assert!(replay.label().contains("5:00"), "the picture is of five minutes back: {}", replay.label());
    let words = replay.head_words().expect("it stands back");
    assert!(words.contains('5') && !words.contains('7'), "{words}");
    assert!(replay.handle() < 0.3, "the handle is where the pointer is, whatever the picture is: {}", replay.handle());
    // The picture of the place that was asked for next comes, and the handle and the picture are one place again.
    assert_eq!(replay.told(picture(450_000, "seven"), &palette(), t0), None);
    assert!(replay.label().contains("7:30"), "{}", replay.label());
    let words = replay.head_words().expect("it stands back");
    assert!(words.contains('8'), "seven and a half minutes is said as eight: {words}");
}

fn screen(text: &str, cols: u16, rows: u16) -> Screen {
    Screen::of(&Moment { ago_ms: 0, cols, rows, screen: text.into() }, &palette())
}

#[test]
fn a_picture_is_a_row_of_letters_one_for_each_cell_with_the_colours_and_styles_of_its_stretches() {
    let p = palette();
    let s = screen("\x1b[31mred\x1b[0m plain \x1b[1;4mbold\x1b[0m", 30, 2);
    let row = &s.rows[0];
    assert_eq!(row.text, "red plain bold");
    assert_eq!(row.runs.iter().map(|(len, _)| *len).collect::<Vec<_>>(), [3, 7, 4]);
    assert_eq!(row.runs[0].1.ink, p.ansi[1]);
    assert_eq!(row.runs[1].1.ink, p.fg);
    assert!(row.runs[2].1.bold && row.runs[2].1.underline && !row.runs[0].1.bold);
    assert!(row.fills.is_empty());
    assert_eq!(s.rows.len(), 2);
    assert_eq!(s.rows[1].text, "", "a row with nothing in it has no letters");
}

#[test]
fn a_stretch_of_cells_of_one_colour_behind_is_one_fill_and_an_inverse_stretch_swaps_ink_and_ground() {
    let p = palette();
    let s = screen("\x1b[44mblue\x1b[0m \x1b[7mrev\x1b[0m", 20, 1);
    let row = &s.rows[0];
    assert_eq!(row.fills, [Fill { col: 0, cells: 4, colour: p.ansi[4] }, Fill { col: 5, cells: 3, colour: p.fg }]);
    assert_eq!(row.runs.last().expect("a run").1.ink, p.bg);
}

#[test]
fn a_wide_letter_takes_two_cells_so_the_letters_after_it_stand_on_the_grid() {
    let s = screen("\u{65e5}\u{672c}x", 10, 1);
    let row = &s.rows[0];
    assert_eq!(row.text.chars().count(), 5);
    assert_eq!(row.text.chars().last(), Some('x'));
    assert_eq!(row.text.chars().nth(1), Some(' '));
}

#[test]
fn a_box_letter_is_a_shape_on_its_cell_and_a_blank_in_the_text() {
    let s = screen("a\u{2502}b", 10, 1);
    let row = &s.rows[0];
    assert_eq!(row.text, "a b");
    assert_eq!(row.shapes, [Shape { col: 1, letter: '\u{2502}', ink: palette().fg }]);
}

#[test]
fn a_screen_is_never_larger_than_the_most_a_pane_can_be_whatever_the_server_says() {
    assert_eq!(screen("x", u16::MAX, 2).cols, usize::from(MOST_COLS));
    assert_eq!(screen("x", 2, u16::MAX).rows.len(), usize::from(MOST_ROWS));
}

#[test]
fn a_screen_is_never_smaller_than_two_cells_by_one_row_whatever_the_server_says() {
    // A letter of two cells needs two to stand in: a moment that says fewer is drawn on the least a grid can be.
    for (cols, rows) in [(0, 0), (1, 1), (0, 4), (6, 0)] {
        let drawn = screen("\u{65e5}x", cols, rows);
        assert_eq!((drawn.cols, drawn.rows.len()), (usize::from(cols).max(2), usize::from(rows).max(1)), "{cols} by {rows}");
    }
}

#[test]
fn the_command_that_opens_the_bar_is_one_row_that_closes_it_in_other_words_and_takes_no_key() {
    use crate::palette::Command;
    let command = Command::ToggleReplayBar;
    assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "one row, listed once");
    assert!(command.title_while_on().is_some_and(|open| open != command.title()), "an open bar is put away by the same row, which says so");
    assert_eq!(command.key_id(), None, "no chord is taken for it");
}
