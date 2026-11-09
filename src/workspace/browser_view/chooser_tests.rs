//! The system's picker for the file chooser of a page (`t6` of `build97_p3_threads_browser_computers`): it opens only when the browser says that the
//! person's own press opened the chooser (`Header::FileChooser`), one at a time, and what it brings back, or nothing when it was cancelled, goes to the
//! browser as `Cmd::SetFiles`. The windows are GPUI's test platform, whose picker the test answers; nothing starts a browser.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::popover_kit as kit;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};
#[cfg(unix)]
use std::path::PathBuf;

/// A window with the browser card open on a page: what the window sends to the browser comes out of the receiver.
#[cfg(unix)]
fn open_block(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, mpsc::Receiver<Cmd>) {
    let (out_stream, _peer) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
    let (tx, rx) = mpsc::channel();
    let conn = Conn::Live(Live {
        link: Arc::new(Link::new(out_stream)),
        out: tx,
        queued: Arc::new(Mutex::new(VecDeque::new())),
        _reading: Task::ready(()),
    });
    let (guard, handle, view) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7600], "page", window, cx);
        let tab = ws.tabs[ws.active].id;
        ws.browser.conn = conn;
        ws.browser.at = At { tab: 1, url: "https://example.com/upload".into(), title: "Upload".into(), loading: false };
        ws.browser.used = true;
        ws.browser.window_open = true;
        ws.browser.open_tabs.insert(tab);
        ws.browser.active_tab = Some(tab);
        ws
    });
    (guard, handle, view, rx)
}

/// The browser says something to the window, as its reader does.
#[cfg(unix)]
fn said(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, header: Header) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.browser_event(Event::Header(header), cx))).expect("window open");
}

/// The answers that the window gave to choosers: the input and the files, as the browser is told them.
#[cfg(unix)]
fn answers(rx: &mpsc::Receiver<Cmd>) -> Vec<(i64, Vec<String>)> {
    rx.try_iter()
        .filter_map(|cmd| if let Cmd::SetFiles { node, paths } = cmd { Some((node, paths)) } else { None })
        .collect()
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_picker_opens_for_a_chooser_that_the_browser_offers_and_what_it_brings_back_goes_to_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx) = open_block(cx);
    assert!(!cx.did_prompt_for_paths(), "nothing asks until the browser offers a chooser");
    said(cx, handle, &view, Header::FileChooser { node: 7, multiple: true });
    assert!(cx.did_prompt_for_paths(), "the system's picker was asked for");
    let brought = vec![PathBuf::from("/tmp/\u{43e}\u{442}\u{447}\u{451}\u{442} 1.txt"), PathBuf::from("/tmp/two  spaces (2).pdf")];
    let given = brought.clone();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.files && !options.directories && options.multiple, "files, and more than one: {options:?}");
        Some(given)
    });
    cx.run_until_parked();
    assert_eq!(answers(&rx), vec![(7, vec!["/tmp/\u{43e}\u{442}\u{447}\u{451}\u{442} 1.txt".to_string(), "/tmp/two  spaces (2).pdf".to_string()])]);
    // The picker is over: the next chooser has its own.
    said(cx, handle, &view, Header::FileChooser { node: 8, multiple: false });
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple, "one file: {options:?}");
        Some(vec![PathBuf::from("/tmp/one.txt")])
    });
    cx.run_until_parked();
    assert_eq!(answers(&rx), vec![(8, vec!["/tmp/one.txt".to_string()])]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_picker_that_was_cancelled_gives_the_page_no_files(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx) = open_block(cx);
    said(cx, handle, &view, Header::FileChooser { node: 7, multiple: false });
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(answers(&rx), vec![(7, Vec::new())], "cancelled is an empty choice, and the browser is told it");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_chooser_while_the_picker_is_open_opens_no_second_picker(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx) = open_block(cx);
    said(cx, handle, &view, Header::FileChooser { node: 7, multiple: false });
    said(cx, handle, &view, Header::FileChooser { node: 8, multiple: false });
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/tmp/a.txt")]));
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_paths(), "the second chooser did not ask for a picker of its own");
    assert_eq!(answers(&rx), vec![(7, vec!["/tmp/a.txt".to_string()])], "the answer is the first one's, and the second is left as it was");
}

#[cfg(unix)]
#[gpui_kit::test]
fn nothing_else_that_the_browser_says_opens_a_picker(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx) = open_block(cx);
    for header in [
        Header::Said { ok: false, text: "file chooser was dismissed".into() },
        Header::Said { ok: true, text: String::new() },
        Header::Tabs { tabs: Vec::new() },
        Header::State { tab: 1, url: "https://example.com/".into(), title: "Upload".into(), loading: false },
        Header::Agent { busy: true, lines: Vec::new(), ring: None, taken_over: false },
        Header::Errors { errors: vec!["boom".into()] },
        Header::Cursor { shape: "pointer".into() },
        Header::Copied { text: "words".into() },
    ] {
        said(cx, handle, &view, header);
    }
    assert!(!cx.did_prompt_for_paths(), "only an offer of a chooser asks for a picker");
    assert!(answers(&rx).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_block_that_is_not_connected_does_not_ask_for_a_picker(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx) = open_block(cx);
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.browser.conn = Conn::Disconnected)).expect("window open");
    said(cx, handle, &view, Header::FileChooser { node: 7, multiple: true });
    assert!(!cx.did_prompt_for_paths());
    assert!(answers(&rx).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_block_that_went_while_the_picker_was_open_gives_the_page_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx) = open_block(cx);
    said(cx, handle, &view, Header::FileChooser { node: 7, multiple: true });
    assert!(cx.did_prompt_for_paths());
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.browser.conn = Conn::Disconnected)).expect("window open");
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/tmp/late.txt")]));
    cx.run_until_parked();
    assert!(answers(&rx).is_empty(), "there is no browser to give the file to");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_whose_name_is_not_text_is_not_given_and_the_person_is_told(cx: &mut TestAppContext) {
    use std::os::unix::ffi::OsStringExt;
    let (_guard, handle, view, rx) = open_block(cx);
    said(cx, handle, &view, Header::FileChooser { node: 7, multiple: true });
    let odd = PathBuf::from(std::ffi::OsString::from_vec(vec![b'/', b't', 0xff, b'.', b't', b'x', b't']));
    cx.simulate_path_prompt_response(move |_| Some(vec![PathBuf::from("/tmp/fine.txt"), odd]));
    cx.run_until_parked();
    assert!(answers(&rx).is_empty(), "nothing goes when one of the files cannot be told to the browser");
    let said_now = cx.update(|cx| view.read(cx).browser.said.as_ref().map(|(text, _)| text.clone()));
    assert_eq!(said_now.as_deref(), Some("A file with that name cannot be given to a page"));
    // The picker is over, and the next chooser may ask for one.
    said(cx, handle, &view, Header::FileChooser { node: 9, multiple: false });
    assert!(cx.did_prompt_for_paths());
}
