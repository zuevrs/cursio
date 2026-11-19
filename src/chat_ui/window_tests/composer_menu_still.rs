//! The model's menu opens over its chip and the field does not move (build305; the owner's A910, way C, item 3: "the model menu opens over its chip and the field does not move";
//! design57's menu of the model still glided the field for a `Mode` row). The chip is IN the card's row now, so the room over it is the room over the card, 76 points less than it was
//! over a chip of the foot row: a menu that is a little taller than that room is cut to it and scrolls (`newroom::menu_clamp`), and only a pane too low to show four rows of it
//! brings the field down, as it did.
//!
//! Read by the boxes of the window, at the widths of the task (900 and 420 points), in the empty Thread, where the field stands in the middle of the pane and a menu that has no
//! room moves it, and in a Thread with messages, where the field is at the foot. The numbers go to stderr for the report (`cargo test ... -- --nocapture`).

use super::edit_and_revert::click_named;
use super::menus_and_slash::slash_window;
use super::new_room_menu::{at, footer, room_of, settled};
use super::*;
use crate::chat_ui::newroom::MenuPlace;

/// The model's menu of `handle` opened at `width` by `height`: the field's top edge before it, while it is open and after it is shut, and the place the rule gave it.
fn round_of_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, what: &str, width: f32, height: f32) {
    let before = cx.update_window(handle, |_, window, cx| settled(window, cx, width, height)).unwrap();
    let (field, chip) = (at(&before, "chat-field"), at(&before, "chat-setting-model"));
    assert!(chip.1 >= field.1 && chip.1 + chip.3 <= field.1 + field.3 + 0.5, "{what} {width}x{height}: the model's chip is in the card, not under it: {chip:?} {field:?}");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-setting-model")).unwrap();
    cx.run_until_parked();
    let (open, way) = cx
        .update_window(handle, |_, window, cx| {
            let (way, _) = view.read(cx).open_menu().unwrap_or_else(|| panic!("{what} {width}x{height}: the menu is open and the Thread knows it"));
            (settled(window, cx, width, height), way)
        })
        .unwrap();
    let (during, menu) = (at(&open, "chat-field"), at(&open, "chat-model-menu"));
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
    let after = cx.update_window(handle, |_, window, cx| settled(window, cx, width, height)).unwrap();
    let again = at(&after, "chat-field");
    eprintln!(
        "build305 field top, {what} {width}x{height}: before {:.2}, menu open {:.2}, after {:.2} ({way:?}; the menu from {:.1} to {:.1}, the chip's top at {:.1})",
        field.1, during.1, again.1, menu.1, menu.1 + menu.3, chip.1
    );
    assert_ne!(way, MenuPlace::Glide, "{what} {width}x{height}: the menu has its place over its chip, the field is not brought down for it");
    assert!((during.1 - field.1).abs() <= 0.5, "{what} {width}x{height}: the field's top edge is where it was while the menu is open: {field:?} {during:?}");
    assert!(menu.1 >= -0.5, "{what} {width}x{height}: the menu does not reach over the head of the pane: {menu:?}");
    assert!(menu.1 + menu.3 <= chip.1 + 0.5, "{what} {width}x{height}: it ends over its chip: {menu:?} {chip:?}");
    assert!((again.1 - field.1).abs() <= 0.5, "{what} {width}x{height}: and the field is where it was after the menu is shut: {field:?} {again:?}");
}

#[gpui_kit::test]
fn the_model_menu_opens_over_its_chip_and_the_field_of_the_empty_thread_does_not_move_at_900_and_at_420(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_of(cx, "Claude Code", footer(3));
    for (width, height) in [(900.0f32, 700.0f32), (420.0, 700.0), (420.0, 560.0)] {
        round_of_the_menu(cx, handle, &view, "the empty Thread", width, height);
    }
}

/// The pane of the report of design57 (b1928): 420 by 500 with a Mode row, where the menu was 287 and the room over the chip 256, and the field glided. The chip is in the card now and the menu is cut to the room.
#[gpui_kit::test]
fn the_model_menu_with_a_mode_row_opens_over_its_chip_and_the_field_does_not_move_in_a_pane_of_420_by_500(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_of(cx, "Claude Code", footer(3));
    round_of_the_menu(cx, handle, &view, "the empty Thread, a Mode row", 420.0, 500.0);
}

#[gpui_kit::test]
fn the_model_menu_opens_over_its_chip_and_the_field_of_a_thread_with_messages_does_not_move_at_900_and_at_420(cx: &mut TestAppContext) {
    let hello = Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let (_guard, handle, _terminal, view) = slash_window(
        cx,
        vec![
            hello,
            Event::Settings { items: footer(3) },
            Event::User { text: "hello".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ],
    );
    for (width, height) in [(900.0f32, 700.0f32), (420.0, 700.0), (420.0, 560.0)] {
        round_of_the_menu(cx, handle, &view, "a Thread with messages", width, height);
    }
}
