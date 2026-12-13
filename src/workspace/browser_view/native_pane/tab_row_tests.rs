//! A strip with more chips than the pane has room for scrolls, and the plus that opens one more tab and the tab in front stay inside the pane. The chips were laid out in one row that the pane
//! clipped at its edge, so from about the tenth tab of a narrow pane the plus, and the chip and the close of the tab that was opened last, were out of reach. A window of the test platform with a
//! stand-in for the system's web view.
use super::super::head_like_thread_tests::{chips_of, frames, head_of, native_browser, on_and_away, pointer_on};
use super::*;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

/// Whether the box `[x, y, w, h]` is between `start` and `edge`, the sides of the pane, to half a point.
fn inside(thing: [f32; 4], start: f32, edge: f32) -> bool {
    thing[0] >= start - 0.5 && thing[0] + thing[2] <= edge + 0.5
}

#[gpui_kit::test]
fn the_plus_and_the_tab_in_front_stay_inside_the_pane_however_many_tabs_it_has(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    let head = head_of(cx, handle, pane);
    let (start, edge) = (head[0], head[0] + head[2]);
    let (on, _) = on_and_away(head);
    // The head's plus makes the second tab, and the strip's plus every one after it: more than a pane of this width has room for at the least width of a chip (`tab_chip::LEAST`).
    pointer_on(cx, handle, on);
    for opened in 2..=24 {
        kit::click(cx, handle, "native-", "native-newtab");
        frames(cx, handle);
        let spots = kit::spots(cx, handle, "native-");
        assert_eq!(chips_of(&spots, "native-tab-").len(), opened, "a chip for each of the {opened} tabs: {:?}", spots.keys().collect::<Vec<_>>());
        let front = cx.update(|cx| ws.read(cx).native_tab().expect("a tab in front").id);
        let plus = spots["native-newtab"];
        assert!(inside(plus, start, edge), "with {opened} tabs the plus is still in the pane: {plus:?} in a pane from {start} to {edge}");
        for name in [format!("native-tab-{front}"), format!("native-tab-close-{front}")] {
            let thing = spots[&name];
            assert!(inside(thing, start, edge), "with {opened} tabs {name}, the tab that was just opened, is in the pane: {thing:?} in a pane from {start} to {edge}");
            assert!(thing[0] + thing[2] <= plus[0] + 0.5, "with {opened} tabs {name} ends before the plus and is not under it: {thing:?}, the plus at {plus:?}");
        }
    }
    // A tab that the row has scrolled out of the pane is brought back into it when it is the one in front.
    let first = cx.update(|cx| ws.read(cx).browser.native.as_ref().expect("the person's pages").tabs[0].id);
    let spots = kit::spots(cx, handle, "native-");
    assert!(!inside(spots[&format!("native-tab-{first}")], start, edge), "the first of 24 tabs has scrolled out of the pane, to the left of it");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_select_tab(first, window, cx))).expect("the window is open");
    frames(cx, handle);
    let spots = kit::spots(cx, handle, "native-");
    let chip = spots[&format!("native-tab-{first}")];
    assert!(inside(chip, start, edge), "the first tab is in front, and its chip is in the pane again: {chip:?} in a pane from {start} to {edge}");
    assert!(inside(spots["native-newtab"], start, edge), "and the plus has not moved out of it: {:?}", spots["native-newtab"]);
}
