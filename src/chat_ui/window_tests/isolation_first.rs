//! The first message of a Thread with `New worktree` chosen (`isolation`, `design27_new_task_as_a_chip`): it is not said to the agent that is up in the folder, the
//! window is asked to make the worktree, and the words stay in the field until it is there; words that are too long to be said at all make no worktree, and stay. The
//! stand-in window and its helpers are those of `isolation_chip.rs`.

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

/// `count` lines of fifty bytes each, the number first so that a cut shows where it fell.
fn lines_of(count: usize) -> String {
    (1..=count).map(|n| format!("{n:05} the quick brown fox jumps over the lazy dog\n")).collect()
}

/// What the Thread has said to itself in a quiet note, in order: the tone that the empty room can have (a red one ends it).
fn quiet_notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn a_first_message_too_long_to_say_makes_no_worktree_and_stays_in_the_field_with_its_files_and_the_choice(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("worktree-too-long");
    let (_guard, handle, terminal, view, _said) = thread_with(cx, Some(a_project(true)));
    let (heard, _listening) = listen(&view, cx);
    let file = super::a_file("first-words-too-long.txt");
    // 6,000 lines are 300 KB: words for the field (⇧⌘V; a megabyte and ten thousand lines are the most), and more than the 256 KiB that one command holds. The program drops such a
    // message and tells nobody, so a worktree made for it would be made for nothing.
    let text = lines_of(6_000);
    super::forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| {
            view.attach(&[file.clone()], cx);
            window.focus(&view.focus, cx);
        });
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let attached = cx.update(|cx| view.read(cx).attached());
    assert_eq!(attached.len(), 1, "the file is attached");
    assert!(cx.update(|cx| view.read(cx).draft(cx)) == text, "the words are in the field");
    // Return, and Return again over the same words: neither makes a worktree, tells an agent, or fills the Thread with the same line twice.
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
        cx.run_until_parked();
    }
    assert!(heard.borrow().iter().all(|choice| *choice == IsolationChoice::Look), "no worktree is asked for: {:?}", heard.borrow());
    assert!(super::said_so().is_empty(), "no agent is told it, in the old folder or in another: {:?}", super::said_so().len());
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.draft(cx) == text, "the words stay in the field");
        assert_eq!(view.attached(), attached, "and so does the file");
        assert!(view.held.is_empty(), "nothing is held for the agent that comes up in a worktree");
        assert!(
            view.isolation_now(cx).is_some_and(|isolation| isolation.worktree && isolation.making.is_none()),
            "the Thread is still in its room, with the worktree chosen: the next press is for a worktree too"
        );
        assert!(super::notes(&terminal, cx).is_empty(), "no red line: it would end the room, and the chip with it: {:?}", super::notes(&terminal, cx));
    });
    let said = cx.update(|cx| quiet_notes(&terminal, cx));
    assert_eq!(said, [crate::reasons::Reason::NotSentTooLong.at(crate::reasons::Spot::Note)], "the Thread says why nothing went, once");
    // The words are cut to what fits: the next press asks for the worktree, once, with the words that are left and the file that was there all along.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx)))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    let asked: Vec<IsolationChoice> = heard.borrow().iter().filter(|choice| **choice != IsolationChoice::Look).cloned().collect();
    assert_eq!(asked, [IsolationChoice::Make { words: "fix the build".into(), files: attached }]);
}

#[gpui_kit::test]
fn a_first_message_that_fits_asks_for_the_worktree_once_with_no_line_and_files_alone_are_a_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _said) = thread_with(cx, Some(a_project(true)));
    let (heard, _listening) = listen(&view, cx);
    let file = super::a_file("first-words-fits.txt");
    super::forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        view.update(cx, |view, cx| view.attach(&[file.clone()], cx));
    })
    .unwrap();
    cx.run_until_parked();
    let attached = cx.update(|cx| view.read(cx).attached());
    assert_eq!(attached.len(), 1, "the file is attached");
    let asked = || -> Vec<IsolationChoice> { heard.borrow().iter().filter(|choice| **choice != IsolationChoice::Look).cloned().collect() };
    // A file with no words is a first message: it asks for the worktree, once.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(asked(), [IsolationChoice::Make { words: String::new(), files: attached.clone() }]);
    // And so are words with it.
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("fix the build", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(asked(), [IsolationChoice::Make { words: "fix the build".into(), files: attached }]);
    assert!(super::said_so().is_empty(), "the agent that is up in the folder is told nothing: {:?}", super::said_so().len());
    assert!(cx.update(|cx| quiet_notes(&terminal, cx)).is_empty(), "a message that fits is turned away with no line");
}
