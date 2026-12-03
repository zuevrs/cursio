//! A Thread on another computer offers no file of its turn to attach (b4839): the paths that its agent named are paths of that disk, and this window cannot read what is there, so a chip
//! `Files N` over them would put in the field a file of this disk that has the same path, or none. Where the Thread is here the chip is drawn, as it always was.

use super::*;
use crate::chat::{Detail, How};

#[gpui_kit::test]
fn a_thread_on_another_computer_draws_no_chip_of_files_to_attach_and_the_same_thread_here_does(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("files-chip-remote");
    let file = dir.join("lib.rs");
    std::fs::write(&file, "pub fn one() {}\n").unwrap();
    let said = vec![
        Event::Hello { who: "Codex".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-files-chip-remote".into()) },
        Event::User { text: "edit lib.rs".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit lib.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit lib.rs".into(),
            ok: true,
            details: vec![Detail::File(file.to_string_lossy().into_owned()), Detail::Removed("pub fn zero() {}".into()), Detail::Added("pub fn one() {}".into())],
            stopped: false,
        },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let here = frames_of(window, cx);
        assert!(here.contains_key("chat-foot-chip-files"), "a Thread here offers the file that its turn changed");
        assert_eq!(view.read(cx).active_suggestions(cx).0, vec![file.to_string_lossy().into_owned()]);

        view.update(cx, |view, cx| {
            view.local = false;
            cx.notify();
        });
        let there = frames_of(window, cx);
        assert!(!there.contains_key("chat-foot-chip-files"), "a Thread on another computer draws no chip: its files are not on this disk");
        assert!(view.read(cx).active_suggestions(cx).0.is_empty(), "and offers no file that a press of the chip could attach");

        view.update(cx, |view, cx| {
            view.local = true;
            cx.notify();
        });
        assert!(frames_of(window, cx).contains_key("chat-foot-chip-files"), "the chip is back with the Thread");
    })
    .unwrap();
}
