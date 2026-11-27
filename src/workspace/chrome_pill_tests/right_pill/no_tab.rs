//! The window with no tab on Windows (`empty_window_bar.rs`), in the window of the shell, which draws the three caption buttons or leaves them to the pill: it hides them at rest and
//! brings one pill at the top right under the pointer while the key says `hover`, as the window with tabs does (`right_pill`); the bar keeps nothing clear at rest, so the search
//! stands farther right than it does beside the pill, and keeps clear of the pill while it is there.

use super::*;

/// The window of the shell with the one tab closed the way the window closes it, and told that it has none (`rest_empty`), as the shell tells it.
fn with_no_tab(cx: &mut TestAppContext, way: ChromeWhenListAway) -> (Held, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, shell) = a_shell(cx, way);
    let local = shell.read_with(cx, |shell, _| shell.local());
    handle
        .update(cx, |_, window, cx| {
            local.update(cx, |ws, cx| {
                ws.close_tab_at(0, window, cx);
                assert!(ws.tabs.is_empty(), "the window has no tab left");
                // The pane of a test has a folder that is not on this disk: the tab that comes back is made in no folder, as it is for a person's.
                for closed in &mut ws.closed {
                    closed.cwd = None;
                }
                ws.rest_empty(window, cx);
            })
        })
        .expect("the window is open");
    settle(cx);
    (guard, handle, local)
}

/// Where the search stands in the bar of the window with no tab: its left edge, top edge, width and height.
fn search_of(seen: &BTreeMap<String, [f32; 4]>) -> [f32; 4] {
    *seen.get("palette").unwrap_or_else(|| panic!("the bar of the window with no tab has the search: {:?}", keys(seen)))
}

#[gpui_kit::test]
fn on_windows_the_window_with_no_tab_hides_its_three_buttons_at_rest_and_the_pointer_in_the_band_brings_one_pill_that_the_bar_keeps_clear_of(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = with_no_tab(cx, ChromeWhenListAway::Hover);
    // At rest: this is the window with no tab, none of the three buttons is drawn, and the bar keeps nothing clear at its right end, so the search stands at the margin.
    let seen = drawn(cx, handle);
    assert!(seen.contains_key("empty-new-tab"), "the window has no tab: {:?}", keys(&seen));
    assert_eq!(button_height(&seen), None, "none of the three buttons is drawn at rest: {:?}", keys(&seen));
    assert!(!up(cx, &workspace), "and the pill is not up");
    // Where the search stands at rest (how far from the window's edge) is a look and is not pinned here, as it was to the point (the bar's margin moved by one); that it
    // stands farther right at rest than beside the pill, and is back where it stood once the pill is gone, is what the bar owes.
    let at_rest = search_of(&seen);
    // The pointer in the band at the top right brings the one pill, a control high; the search keeps clear of it and stands on its line.
    point_at(cx, handle, IN_THE_BAND);
    assert!(up(cx, &workspace), "the pointer in the band at the top right brings the pill");
    let seen = drawn(cx, handle);
    let height = button_height(&seen).unwrap_or_else(|| panic!("the pill has the three buttons: {:?}", keys(&seen)));
    assert!((height - design::rhythm::CONTROL).abs() <= SAME, "the buttons in the pill are a control high: {height}");
    let (capsule, search) = (seen["chrome-pill-caption"], search_of(&seen));
    assert!(search[0] + search[2] <= capsule[0] + SAME, "the search {search:?} keeps clear of the pill {capsule:?}");
    assert!(search[0] + search[2] < at_rest[0] + at_rest[2] - SAME, "the bar keeps nothing clear at rest, so the search stands farther right at rest {at_rest:?} than beside the pill {search:?}");
    assert!((capsule[1] + capsule[3] / 2.0 - (search[1] + search[3] / 2.0)).abs() <= SAME, "the pill {capsule:?} stands on the line of the search {search:?}");
    // The pointer goes: the wait of the pill passes, the buttons are away and the search is back where it stood.
    leave(cx, handle, (WIDTH, 2.0));
    pass(cx, handle, 1300);
    assert!(!up(cx, &workspace), "the pill is gone the wait after the pointer left");
    let seen = drawn(cx, handle);
    assert_eq!(button_height(&seen), None, "no button is drawn once the pill is gone: {:?}", keys(&seen));
    let back = search_of(&seen);
    assert!((back[0] + back[2] - (at_rest[0] + at_rest[2])).abs() <= SAME, "the search is where it stood at rest again: {back:?} against {at_rest:?}");
}
