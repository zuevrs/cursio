//! Pressing every row of `Your messages` and `Agent messages` in the strip's panel (`history_rail.rs`), including narrations inside shut
//! runs of tools (`Shown::Run` and `Shown::Inside`).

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
    settle(cx, handle);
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
fn pressing_every_row_of_both_tabs_opens_shut_runs_shows_the_message_and_keeps_the_pressed_row_marked(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, three_turns_with_narrations());
    size_to(cx, handle, 1280.0, 700.0);

    let (marks, says) = cx.read(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        (marks_of(&log.items), answers_of(&log.items))
    });
    assert_eq!(marks.len(), 3, "three user messages: {marks:?}");
    assert_eq!(says.len(), 9, "nine agent messages (two narrations and one final answer per turn): {says:?}");

    // Point at the strip to open the panel on `Your messages`.
    let (sx, sy, sw, sh) = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, sx + sw / 2.0, sy + sh / 2.0)).unwrap();
    settle(cx, handle);

    // Press every row of `Your messages` (0..3), and reversed, asserting the message box is in sight and the pressed row stays marked.
    for row in [0usize, 1, 2, 1, 0, 2] {
        let row_name = format!("history-rail-row-{row}");
        press_named(cx, handle, &row_name);
        let now = boxes(cx, handle);
        let msg_name = format!("msg-box-{}", marks[row]);
        assert!(
            in_sight_in_transcript(&now, &msg_name),
            "Your messages row {row} (item {}) should bring {msg_name} into sight in the transcript",
            marks[row]
        );
        assert_eq!(
            now.get("history-rail-marked"),
            now.get(&row_name),
            "Your messages row {row} was pressed and must be history-rail-marked"
        );
    }

    // Switch to `Agent messages` and press every one of the 9 rows (including both narrations inside each turn's shut run).
    press_named(cx, handle, "history-rail-tab-agent");
    for row in (0..9).chain((0..8).rev()) {
        let row_name = format!("history-rail-row-{row}");
        press_named(cx, handle, &row_name);
        let now = boxes(cx, handle);
        let said_name = format!("chat-said-{}", says[row]);
        assert!(
            in_sight_in_transcript(&now, &said_name),
            "Agent messages row {row} (item {}) should open its run and bring {said_name} into sight in the transcript",
            says[row]
        );
        assert_eq!(
            now.get("history-rail-marked"),
            now.get(&row_name),
            "Agent messages row {row} (item {}) was pressed and must stay history-rail-marked",
            says[row]
        );
    }

    // A run that was opened by pressing a narration row can be shut again by clicking its fold line, and the choice stays the user's.
    press_named(cx, handle, "history-rail-row-0");
    let first_run = says[0];
    assert!(in_sight_in_transcript(&boxes(cx, handle), &format!("chat-said-{first_run}")));
    press_named(cx, handle, &format!("chat-fold-{first_run}"));
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    settle(cx, handle);
    assert!(
        !in_sight_in_transcript(&boxes(cx, handle), &format!("chat-said-{first_run}")),
        "clicking the fold line shuts the run again"
    );

    // Pressing a narration near the end of the Thread (row 6, item 15) marks row 6 even while the end of the Thread stays in view,
    // and scrolling up somewhere else moves history-rail-marked to where the person is reading now.
    let (sx, sy, sw, sh) = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, sx + sw / 2.0, sy + sh / 2.0)).unwrap();
    settle(cx, handle);
    press_named(cx, handle, "history-rail-tab-agent");
    press_named(cx, handle, "history-rail-row-6");
    assert_eq!(boxes(cx, handle).get("history-rail-marked"), boxes(cx, handle).get("history-rail-row-6"));
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::ScrollWheel(gpui_kit::ScrollWheelEvent {
            position: gpui_kit::point(px(400.0), px(300.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(1200.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
    settle(cx, handle);
    let scrolled = boxes(cx, handle);
    assert_ne!(
        scrolled.get("history-rail-marked"),
        scrolled.get("history-rail-row-6"),
        "when the person scrolls to read somewhere else, history-rail-marked follows where they read"
    );
}

#[gpui_kit::test]
fn retried_turns_and_empty_fences_are_not_listed_so_every_row_in_both_tabs_has_a_message_in_the_thread(cx: &mut TestAppContext) {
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
    assert_eq!(marks.len(), 4, "the retried User item is Fold::Again (Shown::Hidden) and is not a second row: {marks:?}");
    assert_eq!(says.len(), 10, "the empty code fence is not listed as an answer: {says:?}");

    let (sx, sy, sw, sh) = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, sx + sw / 2.0, sy + sh / 2.0)).unwrap();
    settle(cx, handle);

    for (row, &item) in marks.iter().enumerate() {
        let row_name = format!("history-rail-row-{row}");
        press_named(cx, handle, &row_name);
        let now = boxes(cx, handle);
        assert!(in_sight_in_transcript(&now, &format!("msg-box-{item}")), "Your messages row {row} (item {item}) is in sight");
        assert_eq!(now.get("history-rail-marked"), now.get(&row_name));
    }

    press_named(cx, handle, "history-rail-tab-agent");
    for (row, &item) in says.iter().enumerate() {
        let row_name = format!("history-rail-row-{row}");
        press_named(cx, handle, &row_name);
        let now = boxes(cx, handle);
        assert!(in_sight_in_transcript(&now, &format!("chat-said-{item}")), "Agent messages row {row} (item {item}) is in sight");
        assert_eq!(now.get("history-rail-marked"), now.get(&row_name));
    }
}
