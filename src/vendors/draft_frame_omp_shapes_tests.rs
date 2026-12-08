//! omp's eight composer shapes, each read on the screens that omp 19.4.9 really drew in it (`omp_shapes/`), and the default one, `band`, in omp 19.0.0 too.
//!
//! omp has a setting for the shape of the box where a person types (`composer.shape`, eight shapes) and has drawn `band` by default since 19.0.0, so a person who never chose one has a
//! box that the card's first reading (two rules and an angle, read on omp 18.16.0) does not find: the words half typed in omp's own box were not carried to the Thread, and `explain`
//! said there was no prompt. Each shape was started for real on 2026-12-08, in a scratch folder with a home of its own, and four states were kept as text, one file for a shape and
//! each state under `=== N. title ===`: the empty box, `draft check 4821` typed and not sent, forty words that are longer than a row, and `/mod`. The line that the capture tool
//! wrote under each state (what the diagnostics said that day) is cut out of these copies; the screens are as they were captured.
//!
//! The captures kept no cursor, and the card of omp is `ghost` (omp completes the word that is being typed in a dim colour that the text of a screen does not tell from the
//! person's), so a reading needs one. These tests put it where omp's own painter puts it (its `frame.ts`: the cursor is at the first cell of the words of an empty box and right
//! after the last typed word), and that is the one thing here that was not captured. The first cell of the words is the width of what a shape draws before them (`Shape::gutter`,
//! counted on the screens: `\u{2570}\u{2500} ` is three cells, the angle and its space two, the one space of `pi` one).

use super::draft_frame::{Cursor, Held, composer_readers, look_at, prompt_row};
use super::omp::DRAFT_FRAME;
use unicode_width::UnicodeWidthStr;

/// How wide the screens of the captures are.
pub(crate) const COLUMNS: usize = 110;

/// What omp draws at the right end of an empty box: the glyphs of the two keys, and what they do. It is not words.
pub(crate) const HINT: &str = "\u{21e7}\u{21e5} to change thinking effort";

/// One shape of omp's composer and its capture.
pub(crate) struct Shape {
    /// The name that omp gives the shape (`composer.shape`).
    pub name: &'static str,
    /// The four states, each under `=== N. title ===`.
    pub capture: &'static str,
    /// How many cells a row of the box has before its words begin: where the cursor stands in an empty box.
    pub gutter: usize,
}

/// The eight shapes, as omp 19.4.9 drew them.
pub(crate) const SHAPES: [Shape; 8] = [
    Shape { name: "band", capture: include_str!("omp_shapes/omp-19.4.9_shape-band_states.txt"), gutter: 3 },
    Shape { name: "box", capture: include_str!("omp_shapes/omp-19.4.9_shape-box_states.txt"), gutter: 3 },
    Shape { name: "claude", capture: include_str!("omp_shapes/omp-19.4.9_shape-claude_states.txt"), gutter: 2 },
    Shape { name: "borderless", capture: include_str!("omp_shapes/omp-19.4.9_shape-borderless_states.txt"), gutter: 2 },
    Shape { name: "rule", capture: include_str!("omp_shapes/omp-19.4.9_shape-rule_states.txt"), gutter: 2 },
    Shape { name: "pi", capture: include_str!("omp_shapes/omp-19.4.9_shape-pi_states.txt"), gutter: 1 },
    Shape { name: "field", capture: include_str!("omp_shapes/omp-19.4.9_shape-field_states.txt"), gutter: 2 },
    Shape { name: "rail", capture: include_str!("omp_shapes/omp-19.4.9_shape-rail_states.txt"), gutter: 2 },
];

/// omp 19.0.0 in its default shape: the same three states, and a fourth that has the list of commands open under the box.
const BAND_19_0_0: &str = include_str!("omp_shapes/omp-19.0.0_shape-band_states.txt");

/// The names of the four states, in the order a capture keeps them.
pub(crate) const STATES: [&str; 4] = ["empty", "short", "wrapped", "slash"];

/// What was typed in each state: nothing, short words, forty words, and a slash word.
pub(crate) fn typed_in(state: usize) -> String {
    match state {
        0 => String::new(),
        1 => "draft check 4821".to_string(),
        2 => (1..=40).map(|number| format!("word{number:02}")).collect::<Vec<_>>().join(" "),
        _ => "/mod".to_string(),
    }
}

/// What a reader must find in a state: an empty box, or the words as they were typed.
pub(crate) fn held_in(state: usize) -> Held {
    match typed_in(state) {
        typed if typed.is_empty() => Held::Nothing,
        typed => Held::Words(typed),
    }
}

/// The four screens of a capture, each as the rows of the screen joined by newlines.
pub(crate) fn screens(capture: &str) -> Vec<String> {
    let mut all: Vec<Vec<&str>> = Vec::new();
    for line in capture.lines() {
        if line.starts_with("=== ") {
            all.push(Vec::new());
        } else if let Some(rows) = all.last_mut() {
            rows.push(line);
        }
    }
    assert_eq!(all.len(), 4, "a capture has four states");
    all.into_iter()
        .map(|mut rows| {
            // The blank line under the title and the blank ones before the next title belong to the file, not to the screen.
            if rows.first().is_some_and(|row| row.is_empty()) {
                rows.remove(0);
            }
            while rows.last().is_some_and(|row| row.is_empty()) {
                rows.pop();
            }
            rows.join("\n")
        })
        .collect()
}

/// Where omp's cursor stands on `screen` when `typed` is in the box: right after its last word, on the row that has it; in an empty box at the first cell of the words, on the row that
/// has the hint.
pub(crate) fn caret(shape: &Shape, screen: &str, typed: &str) -> Cursor {
    let rows: Vec<&str> = screen.lines().collect();
    if typed.is_empty() {
        let row = rows.iter().rposition(|row| row.contains(HINT)).expect("an empty box shows its hint");
        return Cursor { column: shape.gutter, row };
    }
    let last = typed.rsplit(' ').next().expect("a word");
    let row = rows.iter().rposition(|row| row.contains(last)).expect("the typed words are on the screen");
    let end = rows[row].rfind(last).expect("found a line above") + last.len();
    Cursor { column: rows[row][..end].width(), row }
}

/// Every screen of the eight captures with its shape and its state.
fn every_screen() -> Vec<(&'static Shape, usize, String)> {
    let mut all = Vec::new();
    for shape in &SHAPES {
        for (state, screen) in screens(shape.capture).into_iter().enumerate() {
            all.push((shape, state, screen));
        }
    }
    all
}

#[test]
fn the_box_of_every_shape_is_read_in_each_of_its_four_states() {
    let mut wrong = Vec::new();
    for (shape, state, screen) in every_screen() {
        let got = look_at(&DRAFT_FRAME, &screen, COLUMNS, Some(caret(shape, &screen, &typed_in(state))));
        if got != held_in(state) {
            wrong.push(format!("{} {}: {got:?}, wanted {:?}", shape.name, STATES[state], held_in(state)));
        }
    }
    assert!(wrong.is_empty(), "{} of 32 screens read wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn forty_words_that_omp_wrapped_are_one_line_of_words_in_every_shape() {
    for (shape, state, screen) in every_screen().into_iter().filter(|(_, state, _)| *state == 2) {
        assert!(screen.contains("word16 word17") && !screen.contains("word15 word16"), "{}: the capture wraps after the fifteenth word", shape.name);
        let words = look_at(&DRAFT_FRAME, &screen, COLUMNS, Some(caret(shape, &screen, &typed_in(state))));
        assert_eq!(words, Held::Words(typed_in(2)), "{}", shape.name);
    }
}

#[test]
fn without_a_cursor_nothing_of_omp_is_read_because_the_text_cannot_say_which_words_are_the_persons() {
    for (shape, state, screen) in every_screen() {
        assert_eq!(look_at(&DRAFT_FRAME, &screen, COLUMNS, None), Held::Unknown, "{} {}", shape.name, STATES[state]);
    }
}

#[test]
fn a_cursor_that_is_not_in_the_words_of_the_box_is_not_believed_in_any_shape() {
    for (shape, state, screen) in every_screen().into_iter().filter(|(_, state, _)| *state == 1) {
        let at = caret(shape, &screen, &typed_in(state));
        // Over the box, under it, left of the words, and outside the screen.
        let places = [
            Cursor { row: at.row - 1, ..at },
            Cursor { row: at.row + 2, ..at },
            Cursor { column: 0, ..at },
            Cursor { column: 500, row: 500 },
        ];
        for place in places {
            assert_eq!(look_at(&DRAFT_FRAME, &screen, COLUMNS, Some(place)), Held::Unknown, "{} at {place:?}", shape.name);
        }
    }
}

#[test]
fn the_hint_of_an_empty_box_is_not_words_even_where_the_cursor_stands_beyond_it() {
    for (shape, state, screen) in every_screen().into_iter().filter(|(_, state, _)| *state == 0) {
        let at = caret(shape, &screen, "");
        assert_eq!(look_at(&DRAFT_FRAME, &screen, COLUMNS, Some(Cursor { column: COLUMNS, ..at })), Held::Nothing, "{} {}", shape.name, STATES[state]);
    }
}

#[test]
fn each_screen_is_read_by_the_finder_of_its_own_shape_and_by_no_other() {
    for (shape, state, screen) in every_screen() {
        let own = match shape.name {
            "band" => "band",
            "box" => "rounded_box",
            "claude" | "pi" => "between_rules",
            "borderless" => "angle_rows",
            "rule" => "under_a_rule",
            "field" => "field",
            _ => "rail",
        };
        assert_eq!(composer_readers(&DRAFT_FRAME, &screen, COLUMNS), [own], "{} {}", shape.name, STATES[state]);
    }
}

#[test]
fn every_shape_has_a_prompt_row_for_the_diagnostics_in_every_state() {
    for (shape, state, screen) in every_screen() {
        let row = prompt_row(&screen, COLUMNS).unwrap_or_else(|| panic!("{} {}: no prompt row", shape.name, STATES[state]));
        // The row of the box that holds the first words, or the hint of an empty one: never the status row that omp draws over or under it.
        let first = typed_in(state).split(' ').next().map(str::to_string).unwrap_or_default();
        let says = if state == 0 { HINT } else { first.as_str() };
        assert!(row.contains(says), "{} {}: {row:?}", shape.name, STATES[state]);
        assert!(!row.contains("glm-5.3-flash"), "{} {}: the status row is not the prompt: {row:?}", shape.name, STATES[state]);
    }
}

#[test]
fn the_default_shape_of_omp_19_0_0_is_read_as_it_is_in_19_4_9() {
    let band = &SHAPES[0];
    assert_eq!(band.name, "band");
    let all = screens(BAND_19_0_0);
    for (state, screen) in all.iter().enumerate().take(3) {
        let got = look_at(&DRAFT_FRAME, screen, COLUMNS, Some(caret(band, screen, &typed_in(state))));
        assert_eq!(got, held_in(state), "omp 19.0.0 {}", STATES[state]);
        assert_eq!(composer_readers(&DRAFT_FRAME, screen, COLUMNS), ["band"], "omp 19.0.0 {}", STATES[state]);
    }
}

#[test]
fn a_list_of_commands_that_omp_draws_under_the_box_is_not_the_foot_and_gives_nothing() {
    let menu = &screens(BAND_19_0_0)[3];
    assert!(menu.contains("Remove a workspace directory from this session"), "the capture has the list under the box");
    let at = caret(&SHAPES[0], menu, "/mod");
    assert!(menu.lines().nth(at.row).is_some_and(|row| row.starts_with("\u{2570}\u{2500} /mod")), "the cursor is on the row of the typed word");
    // With the cursor where the person's words end, and without it: the rows of the list are not rows of the box, so the screen is not read at all.
    assert_eq!(look_at(&DRAFT_FRAME, menu, COLUMNS, Some(at)), Held::Unknown);
    assert_eq!(look_at(&DRAFT_FRAME, menu, COLUMNS, None), Held::Unknown);
    assert_eq!(composer_readers(&DRAFT_FRAME, menu, COLUMNS), Vec::<&str>::new());
    assert_eq!(prompt_row(menu, COLUMNS), None);
}

#[test]
fn a_row_of_anything_else_under_the_box_is_not_the_foot_in_any_shape() {
    for (shape, state, screen) in every_screen().into_iter().filter(|(_, state, _)| *state == 1) {
        let at = caret(shape, &screen, &typed_in(state));
        let under = format!("{screen}\nnpm test passed in 2.1s");
        assert_eq!(look_at(&DRAFT_FRAME, &under, COLUMNS, Some(at)), Held::Unknown, "{}", shape.name);
        assert_eq!(composer_readers(&DRAFT_FRAME, &under, COLUMNS), Vec::<&str>::new(), "{}", shape.name);
    }
}

#[test]
fn a_screen_of_a_shell_or_of_a_log_is_not_the_box_of_any_shape() {
    // Rows that look like parts of the shapes and are not whole ones: the two-line prompt of a shell, which has a corner of its own, a quoted reply with a bar down its side and no
    // status under it, a line that begins with the angle and has no status under it, a side of a box with no bottom border, and two rules with nothing between them.
    let rule = "\u{2500}".repeat(COLUMNS);
    let screens = [
        "~/work/app on main\n\u{2570}\u{2500} cargo test".to_string(),
        "~/work/app on main\n\u{2570}\u{2500}\u{276f} cargo test".to_string(),
        "\u{258e} the quoted line of a reply\n\u{258e} and its second line".to_string(),
        "\u{276f} cargo test\n done in 2s".to_string(),
        "\u{2502}  words  \u{2502}\n\u{2570}\u{2500} words ".to_string(),
        format!("{rule}\n\n{rule}\n \u{3c0} \u{b7} some status"),
    ];
    for screen in &screens {
        for cursor in [None, Some(Cursor { column: 1, row: 1 })] {
            assert_eq!(look_at(&DRAFT_FRAME, screen, COLUMNS, cursor), Held::Unknown, "{screen:?}");
        }
        assert_eq!(composer_readers(&DRAFT_FRAME, screen, COLUMNS), Vec::<&str>::new(), "{screen:?}");
    }
}

#[test]
fn the_card_of_omp_names_every_shape_by_one_edge_and_keeps_the_marks_of_the_shape_it_was_first_read_on() {
    let frame = &DRAFT_FRAME;
    assert!(matches!(frame.edge, super::draft_frame::Edge::Composer));
    assert_eq!((frame.marks, frame.indent, frame.foot_rows, frame.ghost), (["\u{276f}"].as_slice(), 2, 1, true));
    assert!(frame.placeholders.iter().any(|placeholder| matches!(placeholder, super::draft_frame::Placeholder::Line(line) if *line == HINT)));
}
