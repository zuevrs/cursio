//! A Thread whose own time is no time that a clock holds (the file of a session says a number of seconds as large as a number can be): the row of the one search is made, and the
//! way back to its Thread is gone, all the same. The row says when the MESSAGE was said, or that it is not known, and never the time of the Thread: so a message that has no time of its own
//! reads the same under a Thread of any time. (Before the row went by the message this was the first day of the clock, as it is for a session of the panel (`asked::time_of`).)

use super::*;
use crate::palette::Entry;
use crate::session_index::{Hit, Index, Record, Said, Who, Words};
use crate::sessions::Product;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use std::sync::Arc;

const ID: &str = "e0000006-bbbb-4ccc-8ddd-000000000006";

/// The hit for `lockfile` in a Thread of Claude Code, in the temporary folder, whose time is `at` seconds after 1970.
fn hit_at(at: u64) -> Hit {
    let record = Arc::new(Record {
        product: Product::Claude,
        id: ID.to_string(),
        cwd: std::env::temp_dir().to_string_lossy().into_owned(),
        title: "Release chores".to_string(),
        at,
        // A hit is only found while the file of its Thread is there.
        file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
        len: 1,
        stamp: 1,
        messages: vec![Said { who: Who::You, at: None, text: "please regenerate the lockfile".into() }],
    });
    Index::build(vec![record]).search(&Words::parse("lockfile").unwrap(), 8).hits.into_iter().next().expect("the Thread says the word")
}

#[test]
fn the_row_of_a_message_that_has_no_time_reads_the_same_under_a_thread_of_any_time_and_is_made() {
    let now = SystemTime::now();
    let at_the_start = Entry::words(&hit_at(0), now, "api");
    for at in [u64::MAX, 1 << 62, 253_402_300_800] {
        let entry = Entry::words(&hit_at(at), now, "api");
        assert_eq!(entry.detail, at_the_start.detail, "{at}");
        assert_eq!(entry.title, at_the_start.title, "{at}");
    }
}

#[gpui_kit::test]
fn a_message_whose_time_is_no_time_is_gone_back_to_all_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let hit = hit_at(u64::MAX);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                let tabs = ws.tabs.len();
                ws.open_found_words(&hit, true, false, window, cx);
                assert_eq!(ws.tabs.len(), tabs + 1, "a tab was opened for the Thread");
                let pane = ws.tabs[ws.active].focused;
                let typed = ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string();
                assert!(typed.contains(ID), "the session is what is typed into the tab: {typed}");
            })
        })
        .expect("the window is open");
}
