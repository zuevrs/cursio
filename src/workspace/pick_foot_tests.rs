//! The line of keys at the foot of a menu (`b3307`, his A1065a-b: Rex Beta's popups end in a row of the keys that work in them). `menu_overlay` lays it under its rows, across the whole of the card, and not
//! in the room that the rows keep round themselves, so that its hairline reaches both edges as it does on the lists that the same line stands under (`design::keys_line`). The window is GPUI's test platform
//! and the menu is the library's overlay with rows that carry names, so nothing here reads a size or a colour: only where the foot stands against the card and the rows.

use super::popover_kit::{arrived, spots, window};
use super::*;
use crate::design::{Tone, keys_line};
use crate::theme::Appearance;
use gpui_kit::{FocusHandle, TestAppContext};

/// A menu of three rows over a window, with a foot where it is asked for.
struct Menu {
    focus: FocusHandle,
    foot: bool,
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(Appearance::Dark);
        let rows = (0..3)
            .map(|ix| probe::named(div().h(px(28.0)).w_full().child("row"), move || format!("foot-row-{ix}")).into_any_element())
            .collect();
        let foot = self.foot.then(|| {
            probe::named(keys_line::foot(&theme, Tone::Floating, |line| line.child("keys")), || "foot-keys".to_string()).into_any_element()
        });
        div().size_full().child(widgets::menu_overlay(
            "foot-menu",
            &self.focus,
            (20.0, 20.0),
            (600.0, 400.0),
            280.0,
            200.0,
            rows,
            foot,
            None,
            Rc::new(|_, _| {}),
            theme,
        ))
    }
}

/// Where the card, the last row and the foot of a menu stand, each as left, top, width and height, after the menu has arrived.
fn boxes(cx: &mut TestAppContext, foot: bool) -> std::collections::BTreeMap<String, [f32; 4]> {
    let (_guard, handle, _menu) = window(cx, |_, cx| Menu { focus: cx.focus_handle(), foot });
    arrived(cx, handle, "foot-");
    spots(cx, handle, "foot-")
}

#[gpui_kit::test]
fn the_foot_of_a_menu_stands_under_its_rows_across_the_whole_card(cx: &mut TestAppContext) {
    let found = boxes(cx, true);
    let (card, last, keys) = (found["foot-menu"], found["foot-row-2"], found["foot-keys"]);
    assert!((keys[0] - card[0]).abs() <= 2.0 && (keys[2] - card[2]).abs() <= 2.0, "the foot is not as wide as the card (it stands in the room of the rows): {keys:?} in {card:?}");
    assert!(keys[1] >= last[1] + last[3] - 1.0, "the foot is not under the last row: {keys:?} under {last:?}");
    assert!(keys[1] + keys[3] <= card[1] + card[3] + 1.0, "the foot is outside the card: {keys:?} in {card:?}");
}

#[gpui_kit::test]
fn a_menu_that_is_given_no_foot_draws_none(cx: &mut TestAppContext) {
    let found = boxes(cx, false);
    assert!(found.contains_key("foot-row-2"), "the rows are drawn: {:?}", found.keys().collect::<Vec<_>>());
    assert!(!found.contains_key("foot-keys"), "a foot that nobody asked for");
}
