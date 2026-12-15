use super::*;
use crate::chat::{Detail, How};

pub(super) fn temp_repo(label: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("undo-turns-{label}"));
    // An undo puts the files back as the git of the machine writes them, with its `core.autocrlf` (Git for Windows sets it on): the test reads its own bytes.
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        let ok = std::process::Command::new("git").args(args).current_dir(&dir).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }
    dir
}

pub(super) fn edit_turn_events(dir: &Path, scope: &str, files: &[(&str, &str, &str)]) -> Vec<Event> {
    let mut events = vec![Event::User { text: "update the files".into(), queued: false, files: Vec::new() }];
    for (ix, (name, before, after)) in files.iter().enumerate() {
        let id = format!("t{}", ix + 1);
        let path = dir.join(name).to_string_lossy().into_owned();
        events.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {name}"), kind: "edit".into(), parent: None, agent: None, args: None });
        events.push(Event::ToolEnded {
            id,
            title: format!("Edit {name}"),
            ok: true,
            details: vec![
                Detail::File(path),
                Detail::Removed(before.trim_end_matches('\n').into()),
                Detail::Added(after.trim_end_matches('\n').into()),
            ],
            stopped: false,
        });
    }
    events.push(Event::Said { text: "Updated.".into(), fresh: true });
    events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    events.push(Event::Checkpoint {
        turn: 1,
        scope: scope.into(),
        root: dir.to_string_lossy().into_owned(),
        files: files.len(),
    });
    events
}

#[gpui_kit::test]
fn undo_of_a_turn_whose_file_changed_afterwards_asks_what_to_do(cx: &mut TestAppContext) {
    let dir = temp_repo("conflict");
    let scope = "chat-conflict";
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    std::fs::write(&b, "b-before\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    std::fs::write(&b, "b-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    // A later hand edit to a.txt creates a conflict; b.txt is still as the turn left it.
    std::fs::write(&a, "a-later\n").unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n"), ("b.txt", "b-before\n", "b-turn\n")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let revert = format!("turn-revert-{footer}");
    let card_name = format!("chat-turn-edits-{footer}");

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let at_rest = frames_of(window, cx);
        assert!(at_rest.contains_key(&revert), "Undo All is on the edits card: {:?}", at_rest.keys().collect::<Vec<_>>());
        assert!(!at_rest.contains_key("undo-line-1"), "no conflict question before Undo All is pressed");
        click_named(window, cx, &revert);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let asked = frames_of(window, cx);
        for probe in ["undo-line-1", "undo-rest-1", "undo-cancel-1"] {
            assert!(asked.contains_key(probe), "missing {probe} when a file changed since the turn: {:?}", asked.keys().collect::<Vec<_>>());
        }
        let (card, line, rest, cancel) = (asked[&card_name], asked["undo-line-1"], asked["undo-rest-1"], asked["undo-cancel-1"]);
        assert!(
            line.0 >= card.0 && line.0 + line.2 <= card.0 + card.2 + 1.0 && line.1 >= card.1 && line.1 + line.3 <= card.1 + card.3 + 1.0,
            "the conflict question is drawn inside the edits card: {line:?} in {card:?}"
        );
        assert!(rest.0 < cancel.0, "Undo the rest stands before Cancel: {rest:?} {cancel:?}");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-later\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b-turn\n");

        // Cancel dismisses the question and leaves the files alone.
        click_named(window, cx, "undo-cancel-1");
        let after_cancel = frames_of(window, cx);
        assert!(view.read(cx).undo.is_none(), "Cancel cleared the undo state");
        assert!(!after_cancel.contains_key("undo-line-1") && !after_cancel.contains_key("undo-rest-1"), "the question is gone after Cancel");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-later\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b-turn\n");

        // Pressing Undo All again and choosing Undo the rest restores b.txt and keeps a.txt.
        click_named(window, cx, &revert);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("undo-rest-1"), "the question comes back when Undo All is pressed again");
        click_named(window, cx, "undo-rest-1");
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let done = frames_of(window, cx);
        assert!(!done.contains_key("undo-line-1"), "the question is gone once the rest is undone");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-later\n", "the file changed since the turn stays as it was");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b-before\n", "the untouched file is restored");
        let items = terminal.read(cx).chat().unwrap().items.clone();
        assert!(
            matches!(items.last(), Some(Item::Undone { turn: 1, words, .. }) if words == "1 file restored, 1 you changed was kept"),
            "the conversation records what was restored and what was kept: {:?}",
            items.last()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_undone_turn_is_not_undone_twice(cx: &mut TestAppContext) {
    let dir = temp_repo("once");
    let scope = "chat-once";
    let a = dir.join("a.txt");
    std::fs::write(&a, "a-before\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let revert = format!("turn-revert-{footer}");

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        assert!(view.read(cx).can_undo_last_turn(cx), "before Undo All, the palette offers Undo the Last Turn");

        click_named(window, cx, &revert);
    })
    .unwrap();
    // The files go back off the thread of the window (b4843): the press only begins it.
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");
        let after_first = terminal.read(cx).chat().unwrap().items.clone();
        let undone_count = after_first.iter().filter(|item| matches!(item, Item::Undone { .. })).count();
        assert_eq!(undone_count, 1, "one Undone row was added: {after_first:?}");
        assert!(
            matches!(after_first.last(), Some(Item::Undone { turn: 1, words, .. }) if words == "1 file restored"),
            "the Undone row says 1 file restored: {:?}",
            after_first.last()
        );
        assert!(!view.read(cx).can_undo_last_turn(cx), "after Undo All, the palette does not offer Undo the Last Turn");

        // Pressing again (or calling revert_turn_changes / undo_last_turn) does not add Nothing restored: the card has no `Undo all` left to press, and what is called does nothing.
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            view.undo_last_turn(window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        let after_second = terminal.read(cx).chat().unwrap().items.clone();
        let undone_rows: Vec<_> = after_second
            .iter()
            .filter_map(|item| match item {
                Item::Undone { words, .. } => Some(words.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(undone_rows, vec!["1 file restored".to_string()], "no second Undone or Nothing restored row was added");

        // A turn whose changes were kept with Keep All is also not offered as Undo the Last Turn in the palette.
        view.update(cx, |view, cx| {
            view.kept_turns.insert(footer, chat_tools::HunkState::Accepted);
            assert!(!view.can_undo_last_turn(cx), "a kept turn is not offered as Undo the Last Turn");
        });
    })
    .unwrap();
}

