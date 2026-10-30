//! The chip of a link to an issue or a pull request in a Thread's answer (`g5`, `build95_git_where_the_thread_is`), in the window: the link is
//! drawn as it always was until GitHub has answered for it, and then as a chip of the number that opens the same address and that a script
//! knows as `chat-issue-chip-N`; a link with words of its own keeps them; and the links of the answers are told to the window once, when
//! the Thread rests. What the window asks of GitHub for them is `workspace/ship/issue_chips_window_tests.rs`.
//!
//! The cache of the answers is the process's, shared by all the tests: each test names a repository of its own.

use super::*;
use crate::chat::Item;
use crate::chat_ui::issue_chip::{self, Known, Ref, Standing};

fn answer(text: &str) -> Event {
    Event::Said { text: text.to_string(), fresh: true }
}

/// The window drawn until it settles at 860 points, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn chips(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<&str> {
    boxes.keys().filter(|name| name.starts_with("chat-issue-chip")).map(String::as_str).collect()
}

#[gpui_kit::test]
fn a_link_is_drawn_as_it_always_was_until_github_has_answered_and_then_as_a_chip(cx: &mut TestAppContext) {
    let words = "Fixed in https://github.com/chips-a/widgets/pull/41 and tracked in https://github.com/chips-b/other/issues/3.\n";
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![answer(words)]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        assert!(chips(&boxes).is_empty(), "nobody has answered: both are links, as before: {:?}", chips(&boxes));
    })
    .unwrap();

    // GitHub answered for the first.
    issue_chip::remember(&Ref { owner: "chips-a".into(), repo: "widgets".into(), number: 41, pull: true }, Known { pull: true, title: "Add the parser".into(), standing: Standing::Merged });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        let boxes = drawn(window, cx);
        assert_eq!(chips(&boxes), ["chat-issue-chip-41"], "the one that was answered is a chip, and the other is still a link");
        let (_, _, width, height) = boxes["chat-issue-chip-41"];
        assert!((18.0..=24.0).contains(&height) && width >= 24.0, "a small chip that sits in the line of the words: {width} x {height}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_link_with_words_of_its_own_keeps_them_and_a_number_is_the_chip_it_names(cx: &mut TestAppContext) {
    let words = "The fix: [the parser change](https://github.com/chips-c/widgets/pull/7). And [#8](https://github.com/chips-c/widgets/issues/8).\n";
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![answer(words)]);
    for (number, pull) in [(7, true), (8, false)] {
        issue_chip::remember(&Ref { owner: "chips-c".into(), repo: "widgets".into(), number, pull }, Known { pull, title: "T".into(), standing: Standing::Open });
    }
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        assert_eq!(chips(&boxes), ["chat-issue-chip-8"], "the words of a person's own are not replaced by a number");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_links_of_an_answer_are_told_to_the_window_once_when_the_thread_rests(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Vec<Ref>>::new()));
    let kept = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::IssueRefs(refs) = event {
                kept.borrow_mut().push(refs.clone());
            }
        })
    });
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.chat_put(Item::Said("See https://github.com/chips-d/widgets/issues/5 and https://github.com/chips-d/widgets/pull/6.".into()), cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    let refs = told.borrow().clone();
    assert_eq!(refs.len(), 1, "one look: {refs:?}");
    assert_eq!(refs[0].iter().map(|each| (each.number, each.pull)).collect::<Vec<_>>(), [(5, false), (6, true)]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).unwrap();
    cx.run_until_parked();
    assert_eq!(told.borrow().len(), 1, "what was looked at is not told again");
}
