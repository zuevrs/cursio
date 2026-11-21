//! The strip of the horizontal tabs that hides until the pointer is at its edge (`tabs_hide = "auto"` with `tabs = "horizontal"`, his A1039f: «и даже скрывать их и показывать только при наведении»), in windows of
//! GPUI's test platform with stand-in panes. It is the list's drawer (`sidebar_hide_tests.rs`) read for the strip: the same edge of six points, the same 400 ms, the same things that hold it (a menu of a tab, a
//! rename, a carried tab, the card of a tab) and the same key. The strip along the top comes back into the bar's row and the strip at the foot comes OVER the panes, which do not move for either; the bar that holds
//! the traffic lights is there all the time. Where the strip stands is `strip_bottom_tests.rs`; the time in these tests is the test's (`sidebar_hide_tests::pass`), never the wall's.

use super::popover_kit::spots;
use super::sidebar_hide_tests::{self as list, GUTTER, draw, edit, leave, motion, offered, pass, point_at, press_at, read, run, settle, type_key};
use super::strip_bottom_tests::{WINDOW_HEIGHT, all_boxes, frames, inside, panes_span, set_place, spot, strip_scene};
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use crate::palette::Choice;
use crate::sidebar::hide::{Cause, EDGE, LEAVE};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// Where the pointer rests to bring the strip at the foot (inside the edge of six points), a place in the row it then has, and the same for the strip along the top.
const AT_THE_FOOT: f32 = WINDOW_HEIGHT - 2.0;
const IN_THE_ROW_AT_THE_FOOT: f32 = WINDOW_HEIGHT - 20.0;
const AT_THE_TOP: f32 = 2.0;
const IN_THE_BAR: f32 = 22.0;
/// Across the window, and a place over the panes that is far from both edges.
const ALONG: f32 = 500.0;
const OVER_THE_PANES: f32 = 300.0;
/// The left of the row, in the rim before the first piece: a press there falls on the row itself.
const IN_THE_RIM: f32 = 3.0;

fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

fn cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.strip.drawer.cause())
}

/// The strip's pieces: what is in the row when it is drawn and in none when it is not.
const PIECES: [&str; 6] = ["tab-strip", "tab-0", "tab-1", "tab-2", "new-tab", "strip-free"];

/// What the bar keeps whatever the strip does: the project, the search and the menu.
const OF_THE_BAR: [&str; 3] = ["strip-scope-chip", "palette", "bar-more"];

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).describe_sidebar(cx))
}

#[gpui_kit::test]
fn a_strip_that_hides_at_the_foot_is_not_drawn_and_the_panes_have_the_room_it_had(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let seen = all_boxes(cx, handle);
    for gone in PIECES.iter().chain(["strip-foot"].iter()) {
        assert!(!seen.contains_key(*gone), "{gone} is not drawn while the strip is hidden: {:?}", list::names(&seen));
    }
    assert!(!up(cx, &workspace), "nothing brought it");
    // The bar keeps the project, the search and the menu, and says which tab is in front, with the door to the others, where the strip was.
    for name in OF_THE_BAR.iter().chain(["tabs-all", "side-front-name-0"].iter()) {
        let at = *seen.get(*name).unwrap_or_else(|| panic!("{name} is in the bar; what is: {:?}", list::names(&seen)));
        assert!(at[1] + at[3] <= bar_row() + 0.6, "{name} {at:?} is in the bar's row");
    }
    let (_, bottom) = panes_span(cx, &workspace);
    assert!((bottom - (WINDOW_HEIGHT - GUTTER)).abs() <= 0.6, "the panes go down to the window's gutter: they end at {bottom}");
    assert_eq!(say(cx, &workspace), "strip: at the bottom, hides: strip down\n");
}

#[gpui_kit::test]
fn the_pointer_at_the_bottom_edge_brings_the_strip_over_panes_that_do_not_move_and_it_goes_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer), "the pointer brought it, so the pointer going away takes it");
    frames(cx, handle);
    // The row is the last `bar_row()` of the window, as wide as the window, and all that the strip is made of stands in it.
    let foot = spot(cx, handle, "strip-foot");
    let bar = bar_row();
    assert!(foot[0].abs() <= 0.6 && (foot[2] - 1000.0).abs() <= 0.6 && (foot[1] - (WINDOW_HEIGHT - bar)).abs() <= 0.6 && (foot[3] - bar).abs() <= 0.6, "the foot of the window: {foot:?}");
    for name in PIECES {
        let at = spot(cx, handle, name);
        assert!(inside(at, foot), "{name} {at:?} is in the row {foot:?}");
    }
    assert_eq!(panes_span(cx, &workspace), before, "the panes did not move for it");
    assert_eq!(say(cx, &workspace), "strip: at the bottom, hides: strip up (pointer)\n");
    // It is gone 400 ms after the pointer has left it.
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace), "300 ms after the pointer left: not yet");
    pass(cx, handle, 150);
    assert!(!up(cx, &workspace), "450 ms after: gone");
    frames(cx, handle);
    assert!(spots(cx, handle, "strip-foot").is_empty() && spots(cx, handle, "tab-strip").is_empty(), "and not drawn");
    assert_eq!(panes_span(cx, &workspace), before);
}

#[gpui_kit::test]
fn the_edge_of_the_strip_is_six_points_along_the_whole_bottom_and_the_row_it_has_is_not_an_edge(cx: &mut TestAppContext) {
    assert_eq!(EDGE, 6.0, "the list's own margin, read for the strip");
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    for (x, y, comes) in [
        (ALONG, WINDOW_HEIGHT - 5.9, true),
        (ALONG, WINDOW_HEIGHT - EDGE, false),
        (ALONG, WINDOW_HEIGHT, true),
        (0.0, WINDOW_HEIGHT - 2.0, true),
        (999.0, WINDOW_HEIGHT - 2.0, true),
        (ALONG, WINDOW_HEIGHT - bar_row() + 1.0, false),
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
fn the_strip_stays_while_the_pointer_is_in_its_row_and_a_pointer_that_comes_back_in_time_keeps_it(cx: &mut TestAppContext) {
    assert_eq!(LEAVE, Duration::from_millis(400));
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    point_at(cx, handle, ALONG, IN_THE_ROW_AT_THE_FOOT);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the pointer is in it: it stays for as long as that is");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace));
    // Back in the row in time: the count begins again when it leaves again.
    point_at(cx, handle, ALONG, IN_THE_ROW_AT_THE_FOOT);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace));
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace), "the count began again when it left again");
    // The pointer going out of the window is leaving as well, here through the foot.
    leave(cx, handle, ALONG, WINDOW_HEIGHT - 1.0);
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace), "out of the window for 400 ms");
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
    // The pointer was in the row and not at the edge, so nothing holds the strip down: it comes again when the pointer is at the edge.
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace), "the pointer was not at the edge when it was sent away");
    // Sent away with the pointer at the edge, it does not come back until the pointer has left the edge.
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away at the edge too");
    point_at(cx, handle, ALONG, AT_THE_FOOT - 1.0);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "the pointer is still at the edge it was sent away from");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(up(cx, &workspace), "it has left the edge once: the strip comes again");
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
    assert!(up(cx, &workspace), "and it was the menu's: the strip is still up");
    pass(cx, handle, 100);
    assert!(up(cx, &workspace), "the 400 ms begin when the menu is gone");
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace));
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
    assert!(up(cx, &workspace), "and it was the rename's: the strip is still up");
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace), "400 ms after the rename has gone it goes too");
}

#[gpui_kit::test]
fn the_strip_glides_in_from_the_bottom_edge_over_200_ms_and_out_again_and_the_panes_do_not_move(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let before = panes_span(cx, &workspace);
    let rest = WINDOW_HEIGHT - bar_row();
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    // The first frames after the ask show next to nothing of it (the clock is the test's: it adds no time).
    draw(cx, handle);
    let first = spots(cx, handle, "strip-foot").get("strip-foot").map(|foot| foot[1]);
    assert!(first.is_none_or(|y| y >= WINDOW_HEIGHT - 0.1 * bar_row()), "the glide has hardly begun to show anything: {first:?}");
    pass(cx, handle, 100);
    let y = spot(cx, handle, "strip-foot")[1];
    assert!(y > rest + 0.5 && y < WINDOW_HEIGHT, "half way up: {y} between {rest} and {WINDOW_HEIGHT}");
    pass(cx, handle, 150);
    assert!((spot(cx, handle, "strip-foot")[1] - rest).abs() <= 0.6, "all the way up");
    assert_eq!(panes_span(cx, &workspace), before, "the panes did not move for it");
    type_key(cx, handle, "escape");
    pass(cx, handle, 100);
    let y = spot(cx, handle, "strip-foot")[1];
    assert!(y > rest + 0.5 && y < WINDOW_HEIGHT, "half way down: {y}");
    pass(cx, handle, 150);
    assert!(spots(cx, handle, "strip-foot").is_empty(), "gone");
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn a_strip_that_hides_along_the_top_is_the_bars_row_without_it_and_comes_back_in_that_row_with_the_pointer_at_the_top_edge(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    let seen = all_boxes(cx, handle);
    for gone in PIECES.iter().chain(["strip-foot"].iter()) {
        assert!(!seen.contains_key(*gone), "{gone} is not drawn while the strip is hidden: {:?}", list::names(&seen));
    }
    for name in OF_THE_BAR.iter().chain(["tabs-all", "side-front-name-0"].iter()) {
        let at = *seen.get(*name).unwrap_or_else(|| panic!("{name} is in the bar; what is: {:?}", list::names(&seen)));
        assert!(at[1] + at[3] <= bar_row() + 0.6, "{name} {at:?} is in the bar's row");
    }
    assert_eq!(say(cx, &workspace), "strip: at the top, hides: strip down\n");
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    assert!(up(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer));
    frames(cx, handle);
    let seen = all_boxes(cx, handle);
    assert!(!seen.contains_key("strip-foot"), "the strip along the top has no row at the foot");
    for name in PIECES {
        let at = *seen.get(name).unwrap_or_else(|| panic!("{name} is back in the bar's row; what is: {:?}", list::names(&seen)));
        assert!(at[1] + at[3] <= bar_row() + 0.6, "{name} {at:?} is in the bar's row");
    }
    for name in OF_THE_BAR {
        assert!(seen.contains_key(name), "{name} stays: the bar keeps what is its own while the strip is back");
    }
    assert!(!seen.contains_key("side-front-name-0"), "the strip is where the front tab's name was: {:?}", list::names(&seen));
    assert_eq!(panes_span(cx, &workspace), before, "the panes did not move for it");
    assert_eq!(say(cx, &workspace), "strip: at the top, hides: strip up (pointer)\n");
    // In the bar's row the pointer keeps it, and over the panes it is gone after 400 ms.
    point_at(cx, handle, ALONG, IN_THE_BAR);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the pointer is in the bar's row");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace));
    frames(cx, handle);
    assert!(spots(cx, handle, "tab-strip").is_empty(), "and the bar names the tab in front again");
    assert!(spots(cx, handle, "side-front-name-0").contains_key("side-front-name-0"));
}

#[gpui_kit::test]
fn the_top_edge_is_six_points_and_the_bottom_edge_does_nothing_for_a_strip_along_the_top(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    for (x, y, comes) in [
        (ALONG, 5.9, true),
        (ALONG, EDGE, false),
        (ALONG, 0.0, true),
        (0.0, 2.0, true),
        (999.0, 2.0, true),
        (ALONG, IN_THE_BAR, false),
        (ALONG, WINDOW_HEIGHT - 2.0, false),
        (2.0, OVER_THE_PANES, false),
    ] {
        point_at(cx, handle, ALONG, OVER_THE_PANES);
        pass(cx, handle, 500);
        assert!(!up(cx, &workspace), "the strip is down before ({x}, {y})");
        point_at(cx, handle, x, y);
        assert_eq!(up(cx, &workspace), comes, "the pointer at ({x}, {y})");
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
