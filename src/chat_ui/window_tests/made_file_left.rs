//! Undo All and a file that the turn wrote whole (`revert_turn_changes`). The lines of its Write are all that such a file has, and taking them out would leave an empty file. A file that the call
//! made (`Event::Made`, b2595) is taken away, which is what undoing its making is, and its hunk is marked as put back. One that is not known to be made may have been there before, with something in it
//! that the diffs do not hold (an overwrite says no old text, as a new file does): `chat_tools::revert_turn_hunks_marking` leaves it as it is, the person is told so, and the hunk is not marked
//! as put back, which it once was, so that a person who pressed Undo All was told of a file that is on disk as the agent wrote it. A hunk is marked where the undo wrote its file, and a turn is when none was left.

use super::*;

/// The turn: `src/made.rs` written whole (and told as made when `made` is) and one line of `src/edited.rs` changed, and the folder that they are in.
fn turn(name: &str, made: bool) -> (std::path::PathBuf, Vec<Event>) {
    let dir = crate::testkit::scratch::fresh(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/made.rs"), "pub fn made() {}\n").unwrap();
    std::fs::write(dir.join("src/edited.rs"), "pub fn edited() { two(); }\n").unwrap();
    let mut said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-made".into()) },
        Event::User { text: "make made.rs and change edited.rs".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "w1".into(), title: "Write src/made.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
    ];
    if made {
        said.push(Event::Made { id: "w1".into(), path: "src/made.rs".into() });
    }
    said.extend([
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
    ]);
    (dir, said)
}

#[gpui_kit::test]
fn undo_all_takes_away_a_file_that_the_call_made_and_marks_its_hunk_and_the_turn_as_put_back(cx: &mut TestAppContext) {
    let (dir, said) = turn("made-file-away", true);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    // The footer of the turn is the last row.
    let footer = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.len() - 1);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            assert_eq!(view.hunk_state("e1", 0), chat_tools::HunkState::Rejected, "the edit was put back on disk, and is marked so");
            assert_eq!(view.hunk_state("w1", 0), chat_tools::HunkState::Rejected, "the file that the call made was taken away, and its hunk is marked so");
            assert_eq!(view.turn_change_state(footer), chat_tools::HunkState::Rejected, "a turn that has no file left is undone");
        });
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("src/edited.rs")).unwrap(), "pub fn edited() { one(); }\n");
    assert!(!dir.join("src/made.rs").exists(), "the file that the turn made was not there before the turn, and is not there after the undo of it");
}

#[gpui_kit::test]
fn undo_all_marks_a_hunk_as_put_back_only_where_it_wrote_the_file_and_one_that_is_not_known_to_be_made_is_left_and_said(cx: &mut TestAppContext) {
    let (dir, said) = turn("made-file-left", false);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.len() - 1);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            assert_eq!(view.hunk_state("e1", 0), chat_tools::HunkState::Rejected, "the edit was put back on disk, and is marked so");
            assert_eq!(view.hunk_state("w1", 0), chat_tools::HunkState::Pending, "the file that is not known to be made was left as it is, and what was left is not marked as put back");
            assert_eq!(view.turn_change_state(footer), chat_tools::HunkState::Pending, "a turn with a file that was left is not undone");
        });
        let notes: Vec<String> = terminal.read(cx).chat().unwrap().items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect();
        assert!(
            notes.iter().any(|note| *note == chat_tools::left_words("src/made.rs")),
            "the person is told which file was left, and why (it may have been there before): {notes:?}"
        );
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("src/edited.rs")).unwrap(), "pub fn edited() { one(); }\n");
    assert_eq!(std::fs::read_to_string(dir.join("src/made.rs")).unwrap(), "pub fn made() {}\n", "the file that is not known to be made is as the agent wrote it");
}
