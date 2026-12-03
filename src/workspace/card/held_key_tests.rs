//! A key that is held repeats, and a repeat is nobody's second press (`is_held`): Enter on the line `More sessions` of the Sessions list lists a batch of rows, and the ring then stands on the
//! first row that came, so every repeat of that same Enter went back to that session and opened it in a tab of its own.

use super::session_archive_tests::{panel, past, settle};
use super::session_keys_tests::focus_the_list;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Thirty sessions, newest first: twelve show before `More sessions`. Each test names its own, for the marks file of a test run is one for the whole process.
fn thirty() -> Vec<sessions::Past> {
    (0..30).map(|n| past(&format!("held-{n}"), &format!("Session number {n:02}"), 10 + n)).collect()
}

/// How many rows of the sessions that are over the list has now, as the keys walk them.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let root = ws.sessions_root().expect("the panel is of a folder");
            ws.shown_earlier_rows(&root, cx).len()
        })
    })
}

/// One key-down as a held key sends it: every one after the first has `is_held`.
fn key_down(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str, is_held: bool) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke, is_held, prefer_character_input: false }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn an_enter_that_is_held_on_more_sessions_lists_one_batch_and_opens_nothing_at_its_repeats(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, thirty());
    settle(cx, handle);
    assert_eq!(listed(cx, &view), 12, "twelve show at first");
    focus_the_list(cx, handle, &view);
    // The ring is on the line under the last row, which is the first stop after the sessions.
    cx.update(|cx| view.update(cx, |ws, _| ws.files.card.session_pick = 12));
    let tabs = cx.update(|cx| view.read(cx).tabs.len());
    // The folder of these sessions is not on the disk, so a session that is opened says that it is not there, and that line is how an opening is seen here.
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    key_down(cx, handle, "enter", false);
    assert_eq!(listed(cx, &view), 20, "the press lists a batch of eight");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), tabs, "and opens no session");
    assert!(told.borrow().is_empty(), "nor tries to: {:?}", told.borrow());
    // The key stays down: the repeats come behind the press, with the ring on the first row that came, and a repeat is nobody's second press.
    key_down(cx, handle, "enter", true);
    key_down(cx, handle, "enter", true);
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), tabs, "a repeat opened no session");
    assert!(told.borrow().is_empty(), "and none tried to be opened: {:?}", told.borrow());
    assert_eq!(listed(cx, &view), 20, "and listed no more rows");
}
