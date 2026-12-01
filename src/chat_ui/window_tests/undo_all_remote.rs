//! Undo All in a Thread whose files are on another computer (`revert_turn_changes`). A hunk is marked as put back where the undo wrote its file, and a turn
//! when none was left; the window of another computer writes none, so nothing is marked, nothing here is touched, and the person is told that nothing was put
//! back. The stand-in for the other computer's files is a folder of this one with the same paths, so that a write that went through would show.

use super::*;
use crate::chat::{Detail, How};

#[gpui_kit::test]
fn undo_all_in_a_thread_on_another_computer_marks_no_hunk_and_no_turn_as_put_back_and_says_that_nothing_was(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("undo-all-remote");
    let files = [("one.txt", "one-before", "one-after"), ("two.txt", "two-before", "two-after")];
    let mut said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-remote".into()) },
        Event::User { text: "update the files".into(), queued: false, files: Vec::new() },
    ];
    for (ix, (name, before, after)) in files.iter().enumerate() {
        let id = format!("t{}", ix + 1);
        std::fs::write(dir.join(name), format!("{after}\n")).unwrap();
        said.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {name}"), kind: "edit".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded {
            id,
            title: format!("Edit {name}"),
            ok: true,
            details: vec![Detail::File((*name).into()), Detail::Removed((*before).into()), Detail::Added((*after).into())],
            stopped: false,
        });
    }
    said.push(Event::Said { text: "Updated.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).expect("the footer of the turn"));
    let revert = format!("turn-revert-{footer}");
    let text_of = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, _| view.local = false);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
        for id in ["t1", "t2"] {
            assert_eq!(view.read(cx).hunk_state(id, 0), chat_tools::HunkState::Pending, "{id}: nothing was put back from here, and its hunk is not marked as if it were");
        }
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Pending, "a turn that nothing was put back of is not undone");
        let told = terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Note { text, bad: true } if text.contains("another computer")));
        assert!(told, "the person is told that the files are on another computer and that nothing was put back");
    })
    .unwrap();
    assert_eq!((text_of("one.txt").as_str(), text_of("two.txt").as_str()), ("one-after\n", "two-after\n"), "the files of this folder are as they were");

    // The same press with the files here puts them back: the press from another computer left the turn as it was.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.local = true);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
        let notes: Vec<String> = terminal.read(cx).chat().unwrap().items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect();
        for id in ["t1", "t2"] {
            assert_eq!(view.read(cx).hunk_state(id, 0), chat_tools::HunkState::Rejected, "{id}: put back, and marked so ({notes:?})");
        }
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected);
    })
    .unwrap();
    assert_eq!((text_of("one.txt").as_str(), text_of("two.txt").as_str()), ("one-before\n", "two-before\n"));
}

/// The row of the turn's files that a Thread keeps (`Item::Checkpoint`) is what an undo of the whole turn goes by where there is one, and it writes the folder that the
/// row names. On another computer that folder is one there; a folder of this computer that has the same path (the stand-in here) is not to be put back by a press from
/// another computer, and no row of an undo is made.
#[gpui_kit::test]
fn undo_all_in_a_thread_on_another_computer_does_not_put_back_a_folder_of_this_one_from_the_checkpoints_of_the_turn(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("undo-all-remote-kept");
    let scope = "chat-undo-all-remote";
    let file = dir.join("one.txt");
    std::fs::write(&file, "one-before\n").unwrap();
    crate::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&file, "one-after\n").unwrap();
    crate::checkpoint::on_turn_end(scope, &dir).unwrap();
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-remote-kept".into()) },
        Event::User { text: "update the file".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit one.txt".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit one.txt".into(),
            ok: true,
            details: vec![Detail::File("one.txt".into()), Detail::Removed("one-before".into()), Detail::Added("one-after".into())],
            stopped: false,
        },
        Event::Said { text: "Updated.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { turn: 1, scope: scope.into(), root: dir.to_string_lossy().into_owned(), files: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).expect("the footer of the turn"));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, _| view.local = false);
        let _ = frames_of(window, cx);
        click_named(window, cx, &format!("turn-revert-{footer}"));
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Pending, "a turn that nothing was put back of is not undone");
        let undone = terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Undone { .. }));
        assert!(!undone, "no row says that the turn was put back");
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one-after\n", "the folder of this computer was not put back from the checkpoints");
}

/// The `Reject` of one hunk is the same press as Undo All for that hunk: a hunk is marked as put back where its file was written, and the window of another computer writes none. So a hunk
/// that is rejected from there is not marked `Reverted` while its file is as the agent left it, and the person is told that nothing was put back, in the words of Undo All. The same
/// press with the files here puts the hunk back and marks it.
#[gpui_kit::test]
fn rejecting_one_hunk_in_a_thread_on_another_computer_marks_nothing_as_put_back_and_says_that_nothing_was(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("reject-hunk-remote");
    let file = dir.join("one.txt");
    std::fs::write(&file, "one-after\n").unwrap();
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-reject-remote".into()) },
        Event::User { text: "update the file".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit one.txt".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit one.txt".into(),
            ok: true,
            details: vec![Detail::File("one.txt".into()), Detail::Removed("one-before".into()), Detail::Added("one-after".into())],
            stopped: false,
        },
        Event::Said { text: "Updated.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, _| view.local = false);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.reject_hunk("t1".into(), 0, 1, cx));
        assert_eq!(view.read(cx).hunk_state("t1", 0), chat_tools::HunkState::Pending, "nothing was put back from here, and the hunk is not marked as if it were");
        let told = terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Note { text, bad: true } if text.contains("another computer")));
        assert!(told, "the person is told that the files are on another computer and that nothing was put back");
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one-after\n", "the file of this folder is as it was");

    // The same press with the files here puts the hunk back: the press from another computer left the hunk as it was.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.local = true);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.reject_hunk("t1".into(), 0, 1, cx));
        assert_eq!(view.read(cx).hunk_state("t1", 0), chat_tools::HunkState::Rejected, "put back, and marked so");
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one-before\n");
}
