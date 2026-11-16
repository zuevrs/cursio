//! Pressing every tick of the strip (`history_rail.rs`) of a Thread whose turns have narrations inside shut runs of tools (`Shown::Run` and
//! `Shown::Inside`), and the card of each tick. (Until build167 this file pressed the rows of the strip's two-tab panel, `Your messages` and
//! `Agent messages`; the panel is gone and so are the rows of the agent's messages: an answer is told in the card of his message.)

use super::jump_glide::let_the_jump_end;
use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::history_rail::{answers_of, marks_of};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let event = gpui_kit::MouseMoveEvent {
        position: gpui_kit::point(px(x), px(y)),
        pressed_button: None,
        modifiers: gpui_kit::Modifiers::none(),
    };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
}

fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    move_to(window, cx, x, y);
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent {
        button: gpui_kit::MouseButton::Left,
        position,
        modifiers: gpui_kit::Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    let up = gpui_kit::MouseUpEvent {
        button: gpui_kit::MouseButton::Left,
        position,
        modifiers: gpui_kit::Modifiers::none(),
        click_count: 1,
    };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let found = boxes(cx, handle);
    let (x, y, w, h) = found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x + w / 2.0, y + h / 2.0)).unwrap();
    // The jump that a press takes glides (`build309`, his A900c): the clock goes on until it is over, and the list is where the cut put it.
    let_the_jump_end(cx, handle);
}

/// Three turns where each turn has two agent narrations inside a shut run of tools (one before the first tool, one between the two tools)
/// and one final answer: 3 user messages and 9 agent messages.
fn three_turns_with_narrations() -> Vec<Event> {
    let mut out = Vec::new();
    for turn in 0..3 {
        let user_body: String = (0..4)
            .map(|line| format!("User prompt {turn} line {line}: check the strip panel navigation."))
            .collect::<Vec<_>>()
            .join("\n");
        let final_body: String = (0..10)
            .map(|line| format!("Final answer {turn} line {line}: the turn finished after two tools and two narrations."))
            .collect::<Vec<_>>()
            .join("\n");
        out.push(Event::User { text: user_body, queued: false, files: Vec::new() });
        out.push(Event::Said {
            text: format!("First narration of turn {turn}: reading the module first."),
            fresh: true,
        });
        out.push(Event::ToolBegan {
            id: format!("t-{turn}-a"),
            title: format!("Read src/part_{turn}.rs"),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        });
        out.push(Event::ToolEnded {
            id: format!("t-{turn}-a"),
            title: format!("Read src/part_{turn}.rs"),
            ok: true,
            details: vec![Detail::File(format!("src/part_{turn}.rs")), Detail::Added("pub fn step() {}".into())],
            stopped: false,
        });
        out.push(Event::Said {
            text: format!("Second narration of turn {turn}: running the check now."),
            fresh: true,
        });
        out.push(Event::ToolBegan {
            id: format!("t-{turn}-b"),
            title: format!("cargo test part_{turn}"),
            kind: "bash".into(),
            parent: None,
            agent: None,
            args: None,
        });
        out.push(Event::ToolEnded {
            id: format!("t-{turn}-b"),
            title: format!("cargo test part_{turn}"),
            ok: true,
            details: vec![Detail::Output("test result: ok.".into())],
            stopped: false,
        });
        out.push(Event::Said { text: final_body, fresh: true });
        out.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    }
    out
}

fn in_sight_in_transcript(found: &Boxes, name: &str) -> bool {
    let Some(&(_, ty, _, th)) = found.get("chat-transcript") else { return false };
    let Some(&(_, y, _, h)) = found.get(name) else { return false };
    let top = y.max(ty);
    let bottom = (y + h).min(ty + th);
    bottom - top >= 12.0
}

#[gpui_kit::test]
fn pressing_every_tick_shows_the_message_and_keeps_the_pressed_tick_marked_and_each_tick_has_a_card_with_his_words_and_the_answers_start(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, three_turns_with_narrations());
    size_to(cx, handle, 1280.0, 700.0);

    let (marks, says) = cx.read(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        (marks_of(&log.items), answers_of(&log.items))
    });
    assert_eq!(marks.len(), 3, "three user messages: {marks:?}");
    assert_eq!(says.len(), 9, "nine agent messages (two narrations and one final answer per turn): {says:?}");

    // Press every tick (0..3), and again in another order, asserting the message box is in sight and the pressed tick is the one that is read.
    for row in [0usize, 1, 2, 1, 0, 2] {
        let tick_name = format!("history-tick-{row}");
        press_named(cx, handle, &tick_name);
        let now = boxes(cx, handle);
        let msg_name = format!("msg-box-{}", marks[row]);
        assert!(
            in_sight_in_transcript(&now, &msg_name),
            "tick {row} (item {}) should bring {msg_name} into sight in the transcript",
            marks[row]
        );
        assert_eq!(
            now.get("history-rail-active"),
            now.get(&tick_name),
            "tick {row} was pressed and must be the one that is read"
        );
    }

    // The pointer is on the strip after the presses: the card of the tick that is lit is up, and every tick has one. Each message has an answer
    // (the first of its turn is a narration inside a shut run), so each card is the two parts: his words and the start of the answer, 80 at
    // most and more than one part alone.
    for row in 0..3 {
        let tick = boxes(cx, handle)[&format!("history-tick-{row}")];
        cx.update_window(handle, |_, window, cx| move_to(window, cx, tick.0 + 2.0, tick.1 + tick.3 / 2.0)).unwrap();
        settle(cx, handle);
        crate::widgets::advance_clock(std::time::Duration::from_millis(250));
        settle(cx, handle);
        let now = boxes(cx, handle);
        let card = *now.get("history-card").unwrap_or_else(|| panic!("tick {row} has a card: {:?}", now.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>()));
        assert!(card.3 > 28.0 && card.3 <= 80.5, "tick {row}: his words and the start of the answer, two lines each at most: {card:?}");
    }

    // Pressing the last message (item 18, near the end of the Thread) marks it even while the end of the Thread stays in view, and scrolling up
    // somewhere else moves the mark to where the person is reading now.
    press_named(cx, handle, "history-tick-2");
    assert_eq!(boxes(cx, handle).get("history-rail-active"), boxes(cx, handle).get("history-tick-2"));
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(400.0), px(300.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(1200.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
    settle(cx, handle);
    let scrolled = boxes(cx, handle);
    assert_ne!(
        scrolled.get("history-rail-active"),
        scrolled.get("history-tick-2"),
        "when the person scrolls to read somewhere else, the mark follows where they read"
    );
}

#[gpui_kit::test]
fn retried_turns_and_empty_fences_are_not_listed_so_every_tick_has_a_message_in_the_thread(cx: &mut TestAppContext) {
    let mut events = three_turns_with_narrations();
    // Turn 3 fails and is tried again with the same prompt (`Fold::Again`), plus an empty fence chunk before the real answer.
    events.push(Event::User {
        text: "Retry this failing step until it passes.".into(),
        queued: false,
        files: Vec::new(),
    });
    events.push(Event::Done { how: How::Failed, words: "connection reset".into(), secs: 1 });
    events.push(Event::User {
        text: "Retry this failing step until it passes.".into(),
        queued: false,
        files: Vec::new(),
    });
    events.push(Event::Said { text: "```rust\n\n```".into(), fresh: true });
    events.push(Event::Said {
        text: "Recovered on the second try and finished the build.".into(),
        fresh: true,
    });
    events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });

    let (_guard, handle, terminal, _view) = chat_window(cx, true, events);
    size_to(cx, handle, 1280.0, 700.0);

    let (marks, says) = cx.read(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        (marks_of(&log.items), answers_of(&log.items))
    });
    assert_eq!(marks.len(), 4, "the retried User item is Fold::Again (Shown::Hidden) and is not a second tick: {marks:?}");
    assert_eq!(says.len(), 10, "the empty code fence is not listed as an answer: {says:?}");

    for (row, &item) in marks.iter().enumerate() {
        let tick_name = format!("history-tick-{row}");
        press_named(cx, handle, &tick_name);
        let now = boxes(cx, handle);
        assert!(in_sight_in_transcript(&now, &format!("msg-box-{item}")), "tick {row} (item {item}) is in sight");
        assert_eq!(now.get("history-rail-active"), now.get(&tick_name));
    }
}
