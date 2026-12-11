//! Settings, General: the row `Use trackpad gestures` (b3489, after Rex Beta): ONE switch over the pinch that zooms a pane and the swipe that puts the list of the tabs away.

use super::notify_buttons::reach;
use super::*;

#[gpui_kit::test]
fn the_page_has_one_switch_for_every_gesture(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // Mended to the new fact (the page in the calm shape): the switch is one of the rows that a person sets once, behind `More`.
    open_more(cx, handle, &view, "general-more");
    assert!(drawn(cx, handle).has("trackpad-gestures"), "General has no switch for the gestures of the trackpad");
}

#[gpui_kit::test]
fn the_switch_is_on_while_the_file_says_nothing_and_a_press_writes_off_and_a_file_that_says_off_has_it_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    // The switch is the first row behind `More` and may stand under the window's fold: `More` is opened and the page is taken down to it first, as a script would.
    open_more(cx, handle, &view, "general-more");
    reach(cx, handle, &view, "trackpad-gestures");
    click(cx, handle, "trackpad-gestures");
    assert_eq!(*picks.borrow(), [Pick::TrackpadGestures(false)], "on to begin with, so the press turns it off");
    let off = Config::parse("trackpad_gestures = false\n").expect("a file of the test");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    open_more(cx, handle, &view, "general-more");
    reach(cx, handle, &view, "trackpad-gestures");
    click(cx, handle, "trackpad-gestures");
    assert_eq!(picks.borrow().last(), Some(&Pick::TrackpadGestures(true)), "a file that says off has it off, and the press turns it on");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_it_holds(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for words in ["pinch", "trackpad", "swipe", "gestures"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(words, window, cx)
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.iter().any(|(page, title, _)| *page == Page::General && *title == "Trackpad gestures"));
        assert!(found, "{words} does not find the row of the gestures");
    }
}

#[gpui_kit::test]
fn with_the_gestures_off_the_row_of_the_tab_list_waits_for_no_swipe(cx: &mut TestAppContext) {
    use crate::workspace::sidebar_swipe::{Heard, Verdict, forget_heard, hear_for_test};
    let on = Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\n").expect("a file of the test");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    forget_heard();
    hear_for_test(Heard { at: crate::widgets::now(), verdict: Verdict::Shown, along: 84.0, from: 12.0, shown: false });
    assert!(cx.update(|cx| view.read(cx).swipe_readout()).is_some(), "with the gestures on, a swipe that was heard is told on the row of the tab list");
    let off = Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\ntrackpad_gestures = false\n").expect("a file of the test");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(cx.update(|cx| view.read(cx).swipe_readout()).is_none(), "with them off the window hears no swipe, so the row does not wait for one");
    forget_heard();
}
