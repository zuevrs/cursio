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

    crate::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    std::fs::write(&b, "b-turn\n").unwrap();
    crate::checkpoint::on_turn_end(scope, &dir).unwrap();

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

/// A turn that was put back keeps nothing: `Undo all` leaves `Keep all` on the card where `Undone` stands, and a press on it must not turn the card to `Kept` (the key of it, Command and
/// Return on an empty field, already refuses a turn that was put back: `keep_last_turn`). The files stay as the undo left them.
#[gpui_kit::test]
fn keep_all_on_a_turn_that_was_put_back_keeps_nothing_and_the_card_does_not_say_kept(cx: &mut TestAppContext) {
    let dir = temp_repo("keep-after-undo");
    let scope = "chat-keep-after-undo";
    let a = dir.join("a.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    crate::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    crate::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n")]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let (revert, keep) = (format!("turn-revert-{footer}"), format!("turn-keep-all-{footer}"));

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &revert);
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected, "Undo all puts the turn back");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");

        let _ = frames_of(window, cx);
        click_named(window, cx, &keep);
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected, "what was put back is not kept");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-before\n");
    })
    .unwrap();
}
