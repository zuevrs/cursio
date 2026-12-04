use super::*;
use crate::chat::{Detail, How};

fn temp_repo(label: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("edits-card-undo-{label}"));
    // An undo puts the files back as the git of the machine writes them, with its `core.autocrlf` (Git for Windows sets it on): the test reads its own bytes.
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        let ok = std::process::Command::new("git").args(args).current_dir(&dir).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }
    dir
}

fn edit_turn_events(dir: &Path, scope: &str, files: &[(&str, &str, &str)]) -> Vec<Event> {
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
fn keeping_or_finishing_undo_on_an_edits_card_clears_its_conflict_line_and_undo_the_rest(cx: &mut TestAppContext) {
    let dir = temp_repo("kept-clears-conflict");
    let scope = "chat-kept-conflict";
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    std::fs::write(&b, "b-before\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    std::fs::write(&b, "b-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    // A later hand edit to a.txt creates a conflict when Undo all is pressed.
    std::fs::write(&a, "a-later\n").unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n"), ("b.txt", "b-before\n", "b-turn\n")]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let revert = format!("turn-revert-{footer}");
    let keep = format!("turn-keep-all-{footer}");

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("undo-line-1"), "conflict line is shown before Keep all");
        assert!(asked.contains_key("undo-rest-1"), "Undo the rest is shown before Keep all");
        assert!(view.read(cx).undo.is_some(), "self.undo holds the pending conflict");

        // Pressing Keep all marks the card Kept and clears the pending conflict of that turn.
        click_named(window, cx, &keep);
        let after_keep = frames_of(window, cx);
        assert!(view.read(cx).undo.is_none(), "Keep all cleared self.undo for that turn");
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Accepted);
        assert!(!after_keep.contains_key("undo-line-1"), "Kept card shows no conflict line");
        assert!(!after_keep.contains_key("undo-rest-1"), "Kept card shows no Undo the rest");
        assert!(!after_keep.contains_key("undo-cancel-1"), "Kept card shows no Cancel");

        // If Undo all is pressed after the hand conflict is resolved so that Undo all finishes directly,
        // any pending self.undo for that turn is also cleared and the Undone card shows no conflict line.
        view.update(cx, |this, _| {
            this.kept_turns.remove(&footer);
        });
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("undo-line-1"), "conflict line is back when pending again");

        // Resolve the conflict on disk and press Undo all again: revert_turn_changes finishes directly.
        std::fs::write(&a, "a-turn\n").unwrap();
        click_named(window, cx, &revert);
    })
    .unwrap();
    // The files go back off the thread of the window (b4843): the press only begins it.
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let after_undo = frames_of(window, cx);
        assert!(view.read(cx).undo.is_none(), "finishing Undo all cleared self.undo for that turn");
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected);
        assert!(!after_undo.contains_key("undo-line-1"), "Undone card shows no conflict line");
        assert!(!after_undo.contains_key("undo-rest-1"), "Undone card shows no Undo the rest");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b-before\n");
    })
    .unwrap();
}

/// A turn that was put back keeps nothing (b4840): the card where `Undone` stands has no `Keep all` to press, and the other ways to keep it (the key of it, Command and Return on an empty
/// field, and the call that the button made) refuse a turn that was put back too. The files stay as the undo left them.
#[gpui_kit::test]
fn the_card_of_a_turn_that_was_put_back_has_no_keep_all_and_keeping_it_any_other_way_keeps_nothing(cx: &mut TestAppContext) {
    let dir = temp_repo("keep-after-undo");
    let scope = "chat-keep-after-undo";
    let a = dir.join("a.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n")]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let (revert, keep) = (format!("turn-revert-{footer}"), format!("turn-keep-all-{footer}"));

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let open = frames_of(window, cx);
        assert!(open.contains_key(&revert) && open.contains_key(&keep), "while nothing is decided the card offers both of its ways");
        click_named(window, cx, &revert);
    })
    .unwrap();
    // The files go back off the thread of the window (b4843): the press only begins it.
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected, "Undo all puts the turn back");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");

        let put_back = frames_of(window, cx);
        assert!(!put_back.contains_key(&keep), "`Undone` stands on the card and `Keep all` does not: there is nothing left to keep");
        assert_eq!(view.read(cx).turn_standing(footer, cx), crate::chat_ui::undo::Standing::PutBack, "the card stands at `Undone`, and its slot for `Undo all` holds that word");
        view.update(cx, |view, cx| {
            view.keep_turn_changes(footer, cx);
            assert!(!view.keep_last_turn(cx), "the key of `Keep all` refuses a turn that was put back");
        });
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected, "what was put back is not kept");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");
    })
    .unwrap();
}

/// A second press while the first is at work does nothing (b4843): the card says `Undoing…` where `Undo all` stood and has no `Keep all` meanwhile (b4840), and what is called by the other
/// ways does not begin another reading. One undo is made, and one row says so.
#[gpui_kit::test]
fn undo_all_pressed_again_while_it_is_at_work_does_nothing_and_the_card_says_so(cx: &mut TestAppContext) {
    let dir = temp_repo("twice");
    let scope = "chat-twice";
    let a = dir.join("a.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let (revert, keep) = (format!("turn-revert-{footer}"), format!("turn-keep-all-{footer}"));

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
        let at_work = frames_of(window, cx);
        assert_eq!(view.read(cx).turn_standing(footer, cx), crate::chat_ui::undo::Standing::Putting, "`Undoing…` stands where `Undo all` was: there is no second press to make");
        assert!(!at_work.contains_key(&keep), "and nothing is kept while the files are being put back");
        assert_eq!(view.read(cx).undid, 1, "one undo began");
        assert_eq!(view.read(cx).undo_said().as_deref(), Some("Undoing\u{2026}"));
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            view.revert_turn_changes(footer, window, cx);
            view.keep_turn_changes(footer, cx);
        });
        assert_eq!(view.read(cx).undid, 1, "a press that comes while it is at work does not begin another");
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Pending, "and the turn is not kept in the meanwhile");
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        let rows: Vec<String> = terminal
            .read(cx)
            .chat()
            .unwrap()
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Undone { words, .. } => Some(words.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(rows, vec!["1 file restored".to_string()], "one undo was made, and one row says so");
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");
    })
    .unwrap();
}

/// What fails at the writing says why and stops (b4842): the files may be half put back, and a second way over them, the turn's own patches that the card tried before, is not tried. The card is as it
/// was with both of its ways, and the line under it says why and can be put away.
#[gpui_kit::test]
fn undo_all_that_cannot_put_the_files_back_says_why_and_does_not_try_the_turns_patches(cx: &mut TestAppContext) {
    let dir = temp_repo("cannot");
    let scope = "chat-cannot";
    let (a, b) = (dir.join("a.txt"), dir.join("b.txt"));
    std::fs::write(&a, "a-before\n").unwrap();
    std::fs::write(&b, "b-before\n").unwrap();
    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    std::fs::write(&b, "b-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();
    // A hand edit makes the first press ask what to do: that is this test's pause between the reading and the writing.
    std::fs::write(&a, "a-later\n").unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n"), ("b.txt", "b-before\n", "b-turn\n")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let (revert, keep) = (format!("turn-revert-{footer}"), format!("turn-keep-all-{footer}"));

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
    })
    .unwrap();
    cx.run_until_parked();

    // Git cannot read the project any more by the time the answer comes: what stands where `.git` was is not a repository, and git says so in its own words.
    std::fs::remove_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git"), "this is not a gitfile\n").unwrap();
    cx.update_window(handle, |_, window, cx| {
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("undo-rest-1"), "the question stands with its answer: {:?}", asked.keys().collect::<Vec<_>>());
        click_named(window, cx, "undo-rest-1");
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        let failed = frames_of(window, cx);
        let said = view.read(cx).undo_said().expect("what failed is said under the card");
        let lead = "The files were not put back: ";
        assert!(said.starts_with(lead) && said.len() > lead.len(), "the line says that it could not, and why: {said:?}");
        assert!(failed.contains_key("undo-line-1") && failed.contains_key("undo-close-1"), "the line stands under the card and can be closed: {:?}", failed.keys().collect::<Vec<_>>());
        assert!(failed.contains_key(&revert) && failed.contains_key(&keep), "the card is as it was, with both of its ways");
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Pending, "nothing is marked as put back");
        let undone = terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Undone { .. }));
        assert!(!undone, "no row says that the turn was put back");
        // The turn's patches would have put `b.txt` back, as they did before this: it is as the turn left it, and so is the file that was changed since.
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b-turn\n", "no second way was tried");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-later\n");
        click_named(window, cx, "undo-close-1");
        assert!(view.read(cx).undo.is_none(), "Close puts the line away");
    })
    .unwrap();
}

/// Where the checkpoints of a turn cannot be read (they were cleared away) nothing was written yet, and the card goes on by the turn's own patches, as it always did: b4842 stops only what failed at the
/// writing.
#[gpui_kit::test]
fn undo_all_on_a_turn_whose_checkpoints_are_gone_goes_on_by_the_turns_own_patches(cx: &mut TestAppContext) {
    let dir = temp_repo("gone");
    let a = dir.join("a.txt");
    std::fs::write(&a, "a-turn\n").unwrap();
    // The row says that the turn kept checkpoints, and git holds none of them. The Thread works in the folder of the file: the patches put a file back inside it and nowhere else.
    let mut events = edit_turn_events(&dir, "chat-gone", &[("a.txt", "a-before\n", "a-turn\n")]);
    events.insert(0, Event::Hello { who: "Claude".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-gone".into()) });
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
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
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n", "the patch of the turn put the file back");
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected);
        assert!(view.read(cx).undo.is_none(), "no line is left asking or failing");
        let bad = terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Note { bad: true, .. }));
        assert!(!bad, "nothing is said to have failed");
    })
    .unwrap();
}

/// Going back to a message whose turns kept checkpoints asks git and writes the files off the window's thread (b4843): the list is cut when the files are back and not before, and a second press
/// while it is at work does nothing.
#[gpui_kit::test]
fn going_back_to_a_message_puts_its_files_back_off_the_window_thread_and_cuts_the_list_when_they_are_back(cx: &mut TestAppContext) {
    let dir = temp_repo("go-back");
    let scope = "chat-go-back";
    let a = dir.join("a.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let whole = cx.update(|cx| terminal.read(cx).chat().unwrap().items.len());
    assert!(whole > 1, "the turn is in the list");

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| {
            view.revert_to_here(0, false, window, cx);
            assert!(view.reverting, "git is asked and the files are written elsewhere");
            view.revert_to_here(0, false, window, cx);
        });
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), whole, "the list is whole until the files are back");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-turn\n", "nothing was written from the window's thread");
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n", "the file is as it was before the turn");
        assert!(!view.read(cx).reverting, "and the press is free again");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 0, "the list was cut before his message once the files were back");
    })
    .unwrap();
}
