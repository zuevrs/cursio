//! How tall OpenCode's box grows before it scrolls inside itself (b4828, measured on OpenCode 1.19.6 at 110 columns in windows of 24, 34 and 50 rows, with the words typed and Ctrl+J between the rows):
//! the field shows at most a third of the window's rows, rounded down (8, 11 and 16). Below that the words are whole, so the reader (`draft_frame::Edge::Bar`) takes them. AT it the first rows may be
//! gone (12 typed at 34 rows show 11 and the first row is scrolled away, and 16 typed at 50 rows show 16 and are whole, and the screen says nothing that tells them apart), so the reader gives
//! nothing. It refused every box of six rows and more at a window of any height, and a text of seven rows at 34 is whole.

use super::draft_frame::{Held, look};
use super::opencode::DRAFT_FRAME as FRAME;

/// What OpenCode 1.19.6 drew in a window of 34 rows and 110 columns with seven rows typed (`row 1 of 7` to `row 7 of 7`), as the capture has it (the row at the foot, which is blank, is cut off).
const REAL_34_SEVEN: &str = r#"
  ┃
  ┃  Reply with the single word PONG and nothing else.
  ┃

     + Thought: 7ms

     PONG

     ▣  Build · glm-5.3-flash · 5.3s











  ┃
  ┃  row 1 of 7
  ┃  row 2 of 7
  ┃  row 3 of 7
  ┃  row 4 of 7
  ┃  row 5 of 7
  ┃  row 6 of 7
  ┃  row 7 of 7
  ┃
  ┃  Build · glm-5.3-flash router
  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀
   /private/tmp/live/work-six-screen-opencode-97902                                    7.8K  ctrl+p commands"#;

/// The same window with twelve rows typed: the box shows eleven, and `row 1 of 12` is gone.
const REAL_34_TWELVE: &str = r#"
  ┃
  ┃  Reply with the single word PONG and nothing else.
  ┃

     + Thought: 7ms

     PONG

     ▣  Build · glm-5.3-flash · 5.3s







  ┃
  ┃  row 2 of 12
  ┃  row 3 of 12
  ┃  row 4 of 12
  ┃  row 5 of 12
  ┃  row 6 of 12
  ┃  row 7 of 12
  ┃  row 8 of 12
  ┃  row 9 of 12
  ┃  row 10 of 12
  ┃  row 11 of 12
  ┃  row 12 of 12
  ┃
  ┃  Build · glm-5.3-flash router
  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀
   /private/tmp/live/work-six-screen-opencode-97902                                    7.8K  ctrl+p commands"#;

/// The text of a screen as the window gives it: a line for each row of the pane, the blank rows at the foot too (the captures have the last one cut off).
fn at_height(capture: &str, rows: usize) -> String {
    let mut lines: Vec<&str> = capture.lines().collect();
    assert!(lines.len() <= rows, "the capture has {} rows and the window {rows}", lines.len());
    lines.resize(rows, "");
    lines.join("\n") + "\n"
}

/// A screen of a session of OpenCode in a window of `height` rows, laid out as the 1.19.6 captures are: an answer above, blank rows, the box on its bars two columns in with `shown` rows of words (`row 1`, `row 2` ...),
/// its edge, the foot row, and a blank row under it.
fn session_screen(height: usize, shown: usize) -> String {
    let mut rows: Vec<String> = vec![String::new(), "     PONG".to_string()];
    let mut the_box = vec!["  \u{2503}".to_string()];
    the_box.extend((1..=shown).map(|n| format!("  \u{2503}  row {n}")));
    the_box.extend(["  \u{2503}".to_string(), "  \u{2503}  Build \u{b7} glm-5.3-flash router".to_string(), format!("  \u{2579}{}", "\u{2580}".repeat(105))]);
    let gap = height.checked_sub(rows.len() + the_box.len() + 2).expect("the box fits in the window");
    rows.extend(std::iter::repeat_n(String::new(), gap));
    rows.extend(the_box);
    rows.push("   /work/app                                                                                7.8K  ctrl+p commands".to_string());
    rows.push(String::new());
    assert_eq!(rows.len(), height);
    rows.join("\n") + "\n"
}

fn words_of(shown: usize) -> String {
    (1..=shown).map(|n| format!("row {n}")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_real_box_of_seven_rows_at_34_rows_is_read_whole_and_the_one_of_twelve_that_scrolled_is_not() {
    let seven = at_height(REAL_34_SEVEN, 34);
    let words: Vec<String> = (1..=7).map(|n| format!("row {n} of 7")).collect();
    assert_eq!(look(&FRAME, &seven, 110), Held::Words(words.join("\n")), "seven rows are below the eleven that the field holds at 34 rows");
    let twelve = at_height(REAL_34_TWELVE, 34);
    assert!(twelve.contains("row 2 of 12") && !twelve.contains("row 1 of 12"), "the capture is of the box that scrolled");
    assert_eq!(look(&FRAME, &twelve, 110), Held::Unknown, "eleven rows are what the field holds at 34 rows: the first of twelve is gone, and the screen does not say so");
}

#[test]
fn the_measured_cells_of_the_three_windows_are_read_as_whole_below_the_cap_and_as_maybe_scrolled_at_it() {
    // (rows of the window, rows of words that the box showed, whether they are read): the table of OpenCode 1.19.6 as it was measured.
    for (height, shown, read) in [(24, 6, true), (24, 7, true), (24, 8, false), (34, 6, true), (34, 7, true), (34, 10, true), (34, 11, false), (50, 12, true), (50, 15, true), (50, 16, false)] {
        let held = look(&FRAME, &session_screen(height, shown), 110);
        let want = if read { Held::Words(words_of(shown)) } else { Held::Unknown };
        assert_eq!(held, want, "{shown} rows of words in a window of {height} rows");
    }
}

#[test]
fn a_box_is_read_exactly_when_it_has_fewer_rows_than_a_third_of_the_window_for_every_height() {
    for height in 18..=90 {
        let cap = height / 3;
        for shown in 1..=cap + 2 {
            let held = look(&FRAME, &session_screen(height, shown), 110);
            if shown < cap {
                assert_eq!(held, Held::Words(words_of(shown)), "{shown} of {cap} rows at {height}");
            } else {
                assert_eq!(held, Held::Unknown, "{shown} of {cap} rows at {height}");
            }
        }
    }
}

#[test]
fn a_window_too_short_for_the_field_to_grow_reads_only_what_fits_below_its_third() {
    // 12 rows give a cap of 4: a box of three rows of words is whole and one of four may have scrolled.
    assert_eq!(look(&FRAME, &session_screen(12, 3), 110), Held::Words(words_of(3)));
    assert_eq!(look(&FRAME, &session_screen(12, 4), 110), Held::Unknown);
}
