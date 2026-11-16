//! Undo All and a file that it left (`revert_turn_changes`). A file that a turn made is written whole by the agent, so the lines of its hunk are all that it has, and taking them out would leave an
//! empty file, which is neither what there was (nothing) nor what the agent wrote: `chat_tools::revert_turn_hunks` leaves such a file as it is. The view marked its hunk as put back all the same,
//! and the turn with it, so that a person who pressed Undo All was told of a file that is on disk as the agent made it. A hunk is marked where the undo wrote its file, and a turn is when none was left.

use super::*;

#[gpui_kit::test]
fn undo_all_marks_a_hunk_as_put_back_only_where_it_wrote_the_file_and_a_made_file_that_it_left_is_not(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("made-file-left");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    // The turn made `made.rs` (the lines of its Write are the whole file) and changed one line of `edited.rs`.
    std::fs::write(dir.join("src/made.rs"), "pub fn made() {}\n").unwrap();
    std::fs::write(dir.join("src/edited.rs"), "pub fn edited() { two(); }\n").unwrap();
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-made".into()) },
        Event::User { text: "make made.rs and change edited.rs".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "w1".into(), title: "Write src/made.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "w1".into(),
            title: "Write src/made.rs".into(),
            ok: true,
            details: vec![Detail::File("src/made.rs".into()), Detail::Added("pub fn made() {}".into())],
            stopped: false,
        },
        Event::ToolBegan { id: "e1".into(), title: "Edit src/edited.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "e1".into(),
            title: "Edit src/edited.rs".into(),
            ok: true,
            details: vec![
                Detail::File("src/edited.rs".into()),
                Detail::Removed("pub fn edited() { one(); }".into()),
                Detail::Added("pub fn edited() { two(); }".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    // The footer of the turn is the last row.
    let footer = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.len() - 1);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            assert_eq!(view.hunk_state("e1", 0), chat_tools::HunkState::Rejected, "the edit was put back on disk, and is marked so");
            assert_eq!(view.hunk_state("w1", 0), chat_tools::HunkState::Pending, "the made file was left as it is, and what was left is not marked as put back");
            assert_eq!(view.turn_change_state(footer), chat_tools::HunkState::Pending, "a turn with a file that was left is not undone");
        });
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("src/edited.rs")).unwrap(), "pub fn edited() { one(); }\n");
    assert_eq!(std::fs::read_to_string(dir.join("src/made.rs")).unwrap(), "pub fn made() {}\n", "the file that the turn made is as it was");
}
