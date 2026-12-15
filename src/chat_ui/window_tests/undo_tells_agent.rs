//! An undo of a turn tells the agent which files are back as they were (`chat::Input::Undone`), once, and only the files that were put back: a file that somebody changed since the turn
//! stays as it is and is not told. Nothing is shown of it to the person: the line under the turn says it already.

use super::undo_turns::{edit_turn_events, temp_repo};
use super::*;
use crate::checkpoint::Report;

/// What the window said to the agent about an undo, in order.
fn told_of_undo() -> Vec<chat::Input> {
    said_so().into_iter().filter(|input| matches!(input, chat::Input::Undone { .. })).collect()
}

fn files_told(files: &[&str], more: usize) -> chat::Input {
    chat::Input::Undone { files: files.iter().map(|name| name.to_string()).collect(), more }
}

#[gpui_kit::test]
fn an_undo_tells_the_agent_the_files_that_are_back_and_not_the_one_that_stayed(cx: &mut TestAppContext) {
    let dir = temp_repo("tells-agent");
    let scope = "chat-tells-agent";
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "a-before\n").unwrap();
    std::fs::write(&b, "b-before\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&a, "a-turn\n").unwrap();
    std::fs::write(&b, "b-turn\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();
    // A later hand edit to a.txt: it stays as it is when the rest is put back.
    std::fs::write(&a, "a-later\n").unwrap();

    let events = edit_turn_events(&dir, scope, &[("a.txt", "a-before\n", "a-turn\n"), ("b.txt", "b-before\n", "b-turn\n")]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    forget_told();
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
    assert!(told_of_undo().is_empty(), "nothing is told while the question about the changed file waits: {:?}", said_so());

    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        click_named(window, cx, "undo-rest-1");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "b-before\n");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a-later\n");
    assert_eq!(told_of_undo(), [files_told(&["b.txt"], 0)], "only the file that is back is told");

    // What the person reads is the line of the undo and nothing of what the agent is told.
    cx.update_window(handle, |_, _, cx| {
        let items = terminal.read(cx).chat().unwrap().items.clone();
        assert!(!items.iter().any(|item| format!("{item:?}").contains("back as they were")), "{items:?}");
    })
    .unwrap();

    // The turn is put back once: a second ask does nothing, and so tells nothing.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.revert_turn_changes(footer, window, cx);
            view.undo_last_turn(window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(told_of_undo().len(), 1, "a turn that is put back is told once: {:?}", told_of_undo());
}

#[gpui_kit::test]
fn an_undo_that_put_back_no_file_tells_the_agent_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.tell_what_is_back(&Report::default(), cx);
            view.tell_what_is_back(&Report { skipped: vec![crate::checkpoint::Skipped { path: "mine.rs".into(), why: crate::checkpoint::Why::Changed }], ..Report::default() }, cx);
        });
    })
    .unwrap();
    assert!(said_so().is_empty(), "no file is back, so the agent is told nothing: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.tell_what_is_back(&Report { restored: vec!["a.rs".into()], ..Report::default() }, cx));
    })
    .unwrap();
    assert_eq!(told_of_undo(), [files_told(&["a.rs"], 0)], "and one file that is back is told");
}
