//! The line of keys at the foot of the menu over a Thread's field (`/` and `@`) is the one line that every list says (`design::keys_line`): the words of the table, one hairline over
//! them, as tall as the table says, at the width of a wide pane and of a narrow one.

use super::edit_and_revert::drawn_at;
use super::menus_and_slash::{claude_settings, names_with, one_turn, slash_window};
use super::*;
use crate::design::keys_line;

#[gpui_kit::test]
fn the_menu_over_the_field_ends_in_the_one_keys_line_as_tall_as_the_table_says_at_every_width(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        for width in [700.0, 410.0] {
            let boxes = drawn_at(window, cx, width);
            let foot = boxes
                .get("chat-offers-keys")
                .copied()
                .unwrap_or_else(|| panic!("the line of keys is drawn at {width}: {:?}", names_with(&boxes, "chat-offers")));
            assert!((foot.3 - keys_line::HEIGHT).abs() < 0.6, "the line is {} points tall at {width}, and the table says {}", foot.3, keys_line::HEIGHT);
        }
    })
    .unwrap();
}
