//! The title row of a list that is SHOWN, under the rule of the pill (`chrome_when_list_away = "hover"`, b3172, his A1065a: Rex hides the title row of its sidebar until the pointer
//! reaches the top): at rest the row draws no button and the window's own buttons are away, the pointer that stays in the very top strip of the window brings them over the stack of the list, which
//! stays where it is (his A1234c, `list_top_stack_tests`; his A1117 had the stack go down with them), and so do the panes and the foot of the list, and the places that keep the row as it always was
//! (the key at `always`, a window under 700 points, a list at the right edge) are drawn whole. The pill's own rule is `sidebar::reveal_tests` and `reveal_wait_tests`; the pill itself is `chrome_pill_tests`.

use super::*;
use crate::config::TabsSide;

/// A place in the very top strip of the window over the list, where the pointer brings the row of the list: the top `design::list_rest` points only (`Zone::with_strip`, his A1234c). The corner's
/// pill is brought by the whole row of the bar (`IN_THE_STRIP`).
const ON_THE_VERY_TOP: (f32, f32) = (40.0, 3.0);

/// How far in the title row of the list was in the last frame: none where the frame did not hide it.
fn head(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<f32> {
    read(cx, workspace, |ws| ws.sidebar.chrome.head_shown())
}

/// Whether the rule has the row up.
fn head_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.chrome.head_is_up())
}

/// Whether the row's two buttons are drawn: the button that puts the list away, and the search.
fn buttons(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (bool, bool) {
    let seen = names(cx, handle);
    (seen.contains_key("side-hide"), seen.contains_key("side-search"))
}

#[test]
fn the_row_is_hidden_only_by_hover_in_a_wide_window_of_a_mac_that_shows_the_list_at_the_left() {
    use ChromeWhenListAway::{Always, Hover};
    let hides = chrome_pill::hides_list_head;
    assert!(hides(Hover, false, 900.0, false, true));
    assert!(!hides(Always, false, 900.0, false, true), "the key says always");
    assert!(!hides(Hover, true, 900.0, false, true), "a Windows window has the pill of its caption and its list has no lights");
    assert!(!hides(Hover, false, reveal::NARROW - 1.0, false, true), "a window under the narrow one keeps the row");
    assert!(hides(Hover, false, reveal::NARROW, false, true), "the narrow one is the narrowest that hides");
    assert!(!hides(Hover, false, 900.0, true, true), "full screen has no window buttons to hide");
    assert!(!hides(Hover, false, 900.0, false, false), "a list that is put away, at the right edge or in its drawer is not this row");
}

#[test]
fn a_button_of_the_row_is_drawn_whole_or_not_at_all_and_part_way_it_is_drawn_too() {
    let button = || div().into_any_element();
    assert!(chrome_pill::in_the_list_head(None, button()).is_some(), "nothing hides the row: the button is as it was");
    assert!(chrome_pill::in_the_list_head(Some(1.0), button()).is_some(), "all the way in");
    assert!(chrome_pill::in_the_list_head(Some(0.4), button()).is_some(), "part way in it is drawn, fading");
    assert!(chrome_pill::in_the_list_head(Some(0.0), button()).is_none(), "all the way out it is not drawn, so it takes no press");
}

#[gpui_kit::test]
fn at_rest_a_shown_list_has_no_button_in_its_title_row_and_the_windows_own_are_away(cx: &mut TestAppContext) {
    // The same window with the key at always draws the buttons, so what is missing at rest is what the key hid.
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Always, false, &[100]);
    let (hide, search) = buttons(cx, handle);
    assert!(hide, "the key says always: the list's button that puts it away is drawn");
    assert_eq!(head(cx, &workspace), None, "and nothing of the row is hidden");
    set_way(cx, &workspace, ChromeWhenListAway::Hover);
    leave(cx, handle, OVER_THE_PANES);
    assert_eq!(buttons(cx, handle), (false, false), "at rest the row draws neither (the search was there before: {search})");
    assert_eq!(head(cx, &workspace), Some(0.0));
    assert_eq!(lights(cx, &workspace), 0.0, "the window's own buttons are asked to be away too");
    assert!(!names(cx, handle).contains_key("chrome-pill"), "no capsule is drawn: the list is shown, so the buttons come where they stand");
    let said = read(cx, &workspace, |ws| ws.describe_chrome()).expect("the key says hover");
    assert!(said.contains("list row down") && said.contains("lights 0.00"), "{said}");
}

// Mended to the new fact (his A1234c, rule 8): the row is brought by the very top strip alone (it was the whole row of the bar, 44 points, at y 20 here), and nothing in the list moves for it
// (his A1117 had the stack go down with the buttons: `list_top_stack_tests` says the stack stays); the foot of the list and the panes are not laid out again for the buttons.
#[gpui_kit::test]
fn the_pointer_in_the_very_top_strip_brings_the_buttons_and_the_foot_of_the_list_and_the_panes_stay_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100, 101]);
    let rest = names(cx, handle);
    let cards = panes(cx, &workspace);
    assert_eq!(buttons(cx, handle), (false, false));
    point_at(cx, handle, IN_THE_STRIP);
    assert!(!head_up(cx, &workspace), "the row is not brought by the pointer in the bar's row under the strip: the chip and the first rows of the list are there");
    point_at(cx, handle, ON_THE_VERY_TOP);
    assert!(head_up(cx, &workspace), "the rule has the row up");
    assert_eq!(head(cx, &workspace), Some(1.0), "and whole at once with motion off");
    assert_eq!(lights(cx, &workspace), 1.0, "the window's own buttons come with it");
    let up = names(cx, handle);
    assert!(up.contains_key("side-hide"), "the button that puts the list away is drawn: {up:?}");
    assert!(!up.contains_key("chrome-pill"), "and no pill");
    for name in ["side-eye", "new-tab"] {
        assert_eq!(up.get(name), rest.get(name), "{name} of the foot of the list stands where it stood: the row lies over the stack, the foot is at the window's bottom");
    }
    assert_eq!(panes(cx, &workspace), cards, "a row that comes lays nothing out again");
    let said = read(cx, &workspace, |ws| ws.describe_chrome()).expect("the key says hover");
    assert!(said.contains("list row up") && said.contains("lights 1.00"), "{said}");
    // The pointer goes: the row goes with it, and what it took with it is not drawn.
    leave(cx, handle, OVER_THE_PANES);
    assert!(!head_up(cx, &workspace));
    assert_eq!(buttons(cx, handle), (false, false));
    assert_eq!(lights(cx, &workspace), 0.0);
    assert_eq!(panes(cx, &workspace), cards, "nor does one that goes");
}

#[gpui_kit::test]
fn the_margin_under_the_band_holds_the_row_and_brings_nothing_and_a_press_outside_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    names(cx, handle);
    let zone = read(cx, &workspace, |ws| ws.list_head_zone());
    assert_eq!(zone.width, 900.0, "the band is as wide as the window, as the pill's is");
    // In the margin the row is not brought ...
    point_at(cx, handle, (300.0, zone.height + zone.margin / 2.0));
    assert!(!head_up(cx, &workspace), "the margin brings nothing");
    // ... nor is it by the band under the strip, where the chip of the projects and the first rows stand (his A1234c: it was, and the chip went away from the pointer) ...
    point_at(cx, handle, (300.0, zone.height / 2.0));
    assert!(!head_up(cx, &workspace), "the band under the strip brings nothing");
    // ... but, once the strip has brought it, the band and the margin hold it.
    point_at(cx, handle, (300.0, zone.bring / 2.0));
    assert!(head_up(cx, &workspace), "the strip at the very top brings it");
    point_at(cx, handle, (300.0, zone.height / 2.0));
    assert!(head_up(cx, &workspace), "the band under the strip holds it");
    point_at(cx, handle, (300.0, zone.height + zone.margin / 2.0));
    assert!(head_up(cx, &workspace), "the margin holds it");
    point_at(cx, handle, (300.0, zone.height + zone.margin + 4.0));
    assert!(!head_up(cx, &workspace), "and it goes the moment the pointer is past the margin");
    // A press outside the band puts a row that is up away. (One that is still down holds the row where it is, `list_top_stack_tests`; a click is over in its own frame.)
    point_at(cx, handle, (300.0, zone.bring / 2.0));
    assert!(head_up(cx, &workspace));
    press_at(cx, handle, MouseButton::Left, OVER_THE_PANES, 1);
    assert!(!head_up(cx, &workspace), "a press on a pane puts it away");
}

#[gpui_kit::test]
fn with_motion_the_row_comes_in_and_goes_out_and_the_windows_own_buttons_are_as_clear_at_every_frame(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    assert!(motion(cx, true), "motion is on");
    names(cx, handle);
    assert_eq!(head(cx, &workspace), Some(0.0));
    // Mended to the new fact (his A1234c, rule 8): the row waits for the pointer in the very top strip (`reveal::Wait`, a fifth of a second in and two fifths out) before its glide of 120 ms
    // begins, so the glide is read from the frame in which the wait is out. The rule itself still answers at once.
    point_at(cx, handle, ON_THE_VERY_TOP);
    assert!(head_up(cx, &workspace), "the rule has it up at once");
    assert_eq!(head(cx, &workspace), Some(0.0), "and the row has not begun to come in the frame that started it");
    pass(cx, handle, 150);
    assert_eq!(head(cx, &workspace), Some(0.0), "the pointer has not stayed long enough in 150 ms: nothing has come");
    pass(cx, handle, 100);
    pass(cx, handle, 60);
    let half = head(cx, &workspace).expect("hidden at rest");
    assert!(half > 0.0 && half < 1.0, "half way in 60 ms after the wait: {half}");
    assert_eq!(lights(cx, &workspace), half, "the window's own buttons are as clear as the row");
    assert!(buttons(cx, handle).0, "a button that can be seen is drawn, and can be pressed");
    pass(cx, handle, 60);
    assert_eq!(head(cx, &workspace), Some(1.0), "all the way in by 120 ms after it");
    point_at(cx, handle, OVER_THE_PANES);
    assert!(!head_up(cx, &workspace), "the rule puts it away in the frame of the pointer: it is the row that waits");
    pass(cx, handle, 300);
    assert_eq!(head(cx, &workspace), Some(1.0), "the pointer that has left is waited for 400 ms: the row is still all in");
    pass(cx, handle, 150);
    pass(cx, handle, 60);
    let going = head(cx, &workspace).expect("hidden at rest");
    assert!(going > 0.0 && going < 1.0, "on its way out after 60 ms: {going}");
    assert_eq!(lights(cx, &workspace), going);
    pass(cx, handle, 60);
    assert_eq!(head(cx, &workspace), Some(0.0), "all the way out by 120 ms");
    assert_eq!(buttons(cx, handle), (false, false), "and nothing of it is drawn");
}

#[gpui_kit::test]
fn a_narrow_window_keeps_the_row_as_it_was(cx: &mut TestAppContext) {
    // Under 700 points the list is shown and the row is drawn.
    let (_guard, handle, workspace) = open(cx, 690.0, ChromeWhenListAway::Hover, false, &[100]);
    leave(cx, handle, OVER_THE_PANES);
    assert!(buttons(cx, handle).0, "a narrow window keeps the buttons of the row");
    assert_eq!(head(cx, &workspace), None);
    assert_eq!(lights(cx, &workspace), 1.0);
}

#[gpui_kit::test]
fn a_list_at_the_right_edge_keeps_its_row_and_the_lights(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    edit(cx, &workspace, |ws, cx| {
        ws.config.tabs_side = TabsSide::Right;
        cx.notify();
    });
    settle(cx);
    leave(cx, handle, OVER_THE_PANES);
    assert!(buttons(cx, handle).0, "the list stands at the right edge: its row is as it was");
    assert_eq!(head(cx, &workspace), None);
    assert_eq!(lights(cx, &workspace), 1.0);
}

#[gpui_kit::test]
fn the_list_put_away_by_its_button_in_the_row_hands_the_buttons_to_the_pill_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    names(cx, handle);
    let seen = {
        point_at(cx, handle, ON_THE_VERY_TOP);
        names(cx, handle)
    };
    assert!(head_up(cx, &workspace) && seen.contains_key("side-hide"), "the pointer in the row has it up: {seen:?}");
    // The button of the row is pressed (the pointer is in the row for it). The row is a place that drags the window, which the test platform does not do, so the press is the one that the other tests give there.
    press_at(cx, handle, MouseButton::Left, middle_of(seen["side-hide"]), ON_A_DRAG_PLACE);
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.sidebar.away), "the button put the list away");
    assert_eq!(head(cx, &workspace), None, "the list is not shown: the row has nothing to hide");
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "the window is in one row now and hides its buttons at rest");
    assert!(up(cx, &workspace) && shown(cx, &workspace) == 1.0, "the pointer is still in the row: the pill is up and whole, so the buttons do not blink");
    assert_eq!(lights(cx, &workspace), 1.0);
}
