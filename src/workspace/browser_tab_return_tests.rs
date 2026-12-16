//! A tab of the Browser that was taken out into a window of its own and comes back (`agent_window.rs`): what the window made while the tab was out is as it was made, the tab takes the place that
//! it stood at and no pane's, and it is the Browser again with the pane number that it had. The windows are stand-ins over a session of the test that keeps no pane; nothing is spawned and no
//! page is made (the pictures of the agent's browser are what the file asks for).

use super::agent_window_move_tests::{move_it, press_the_red_button, seat_of, tab_panes};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::BrowserView;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A shell at the start of the strip.
const FIRST: PaneId = 9610;
/// The Browser, in the middle.
const BROWSER: PaneId = 9611;
/// A shell at the end.
const LAST: PaneId = 9612;
/// A shell that the window makes while the Browser is out.
const LATER: PaneId = 9613;
/// A Browser that the window makes while the other is out: it has none of its own then.
const OTHER: PaneId = 9614;

/// A window with three tabs, a shell, the Browser and a shell, the Browser's in front.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Mirror);
        tab_of(&mut ws, &[FIRST], "first", window, cx);
        tab_of(&mut ws, &[BROWSER], "browser", window, cx);
        tab_of(&mut ws, &[LAST], "last", window, cx);
        ws.active = 1;
        ws
    });
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                // The browser is being reached: the window does not look for the person's own browser, nor start one.
                ws.browser_being_reached();
                ws.make_browser(BROWSER, window, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    (guard, handle, ws)
}

/// The programs of the panes `ids`: the one entity that is the program wherever the pane is shown.
fn programs(cx: &mut TestAppContext, ws: &Entity<Workspace>, ids: &[PaneId]) -> Vec<Entity<Terminal>> {
    cx.update(|cx| ids.iter().map(|id| ws.read(cx).panes[id].terminal.clone()).collect())
}

/// How many of these windows hold the pane `id`.
fn holders(cx: &mut TestAppContext, id: PaneId, workspaces: &[&Entity<Workspace>]) -> usize {
    cx.update(|cx| workspaces.iter().filter(|workspace| workspace.read(cx).panes.contains_key(&id)).count())
}

#[gpui_kit::test]
fn a_browser_tab_that_comes_back_takes_its_own_place_and_replaces_no_pane_that_was_made_while_it_was_out(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx);
    let kept = programs(cx, &ws, &[FIRST, LAST]);
    assert!(move_it(cx, handle, &ws, BROWSER), "the tab went out");
    let (torn, away) = seat_of(cx, &ws, BROWSER);
    assert_eq!(tab_panes(cx, &ws), vec![vec![FIRST], vec![LAST]], "the tab left the strip and the others stayed");
    cx.update(|cx| assert_eq!(ws.read(cx).browser_pane(), None, "the window has no Browser while it is out"));
    // The window makes a shell and, having no Browser, a Browser of its own.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[LATER], "later", window, cx);
                tab_of(ws, &[OTHER], "other", window, cx);
                ws.make_browser(OTHER, window, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    let made = programs(cx, &ws, &[LATER, OTHER]);
    press_the_red_button(cx, torn);
    settle(cx, handle);
    assert_eq!(
        tab_panes(cx, &ws),
        vec![vec![FIRST], vec![BROWSER], vec![LAST], vec![LATER], vec![OTHER]],
        "the Browser is back between the two it stood between, and what was made while it was out is where it was made"
    );
    for id in [FIRST, BROWSER, LAST, LATER, OTHER] {
        assert_eq!(holders(cx, id, &[&ws, &away]), 1, "pane {id} is held by one window and by none other");
    }
    let ids = [FIRST, LAST, LATER, OTHER];
    let before: Vec<Entity<Terminal>> = kept.into_iter().chain(made).collect();
    let now = programs(cx, &ws, &ids);
    for ((id, before), now) in ids.iter().zip(&before).zip(&now) {
        assert_eq!(before.entity_id(), now.entity_id(), "pane {id} is the program that it was, and no pane was replaced by another");
    }
    cx.update(|cx| {
        let ws = ws.read(cx);
        for id in [FIRST, LAST, LATER] {
            assert!(ws.panes[&id].browser.is_none(), "pane {id} is no Browser");
        }
        for id in [BROWSER, OTHER] {
            assert!(ws.panes[&id].browser.is_some(), "pane {id} is a Browser");
        }
        assert_eq!(ws.browsers_saved(), vec![9611, 9614], "the layout says that both are the Browser");
        assert_eq!(ws.tabs[ws.active].focused, BROWSER, "the tab that came back is the tab in front");
        assert_eq!(ws.browser_holder(), Some(BROWSER), "and it is the Browser that is drawn");
        assert!(ws.moved.is_empty(), "nothing is out any more");
    });
}
