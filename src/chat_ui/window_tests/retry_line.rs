//! The line that the working pill of a Thread says while omp waits to ask the provider again (`chat-retry-line`, in the place of the word
//! `Working`): it is read from the box that the window names for it, the notice is no row of thoughts, and it is gone when the agent goes
//! on. What is read as a notice and the words are in `acp/tests/omp_retry_line.rs`; what the log does is in `chat/retry_tests.rs`.

use super::*;
use crate::chat::Event;

/// The chunk of the real wait of 2026-10-23: a limit of requests, 30 s, the first of ten tries.
const REAL: &str = "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests\nRate limit reached for requests (type=1302)]\n";

/// A turn that runs, and has been told of a wait by `notice`.
fn waiting(notice: &str) -> Vec<Event> {
    vec![
        Event::User { text: "say one word".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 3 },
        Event::Thought { text: notice.into() },
    ]
}

/// What a window is told, and the Thread that shows it.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer rests on the middle of the control of this name as a hand rests, and the answer is whether a tooltip came up.
fn tip_comes_up(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    let (x, y) = cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"))
    })
    .expect("the window is open");
    let point_to = |cx: &mut TestAppContext, (x, y): (f32, f32)| {
        cx.update_window(handle, |_, window, cx| {
            let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    point_to(cx, (x, y));
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let came_up = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            crate::probe::forget_named("tooltip");
            window.render_frame(cx);
            crate::probe::drawn_of("tooltip").is_some()
        })
        .expect("the window is open");
    point_to(cx, (1.0, 1.0));
    cx.run_until_parked();
    came_up
}

#[gpui_kit::test]
fn the_working_pill_says_the_wait_in_one_line_before_its_time_and_the_fold_holds_no_notice(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, waiting(REAL));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        let (pill, line, time) = (boxes["chat-edge"], boxes["chat-retry-line"], boxes["chat-edge-time"]);
        assert!(line.0 >= pill.0 && line.0 + line.2 <= pill.0 + pill.2 + 0.5, "the line is in the pill: {line:?} {pill:?}");
        assert!(line.0 + line.2 <= time.0 + 0.5, "the time is after it: {line:?} {time:?}");
        assert!(line.3 <= 24.0, "one line: {line:?}");
        // It is as wide as its words, which are a sentence (about sixty-five characters in the small ink), and not as the one word that was there.
        assert!(line.2 > 250.0, "the sentence is drawn whole where there is room: {line:?}");
        // The notice was never a thought: no row of thoughts is drawn, and the conversation holds none.
        assert!(!boxes.keys().any(|name| name.starts_with("chat-thought")), "{:?}", boxes.keys().collect::<Vec<_>>());
        let log = terminal.read(cx).chat().expect("a conversation");
        assert!(!log.items.iter().any(|item| matches!(item, Item::Thought(_))), "{:?}", log.items);
        assert!(log.describe().contains(&"retry: The provider is limiting requests. Trying again in 30 s (1 of 10).".to_string()), "{:?}", log.describe());
        // The pill is the working line still: the dots turn and the time runs.
        assert!(boxes.contains_key("chat-stop"), "the turn is at work and can be stopped");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_goes_with_the_next_thing_the_agent_does_and_a_real_thought_is_a_row_as_before(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, waiting(REAL));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-retry-line") && !boxes.keys().any(|name| name.starts_with("chat-thought")));
    })
    .unwrap();
    // It thinks: the provider answered. The line is gone, the pill is still the working line, and the thought has its row.
    hear(cx, handle, &terminal, &view, vec![Event::Thought { text: "**Replying**\n\nOne word, then.".into() }]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-retry-line"), "{:?}", boxes.keys().collect::<Vec<_>>());
        // The pill said the work at this point; since A933a the line under the last row does, where the agent is not waiting, and the pill is not drawn.
        assert!(!boxes.contains_key("chat-edge") && boxes.contains_key("chat-stop"), "the turn is at work still, and the pill does not say it: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.keys().any(|name| name.starts_with("chat-thought")), "a thought of its own is a row, as ever: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
    // The next wait of the turn says itself again, and a word ends that too.
    hear(cx, handle, &terminal, &view, vec![Event::Thought { text: "\n[Retrying (2/10) in 30000ms: 429 Rate limit]\n".into() }]);
    cx.update_window(handle, |_, window, cx| assert!(frames_of(window, cx).contains_key("chat-retry-line"))).unwrap();
    hear(cx, handle, &terminal, &view, vec![Event::Said { text: "Done.".into(), fresh: true }]);
    cx.update_window(handle, |_, window, cx| assert!(!frames_of(window, cx).contains_key("chat-retry-line"))).unwrap();
}

#[gpui_kit::test]
fn a_turn_that_waits_for_nothing_has_no_line_and_the_end_of_a_turn_that_waited_takes_the_pill_away(cx: &mut TestAppContext) {
    let told = vec![
        Event::User { text: "say one word".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Reading src/a.rs".into()), secs: 3 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        // A turn that waits for nothing has no pill (A933a): the line under the last row says the work, and the pill comes only with the wait.
        assert!(!boxes.contains_key("chat-edge") && !boxes.contains_key("chat-retry-line"), "{:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
    hear(cx, handle, &terminal, &view, vec![Event::Thought { text: REAL.into() }]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-retry-line") && boxes.contains_key("chat-edge"), "a wait in the middle of a turn that did a tool is the pill's sentence");
    })
    .unwrap();
    hear(cx, handle, &terminal, &view, vec![Event::Done { how: chat::How::Failed, words: "gave up".into(), secs: 120 }]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-retry-line") && !boxes.contains_key("chat-edge"), "nothing is at work: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_reason_that_is_not_a_limit_has_the_other_words_and_a_tooltip_only_when_the_provider_gave_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, waiting("\n[Retrying (2/10) in 8000ms: 529 overloaded_error: Overloaded]\n"));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        let (pill, line) = (boxes["chat-edge"], boxes["chat-retry-line"]);
        assert!(line.2 > 200.0 && line.0 + line.2 <= pill.0 + pill.2 + 0.5, "{line:?} {pill:?}");
        let log = terminal.read(cx).chat().expect("a conversation");
        assert!(log.describe().contains(&"retry: The provider did not answer. Trying again in 8 s (2 of 10).".to_string()), "{:?}", log.describe());
    })
    .unwrap();
    assert!(tip_comes_up(cx, handle, "chat-retry-line"), "the provider's first line of reason is the tooltip of the line");
    // A reason with no words has nothing to say in a card.
    hear(cx, handle, &terminal, &view, vec![Event::Thought { text: "\n[Retrying (3/10) in 8000ms: ]\n".into() }]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-retry-line"), "{:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
    assert!(!tip_comes_up(cx, handle, "chat-retry-line"), "no reason, no card");
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_line_gives_way_to_the_time_and_the_pill_stays_inside_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, waiting(REAL));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(360.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let (pill, line, time) = (boxes["chat-edge"], boxes["chat-retry-line"], boxes["chat-edge-time"]);
        assert!(pill.0 + pill.2 <= 360.0 + 0.5, "the pill does not run out of the pane: {pill:?}");
        assert!(time.0 + time.2 <= pill.0 + pill.2 + 0.5 && line.0 + line.2 <= time.0 + 0.5, "the time is whole and after the line: {line:?} {time:?} {pill:?}");
        assert!(line.2 < 300.0, "the sentence is cut where the pane is narrow: {line:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_is_text_to_read_and_not_a_control_to_press(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, waiting(REAL));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-retry-line"));
        let misses = crate::controls::under_hit(super::super::hit_tests::NOT_PRESSED);
        assert!(misses.is_empty(), "the sentence of the pill stands on the list of what is not pressed, with its reason: {misses:?}");
    })
    .unwrap();
}
