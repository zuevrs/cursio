//! The keys of the cursor's rows, without a window: what each choice writes into the file, read back, with what a person wrote of their own
//! left as it was. (The rows as they are drawn are the window tests of `window_tests/cursor_rows.rs`; the fade's switch is also in the table of
//! `one_place.rs`.)

use super::*;
use crate::config::{CursorBlink, CursorShapeSetting};
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\n";

const SHAPES: [CursorShapeSetting; 5] = [
    CursorShapeSetting::Auto,
    CursorShapeSetting::Block,
    CursorShapeSetting::Rounded,
    CursorShapeSetting::Bar,
    CursorShapeSetting::Underline,
];

const BLINKS: [CursorBlink; 3] = [CursorBlink::Off, CursorBlink::On, CursorBlink::Auto];

#[test]
fn each_choice_of_a_shape_and_a_blink_writes_its_word_into_the_terminal_table() {
    for shape in SHAPES {
        assert_eq!(
            Pick::CursorShape(shape).changes(),
            [Change::Set { table: "terminal", key: "cursor_shape", value: Setting::Text(shape.word().to_string()) }],
            "{shape:?}"
        );
    }
    for blink in BLINKS {
        assert_eq!(
            Pick::CursorBlink(blink).changes(),
            [Change::Set { table: "terminal", key: "cursor_blink", value: Setting::Text(blink.word().to_string()) }],
            "{blink:?}"
        );
    }
    assert_eq!(Pick::CursorFade(false).changes(), [Change::Set { table: "terminal", key: "cursor_fade", value: Setting::Bool(false) }]);
}

#[test]
fn a_shape_and_a_blink_that_were_chosen_are_read_back_from_the_file_whatever_the_file_began_as_and_what_was_written_by_hand_stays() {
    for start in [OWN, config::TEMPLATE] {
        for shape in SHAPES {
            for blink in BLINKS {
                let changes: Vec<Change> = [Pick::CursorShape(shape), Pick::CursorBlink(blink), Pick::CursorFade(false)].iter().flat_map(Pick::changes).collect();
                let text = crate::config_edit::apply(start, &changes).unwrap();
                let config = Config::parse(&text).unwrap();
                assert_eq!(config.terminal.cursor_shape, shape, "{shape:?} {blink:?}: {text}");
                assert_eq!(config.terminal.cursor_blink, blink, "{shape:?} {blink:?}: {text}");
                assert!(!config.terminal.cursor_fade, "{text}");
                for key in ["cursor_shape", "cursor_blink", "cursor_fade"] {
                    let lines = text.lines().filter(|line| line.trim_start().starts_with(&format!("{key} = "))).count();
                    assert_eq!(lines, 1, "{key} is in the file once: {text}");
                }
            }
        }
    }
    let text = crate::config_edit::apply(OWN, &Pick::CursorShape(CursorShapeSetting::Bar).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("scrollback = 5000"), "{text}");
}

#[test]
fn the_words_the_rows_write_are_the_words_the_file_is_read_by() {
    for shape in SHAPES {
        assert_eq!(CursorShapeSetting::from_word(shape.word()), Some(shape));
    }
    for blink in BLINKS {
        assert_eq!(CursorBlink::from_word(blink.word()), Some(blink));
    }
}
