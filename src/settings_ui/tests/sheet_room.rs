//! The room of the sheet without a window: the card of the settings for a window of a given size (`card_shape`). The card follows the window (his A1085j, «у нас окно настроек
//! слишком мелкое для такого количества настроек. все сжато»): it takes its share of the window up to a limit, stays inside the window, stands in the middle of it where the limit holds
//! it, and the pages still fold into a strip where the window is narrow. What the pages draw in that room is the window test `window_tests/sheet_room_drawn.rs`.

use super::*;
use crate::settings_ui::catalogue_page::agent_page::{COLUMN_LEAST, COLUMN_MOST, LIST_WIDTH};

/// The windows that people have: the smallest the app allows, the ones under and over the fold of the pages (759 and 760), a laptop's, the one a new window opens in, a monitor's
/// and a very big one.
const WIDTHS: [f32; 11] = [560.0, 700.0, 759.0, 760.0, 900.0, 1000.0, 1180.0, 1280.0, 1600.0, 2560.0, 5120.0];
const HEIGHTS: [f32; 10] = [360.0, 499.0, 500.0, 640.0, 760.0, 800.0, 1000.0, 1440.0, 2160.0, 4000.0];

#[test]
fn the_card_is_inside_the_window_at_every_size() {
    for width in WIDTHS {
        for height in HEIGHTS {
            let shape = card_shape(width, height);
            assert!(shape.across <= width * SHARE_ACROSS + 0.5, "{width} x {height}: the card is {} wide", shape.across);
            assert!(shape.across.fract() == 0.0 && shape.card.fract() == 0.0 && shape.top.fract() == 0.0, "{width} x {height}: the card stands on whole points: {} x {} at {}", shape.across, shape.card, shape.top);
            assert!(shape.card + shape.top <= height + 0.01, "{width} x {height}: the card ends at {} of {height}", shape.card + shape.top);
            assert!(shape.top >= 12.0, "{width} x {height}: the card is {} from the top edge", shape.top);
        }
    }
}

#[test]
fn a_bigger_window_never_gives_a_smaller_card_and_the_card_stops_at_its_limit() {
    // Among the windows that are not narrow: under 760 the pages are a strip over the page, and the card has its own shapes.
    let wide: Vec<f32> = WIDTHS.into_iter().filter(|width| *width >= NARROW).collect();
    for pair in wide.windows(2) {
        assert!(card_shape(pair[1], 900.0).across >= card_shape(pair[0], 900.0).across, "{} to {} wide", pair[0], pair[1]);
    }
    for pair in HEIGHTS.windows(2) {
        assert!(card_shape(1180.0, pair[1]).card >= card_shape(1180.0, pair[0]).card, "{} to {} high", pair[0], pair[1]);
    }
    let biggest = card_shape(10_000.0, 10_000.0);
    assert_eq!((biggest.across, biggest.card), (MOST_ACROSS, MOST_DOWN), "a window that has all the room gives the card its limit and no more");
    // The limit is reached at the window whose share it is, and not before.
    assert!(card_shape(MOST_ACROSS / SHARE_ACROSS - 1.0, 900.0).across < MOST_ACROSS);
    assert_eq!(card_shape(MOST_ACROSS / SHARE_ACROSS + 1.0, 900.0).across, MOST_ACROSS);
}

#[test]
fn a_card_that_the_limit_holds_stands_in_the_middle_of_the_window() {
    for (width, height) in [(1600.0, 1000.0), (1280.0, 1000.0), (2560.0, 1440.0), (1180.0, 1100.0)] {
        assert!(height * SHARE_DOWN > MOST_DOWN, "{width} x {height} is a window that the limit holds");
        let shape = card_shape(width, height);
        // To a whole point: where the room is odd, the point that is left over is under the card.
        let under = height - shape.card - shape.top;
        assert!((under - shape.top).abs() <= 1.0, "{width} x {height}: {} over the card and {under} under it", shape.top);
    }
}

#[test]
fn the_pages_fold_into_a_strip_where_the_window_is_narrow_as_they_did() {
    for height in HEIGHTS {
        assert!(card_shape(NARROW - 1.0, height).narrow, "under {NARROW} the pages are a strip, at {height} high");
        assert!(!card_shape(NARROW, height).narrow, "from {NARROW} they are a list, at {height} high");
    }
    assert!(card_shape(NARROW - 1.0, COMPACT - 1.0).compact && !card_shape(NARROW - 1.0, COMPACT).compact);
    assert!(!card_shape(1600.0, 360.0).compact, "a low window that is wide keeps the list of pages");
}

/// His fault (picture 10 of 2026-11-24): the page of an agent was a column of 360 beside a list of pages and a list of agents in a card of 820, and its words broke into three lines
/// beside one button. At the window a person starts with, the card now leaves that page the least that Rex Beta's settings window gives the page beside its list.
#[test]
fn at_the_window_a_person_starts_with_the_page_of_an_agent_has_the_room_that_rex_gives_its_page() {
    let start = crate::config::WindowConfig::default();
    let shape = card_shape(start.width, start.height);
    let room = shape.across - SIDEBAR - LIST_WIDTH - 1.0 - 2.0 * controls::XL;
    assert!(room >= COLUMN_LEAST, "the column has {room} of the {} that Rex Beta's page is never given less than", COLUMN_LEAST);
    assert!(room <= COLUMN_MOST + 0.01, "and the column does not run past what the widest card leaves ({room} against {})", COLUMN_MOST);
}

#[test]
fn the_column_of_an_agent_is_all_that_the_widest_card_leaves_beside_the_lists() {
    let widest = card_shape(10_000.0, 10_000.0);
    let room = widest.across - SIDEBAR - LIST_WIDTH - 1.0 - 2.0 * controls::XL;
    assert!((room - COLUMN_MOST).abs() < 0.01, "the widest card leaves {room}, and the column is made for {}", COLUMN_MOST);
}
