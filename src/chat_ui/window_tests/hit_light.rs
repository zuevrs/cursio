//! A Thread opened at the message that the one search found by the words said in it (find anything, `view_hit.rs`): the list goes to the
//! message and lights it as the find lights its hit, a Thread that is still loading waits for its messages and then goes, a long answer
//! is shown at the part that says the word, and the light goes out after a moment.

use super::*;
use crate::session_index::Words;

/// `turns` questions, each with its answer; the answer of turn `at` says `needle` and no other does.
fn a_long_thread(turns: usize, at: usize, needle: &str) -> Vec<Event> {
    let mut events = Vec::new();
    for turn in 0..turns {
        events.push(Event::User { text: format!("Question {turn}: how is part {turn} of the build kept?"), queued: false, files: Vec::new() });
        let text = if turn == at {
            format!("Part {turn} is kept by the {needle}, as the others are by the makefile.")
        } else {
            format!("Part {turn} is kept by the makefile and by nothing else.")
        };
        events.push(Event::Said { text, fresh: true });
        events.push(Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
    }
    events
}

/// The item of the Thread that says `needle` (the first).
fn item_that_says(terminal: &Entity<Terminal>, needle: &str, cx: &App) -> usize {
    let log = terminal.read(cx).chat().expect("a Thread");
    log.items.iter().position(|item| matches!(item, Item::Said(text) if text.contains(needle))).expect("the answer is in the Thread")
}

/// The names of the drawn boxes that mark a lit message.
fn lit(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with("chat-find-hit-")).cloned().collect()
}

/// Whether the box `inner` lies inside the box `outer` (a point of give for the border).
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.1 >= outer.1 - 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn a_thread_opened_at_a_hit_goes_to_the_message_and_lights_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_long_thread(60, 5, "zebrafish"));
    cx.update_window(handle, |_, window, cx| {
        let before = drawn_boxes(window, cx);
        assert!(lit(&before).is_empty(), "nothing is lit at rest: {:?}", lit(&before));
        let ix = item_that_says(&terminal, "zebrafish", cx);
        assert!(!before.contains_key(&format!("msg-row-{ix}")), "the message is far from where the Thread rests, at its end");
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
        let after = drawn_boxes(window, cx);
        assert_eq!(lit(&after), vec![format!("chat-find-hit-{ix}")], "the message that says it is lit, and no other");
        assert!(inside(after[&format!("chat-find-hit-{ix}")], after["chat-transcript"]), "it is in sight: {:?} in {:?}", after[&format!("chat-find-hit-{ix}")], after["chat-transcript"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_nth_message_that_says_the_words_is_the_one_that_is_lit(cx: &mut TestAppContext) {
    let mut said = a_long_thread(40, 3, "zebrafish");
    said.extend(a_long_thread(1, 0, "zebrafish"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_boxes(window, cx);
        let log = terminal.read(cx).chat().unwrap();
        let both: Vec<usize> = log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Said(text) if text.contains("zebrafish"))).map(|(ix, _)| ix).collect();
        assert_eq!(both.len(), 2);
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 1, cx));
        let after = drawn_boxes(window, cx);
        assert_eq!(lit(&after), vec![format!("chat-find-hit-{}", both[1])], "the second of the two says it last: {:?}", lit(&after));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_is_still_loading_waits_for_its_messages_and_then_goes_to_the_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // The pane was asked for a session and has not heard of it yet: the Thread shows that it loads.
    cx.update(|cx| {
        let loading = [Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s1".into()) }, Event::Loading { total: 180 }];
        // The window of a real pane is told that it changed when what the program said has been taken in; `hears` does not tell it.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&loading, cx);
            cx.notify();
        });
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let waiting = drawn_boxes(window, cx);
        assert!(lit(&waiting).is_empty(), "nothing is lit while it loads: {:?}", lit(&waiting));
    })
    .unwrap();
    // The messages come, and then the program is ready: the Thread looks at the log as it changes, goes to the message and lights it.
    cx.update(|cx| {
        let mut told = a_long_thread(60, 5, "zebrafish");
        told.push(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let ix = item_that_says(&terminal, "zebrafish", cx);
        let after = drawn_boxes(window, cx);
        assert_eq!(lit(&after), vec![format!("chat-find-hit-{ix}")], "{:?}", lit(&after));
        assert!(inside(after[&format!("chat-find-hit-{ix}")], after["chat-transcript"]), "it is in sight: {:?}", after.get("chat-transcript"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_hit_that_the_thread_does_not_hold_lights_nothing_and_is_not_kept_for_later(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_long_thread(30, 99, "zebrafish"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
        assert!(lit(&drawn_boxes(window, cx)).is_empty());
        // A message that says it comes afterwards is not lit by the old hit.
        terminal.update(cx, |terminal, cx| terminal.hears(&a_long_thread(1, 0, "zebrafish"), cx));
        assert!(lit(&drawn_boxes(window, cx)).is_empty(), "the hit was dropped when it was not found");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_long_answer_is_shown_at_the_part_that_says_the_word(cx: &mut TestAppContext) {
    let paragraphs: Vec<String> = (0..40)
        .map(|n| if n == 31 { format!("Paragraph {n} says the zebrafish at last.") } else { format!("Paragraph {n} is about the makefile and the build and what keeps it.") })
        .collect();
    let said = vec![
        Event::User { text: "Tell me everything.".into(), queued: false, files: Vec::new() },
        Event::Said { text: paragraphs.join("\n\n"), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_boxes(window, cx);
        let ix = item_that_says(&terminal, "zebrafish", cx);
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
        let after = drawn_boxes(window, cx);
        assert_eq!(lit(&after), vec![format!("chat-find-hit-{ix}")], "only the block that says it is lit: {:?}", lit(&after));
        assert!(inside(after[&format!("chat-find-hit-{ix}")], after["chat-transcript"]), "the block is in sight, not the top of the answer: {:?}", after.get("chat-transcript"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_light_goes_out_after_a_moment_and_comes_again_with_another_hit(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_long_thread(60, 5, "zebrafish"));
    let ix = cx.update_window(handle, |_, window, cx| {
        drawn_boxes(window, cx);
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
        assert_eq!(lit(&drawn_boxes(window, cx)).len(), 1, "lit at first");
        item_that_says(&terminal, "zebrafish", cx)
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(2_600));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let later = drawn_boxes(window, cx);
        assert!(lit(&later).is_empty(), "the light is out after its moment: {:?}", lit(&later));
        view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
        assert_eq!(lit(&drawn_boxes(window, cx)), vec![format!("chat-find-hit-{ix}")], "another hit lights it again");
    })
    .unwrap();
}
