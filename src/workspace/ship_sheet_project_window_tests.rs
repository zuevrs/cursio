//! The sheet of a pull request is for the project it was opened for (b4853): when another project comes to the front the sheet is closed and the pane says why, and a press on Make that
//! comes before the window has seen the change makes nothing. The title, the text and the bases in the sheet were read in one project, and what Make asks for is the project in front.
//!
//! GitHub is said to be missing, so the sheet opens with no reading of git and nothing here asks for a pull request; the folders are empty ones made for the test.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::ship::SheetState;
use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const CLOSED: &str = "The pull request sheet was closed: another project is in front now.";

/// A window with one tab whose pane is in `root`, the tree of `root`, and the sheet of a pull request open over it.
fn opened_for(cx: &mut TestAppContext, root: &Path) -> Opened {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
        }
        ws.files.tree = Some(crate::files::Tree::new(root));
        ws.files.card.ship.prs.last = Some(Err(crate::gitops::Error::GhMissing));
        ws
    });
    settle(cx, handle);
    let opened = (guard, handle, view);
    with(cx, &opened, |ws, window, cx| ws.ship_open_sheet(window, cx));
    assert!(sheet_is_open(cx, &opened), "the sheet is open over the project");
    opened
}

fn with(cx: &mut TestAppContext, opened: &Opened, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| act(ws, window, cx))).expect("the window is open");
    settle(cx, *handle);
}

fn sheet_is_open(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, _| ws.files.card.ship.sheet.is_some())
}

/// What the pane in front says in its corner, and whether it is a trouble.
fn note(cx: &mut TestAppContext, opened: &Opened) -> Option<(String, bool)> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// What the window does when another project comes to the front: the pane is in its folder, and the tree of the panel is its.
fn go_to(ws: &mut Workspace, root: &Path, cx: &mut Context<Workspace>) {
    if let Some(pane) = ws.panes.get(&1) {
        pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.to_path_buf()));
    }
    ws.files.tree = Some(crate::files::Tree::new(root.to_path_buf()));
}

fn state_of(cx: &mut TestAppContext, opened: &Opened, state: SheetState) {
    opened.2.update(cx, |ws, _| ws.files.card.ship.sheet.as_mut().expect("the sheet is open").state = state);
}

#[gpui_kit::test]
fn the_sheet_of_a_pull_request_goes_when_another_project_comes_to_the_front_and_the_pane_says_why(cx: &mut TestAppContext) {
    let (a, b) = (Scratch::new("sheet-project-a"), Scratch::new("sheet-project-b"));
    let opened = opened_for(cx, a.create());
    assert_eq!(note(cx, &opened), None);
    with(cx, &opened, |ws, _, cx| go_to(ws, b.create(), cx));
    assert!(!sheet_is_open(cx, &opened), "a press on Make would have made the pull request in the project in front, with the words of the other");
    assert_eq!(note(cx, &opened), Some((CLOSED.to_string(), false)), "the pane says why the sheet went, and it is no trouble");
}

#[gpui_kit::test]
fn the_sheet_stays_while_its_project_is_in_front_and_when_the_person_comes_back_to_it_the_sheet_is_not_there_again(cx: &mut TestAppContext) {
    let (a, b) = (Scratch::new("sheet-stays-a"), Scratch::new("sheet-stays-b"));
    let opened = opened_for(cx, a.create());
    for _ in 0..3 {
        settle(cx, opened.1);
    }
    assert!(sheet_is_open(cx, &opened), "frames of the same project do not close it");
    assert_eq!(note(cx, &opened), None);
    with(cx, &opened, |ws, _, cx| go_to(ws, b.create(), cx));
    with(cx, &opened, |ws, _, cx| go_to(ws, a.create(), cx));
    assert!(!sheet_is_open(cx, &opened), "the sheet that was shut is not brought back by the way back");
}

#[gpui_kit::test]
fn a_pull_request_that_is_being_made_keeps_its_sheet_and_the_sheet_goes_once_it_has_ended_with_another_project_in_front(cx: &mut TestAppContext) {
    let (a, b) = (Scratch::new("sheet-making-a"), Scratch::new("sheet-making-b"));
    let opened = opened_for(cx, a.create());
    state_of(cx, &opened, SheetState::Making);
    with(cx, &opened, |ws, _, cx| go_to(ws, b.create(), cx));
    assert!(sheet_is_open(cx, &opened), "the pull request is made where it was asked for, whatever is in front");
    assert_eq!(note(cx, &opened), None);
    // It ended with a failure: another press on Make would have made it in the project in front.
    state_of(cx, &opened, SheetState::Failed(crate::gitops::Error::EmptyTitle));
    settle(cx, opened.1);
    assert!(!sheet_is_open(cx, &opened));
    assert_eq!(note(cx, &opened), Some((CLOSED.to_string(), false)));
}

#[gpui_kit::test]
fn a_sheet_that_has_made_its_pull_request_goes_with_the_project_without_a_word(cx: &mut TestAppContext) {
    let (a, b) = (Scratch::new("sheet-made-a"), Scratch::new("sheet-made-b"));
    let opened = opened_for(cx, a.create());
    state_of(cx, &opened, SheetState::Made("https://github.com/jane/app/pull/7".to_string()));
    with(cx, &opened, |ws, _, cx| go_to(ws, b.create(), cx));
    assert!(!sheet_is_open(cx, &opened));
    assert_eq!(note(cx, &opened), None, "nothing was lost: the pull request is made");
}

#[gpui_kit::test]
fn a_press_on_make_before_the_window_has_seen_the_other_project_makes_nothing_and_closes_the_sheet(cx: &mut TestAppContext) {
    let (a, b) = (Scratch::new("sheet-press-a"), Scratch::new("sheet-press-b"));
    let opened = opened_for(cx, a.create());
    state_of(cx, &opened, SheetState::Ready);
    // The project changes and the press comes in the same breath, with no frame between: the sheet is read for A and the folder in front is B.
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            go_to(ws, b.create(), cx);
            ws.ship_make_pr(window, cx);
            assert!(ws.files.card.ship.sheet.is_none(), "no pull request was asked for: the sheet that is not this project's is shut");
        })
    })
    .expect("the window is open");
    settle(cx, opened.1);
    assert_eq!(note(cx, &opened), Some((CLOSED.to_string(), false)));
}
