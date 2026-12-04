//! The rows of Recent commits under the commit box: the button at the end of a row copies the whole hash of its commit, not the seven letters the row shows, and the window says `Copied`, as the
//! row of a commit in Cursor does. Nothing here asks git: the window is given the commits it would have read.

use super::ship_depth_window_tests::with_stashes;
use super::*;
use crate::gitops::Commit;
use crate::workspace::popover_kit::{arrived, click, spots, window};
use gpui_kit::TestAppContext;
use std::{cell::RefCell, rc::Rc};

const ROOT: &str = "/tmp/ship-depth-window";
const HEAD: &str = "0123456789abcdef";
const FIRST: &str = "8f14e45fceea167a5a36dedd4bea2543d3f5a7b1";
const SECOND: &str = "c9f0f895fb98ab9159f51fd0297e236d9e1b2c4d";

fn commit(oid: &str, subject: &str) -> Commit {
    Commit { oid: oid.to_string(), short: oid.chars().take(7).collect(), subject: subject.to_string(), author: "Ana".to_string(), time: 1_700_000_000 }
}

/// The window of the stashes' fixture, with the list of the recent commits open as the menu behind the three dots opens it, and the commits that git would have said for the head it has.
fn with_recent(commits: Vec<Commit>) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    let built = with_stashes(Ok(Vec::new()));
    move |window, cx| {
        let mut ws = built(window, cx);
        let ship = &mut ws.files.card.ship;
        ship.recent_open = true;
        ship.recent = Some(ship::Recent { root: PathBuf::from(ROOT), head: Some(HEAD.to_string()), commits: Ok(commits) });
        ws
    }
}

#[gpui_kit::test]
fn the_button_of_a_recent_commit_copies_its_whole_hash_and_the_window_says_copied(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_recent(vec![commit(FIRST, "Add the login"), commit(SECOND, "Fix the loader")]));
    // What the window tells the person from here on (the shell shows it in a line at the foot).
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-recent");
    assert!(names.contains_key("ship-recent-0") && names.contains_key("ship-recent-1"), "the two rows are drawn: {names:?}");
    assert!(names.contains_key("ship-recent-copy-0") && names.contains_key("ship-recent-copy-1"), "each row has its button: {names:?}");

    click(cx, handle, "ship-recent-copy", "ship-recent-copy-1");
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(SECOND), "the whole hash of the second commit, and not the seven letters of it");
    assert_eq!(told.borrow().as_slice(), ["Copied".to_string()], "the window says once that it was copied");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.busy.is_none()), "nothing was run to do it");

    click(cx, handle, "ship-recent-copy", "ship-recent-copy-0");
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(FIRST), "and the first row's own");
}
