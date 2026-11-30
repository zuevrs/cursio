//! The strip of the horizontal tabs that hides until the pointer is at its edge (`tabs_hide = "auto"` with `tabs = "horizontal"`, his A1039f: «и даже скрывать их и показывать только при наведении»), in windows of
//! GPUI's test platform with stand-in panes. It is the list's drawer (`sidebar_hide_tests.rs`) read for the strip: the same things that hold it (a menu of a tab, a rename, a carried tab, the card of a tab) and the
//! same key, with the strip's OWN reach (Rex Beta's numbers: the band is its row, a margin of twelve points keeps it, nothing waits; the list's drawer keeps its six points and its 400 ms). The strip along the top
//! comes back into the bar's row and the bar at the foot comes OVER the panes, which do not move for either, with everything it holds (his A1163a: it is one row at the edge a person chose); the traffic
//! lights stay with the head of the first pane where the bar is at the foot. Where the strip stands is
//! `strip_bottom_tests.rs`, the band and the motion are `strip_motion_tests.rs`; the time in these tests is the test's (`sidebar_hide_tests::pass`), never the wall's.

use super::popover_kit::spots;
use super::sidebar_hide_tests::{self as list, GUTTER, draw, edit, leave, motion, offered, pass, point_at, press_at, read, run, settle, type_key};
use super::strip_bottom_tests::{WINDOW_HEIGHT, all_boxes, frames, inside, panes_span, set_place, spot, strip_scene};
use super::*;
use crate::config::{PaneStyle, StripAt, TabsHide, TabsLayout};
use crate::palette::Choice;
use crate::sidebar::hide::Cause;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// Where the pointer rests to bring the strip at the foot (at the window's very edge, which is in the row it has), a place in the middle of that row, and the same for the strip along the top.
const AT_THE_FOOT: f32 = WINDOW_HEIGHT - 2.0;
const IN_THE_ROW_AT_THE_FOOT: f32 = WINDOW_HEIGHT - 20.0;
const AT_THE_TOP: f32 = 2.0;
const IN_THE_BAR: f32 = 22.0;
/// Across the window, and a place over the panes that is far from both edges.
const ALONG: f32 = 500.0;
const OVER_THE_PANES: f32 = 300.0;
/// The left of the row, in the rim before the first piece: a press there falls on the row itself.
const IN_THE_RIM: f32 = 3.0;

/// Puts the look back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
pub(super) struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        crate::design::set_pane_style(PaneStyle::Comfortable);
    }
}

fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

/// How clear the window's own three buttons were last asked to be: 0 while the row they stand in is away.
fn lights(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.sidebar.chrome.lights())
}

fn cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.strip.drawer.cause())
}

/// The strip's pieces: what is in the row when it is drawn and in none when it is not.
const PIECES: [&str; 6] = ["tab-strip", "tab-0", "tab-1", "tab-2", "new-tab", "strip-free"];

/// What the bar holds besides the strip: the project, the search and the menu (they come and go with the strip's row).
const OF_THE_BAR: [&str; 3] = ["strip-scope-chip", "palette", "bar-more"];

/// What stands in the bar's row along the top while the strip is up and goes with it: the clock of the Sessions, the project's chip, the search and the menu.
const WHOLE_ROW: [&str; 4] = ["sessions", "strip-scope-chip", "palette", "bar-more"];

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).describe_sidebar(cx))
}

#[gpui_kit::test]
fn a_bar_that_hides_at_the_foot_is_not_drawn_at_all_and_the_panes_have_the_room_it_had(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1163a, rule 8): this was `a_strip_that_hides_at_the_foot_is_not_drawn_and_the_panes_have_the_room_it_had`, and it pinned the project, the search, the menu, the door to the tabs and the
    // name of the tab in front standing in the bar at the top while only the strip was away. The whole bar is the row at the foot and goes with it, so nothing of it is drawn at the top.
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let seen = all_boxes(cx, handle);
    for gone in PIECES.iter().chain(OF_THE_BAR.iter()).chain(["strip-foot", "sessions", "tabs-all", "side-front-name-0"].iter()) {
        assert!(!seen.contains_key(*gone), "{gone} is not drawn while the bar is hidden: {:?}", list::names(&seen));
    }
    assert!(!up(cx, &workspace), "nothing brought it");
    // The window's own buttons stay: they are the head of the first pane's, which the bar's hiding does not take.
    assert_eq!(lights(cx, &workspace), 1.0, "the window's own buttons stand in the head of the first pane and stay");
    let (top, bottom) = panes_span(cx, &workspace);
    assert!((top - GUTTER).abs() <= 0.6, "the panes begin at the window's gutter, with no row over them: they begin at {top}");
    assert!((bottom - (WINDOW_HEIGHT - GUTTER)).abs() <= 0.6, "the panes go down to the window's gutter: they end at {bottom}");
    assert_eq!(say(cx, &workspace), "strip: at the bottom, hides: strip down\n");
}

#[gpui_kit::test]
fn the_pointer_in_the_row_at_the_foot_brings_the_strip_over_panes_that_do_not_move_and_it_goes_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer), "the pointer brought it, so the pointer going away takes it");
    frames(cx, handle);
    // The row is the last `foot_row()` of the window, as wide as the window, and all that the strip is made of stands in it.
    let foot = spot(cx, handle, "strip-foot");
    let row = foot_row();
    assert!(foot[0].abs() <= 0.6 && (foot[2] - 1000.0).abs() <= 0.6 && (foot[1] - (WINDOW_HEIGHT - row)).abs() <= 0.6 && (foot[3] - row).abs() <= 0.6, "the foot of the window: {foot:?}");
    for name in PIECES.iter().chain(OF_THE_BAR.iter()) {
        let at = spot(cx, handle, name);
        assert!(inside(at, foot), "{name} {at:?} is in the row {foot:?}: the whole bar comes, not the strip alone");
    }
    assert_eq!(lights(cx, &workspace), 1.0, "the window's own buttons were never part of the row");
    assert_eq!(panes_span(cx, &workspace), before, "the panes did not move for it");
    assert_eq!(say(cx, &workspace), "strip: at the bottom, hides: strip up (pointer)\n");
    // MENDED (the strip had the list's 400 ms, and was gone 450 ms after the pointer left): it waits for nothing, so the move of the pointer over the panes is the move that takes it away.
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "the pointer is far past the row and its margin: gone with that move, no time passed");
    frames(cx, handle);
    assert!(spots(cx, handle, "strip-foot").is_empty() && spots(cx, handle, "tab-strip").is_empty(), "and not drawn");
    assert_eq!(panes_span(cx, &workspace), before);
}

#[gpui_kit::test]
fn the_band_of_the_strip_at_the_foot_is_as_deep_as_its_row_along_the_whole_width_and_the_margin_past_it_brings_nothing(cx: &mut TestAppContext) {
    // MENDED (this pinned `EDGE == 6.0`, the list's own six points read for the strip, and the row it has as no edge): the strip's band is its row, `foot_row()` deep from the window's foot, and
    // the twelve points past it keep a strip that is up and bring none (`design::STRIP_MARGIN`). The list's six points are the list's (`sidebar_hide_tests.rs`).
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let row = foot_row();
    for (x, y, comes) in [
        (ALONG, WINDOW_HEIGHT - 5.9, true),
        (ALONG, WINDOW_HEIGHT - 6.0, true),
        (ALONG, WINDOW_HEIGHT, true),
        (0.0, WINDOW_HEIGHT - 2.0, true),
        (999.0, WINDOW_HEIGHT - 2.0, true),
        (ALONG, WINDOW_HEIGHT - row + 1.0, true),
        (ALONG, WINDOW_HEIGHT - row, false),
        (ALONG, WINDOW_HEIGHT - row - 6.0, false),
        (ALONG, WINDOW_HEIGHT - row - crate::design::STRIP_MARGIN, false),
        (ALONG, OVER_THE_PANES, false),
        (3.0, OVER_THE_PANES, false),
        (ALONG, 2.0, false),
    ] {
        point_at(cx, handle, ALONG, OVER_THE_PANES);
        pass(cx, handle, 500);
        assert!(!up(cx, &workspace), "the strip is down before ({x}, {y})");
        point_at(cx, handle, x, y);
        assert_eq!(up(cx, &workspace), comes, "the pointer at ({x}, {y})");
    }
}

#[gpui_kit::test]
fn the_strip_stays_while_the_pointer_is_in_its_row_and_goes_with_the_move_that_takes_it_past_the_margin_with_no_wait(cx: &mut TestAppContext) {
    // MENDED (this pinned `LEAVE == 400 ms`, waits of 300 ms that still kept the strip, a count that began again for a pointer that came back, and a strip gone 450 ms after the pointer left the window): the strip
    // waits for nothing, and it is the pointer's own move out of the row and its margin that takes it away.
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    point_at(cx, handle, ALONG, IN_THE_ROW_AT_THE_FOOT);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the pointer is in it: it stays for as long as that is");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "the pointer left: gone with that move, not 300 ms after it");
    // Back in the row: it comes again at once, and goes at once when the pointer leaves again.
    point_at(cx, handle, ALONG, IN_THE_ROW_AT_THE_FOOT);
    assert!(up(cx, &workspace));
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "and the same again");
    // The pointer going out of the window is leaving as well, here through the foot: at once too.
    point_at(cx, handle, ALONG, IN_THE_ROW_AT_THE_FOOT);
    assert!(up(cx, &workspace));
    leave(cx, handle, ALONG, WINDOW_HEIGHT - 1.0);
    assert!(!up(cx, &workspace), "out of the window: gone with no time passed");
}

#[gpui_kit::test]
fn escape_and_a_press_in_a_pane_put_the_strip_away_at_once_and_a_press_in_its_row_does_not(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    point_at(cx, handle, IN_THE_RIM, IN_THE_ROW_AT_THE_FOOT);
    assert!(up(cx, &workspace));
    press_at(cx, handle, IN_THE_RIM, IN_THE_ROW_AT_THE_FOOT, 1);
    assert!(up(cx, &workspace), "a press in the row is the row's own");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away at once, with no time passed");
    // MENDED (the row was no edge, so a strip sent away with the pointer in the row came back at the edge): the row IS the band now, so a strip sent away with the pointer in it stays down until the pointer has left
    // the band once, or it would spring back under the hand that sent it away.
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(!up(cx, &workspace), "the pointer is still in the row it was sent away from");
    point_at(cx, handle, ALONG, AT_THE_FOOT - 1.0);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "and a half second of it changes nothing");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace), "it has left the band once: the strip comes again");
    // Sent away from the margin (a pointer that has left the row by a few points) it is not held down: the margin is outside the band.
    point_at(cx, handle, ALONG, WINDOW_HEIGHT - foot_row() - 5.0);
    assert!(up(cx, &workspace), "the margin keeps it");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away from the margin as well");
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace), "the pointer was not in the band when it was sent away: the band brings it again");
    // A press in a pane puts it away at once, and goes on to the pane.
    press_at(cx, handle, ALONG, OVER_THE_PANES, 1);
    assert!(!up(cx, &workspace), "a press over the panes is not the strip's");
}

#[gpui_kit::test]
fn the_key_of_the_list_brings_the_strip_by_hand_and_it_stays_until_escape(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let item = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.dispatch_action(Box::new(ToggleTabList), cx);
        })
        .expect("the window is open");
        settle(cx);
        draw(cx, handle);
    };
    item(cx);
    assert!(up(cx, &workspace), "the View menu's line brings the strip");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand), "a hand asked");
    assert_eq!(say(cx, &workspace), "strip: at the bottom, hides: strip up (hand)\n");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 2000);
    assert!(up(cx, &workspace), "a strip that a hand asked for does not go with the pointer");
    item(cx);
    assert!(!up(cx, &workspace), "the same key puts it away");
    item(cx);
    assert!(up(cx, &workspace));
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "and so does Escape");
}

#[gpui_kit::test]
fn a_menu_of_a_tab_holds_the_strip_and_escape_closes_the_menu_before_the_strip(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    let tab = read(cx, &workspace, |ws| ws.tabs[1].id);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_tab_menu(tab, list::here(200.0, IN_THE_ROW_AT_THE_FOOT), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "the menu of the tab is open");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the menu belongs to the strip: it holds it, the pointer being away");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "Escape closed the menu");
    // MENDED (the strip stayed 400 ms after the menu was gone, and these lines pinned it up at 100 ms and down at 550): the menu was all that held it and the pointer is away, so it goes with the frame after the menu.
    assert!(!up(cx, &workspace), "the menu was all that held it: it goes with the first frame after, no 400 ms begin");
    // Escape is the menu's FIRST: with the pointer in the row, which keeps the strip, the menu closes and the strip is still there.
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    point_at(cx, handle, ALONG, IN_THE_ROW_AT_THE_FOOT);
    assert!(up(cx, &workspace));
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_tab_menu(tab, list::here(200.0, IN_THE_ROW_AT_THE_FOOT), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "the menu is open again");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "Escape closed it");
    assert!(up(cx, &workspace), "and it was the menu's: the pointer is in the row, so the strip is still up");
}

#[gpui_kit::test]
fn a_rename_in_the_strip_holds_it_until_the_name_is_done(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_rename(1, window, cx))).expect("the window is open");
    frames(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.renaming.is_some()), "a name is being typed");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "a rename holds the strip, the pointer being away");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.renaming.is_none()), "Escape ends the rename");
    // MENDED (a pause of 450 ms after the rename went, and "it was the rename's: the strip is still up" before it): the rename was all that held it and the pointer is away, so the first frame after it takes the strip too.
    assert!(!up(cx, &workspace), "the rename was all that held it: it goes with the first frame after, no 400 ms begin");
}

// The glide of 200 ms that stood here (`widgets::MOTION`, the whole row, `bar_row()` of travel) is the fade of 120 ms with a slide of eight points now: its pins are in `strip_motion_tests.rs`, mended to the new numbers.

// MENDED to the new fact (his A1144d: «не скрывается все как в рексе»): this was `a_strip_that_hides_along_the_top_is_the_bars_row_without_it_and_comes_back_in_that_row_with_the_pointer_at_the_top_edge`, and it
// pinned the bar keeping the project's chip, the search, the menu and the name of the tab in front while the strip was away. Rex hides the whole toolbar row as one, so the whole row of the bar goes with the strip
// along the top and comes as one; the bar at the foot (his A1163a) is the same one row put at the foot, and comes and goes there as one (the tests above it).
#[gpui_kit::test]
fn a_strip_that_hides_along_the_top_takes_the_whole_row_of_the_bar_with_it_and_the_pointer_at_the_top_edge_brings_the_whole_row_back(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    let seen = all_boxes(cx, handle);
    for gone in PIECES.iter().chain(WHOLE_ROW.iter()).chain(["strip-foot", "tabs-all", "side-front-name-0"].iter()) {
        assert!(!seen.contains_key(*gone), "{gone} is not drawn while the row is away: {:?}", list::names(&seen));
    }
    assert_eq!(lights(cx, &workspace), 0.0, "the window's own buttons stand in the row and go with it");
    assert_eq!(say(cx, &workspace), "strip: at the top, hides: strip down\n");
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    assert!(up(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer));
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    assert!(!seen.contains_key("strip-foot"), "the strip along the top has no row at the foot");
    for name in PIECES.iter().chain(WHOLE_ROW.iter()) {
        let at = *seen.get(*name).unwrap_or_else(|| panic!("{name} is back in the bar's row; what is: {:?}", list::names(&seen)));
        assert!(at[1] + at[3] <= strip_row() + 0.6, "{name} {at:?} is in the bar's row");
    }
    assert!(!seen.contains_key("side-front-name-0"), "the strip is where the front tab's name was: {:?}", list::names(&seen));
    assert_eq!(lights(cx, &workspace), 1.0, "the window's own buttons come with the row");
    assert_eq!(panes_span(cx, &workspace), before, "the panes did not move for it");
    assert_eq!(say(cx, &workspace), "strip: at the top, hides: strip up (pointer)\n");
    // In the bar's row the pointer keeps it, and over the panes it is gone with the move (MENDED: it was gone 450 ms after).
    point_at(cx, handle, ALONG, IN_THE_BAR);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the pointer is in the bar's row");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "gone with the move that took the pointer over the panes");
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    for gone in PIECES.iter().chain(WHOLE_ROW.iter()).chain(["tabs-all", "side-front-name-0"].iter()) {
        assert!(!seen.contains_key(*gone), "{gone} is gone with the row: {:?}", list::names(&seen));
    }
    assert_eq!(lights(cx, &workspace), 0.0, "and so are the window's own buttons");
    assert_eq!(panes_span(cx, &workspace), before, "the panes are where they were, whether the row is there or not");
}

#[gpui_kit::test]
fn a_menu_of_the_bar_a_rename_and_a_card_of_the_sessions_hold_the_whole_row_and_it_goes_with_the_first_frame_after(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    // The one menu of the bar (`...`): it hangs from a button that is not the strip's, and while it is open the row it hangs from stays, the pointer being down in the menu.
    point_at(cx, handle, ALONG, AT_THE_TOP);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_more_menu(list::here(900.0, IN_THE_BAR), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "the menu of the bar is open");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the menu holds the row, the pointer being away");
    let seen = all_boxes(cx, handle);
    for name in WHOLE_ROW {
        assert!(seen.contains_key(name), "{name} stays while the menu hangs from the row: {:?}", list::names(&seen));
    }
    assert_eq!(lights(cx, &workspace), 1.0, "and so do the window's own buttons");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "Escape closed the menu");
    assert!(!up(cx, &workspace), "the menu was all that held it: the row goes with the first frame after, no time begins");
    frames(cx, handle);
    assert!(!all_boxes(cx, handle).contains_key("palette"), "and nothing of the row is drawn");
    // A rename in a tab of the strip holds the whole row as it holds the strip.
    point_at(cx, handle, ALONG, AT_THE_TOP);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_rename(1, window, cx))).expect("the window is open");
    frames(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.renaming.is_some()), "a name is being typed");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace) && all_boxes(cx, handle).contains_key("palette"), "a rename holds the whole row, the pointer being away");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.renaming.is_none()), "Escape ends the rename");
    assert!(!up(cx, &workspace), "the rename was all that held it: the row goes with the first frame after it");
    // The card of the Sessions hangs from the clock, which is a button of the row: it holds the row while it is up.
    point_at(cx, handle, ALONG, AT_THE_TOP);
    cx.update_window(handle, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            ws.ask_for_the_sessions();
            cx.notify();
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.sessions_card_open()), "the card of the Sessions is up");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the card hangs from the clock of the row and holds it");
}

#[gpui_kit::test]
fn hidden_hides_the_whole_row_until_the_key_of_the_list_and_the_pointer_at_the_top_edge_brings_nothing(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Hidden);
    let seen = all_boxes(cx, handle);
    for gone in PIECES.iter().chain(WHOLE_ROW.iter()) {
        assert!(!seen.contains_key(*gone), "{gone} is not drawn while the row is hidden: {:?}", list::names(&seen));
    }
    assert_eq!(lights(cx, &workspace), 0.0, "the window's own buttons are away with it");
    point_at(cx, handle, ALONG, AT_THE_TOP);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "with hidden the pointer at the edge brings nothing");
    assert!(!all_boxes(cx, handle).contains_key("palette"));
    let item = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.dispatch_action(Box::new(ToggleTabList), cx);
        })
        .expect("the window is open");
        settle(cx);
        draw(cx, handle);
    };
    item(cx);
    assert!(up(cx, &workspace), "the key of the list's button brings it");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand), "a hand asked");
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    for name in PIECES.iter().chain(WHOLE_ROW.iter()) {
        assert!(seen.contains_key(*name), "{name} is there when the key brought the row: {:?}", list::names(&seen));
    }
    assert_eq!(lights(cx, &workspace), 1.0);
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 2000);
    assert!(up(cx, &workspace), "a row that a hand asked for does not go with the pointer");
    item(cx);
    assert!(!up(cx, &workspace), "the same key puts it away");
    frames(cx, handle);
    assert!(!all_boxes(cx, handle).contains_key("palette") && lights(cx, &workspace) == 0.0);
}

#[gpui_kit::test]
fn the_whole_row_comes_and_goes_as_one_move_of_120_ms_the_window_buttons_clear_as_the_row_is_and_the_row_standing_eight_points_high_for_what_is_missing(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    pass(cx, handle, 120);
    assert_eq!(read(cx, &workspace, |ws| ws.strip_out()), 1.0, "whole at the end of its 120 ms");
    let rest = spot(cx, handle, "palette")[1];
    // Out again with the key: half way out the row is where the ease-in puts it, the window's own buttons are as clear as the row, and the row stands the rest of the eight points high.
    type_key(cx, handle, "escape");
    pass(cx, handle, 60);
    let half = read(cx, &workspace, |ws| ws.strip_out());
    assert!(half > 0.5 && half < 1.0, "the ease-in lingers: more than half of the row is still there at half the time: {half}");
    assert!((lights(cx, &workspace) - half).abs() < 1e-3, "the window's own buttons are as clear as the row is: {} of {half}", lights(cx, &workspace));
    let y = spot(cx, handle, "palette")[1];
    let missing = crate::design::STRIP_SLIDE * (1.0 - half);
    assert!((y - (rest - missing)).abs() <= 0.6, "{missing} of the eight points still to slide up: the search is at {y}, at rest {rest}");
    assert_eq!(panes_span(cx, &workspace), before, "the panes do not move while the row goes");
    pass(cx, handle, 60);
    assert!(!all_boxes(cx, handle).contains_key("palette"), "gone at the end of its 120 ms");
    assert_eq!(lights(cx, &workspace), 0.0);
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn the_strip_along_the_top_is_brought_from_the_gutter_above_the_cards_and_kept_by_its_row_and_the_margin_in_each_look_and_the_foot_brings_nothing(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1151a, rule 8; this was `the_band_of_the_strip_along_the_top_is_as_deep_as_its_row...`, which had the row bring the bar from every point of it): the bar comes over the heads of the
    // first cards now, which stand in the row it has, so the pointer brings it from the gutter above them (`strip_bring_depth`) and not from anywhere in the row, where a close button and a menu of a head are. What
    // keeps a bar that is up is as it was: its own row (46 points in the comfortable look, 40 in the compact one) and the twelve past it.
    let _restore = Restore;
    for style in [PaneStyle::Comfortable, PaneStyle::Compact] {
        crate::design::set_pane_style(style);
        let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
        let row = strip_row();
        assert_eq!(row, if style == PaneStyle::Compact { 40.0 } else { 46.0 }, "the strip's row in the {style:?} look");
        for (x, y, comes) in [
            (ALONG, GUTTER - 0.1, true),
            (ALONG, 0.0, true),
            (0.0, 2.0, true),
            (999.0, 2.0, true),
            (ALONG, GUTTER, false),
            (ALONG, IN_THE_BAR, false),
            (ALONG, row - 0.1, false),
            (ALONG, row, false),
            (ALONG, row + crate::design::STRIP_MARGIN, false),
            (ALONG, WINDOW_HEIGHT - 2.0, false),
            (2.0, OVER_THE_PANES, false),
        ] {
            point_at(cx, handle, ALONG, OVER_THE_PANES);
            pass(cx, handle, 500);
            assert!(!up(cx, &workspace), "the strip is down before ({x}, {y})");
            point_at(cx, handle, x, y);
            assert_eq!(up(cx, &workspace), comes, "{style:?}: the pointer at ({x}, {y}), the gutter that brings it being {GUTTER} deep");
        }
        for (y, keeps) in [(IN_THE_BAR, true), (row - 0.1, true), (row, true), (row + crate::design::STRIP_MARGIN - 0.1, true), (row + crate::design::STRIP_MARGIN, false)] {
            point_at(cx, handle, ALONG, OVER_THE_PANES);
            pass(cx, handle, 500);
            point_at(cx, handle, ALONG, AT_THE_TOP);
            assert!(up(cx, &workspace), "the gutter brought it");
            point_at(cx, handle, ALONG, y);
            assert_eq!(up(cx, &workspace), keeps, "{style:?}: a strip that is up and the pointer gone down to {y}: its row is {row} deep and the margin past it twelve");
        }
    }
}

#[gpui_kit::test]
fn a_strip_that_is_moved_to_the_other_edge_while_it_is_up_lets_go_and_comes_at_the_new_one(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace));
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Auto);
    assert!(!up(cx, &workspace), "what the old edge had is let go");
    assert!(spots(cx, handle, "strip-foot").is_empty() && spots(cx, handle, "tab-strip").is_empty(), "and nothing is drawn of it");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    assert!(up(cx, &workspace), "the top edge brings it now");
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Never);
    assert!(!up(cx, &workspace), "the setting off lets it go, and the strip is in the bar to stay");
    assert!(spots(cx, handle, "tab-strip").contains_key("tab-strip"));
    assert_eq!(say(cx, &workspace), "", "a strip in the bar that never hides says nothing, as before the key");
}

#[gpui_kit::test]
fn the_list_of_vertical_tabs_that_hides_is_not_touched_and_its_window_has_no_strip_to_bring(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Vertical, StripAt::Bottom, TabsHide::Auto);
    assert!(!read(cx, &workspace, |ws| ws.strip_hides()), "with the list there is no strip to hide");
    assert!(edit(cx, &workspace, |ws, cx| ws.strip_ears(cx).is_none()), "and nothing listens for one");
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    pass(cx, handle, 100);
    assert!(!up(cx, &workspace) && spots(cx, handle, "strip-foot").is_empty(), "the bottom edge brings nothing with the list");
    point_at(cx, handle, ALONG, AT_THE_TOP);
    assert!(!up(cx, &workspace), "nor does the top one");
    // The list's own drawer is where it was: at the left edge.
    assert!(!list::up(cx, &workspace));
    point_at(cx, handle, list::AT_THE_EDGE, list::MIDDLE);
    assert!(list::up(cx, &workspace), "the pointer at the left edge brings the list's drawer, as before");
    assert!(!up(cx, &workspace), "and not the strip");
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("tabs-drawer") && !seen.contains_key("strip-foot"), "{:?}", list::names(&seen));
}

#[gpui_kit::test]
fn the_commands_that_hide_the_list_hide_the_strip_too_and_the_one_for_the_place_writes_the_one_key(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    let picks = list::listen(cx, &workspace);
    let (hide, always, place) = (Command::HideTabListUntilNeeded, Command::AlwaysShowTabList, Command::TabsStripAt);
    assert!(offered(cx, &workspace, hide) && !offered(cx, &workspace, always), "a strip that stays can be told to hide");
    assert!(offered(cx, &workspace, place), "the strip can be put at the other edge from the palette");
    run(cx, handle, &workspace, hide);
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Auto)], "one word for the file: the key of the list, read for the strip");
    picks.borrow_mut().clear();
    run(cx, handle, &workspace, place);
    assert_eq!(*picks.borrow(), [Pick::StripAt(StripAt::Bottom)], "from the top it goes to the bottom, and nothing else is written");
    picks.borrow_mut().clear();
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Auto);
    assert!(offered(cx, &workspace, always) && !offered(cx, &workspace, hide), "a strip that hides can be told to stay");
    let title = cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(place)).map(|entry| entry.title));
    assert_eq!(title.as_deref(), Some("Put the tabs at the top"), "at the bottom the command says where it goes now");
    run(cx, handle, &workspace, place);
    assert_eq!(*picks.borrow(), [Pick::StripAt(StripAt::Top)]);
    // With the list of the vertical tabs there is no strip to put anywhere.
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Never);
    list::set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    assert!(!offered(cx, &workspace, place), "the list has no strip");
}
