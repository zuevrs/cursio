//! The undo of a turn that another agent worked in the folder of (`GitRow::Company`, put under the end of the turn by `workspace/git_bar/company.rs`). The files of the turn are whatever changed in the
//! folder meanwhile, so the other agent's files are among them: the card's `Undo all` asks before it writes back a file that this agent did not edit itself, names those files, and offers to put back
//! only the agent's own. A turn that nobody shared its folder with is undone at once, as it was.

use super::*;
use crate::chat::{Company, Detail, GitRow, How, Item};

fn temp_repo(label: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("company-undo-{label}"));
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        let ok = std::process::Command::new("git").args(args).current_dir(&dir).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }
    dir
}

/// A turn whose agent edited `a.txt` with a call of its own, while another agent that works in the same folder wrote `b.txt`: the checkpoints of the turn hold both files, the rows of the Thread
/// tell one edit. `company` is whether the window saw the other agent (the line that it puts under the turn).
fn a_turn_in_a_shared_folder(cx: &mut TestAppContext, label: &str, company: bool) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, PathBuf, usize) {
    let dir = temp_repo(label);
    let scope = format!("chat-company-{label}");
    std::fs::write(dir.join("a.txt"), "a-before\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b-before\n").unwrap();
    crate::testkit::checkpoint::on_turn_start(&scope, &dir).unwrap();
    std::fs::write(dir.join("a.txt"), "a-turn\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b-by-the-other-agent\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(&scope, &dir).unwrap();

    let path = dir.join("a.txt").to_string_lossy().into_owned();
    let events = vec![
        Event::User { text: "update a".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit a.txt".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit a.txt".into(),
            ok: true,
            details: vec![Detail::File(path), Detail::Removed("a-before".into()), Detail::Added("a-turn".into())],
            stopped: false,
        },
        Event::Said { text: "Updated.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { turn: 1, scope: scope.clone(), root: dir.to_string_lossy().into_owned(), files: 2 },
    ];
    let (guard, handle, terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    if company {
        let row = GitRow::Company(Company { others: vec!["Codex".to_string()] });
        cx.update(|cx| terminal.update(cx, |terminal, cx| assert!(terminal.chat_put_under_turn(footer, row, cx), "the line is put under the turn")));
    }
    (guard, handle, view, dir, footer)
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// A window tall enough for the whole turn.
fn made_room(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
}

/// Presses the card's `Undo all` and lets what it began finish.
fn press_undo_all(cx: &mut TestAppContext, handle: AnyWindowHandle, footer: usize) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, &format!("turn-revert-{footer}"))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn undo_all_on_a_turn_that_another_agent_shared_asks_and_names_what_it_would_put_back_and_writes_nothing_before_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir, footer) = a_turn_in_a_shared_folder(cx, "asks", true);
    made_room(cx, handle);
    // The line under the end of the turn is drawn.
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_of(window, cx);
        assert!(drawn.keys().any(|name| name.starts_with("chat-turn-git-company-")), "the line that says another agent was there is drawn: {:?}", drawn.keys().filter(|name| name.starts_with("chat-turn")).collect::<Vec<_>>());
    })
    .unwrap();

    press_undo_all(cx, handle, footer);
    cx.update_window(handle, |_, window, cx| {
        let asked = frames_of(window, cx);
        for name in ["undo-line-1", "undo-own-1", "undo-all-1", "undo-cancel-1"] {
            assert!(asked.contains_key(name), "{name} is drawn: {:?}", asked.keys().filter(|name| name.starts_with("undo")).collect::<Vec<_>>());
        }
        let said = view.read(cx).undo_said().expect("the question is said under the card");
        assert!(said.contains("b.txt"), "the file that this agent did not edit is named: {said}");
        assert!(!said.contains("a.txt"), "the file that it did edit is not one of those that are asked about: {said}");
    })
    .unwrap();
    assert_eq!((read(&dir, "a.txt").as_str(), read(&dir, "b.txt").as_str()), ("a-turn\n", "b-by-the-other-agent\n"), "nothing is written until it is answered");
}

#[gpui_kit::test]
fn the_answer_that_puts_back_only_the_agents_own_files_leaves_the_file_of_the_other_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir, footer) = a_turn_in_a_shared_folder(cx, "own", true);
    made_room(cx, handle);
    press_undo_all(cx, handle, footer);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "undo-own-1")).unwrap();
    cx.run_until_parked();
    assert_eq!(read(&dir, "a.txt"), "a-before\n", "the file that this agent edited is back");
    assert_eq!(read(&dir, "b.txt"), "b-by-the-other-agent\n", "the other agent's file is where it was");
    cx.update(|cx| assert!(view.read(cx).undo.is_none(), "the line is gone once it is done"));
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).turn_change_state(footer), chat_tools::HunkState::Rejected, "the card says the turn was put back");
        let _ = frames_of(window, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_answer_undo_all_puts_back_the_other_agents_file_too_and_cancel_puts_back_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _view, dir, footer) = a_turn_in_a_shared_folder(cx, "all", true);
    made_room(cx, handle);
    press_undo_all(cx, handle, footer);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "undo-cancel-1")).unwrap();
    cx.run_until_parked();
    assert_eq!((read(&dir, "a.txt").as_str(), read(&dir, "b.txt").as_str()), ("a-turn\n", "b-by-the-other-agent\n"), "cancel writes nothing");

    press_undo_all(cx, handle, footer);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "undo-all-1")).unwrap();
    cx.run_until_parked();
    assert_eq!((read(&dir, "a.txt").as_str(), read(&dir, "b.txt").as_str()), ("a-before\n", "b-before\n"), "what was asked for is done");
}

#[gpui_kit::test]
fn a_turn_that_nobody_shared_its_folder_with_is_undone_at_once_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir, footer) = a_turn_in_a_shared_folder(cx, "alone", false);
    made_room(cx, handle);
    press_undo_all(cx, handle, footer);
    assert_eq!((read(&dir, "a.txt").as_str(), read(&dir, "b.txt").as_str()), ("a-before\n", "b-before\n"), "no line, no question: the files of the turn go back");
    cx.update(|cx| assert!(view.read(cx).undo.is_none()));
}
