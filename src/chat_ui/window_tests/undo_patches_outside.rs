//! `Undo all` on a turn that kept no checkpoint, or whose checkpoint cannot be read, puts its files back by their patches. A file outside the folder is one that no window writes (`resolve_hunk_path`): the files of the
//! project go back all the same, and the card says which file it left, once, in the words that the patches refuse such a path with. It once refused the whole turn, the project's files too, for that one file.

use super::*;

/// A turn that changed `a.txt` in the folder and `notes.md` in a folder beside it, and kept no checkpoint: the folder, the file outside it and what the agent told.
fn turn(name: &str, files: &[&str]) -> (PathBuf, PathBuf, Vec<Event>) {
    let dir = crate::testkit::scratch::fresh(name);
    let beside = crate::testkit::scratch::fresh(&format!("{name}-beside"));
    std::fs::write(dir.join("a.txt"), "a-turn\n").unwrap();
    std::fs::write(beside.join("notes.md"), "n-turn\n").unwrap();
    let outside = beside.join("notes.md").to_string_lossy().into_owned();
    let mut said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-patches-outside".into()) },
        Event::User { text: "update the files".into(), queued: false, files: Vec::new() },
    ];
    for (ix, file) in files.iter().enumerate() {
        let (path, before, after) = if *file == "a.txt" { ("a.txt".to_string(), "a-before", "a-turn") } else { (outside.clone(), "n-before", "n-turn") };
        let id = format!("e{}", ix + 1);
        said.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {path}"), kind: "edit".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded {
            id,
            title: format!("Edit {path}"),
            ok: true,
            details: vec![Detail::File(path), Detail::Removed(before.into()), Detail::Added(after.into())],
            stopped: false,
        });
    }
    said.push(Event::Said { text: "Updated.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    (dir, beside, said)
}

/// The texts of the notes that the Thread holds.
fn notes_of(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    terminal.read(cx).chat().unwrap().items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
}

#[gpui_kit::test]
fn undo_all_by_patches_puts_the_project_back_and_names_the_file_outside_the_folder_as_left(cx: &mut TestAppContext) {
    let (dir, beside, said) = turn("patches-outside-one", &["a.txt", "notes.md"]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.len() - 1);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            assert_eq!(view.hunk_state("e1", 0), chat_tools::HunkState::Rejected, "the file of the project was put back, and its hunk is marked so");
            assert_eq!(view.hunk_state("e2", 0), chat_tools::HunkState::Pending, "the file outside the folder was left, and what was left is not marked as put back");
            assert_ne!(view.turn_change_state(footer), chat_tools::HunkState::Rejected, "a turn with a file that was left is not undone");
        });
        let outside = beside.join("notes.md").to_string_lossy().into_owned();
        let left: Vec<String> = notes_of(&terminal, cx).into_iter().filter(|note| note.contains("outside the folder")).collect();
        assert_eq!(left.len(), 1, "the file that was left is told, once: {left:?}");
        assert!(left[0].contains(&outside), "the note names it: {left:?}");
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a-before\n", "the file of the project went back");
    assert_eq!(std::fs::read_to_string(beside.join("notes.md")).unwrap(), "n-turn\n", "a window does not write outside the folder");
}

#[gpui_kit::test]
fn undo_all_by_patches_of_a_turn_that_changed_only_a_file_outside_the_folder_leaves_it_and_says_so(cx: &mut TestAppContext) {
    let (dir, beside, said) = turn("patches-outside-only", &["notes.md"]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.len() - 1);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            assert_eq!(view.hunk_state("e1", 0), chat_tools::HunkState::Pending);
            assert_ne!(view.turn_change_state(footer), chat_tools::HunkState::Rejected);
        });
        let left: Vec<String> = notes_of(&terminal, cx).into_iter().filter(|note| note.contains("outside the folder")).collect();
        assert_eq!(left.len(), 1, "{left:?}");
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(beside.join("notes.md")).unwrap(), "n-turn\n");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a-turn\n", "a file that the turn did not change is as it was");
}
