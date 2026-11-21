//! The third word of `tabs_hide`, `hidden` (`tabs_hidden.rs`, his A1046b), in windows of GPUI's test platform with stand-in panes. The tabs hide as they do with `auto` (the list is not in the layout, the strip is not
//! drawn) and the pointer is taken out of it: a pointer at the edge does nothing, so the palette's `Reveal the tabs`, the View menu's `Show or Hide Tab List`, F6 (for the list) and the swipe (for the list) are the hands
//! that bring the tabs, and what a hand brings stays until Escape or a press in a pane puts it away. The words `never` and `auto` are pinned where they were (`sidebar_hide_tests.rs`, `strip_hide_tests.rs`); time in
//! these tests is the test's (`sidebar_hide_tests::pass`, `settle`), never the wall's.

use super::popover_kit::spots;
use super::sidebar_hide_tests::{
    AT_THE_EDGE, GUTTER, MIDDLE, OVER_THE_PANES, cause, draw, edit, listen, names, offered, open, open_with, pass, point_at, read, run, set_config, settle, type_key, up,
};
use super::strip_bottom_tests::{WINDOW_HEIGHT, all_boxes, frames, set_place, strip_scene};
use super::*;
use crate::config::{SidebarSwipe, StripAt, TabsHide, TabsLayout, TabsSide};
use crate::sidebar::hide::Cause;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Where the pointer rests to bring the strip at the foot (inside the edge of six points) and the strip along the top, and a place along the window.
const AT_THE_FOOT: f32 = WINDOW_HEIGHT - 2.0;
const AT_THE_TOP: f32 = 2.0;
const ALONG: f32 = 500.0;

/// What the strip is made of: in the row when it is drawn, in none when it is not.
const PIECES: [&str; 7] = ["tab-strip", "tab-0", "tab-1", "tab-2", "new-tab", "strip-free", "strip-foot"];

/// Where the first pane begins across the window, as the last frame laid it out.
fn panes_begin(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.layout.panes.first().map(|(_, rect)| rect.x)).expect("a pane is laid out")
}

/// Whether the strip is on show, and what brought it.
fn strip_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

fn strip_cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.strip.drawer.cause())
}

/// The View menu's line `Show or Hide Tab List`, as the menu sends it: the action reaches the window with the front pane in focus.
fn view_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(ToggleTabList), cx);
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

fn names_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    names(&spots(cx, handle, "")).into_iter().map(String::from).collect()
}

#[gpui_kit::test]
fn a_list_that_is_hidden_is_not_drawn_at_rest_and_is_the_picture_that_on_hover_has_at_rest(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Hidden);
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 0.0, "the layout has no column");
    assert_eq!(panes_begin(cx, &workspace), GUTTER, "the panes have the room that the list had");
    let seen = spots(cx, handle, "");
    for gone in ["sidebar", "side-list", "tab-strip", "tabs-layout", "tabs-drawer", "tabs-hide-mark"] {
        assert!(!seen.contains_key(gone), "{gone} is not drawn while the tabs are hidden and nothing waits: {:?}", names(&seen));
    }
    assert!(seen.contains_key("tabs-list"), "the bar keeps its list button, which is a hand: {:?}", names(&seen));
    assert!(!up(cx, &workspace), "nothing brought it");
    let hidden = names_of(cx, handle);
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    draw(cx, handle);
    assert_eq!(names_of(cx, handle), hidden, "at rest `hidden` is drawn as `On hover` is: what the third word takes away is the pointer and nothing else");
    // And the list in the layout, which is `Always`, is not touched by any of it.
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    draw(cx, handle);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("side-list") && !seen.contains_key("tabs-list"), "{:?}", names(&seen));
}

#[gpui_kit::test]
fn the_pointer_at_the_edge_of_a_list_that_is_hidden_brings_nothing_at_the_left_or_at_the_right(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Hidden);
    draw(cx, handle);
    for (x, y) in [(AT_THE_EDGE, MIDDLE), (0.0, MIDDLE), (3.0, 690.0), (5.9, 200.0)] {
        point_at(cx, handle, OVER_THE_PANES, MIDDLE);
        pass(cx, handle, 500);
        point_at(cx, handle, x, y);
        pass(cx, handle, 500);
        assert!(!up(cx, &workspace), "the pointer at ({x}, {y}) brings nothing");
    }
    assert!(!spots(cx, handle, "").contains_key("tabs-drawer"), "and no drawer is drawn");
    // The same pointer at the same place brings the drawer with `On hover`: the word is what is different.
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 500);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "with `On hover` the pointer at the edge brings it");
    // The list at the right edge hears its own edge, and `hidden` takes that pointer out too.
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Hidden);
    edit(cx, &workspace, |ws, cx| {
        let config = Config { tabs_side: TabsSide::Right, ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    draw(cx, handle);
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "the pointer is away from the drawer that `On hover` brought: it is put away");
    point_at(cx, handle, 858.0, MIDDLE);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "the pointer at the right edge brings nothing either");
}

#[gpui_kit::test]
fn reveal_the_tabs_brings_the_drawer_by_hand_and_it_stays_until_escape_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Hidden);
    assert!(offered(cx, &workspace, Command::RevealTabs), "the tabs are hidden and not on show: the palette offers the way back");
    run(cx, handle, &workspace, Command::RevealTabs);
    draw(cx, handle);
    assert!(up(cx, &workspace), "the command brings the drawer");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand), "a hand asked, so the pointer going elsewhere does not take it");
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("tabs-drawer") && seen.contains_key("side-list"), "the column of the list is in it: {:?}", names(&seen));
    assert!(!offered(cx, &workspace, Command::RevealTabs), "while they are on show there is nothing to reveal");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 2000);
    assert!(up(cx, &workspace), "a drawer that a hand asked for does not go with the pointer");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away");
    assert!(offered(cx, &workspace, Command::RevealTabs), "and the command is offered again");
    draw(cx, handle);
    assert!(!spots(cx, handle, "").contains_key("tabs-drawer"), "and nothing is drawn");
}

#[gpui_kit::test]
fn the_view_menu_and_f6_bring_a_list_that_is_hidden_and_the_menu_puts_it_away_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Hidden);
    view_menu(cx, handle, &workspace);
    assert!(up(cx, &workspace), "the View menu's `Show or Hide Tab List` brings the drawer");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand));
    view_menu(cx, handle, &workspace);
    assert!(!up(cx, &workspace), "and the same line puts it away");
    // F6 walks the areas of the window, and a list that hides is one of them: it comes round to it and brings its drawer, as it does with `On hover`.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.move_to_area(1, window, cx))).expect("the window is open");
    settle(cx);
    draw(cx, handle);
    assert!(up(cx, &workspace), "the keyboard came round to the list, and the list came with it");
}

#[gpui_kit::test]
fn a_list_that_is_hidden_listens_for_the_swipe_whatever_the_gesture_key_says(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open_with(cx, 860.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Hidden;
        config.sidebar_swipe = SidebarSwipe::Off;
    });
    assert!(cx.update(|cx| workspace.update(cx, |ws, cx| ws.swipe_ears(cx).is_some())), "the swipe is one of the hands that bring a list that is hidden, whatever the file's key says");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    assert!(cx.update(|cx| workspace.update(cx, |ws, cx| ws.swipe_ears(cx).is_none())), "with the list always shown and the key off nothing listens, as it was");
}

#[gpui_kit::test]
fn reveal_the_tabs_is_offered_only_while_the_tabs_are_hidden_and_the_older_commands_take_hidden_for_a_word_that_hides(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let reveal = Command::RevealTabs;
    assert!(!offered(cx, &workspace, reveal), "the tabs are shown: there is nothing to reveal");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!offered(cx, &workspace, reveal), "`On hover` has the pointer to bring them, and the commands that were there");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Hidden);
    assert!(offered(cx, &workspace, reveal), "hidden: the one thing to say is how they come back");
    // The two commands of `tabs_hide` that were there: they were pinned for two words, and the third is one that hides.
    assert!(offered(cx, &workspace, Command::HideTabListUntilNeeded), "`On hover` is a word to go to from `Hidden`");
    assert!(offered(cx, &workspace, Command::AlwaysShowTabList), "and `Always` is, for the tabs hide");
    let picks = listen(cx, &workspace);
    run(cx, handle, &workspace, Command::AlwaysShowTabList);
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Never)], "the one key, and the layout of the tabs is not touched");
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Hidden);
    assert!(offered(cx, &workspace, reveal), "the strip along the top has the same way back");
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Never);
    assert!(!offered(cx, &workspace, reveal), "and nothing to reveal when it is drawn");
}

#[gpui_kit::test]
fn a_strip_that_is_hidden_is_not_drawn_and_the_pointer_at_its_edge_brings_nothing_at_the_foot_or_at_the_top(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Hidden);
    let seen = all_boxes(cx, handle);
    for gone in PIECES {
        assert!(!seen.contains_key(gone), "{gone} is not drawn while the strip is hidden: {:?}", names(&seen));
    }
    assert!(!strip_up(cx, &workspace), "nothing brought it");
    point_at(cx, handle, ALONG, MIDDLE);
    pass(cx, handle, 500);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    pass(cx, handle, 500);
    assert!(!strip_up(cx, &workspace), "the pointer at the foot brings nothing");
    // The same pointer at the same edge brings the strip with `On hover`.
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Auto);
    point_at(cx, handle, ALONG, MIDDLE);
    pass(cx, handle, 500);
    point_at(cx, handle, ALONG, AT_THE_FOOT);
    assert!(strip_up(cx, &workspace), "with `On hover` it does");
    // Along the top.
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Hidden);
    point_at(cx, handle, ALONG, MIDDLE);
    pass(cx, handle, 500);
    assert!(!strip_up(cx, &workspace), "the strip that was brought by the pointer goes when the word is `hidden` and the pointer has left");
    let seen = all_boxes(cx, handle);
    assert!(!seen.contains_key("tab-strip"), "the strip along the top is not in the bar's row: {:?}", names(&seen));
    point_at(cx, handle, ALONG, AT_THE_TOP);
    pass(cx, handle, 500);
    assert!(!strip_up(cx, &workspace), "the pointer at the top edge brings nothing");
}

#[gpui_kit::test]
fn reveal_the_tabs_brings_the_strip_by_hand_and_the_view_menu_brings_it_and_puts_it_away(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Hidden);
    assert!(offered(cx, &workspace, Command::RevealTabs));
    run(cx, handle, &workspace, Command::RevealTabs);
    frames(cx, handle);
    assert!(strip_up(cx, &workspace), "the command brings the strip");
    assert_eq!(strip_cause(cx, &workspace), Some(Cause::Hand), "a hand asked");
    let seen = all_boxes(cx, handle);
    for name in ["tab-strip", "strip-foot", "tab-0", "new-tab"] {
        assert!(seen.contains_key(name), "{name} is drawn with the strip: {:?}", names(&seen));
    }
    assert!(!offered(cx, &workspace, Command::RevealTabs), "while the strip is on show there is nothing to reveal");
    point_at(cx, handle, ALONG, MIDDLE);
    pass(cx, handle, 2000);
    assert!(strip_up(cx, &workspace), "a strip that a hand asked for does not go with the pointer");
    type_key(cx, handle, "escape");
    assert!(!strip_up(cx, &workspace), "Escape puts it away");
    view_menu(cx, handle, &workspace);
    assert!(strip_up(cx, &workspace), "the View menu's line brings it");
    view_menu(cx, handle, &workspace);
    assert!(!strip_up(cx, &workspace), "and puts it away");
}
