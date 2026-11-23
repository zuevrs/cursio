//! One key shows what the window hides at the top for a few seconds (`glance.rs`), in a window of GPUI's test platform. It is for the person who keeps the window quiet and wants to see what is
//! there without moving the pointer to find out. What the key brings is what the pointer brings (the list's drawer, the strip of the tabs, the top buttons of a window whose list is away), it
//! stays while the span is on and goes the way the pointer's goes when it is over, and a press in a pane ends it at once. The time is the test's (`sidebar_hide_tests::pass`), never the
//! wall's, and the key is the table's (`keymap/table.rs`) through the window's real input path.

use super::sidebar_hide_tests::{MIDDLE, OVER_THE_PANES, draw, edit, offered, open, open_with, pass, point_at, press_at, read, run, settle, type_key, up};
use super::*;
use crate::config::{ChromeWhenListAway, TabsHide, TabsLayout};
use gpui_kit::TestAppContext;

/// The key of the glance at the top bar.
const BAR_KEY: &str = "alt-cmd-b";

/// The keys the window has, as the app binds them.
fn keys(cx: &mut TestAppContext) {
    cx.update(|cx| crate::app::bind_keys(cx));
}

fn strip_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

fn pill_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.chrome.is_up())
}

#[gpui_kit::test]
fn the_key_brings_the_list_that_hides_for_three_seconds_and_it_goes_the_way_a_pointers_goes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    keys(cx);
    draw(cx, handle);
    assert!(!up(cx, &workspace), "the list hides and the pointer is nowhere near it");

    type_key(cx, handle, BAR_KEY);
    assert!(up(cx, &workspace), "the key brings the list");
    pass(cx, handle, 2800);
    assert!(up(cx, &workspace), "the list stays for the three seconds");
    pass(cx, handle, 400);
    assert!(up(cx, &workspace), "the span is over, and the list waits as a drawer does that a pointer has left");
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "and then it goes");
}

#[gpui_kit::test]
fn a_second_press_of_the_key_gives_the_glance_three_seconds_more(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    keys(cx);
    draw(cx, handle);

    type_key(cx, handle, BAR_KEY);
    pass(cx, handle, 2000);
    type_key(cx, handle, BAR_KEY);
    pass(cx, handle, 2000);
    assert!(up(cx, &workspace), "four seconds after the first press and two after the second: the second's span is on");
    pass(cx, handle, 1200);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "three seconds after the second press and the wait of a drawer: it went");
}

#[gpui_kit::test]
fn a_press_in_a_pane_ends_the_glance_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    keys(cx);
    draw(cx, handle);

    type_key(cx, handle, BAR_KEY);
    assert!(up(cx, &workspace), "the key brings the list");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    press_at(cx, handle, OVER_THE_PANES, MIDDLE, 1);
    settle(cx);
    draw(cx, handle);
    assert!(!up(cx, &workspace), "a press in a pane puts the list away without waiting for the span, as it does a list that the pointer brought");
    pass(cx, handle, 3500);
    assert!(!up(cx, &workspace), "and nothing brings it back when the span would have ended");
}

#[gpui_kit::test]
fn a_pointer_that_is_in_the_list_when_the_glance_ends_keeps_it_there(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    keys(cx);
    draw(cx, handle);

    type_key(cx, handle, BAR_KEY);
    point_at(cx, handle, 100.0, MIDDLE);
    pass(cx, handle, 4000);
    assert!(up(cx, &workspace), "the span is over and the pointer is in the list: it stays, as a list does that the pointer is in");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 600);
    assert!(!up(cx, &workspace), "and it goes when the pointer has left");
}

#[gpui_kit::test]
fn the_key_brings_the_strip_that_hides_and_it_goes_with_the_glance_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_with(cx, 860.0, 2, |config| {
        config.tabs = TabsLayout::Horizontal;
        config.tabs_hide = TabsHide::Auto;
    });
    keys(cx);
    draw(cx, handle);
    assert!(!strip_up(cx, &workspace), "the strip hides and the pointer is nowhere near it");

    type_key(cx, handle, BAR_KEY);
    assert!(strip_up(cx, &workspace), "the key brings the strip");
    pass(cx, handle, 2800);
    assert!(strip_up(cx, &workspace), "it stays for the three seconds");
    pass(cx, handle, 300);
    assert!(!strip_up(cx, &workspace), "the strip waits for nothing: it is gone with the span");
}

#[gpui_kit::test]
fn the_key_brings_the_top_buttons_of_a_window_whose_list_is_away_and_they_go_with_the_glance(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_with(cx, 860.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.chrome_when_list_away = Some(ChromeWhenListAway::Hover);
    });
    keys(cx);
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.away = true;
        cx.notify();
    });
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "the window hides its top buttons at rest now");
    assert!(!pill_up(cx, &workspace), "and the pointer is not near them");

    type_key(cx, handle, BAR_KEY);
    assert!(pill_up(cx, &workspace), "the key brings the buttons");
    pass(cx, handle, 2800);
    assert!(pill_up(cx, &workspace), "they stay for the three seconds");
    pass(cx, handle, 300);
    assert!(!pill_up(cx, &workspace), "and go with the span");
}

#[gpui_kit::test]
fn the_key_does_nothing_in_a_window_that_hides_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    keys(cx);
    draw(cx, handle);

    type_key(cx, handle, BAR_KEY);
    assert!(!up(cx, &workspace), "the list is in the layout and there is no drawer to bring");
    assert!(!pill_up(cx, &workspace), "the buttons are where they always were");
    assert!(!strip_up(cx, &workspace), "and the tabs are not in a strip");
}

#[gpui_kit::test]
fn the_palette_offers_the_glance_where_the_bar_hides_something_and_its_row_does_what_the_key_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    draw(cx, handle);
    assert!(offered(cx, &workspace, Command::GlanceAtBar), "the list hides and is not on show: there is something to bring");

    run(cx, handle, &workspace, Command::GlanceAtBar);
    assert!(up(cx, &workspace), "the row brings the list as the key does");
    assert!(!offered(cx, &workspace, Command::GlanceAtBar), "what hides is on show now, so there is nothing more to bring");
    pass(cx, handle, 3200);
    assert!(up(cx, &workspace), "the span is over, and the list waits as a drawer does that a pointer has left");
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "and then it goes, the way the key's goes");
}

#[gpui_kit::test]
fn the_palette_does_not_offer_the_glance_where_nothing_hides(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    draw(cx, handle);
    assert!(!offered(cx, &workspace, Command::GlanceAtBar), "the list is in the layout and the top buttons are where they always were");
}
