//! The keyboard through a walk of things that happen to a window with two tabs. A row puts the window in a state, lets a few things happen one after the other and says where the keyboard is after each,
//! in words (`Place`), never by a look; it names every step that disagrees, all together. What no stand-in can walk (a shell that runs, the page of the browser, a composition of the input method,
//! a key that is really held, the Settings window) is for a mini.

use super::keyboard_kit::{in_the_filter, palette_has_the_keyboard, two_tabs};
use super::scene_tests::{press, settle};
use super::*;
use crate::session::News;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Where the keyboard is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// In the pane with this number: its field or its screen, or a field that it draws beside its own.
    Pane(PaneId),
    /// In the field of the search (the palette).
    Search,
    /// In the filter of the Sessions.
    Filter,
    /// On a handle that the frame draws and that is none of these.
    Other,
    /// On no handle, or on one that the frame does not draw: a key pressed is heard by nothing.
    Nowhere,
}

fn place(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Place {
    if palette_has_the_keyboard(cx, handle, workspace) {
        return Place::Search;
    }
    if in_the_filter(cx, handle, workspace) {
        return Place::Filter;
    }
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        if let Some((id, _)) = ws.panes.iter().find(|(_, pane)| pane.holds_keyboard(window, cx)) {
            return Place::Pane(*id);
        }
        if window.focused(cx).is_some() && !window.context_stack().is_empty() {
            Place::Other
        } else {
            Place::Nowhere
        }
    })
    .expect("the window is open")
}

/// One thing that happens to the window.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// A key as a person presses it.
    Press(&'static str),
    /// The tab at this place of the strip is gone to, as a click on its row goes to it.
    GoToTab(usize),
    /// The shell in this pane says that it is over, with no fault.
    ShellEnds(PaneId),
    /// The server says that this pane is gone.
    ServerLetsGo(PaneId),
}

fn happen(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, step: Step) {
    match step {
        Step::Press(keys) => press(cx, handle, keys),
        Step::GoToTab(ix) => cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open"),
        Step::ShellEnds(id) => cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.pane_exited(id, 0, window, cx))).expect("the window is open"),
        Step::ServerLetsGo(id) => cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_news(News::Gone(id), window, cx))).expect("the window is open"),
    }
    settle(cx, handle);
}

/// The window of two tabs, the keyboard in the pane of the first; then the steps one after the other, and the place after each. The lines that say where the place was not the one wanted.
fn walk(cx: &mut TestAppContext, steps: &[(Step, Place)]) -> Vec<String> {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = two_tabs(cx);
    let mut wrong = Vec::new();
    let at = place(cx, handle, &workspace);
    if at != Place::Pane(1) {
        wrong.push(format!("at the start the keyboard is in {at:?}, not in the pane 1"));
    }
    for (step, wanted) in steps {
        happen(cx, handle, &workspace, *step);
        let at = place(cx, handle, &workspace);
        if at != *wanted {
            wrong.push(format!("after {step:?} the keyboard is in {at:?}, and it should be in {wanted:?}"));
        }
    }
    wrong
}

#[gpui_kit::test]
fn the_search_opened_from_a_pane_gives_the_keyboard_back_to_that_pane(cx: &mut TestAppContext) {
    let wrong = walk(cx, &[(Step::Press("cmd-shift-p"), Place::Search), (Step::Press("escape"), Place::Pane(1))]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn the_filter_keeps_the_keyboard_through_a_search_that_is_put_away_and_a_shell_that_ends_behind(cx: &mut TestAppContext) {
    let wrong = walk(
        cx,
        &[
            (Step::Press("cmd-alt-s"), Place::Filter),
            (Step::Press("cmd-shift-p"), Place::Search),
            (Step::Press("escape"), Place::Filter),
            (Step::ShellEnds(2), Place::Filter),
        ],
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn the_search_keeps_the_keyboard_while_the_server_lets_a_pane_go_and_puts_it_in_the_pane_when_it_is_put_away(cx: &mut TestAppContext) {
    let wrong = walk(cx, &[(Step::Press("cmd-shift-p"), Place::Search), (Step::ServerLetsGo(2), Place::Search), (Step::Press("escape"), Place::Pane(1))]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_tab_that_is_gone_to_has_the_keyboard_in_its_pane_and_the_search_from_there_gives_it_back_to_that_pane(cx: &mut TestAppContext) {
    let wrong = walk(
        cx,
        &[
            (Step::GoToTab(1), Place::Pane(2)),
            (Step::Press("cmd-shift-p"), Place::Search),
            (Step::Press("escape"), Place::Pane(2)),
            (Step::ShellEnds(2), Place::Pane(1)),
        ],
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_tab_that_is_gone_to_from_the_filter_takes_the_keyboard_into_its_pane(cx: &mut TestAppContext) {
    let wrong = walk(cx, &[(Step::Press("cmd-alt-s"), Place::Filter), (Step::GoToTab(1), Place::Pane(2))]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
