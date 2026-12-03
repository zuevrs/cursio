//! When the strip of the history is drawn, with no window (his direction of 2026-12-02, b4725, on Cursor's rail: it stands in the margin beside the column, as an absolute
//! child, and is hidden where the margin is under 52 points). The strip takes no room from the words, so the column has the same two edges before the first message, after it
//! and with the strip gone: what is asked here is only WHERE the strip is drawn, from the room that the column leaves, and that it never stands over the words.
//! The strip drawn is `window_tests/strip_narrow.rs`.

use super::*;
use crate::chat_ui::history_rail::*;

#[test]
fn the_strip_is_drawn_exactly_where_the_margin_beside_the_column_holds_its_room() {
    for width in 300..1900 {
        let width = width as f32;
        let drawn = hidden_for(12, Some(width), false).is_none();
        assert_eq!(drawn, room_beside(width) >= MARGIN_LEAST, "at {width}: the room is {}", room_beside(width));
    }
}

#[test]
fn the_room_beside_the_column_never_shrinks_as_the_pane_gets_wider() {
    let mut last = 0.0;
    for width in 200..2400 {
        let now = room_beside(width as f32);
        assert!(now >= last, "at {width}: {now} after {last}");
        last = now;
    }
}

#[test]
fn where_the_column_is_the_whole_row_the_room_is_its_margin_and_where_it_is_capped_the_room_is_half_of_what_the_cap_leaves() {
    use crate::chat_ui::narrow::{class_of_thread, margin};
    // A pane whose row is no wider than the cap: the column is the row, and the room is the margin of the class, which is under what the strip asks for.
    for width in [320.0_f32, 400.0, 678.0, 800.0] {
        assert_eq!(room_beside(width), margin(class_of_thread(width)), "at {width}");
        assert!(room_beside(width) < MARGIN_LEAST, "at {width} the strip has no room");
    }
    // A pane wider than the cap leaves half of the rest at each side, the margin of the class included; where that is under what the strip asks for it has none.
    for width in [850.0_f32, 883.0] {
        assert_eq!(room_beside(width), (width - COLUMN) / 2.0, "at {width}");
        assert!(room_beside(width) < MARGIN_LEAST, "at {width} the strip has no room yet");
    }
    for width in [884.0_f32, 900.0, 1280.0, 1800.0] {
        assert_eq!(room_beside(width), (width - COLUMN) / 2.0, "at {width}");
        assert!(room_beside(width) >= MARGIN_LEAST, "at {width} the strip has its room");
    }
}

#[test]
fn a_thread_with_fewer_than_two_messages_or_not_measured_has_no_strip_and_a_thread_that_fits_has_none_either() {
    assert_eq!(hidden_for(0, Some(1280.0), false), Some(Hidden::Few));
    assert_eq!(hidden_for(1, Some(1280.0), false), Some(Hidden::Few));
    assert_eq!(hidden_for(12, None, false), Some(Hidden::Unmeasured), "a pane that is not measured yet is drawn without the strip for one frame");
    assert_eq!(hidden_for(12, Some(1280.0), true), Some(Hidden::Fits));
    assert_eq!(hidden_for(12, Some(678.0), false), Some(Hidden::Narrow), "no room beside the column");
    assert_eq!(hidden_for(2, Some(1280.0), false), None);
}
