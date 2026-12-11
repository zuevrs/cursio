//! Settings, Shortcuts, calmed (`build170_settings_pages_calm` p4_shortcuts, rows 19, 21 and 22 of `research40`): the `+` of a command is
//! drawn for the row under the pointer or the row that has the keyboard and not about ninety times at rest, the presets stand behind `More`,
//! above the groups of commands, and the cells of the first card are one look.

use super::keyboard_page::point_at;
use super::*;
use crate::keymap::table::row_of;
use gpui_kit::{Modifiers, MouseMoveEvent, PlatformInput};

/// The `+` that are drawn: one name `key-record-ID` for each command that shows one.
fn pluses(boxes: &Drawn) -> Vec<String> {
    boxes.0.keys().filter(|name| name.starts_with("key-record-")).cloned().collect()
}

#[gpui_kit::test]
fn no_plus_is_drawn_on_a_row_at_rest_and_one_is_drawn_for_the_row_under_the_pointer_and_for_the_row_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let rest = pluses(&drawn(cx, handle));
    assert!(rest.is_empty(), "{} `+` are drawn at rest, the first of them {:?}", rest.len(), rest.first());
    // The pointer on the words of a command: that command has its `+`, and no other has.
    let words = crate::probe::slug(row_of("new-tab").expect("the table has the command").words, || "row".to_string());
    point_at(cx, handle, &view, &format!("settings-row-{words}"));
    assert_eq!(pluses(&drawn(cx, handle)), ["key-record-new-tab"], "the pointer is on the row of New tab");
    // The pointer on the keys of another command: it has the `+`, and the first has not.
    point_at(cx, handle, &view, "key-row-close-tab");
    assert_eq!(pluses(&drawn(cx, handle)), ["key-record-close-tab"], "the pointer is on the keys of Close tab");
    // The keyboard on the command's `+`, which is a stop of the Tab key at rest too (Enter records from it): the `+` is drawn for the row that has
    // the keyboard when the pointer is gone.
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: gpui_kit::point(px(2.0), px(2.0)), pressed_button: None, modifiers: Modifiers::none() }), cx);
        view.update(cx, |view, cx| {
            let stop = view.stop("key-record-new-tab", cx);
            window.focus(&stop, cx);
        });
    })
    .expect("the window is open");
    assert_eq!(pluses(&drawn(cx, handle)), ["key-record-new-tab"], "the keyboard is on the `+` of New tab");
}

#[gpui_kit::test]
fn the_presets_stand_behind_more_under_the_card_of_the_keys_that_work_from_anywhere_and_above_the_commands(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    assert!(!drawn(cx, handle).0.keys().any(|name| name.starts_with("key-preset-")), "the presets are behind `More` while it is shut");
    open_more(cx, handle, &view, crate::settings_ui::keyboard_page::MORE_ID);
    let boxes = drawn(cx, handle);
    let (card, head) = (boxes.at("settings-card-0"), boxes.at("settings-header-commands"));
    let preset = boxes.0.iter().filter(|(name, _)| name.starts_with("key-preset-")).map(|(_, spot)| spot.y).fold(f32::MAX, f32::min);
    assert!(preset < f32::MAX, "the presets are drawn");
    assert!(preset >= card.bottom(), "the presets {preset} are not under the card {card:?}");
    assert!(preset < head.y, "the presets {preset} come before the groups of commands, which begin at {head:?}");
}
