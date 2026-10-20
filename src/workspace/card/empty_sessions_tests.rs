//! What the Sessions panel puts over its rows: no word over a list that has nothing in it, and, since the flat list
//! (build4_left_sidebar), none over a list that has sessions either: its first row is the first thing in it (`session_rows.rs`).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{drawn, window};
use gpui_kit::TestAppContext;

/// A panel on a folder whose sessions were read: `list` is what was found there.
fn read(ws: &mut Workspace, list: Vec<sessions::Past>) {
    let root = PathBuf::from("/tmp/sessions-panel-headings");
    ws.found.clear();
    ws.files.tree = Some(files::Tree::far(root.clone()));
    ws.files.sessions.open = true;
    ws.files.card.set_test_earlier(root, list);
}

/// A session of Claude Code that was last at work long ago, whatever the clock says.
fn old_session(root: &str) -> sessions::Past {
    sessions::Past {
        product: sessions::Product::Claude,
        id: "an-old-one".into(),
        title: "Fix the build".into(),
        cwd: PathBuf::from(root),
        at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000),
        file: None,
        named: false,
        archived: false,
    }
}

#[gpui_kit::test]
fn an_empty_sessions_panel_has_no_heading(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        read(&mut ws, Vec::new());
        ws
    });
    let empty = drawn(cx, handle, "state-sessions-empty");
    assert!(!empty.is_empty(), "the panel says that it has no sessions; what it drew: {empty:?}");
    let headings = drawn(cx, handle, "sessions-heading-");
    assert!(headings.is_empty(), "no word may stand over an empty list, as 'Earlier' did; headings drawn: {headings:?}");
}

#[gpui_kit::test]
fn a_sessions_panel_with_sessions_has_no_word_over_them(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        read(&mut ws, vec![old_session("/tmp/sessions-panel-headings")]);
        ws
    });
    // the flat list (build4_left_sidebar): the day words (`Older` here) and `Earlier` are gone, each row says its own age.
    let headings = drawn(cx, handle, "sessions-heading-");
    assert!(headings.is_empty(), "a list of sessions is one run of rows with no word over any part of it; headings drawn: {headings:?}");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "the session is the first thing in the list");
    assert!(drawn(cx, handle, "state-sessions-empty").is_empty(), "a panel with a session is not an empty one");
}
