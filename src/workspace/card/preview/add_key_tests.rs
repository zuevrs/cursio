//! ⌘L in the file that is read (`fix180_thread_quality` t5, b509): the key of the button `Add to prompt` in its head, pressed through the window's own
//! dispatch with the real keys bound. It does what the button does and no more: the file, or the lines that are picked, go on the line of the Thread that asked
//! for it and nothing is sent, and the file is put away. With no file open the key is nobody's, and a Thread's field keeps the keys that it always had.
//! The panes are stand-ins (a closed session, nothing is spawned); a pane is a Thread when it has heard a conversation.

use super::*;
use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The folder that the stand-in tree is of.
const ROOT: &str = "/tmp/add-key-tests";

/// What a program that began a conversation would have told.
fn conversation(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("{ROOT}/{pane}"), ready: true, session: Some(format!("add-key-{pane}")) },
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window with one tab of one Thread (pane 2), the real keys bound, and a stand-in tree of `ROOT` for the files.
fn open(cx: &mut TestAppContext) -> Opened {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[2], "one", window, cx);
        ws.active = 0;
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT)));
        ws.focus_current(window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(2), cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// The window after a step: it is drawn twice.
fn frames(cx: &mut TestAppContext, opened: &Opened) {
    cx.update_window(opened.1, |_, window, cx| {
        crate::widgets::advance_clock(Duration::from_millis(300));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The file `name` of the tree, asked for by the Thread of pane 2, and the frames after it.
fn read(cx: &mut TestAppContext, opened: &Opened, name: &str) {
    let name = name.to_string();
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            ws.tabs[0].focused = 2;
            let root = ws.files.tree.as_ref().map_or_else(|| PathBuf::from(ROOT), |tree| tree.root().to_path_buf());
            ws.preview_open(&root.join(&name), window, cx);
        })
    })
    .unwrap();
    frames(cx, opened);
}

/// A key as a person presses it, through the window's own dispatch, and the frames after it.
fn press(cx: &mut TestAppContext, opened: &Opened, keys: &str) {
    cx.update_window(opened.1, |_, window, cx| window.press(keys, cx)).expect("the window is open");
    cx.run_until_parked();
    frames(cx, opened);
}

fn draft(cx: &mut TestAppContext, opened: &Opened) -> String {
    opened.2.read_with(cx, |ws, cx| ws.panes[&2].chat.as_ref().expect("a Thread").read(cx).draft(cx))
}

#[gpui_kit::test]
fn command_l_in_the_file_that_is_read_adds_it_to_the_line_of_the_thread_that_asked_as_the_button_does(cx: &mut TestAppContext) {
    let opened = open(cx);
    read(cx, &opened, "a.rs");
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "the file is open");
    assert!(draft(cx, &opened).is_empty(), "nothing is on the line yet");
    press(cx, &opened, "cmd-l");
    let said = draft(cx, &opened);
    assert!(said.contains("a.rs"), "the file's name is on the line of the Thread that asked: {said:?}");
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()), "the words went and the file is put away, as the button does it");
}

#[gpui_kit::test]
fn command_l_with_no_file_open_adds_nothing_and_leaves_the_threads_keys_as_they_were(cx: &mut TestAppContext) {
    let opened = open(cx);
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()));
    press(cx, &opened, "cmd-l");
    assert!(draft(cx, &opened).is_empty(), "no bar, no file: the key is bound for neither and does nothing");
}
