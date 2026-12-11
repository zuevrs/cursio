//! The first message of a Thread with `New worktree` chosen (`isolation`, `design27_new_task_as_a_chip`): it is not said to the agent that is up in the folder, the
//! window is asked to make the worktree, and the words stay in the field until it is there. The stand-in window and its helpers are those of `isolation_chip.rs`.

use super::isolation_chip::{a_project, drawn, listen, making, thread_with};
use super::*;

#[gpui_kit::test]
fn the_first_message_with_a_worktree_chosen_is_not_said_to_the_agent_and_asks_the_window_and_the_words_stay_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, said) = thread_with(cx, Some(a_project(true)));
    let (heard, _listening) = listen(&view, cx);
    super::forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        view.update(cx, |view, cx| view.add_text("fix the build", window, cx));
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(super::said_so().is_empty(), "the agent that is up in the folder is told nothing: {:?}", super::said_so());
    let asked: Vec<IsolationChoice> = heard.borrow().iter().filter(|choice| **choice != IsolationChoice::Look).cloned().collect();
    assert_eq!(asked, [IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() }]);
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "fix the build", "the words stay in the field until the worktree is there"));
    // While it is made, the same press asks for nothing more.
    *said.borrow_mut() = Some(making(ISOLATION_MAKING, false));
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "a second press while the worktree is made does nothing: {:?}", heard.borrow());
    // With `This folder` chosen the message goes to the agent as it always did.
    *said.borrow_mut() = Some(a_project(false));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(super::said_so().iter().any(|input| matches!(input, chat::Input::Say { text, .. } if text == "fix the build")), "the words went to the agent: {:?}", super::said_so());
}

#[gpui_kit::test]
fn the_first_message_with_a_worktree_chosen_asks_the_window_with_the_indent_of_its_first_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(a_project(true)));
    let (heard, _listening) = listen(&view, cx);
    super::forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("\n    fix the build\n    then the tests\n", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    let asked: Vec<IsolationChoice> = heard.borrow().iter().filter(|choice| **choice != IsolationChoice::Look).cloned().collect();
    assert_eq!(
        asked,
        [IsolationChoice::Make { words: "    fix the build\n    then the tests".into(), files: Vec::new() }],
        "the words that the Thread goes on with in its worktree are the ones that were written, with the indent of their first line"
    );
}
