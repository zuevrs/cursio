//! `Undo all` on a turn that kept checkpoints puts the files of its project back through them. A file outside the project is in none of them, and a window never writes there, so the card that comes to say `Undone`
//! says which file it left (once), in the words that the patches refuse such a path with. A turn whose files are all in the project says nothing of the kind.

use super::*;
use crate::chat::{Detail, How};

fn temp_repo(label: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("undo-outside-{label}"));
    // An undo puts the files back as the git of the machine writes them, with its `core.autocrlf`: the test reads its own bytes.
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        let ok = std::process::Command::new("git").args(args).current_dir(&dir).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }
    dir
}

/// A turn that changed each of `files` (its place, the line it had, the line it has) and kept the checkpoint of `dir`.
fn turn_of(dir: &Path, scope: &str, files: &[(PathBuf, &str, &str)]) -> Vec<Event> {
    let mut events = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-outside".into()) },
        Event::User { text: "update the files".into(), queued: false, files: Vec::new() },
    ];
    for (ix, (place, before, after)) in files.iter().enumerate() {
        let id = format!("t{}", ix + 1);
        let path = place.to_string_lossy().into_owned();
        events.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {path}"), kind: "edit".into(), parent: None, agent: None, args: None });
        events.push(Event::ToolEnded {
            id,
            title: format!("Edit {path}"),
            ok: true,
            details: vec![Detail::File(path), Detail::Removed((*before).into()), Detail::Added((*after).into())],
            stopped: false,
        });
    }
    events.push(Event::Said { text: "Updated.".into(), fresh: true });
    events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    events.push(Event::Checkpoint { turn: 1, scope: scope.into(), root: dir.to_string_lossy().into_owned(), files: 1 });
    events
}

/// The texts of the notes that the Thread holds.
fn notes_of(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    terminal.read(cx).chat().unwrap().items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
}

#[gpui_kit::test]
fn undo_all_through_the_checkpoints_says_which_file_outside_the_project_it_left(cx: &mut TestAppContext) {
    let dir = temp_repo("one");
    let beside = crate::testkit::scratch::fresh("undo-outside-beside");
    let scope = "chat-outside";
    let (inside, outside) = (dir.join("a.txt"), beside.join("notes.md"));
    std::fs::write(&inside, "a-before\n").unwrap();
    std::fs::write(&outside, "n-before\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&inside, "a-turn\n").unwrap();
    std::fs::write(&outside, "n-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = turn_of(&dir, scope, &[(inside.clone(), "a-before", "a-turn"), (outside.clone(), "n-before", "n-turn")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let revert = format!("turn-revert-{footer}");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
    })
    .unwrap();
    // The files go back off the thread of the window: the press only begins it.
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        assert_eq!(std::fs::read_to_string(&inside).unwrap(), "a-before\n", "the file of the project went back through its checkpoint");
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "n-turn\n", "no checkpoint holds the file outside the project, and a window does not write there");
        let items = terminal.read(cx).chat().unwrap().items.clone();
        assert!(
            matches!(items.iter().rev().find(|item| matches!(item, Item::Undone { .. })), Some(Item::Undone { words, .. }) if words == "1 file restored"),
            "the row that says what was done counts the files that were put back: {:?}",
            items.last()
        );
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected, "the card says that the turn is undone");
        let left: Vec<String> = notes_of(&terminal, cx).into_iter().filter(|note| note.contains("outside the folder")).collect();
        assert_eq!(left.len(), 1, "the file that was left is told, once: {left:?}");
        assert!(left[0].contains(&outside.to_string_lossy().into_owned()), "the note names it: {left:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn undo_all_through_the_checkpoints_says_nothing_of_files_when_all_of_them_are_in_the_project(cx: &mut TestAppContext) {
    let dir = temp_repo("none");
    let scope = "chat-inside";
    let inside = dir.join("a.txt");
    std::fs::write(&inside, "a-before\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&inside, "a-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = turn_of(&dir, scope, &[(inside.clone(), "a-before", "a-turn")]);
    let (_guard, handle, terminal, _view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let revert = format!("turn-revert-{footer}");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        assert_eq!(std::fs::read_to_string(&inside).unwrap(), "a-before\n");
        let notes = notes_of(&terminal, cx);
        assert!(notes.is_empty(), "a turn whose files all went back says nothing of files that were left: {notes:?}");
    })
    .unwrap();
}
