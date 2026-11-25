//! The chips of the strip inside a Browser pane are the app's own tab (his A1085d, 2026-11-24, «табы в браузере тоже стремно выглядят»): the close of a chip is drawn at rest on the tab in front
//! only, as the window's own tabs have it, and on the others it comes with the pointer on the chip (`bar::close_at_rest`).
use super::head_like_thread_tests::{chips_of, frames, head_of, native_browser, on_and_away, picture, point_at, pointer_on};
use crate::browser::native::model::TabId;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_close_of_a_chip_is_drawn_at_rest_on_the_tab_in_front_only_and_the_others_have_it_with_the_pointer_on_them(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    // Two tabs more, by the plus of the head and then the plus of the strip that the first of them brought.
    pointer_on(cx, handle, on);
    kit::click(cx, handle, "native-", "native-newtab");
    frames(cx, handle);
    kit::click(cx, handle, "native-", "native-newtab");
    frames(cx, handle);
    point_at(cx, handle, away);
    let front: TabId = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    let spots = kit::spots(cx, handle, "native-tab-");
    let chips = chips_of(&spots, "native-tab-");
    assert_eq!(chips.len(), 3, "a chip for each tab: {:?}", spots.keys().collect::<Vec<_>>());
    let number = |chip: &String| -> TabId { chip.trim_start_matches("native-tab-").parse().expect("a chip is numbered by its tab") };
    for chip in &chips {
        let drawn = picture(cx, handle, "native-tab-close", number(chip));
        if number(chip) == front {
            assert_ne!(drawn, Some(false), "{chip} is the tab in front: its close is drawn at rest, so the tab that the person is on says how it is closed");
        } else {
            assert_eq!(drawn, Some(false), "{chip} is not in front: its close waits for the pointer on the chip");
        }
    }
    let other = chips.iter().find(|chip| number(chip) != front).expect("a chip that is not in front");
    let chip = spots[other];
    pointer_on(cx, handle, (chip[0] + chip[2] / 2.0, chip[1] + chip[3] / 2.0));
    assert_eq!(picture(cx, handle, "native-tab-close", number(other)), Some(true), "the close of a chip comes with the pointer on it");
}
