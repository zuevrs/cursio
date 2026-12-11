//! The room that the window of the settings gives its page, as it is drawn (his A1085j, picture 10: «окно настроек слишком мелкое»): the column of the page of an agent is given the room the window
//! leaves it. DELETED (his A1148c, the settings are a window of their own): `the_card_is_drawn_as_big_as_the_shape_says_in_the_middle_of_the_window`, a pin of the LOOK of the old card (its size by
//! `card_shape`, its place in the middle of the window and its distance from the top); the settings are the window now and have no card to stand in the middle of one, and the sheet of Customize,
//! which keeps `card_shape`, has its numbers in the tests of `tests/sheet_room.rs`.

use super::agent_page::the_page;
use crate::settings_ui::catalogue_page::agent_page::{COLUMN_LEAST, COLUMN_MOST};
use super::welcome_settings::narrow;
use super::*;

/// His fault: the column of the page of an agent was a fixed 360 and the card gave it no more. At the window a person starts with, it is as wide as the card leaves it, which is
/// the least that Rex Beta's page is given or more, and the frames of the page are as wide as its head.
#[gpui_kit::test]
fn the_column_of_the_page_of_an_agent_takes_what_the_card_leaves_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "sheet-room-column", &[]);
    let start = crate::config::WindowConfig::default();
    let boxes = narrow(cx, handle, start.width, start.height);
    // Mended to the new fact: the frame of what the agent has is behind the fold of the page (More), so the frame of how it starts, which is always drawn, stands for the frames.
    let (column, has) = (boxes.at("agent-page-column"), boxes.at("agent-page-frame-starts"));
    assert!(column.w >= COLUMN_LEAST - 0.5, "the column of the page is {} wide at {} x {}", column.w, start.width, start.height);
    assert!(column.w <= COLUMN_MOST + 0.5, "and not wider than the widest card leaves: {column:?}");
    // Mended to the new fact: the words of the head stand where the words of a row do, one step in from the edge of the frames, so the head's column is inside the frames' and no wider than they are.
    assert!(column.x >= has.x - 0.5 && column.right() <= has.right() + 0.5, "the head's column is inside the column of the frames: {column:?} {has:?}");
    // A window that gives less gives the column less, never more than its card has: it stands inside the card.
    let small = narrow(cx, handle, 900.0, 640.0);
    let (card, column) = (small.at("settings-card"), small.at("agent-page-column"));
    assert!(column.right() <= card.right() + 0.5 && column.w <= COLUMN_MOST + 0.5, "{column:?} in {card:?}");
}
