//! The card of the settings as it is drawn in the windows of a person (his A1085j, picture 10: «окно настроек слишком мелкое»): as wide and as high as `card_shape` says, in the middle of
//! the window and inside it, and the column of the page of an agent given the room the card leaves it. (The numbers of the shape are the tests of `tests/sheet_room.rs`; this is the wiring.)

use super::agent_page::the_page;
use crate::settings_ui::catalogue_page::agent_page::{COLUMN_LEAST, COLUMN_MOST};
use super::welcome_settings::narrow;
use super::*;

#[gpui_kit::test]
fn the_card_is_drawn_as_big_as_the_shape_says_in_the_middle_of_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    for (width, height) in [(900.0, 640.0), (1180.0, 760.0), (1280.0, 800.0), (1600.0, 1000.0), (2560.0, 1440.0)] {
        let boxes = narrow(cx, handle, width, height);
        let (card, shape) = (boxes.at("settings-card"), card_shape(width, height));
        assert!(same(card.w, shape.across) && same(card.h, shape.card), "{width} x {height}: drawn {card:?}, the shape says {} x {}", shape.across, shape.card);
        assert!(same(card.x, (width - card.w) / 2.0), "{width} x {height}: the card is in the middle across: {card:?}");
        assert!(same(card.y, shape.top), "{width} x {height}: and {} from the top: {card:?}", shape.top);
        assert!(card.x >= -0.5 && card.right() <= width + 0.5 && card.bottom() <= height + 0.5, "{width} x {height}: inside the window: {card:?}");
    }
}

/// His fault: the column of the page of an agent was a fixed 360 and the card gave it no more. At the window a person starts with, it is as wide as the card leaves it, which is
/// the least that Rex Beta's page is given or more, and the frames of the page are as wide as its head.
#[gpui_kit::test]
fn the_column_of_the_page_of_an_agent_takes_what_the_card_leaves_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "sheet-room-column", &[]);
    let start = crate::config::WindowConfig::default();
    let boxes = narrow(cx, handle, start.width, start.height);
    let (column, has) = (boxes.at("agent-page-column"), boxes.at("agent-page-frame-has"));
    assert!(column.w >= COLUMN_LEAST - 0.5, "the column of the page is {} wide at {} x {}", column.w, start.width, start.height);
    assert!(column.w <= COLUMN_MOST + 0.5, "and not wider than the widest card leaves: {column:?}");
    assert!(same(has.w, column.w) && same(has.x, column.x), "the frames have the column of the head: {column:?} {has:?}");
    // A window that gives less gives the column less, never more than its card has: it stands inside the card.
    let small = narrow(cx, handle, 900.0, 640.0);
    let (card, column) = (small.at("settings-card"), small.at("agent-page-column"));
    assert!(column.right() <= card.right() + 0.5 && column.w <= COLUMN_MOST + 0.5, "{column:?} in {card:?}");
}
