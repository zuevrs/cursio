//! What the window asks of a person's folders when it writes its layout: which of the folders that carry a lock, a colour or the strip's scope are gone. The layout is written from the thread that draws the window, so
//! the folders are asked together, on a thread of their own, and waited for only a blink (`stuck_disk::dirs_among`): a folder on a mount that does not answer is not known to be gone, and what the window kept for it
//! stays for this write. The stand-in for such a folder is a question that is out for the place that the look asks under and does not come back; the folders are real ones that a window that read them all the same (as it did)
//! would have answered at once, so that window is the one that fails.

use super::*;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

/// A folder of this test's own, with a project in it that is there and one that is not: the look at them is asked under the outer folder.
fn two_projects(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let outer = crate::testkit::scratch::fresh(name);
    let (there, gone) = (outer.join("there"), outer.join("gone"));
    std::fs::create_dir_all(&there).unwrap();
    (outer, there, gone)
}

#[gpui_kit::test]
fn a_lock_on_a_folder_that_is_gone_is_let_go_when_the_folders_answer_and_kept_while_they_do_not(cx: &mut TestAppContext) {
    let (outer, there, gone) = two_projects("layout-locks");
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    view.update(cx, |ws, _| {
        ws.locked.insert(there.clone());
        ws.locked.insert(gone.clone());
    });
    let place = place_of("layout", &outer);
    let release = hold_out(&place);
    view.update(cx, |ws, _| ws.drop_gone_locks());
    view.read_with(cx, |ws, _| assert!(ws.locked.contains(&gone) && ws.locked.contains(&there), "a folder that does not answer is not known to be gone: both locks stay"));
    release.send(()).unwrap();
    until_back(&place);
    view.update(cx, |ws, _| ws.drop_gone_locks());
    view.read_with(cx, |ws, _| assert!(ws.locked.contains(&there) && !ws.locked.contains(&gone), "the folders answered: the lock of the one that is gone is let go"));
}

#[gpui_kit::test]
fn a_colour_of_a_folder_that_is_gone_is_let_go_when_the_folders_answer_and_kept_while_they_do_not(cx: &mut TestAppContext) {
    let (outer, there, gone) = two_projects("layout-colours");
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    view.update(cx, |ws, _| {
        ws.colours.set(there.clone(), Some(0));
        ws.colours.set(gone.clone(), Some(1));
    });
    let place = place_of("layout", &outer);
    let release = hold_out(&place);
    view.update(cx, |ws, _| ws.drop_gone_colours());
    view.read_with(cx, |ws, _| assert_eq!(ws.colours.len(), 2, "a folder that does not answer is not known to be gone: both colours stay"));
    release.send(()).unwrap();
    until_back(&place);
    view.update(cx, |ws, _| ws.drop_gone_colours());
    view.read_with(cx, |ws, _| {
        assert_eq!(ws.colours.get(&there), Some(0));
        assert_eq!(ws.colours.get(&gone), None, "the folders answered: the colour of the one that is gone is let go");
    });
}

#[gpui_kit::test]
fn the_scope_of_the_strip_on_a_folder_that_is_gone_is_let_go_when_the_folder_answers_and_kept_while_it_does_not(cx: &mut TestAppContext) {
    let (outer, _there, gone) = two_projects("layout-scope");
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    view.update(cx, |ws, _| ws.strip_scope = Some(gone.clone()));
    let place = place_of("layout", &outer);
    let release = hold_out(&place);
    view.update(cx, |ws, _| ws.drop_gone_scope());
    view.read_with(cx, |ws, _| assert_eq!(ws.strip_scope.as_deref(), Some(gone.as_path()), "a folder that does not answer is not known to be gone: the scope stays"));
    release.send(()).unwrap();
    until_back(&place);
    view.update(cx, |ws, _| ws.drop_gone_scope());
    view.read_with(cx, |ws, _| assert_eq!(ws.strip_scope, None, "the folder answered: the scope of a folder that is gone is every project again"));
}
