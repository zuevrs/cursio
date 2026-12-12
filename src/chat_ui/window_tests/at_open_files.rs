//! The files that are open in the window are the first that an `@` names (`ChatView::set_open_files`, which the window calls when its panes change what they show): then come the files that the Thread
//! worked on, and then the others as they were. A file that is not in the folder of the Thread, or is not there, is no file of its list. No agent runs.

use super::*;

/// The words are written into the field as a hand writes them, from the first letter.
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.clear_field(window, cx);
            view.add_text(text, window, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn open(cx: &mut TestAppContext, view: &Entity<ChatView>, files: Vec<PathBuf>) {
    view.update(cx, |view, _| view.set_open_files(files));
}

#[gpui_kit::test]
fn a_file_that_is_open_comes_before_the_ones_the_thread_read_and_those_before_the_rest_and_none_open_leaves_what_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-open");
    for name in ["a_lib.rs", "b_lib.rs", "c_lib.rs", "d_lib.rs"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["a_lib.rs", "b_lib.rs", "c_lib.rs", "d_lib.rs"], "with nothing open and nothing worked on the files go by their names");

    open(cx, &view, vec![dir.join("d_lib.rs")]);
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["d_lib.rs", "a_lib.rs", "b_lib.rs", "c_lib.rs"], "the file that is open is the first");

    let read = dir.join("c_lib.rs").display().to_string();
    let told = vec![
        crate::chat::Event::ToolBegan { id: "r1".into(), title: "Read c_lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        crate::chat::Event::ToolEnded { id: "r1".into(), title: "Read c_lib.rs".into(), ok: true, details: vec![crate::chat::Detail::File(read)], stopped: false },
    ];
    terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    cx.run_until_parked();
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["d_lib.rs", "c_lib.rs", "a_lib.rs", "b_lib.rs"], "the open file, then the one that was read, then the others in their order");

    open(cx, &view, Vec::new());
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["c_lib.rs", "a_lib.rs", "b_lib.rs", "d_lib.rs"], "a file that is shut is no longer first");
}

#[gpui_kit::test]
fn an_open_file_that_is_outside_the_folder_or_not_there_is_not_named_and_one_that_is_read_too_is_named_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-open-outside");
    for name in ["a_lib.rs", "b_lib.rs"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@lib");
    let read = dir.join("b_lib.rs").display().to_string();
    let told = vec![
        crate::chat::Event::ToolBegan { id: "r1".into(), title: "Read b_lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        crate::chat::Event::ToolEnded { id: "r1".into(), title: "Read b_lib.rs".into(), ok: true, details: vec![crate::chat::Detail::File(read)], stopped: false },
    ];
    terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    cx.run_until_parked();
    open(cx, &view, vec![PathBuf::from("/etc/hosts"), dir.join("gone_lib.rs"), dir.join("b_lib.rs")]);
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["b_lib.rs", "a_lib.rs"], "the file outside the folder and the one that is gone are not named, and the one that is open and was read is named once");
}

#[gpui_kit::test]
fn the_files_that_are_open_come_first_in_an_at_with_nothing_typed_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-open-bare");
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@");
    let before = offered(cx, &view);
    let place = |rows: &[String], name: &str| rows.iter().position(|row| row == name).unwrap_or_else(|| panic!("{name} is not offered: {rows:?}"));
    assert!(place(&before, "a.txt") < place(&before, "c.txt"), "by their names at first: {before:?}");
    open(cx, &view, vec![dir.join("c.txt")]);
    write(cx, handle, &view, "@");
    let after = offered(cx, &view);
    assert!(place(&after, "c.txt") < place(&after, "a.txt"), "the open file is the first of the files: {after:?}");
}
