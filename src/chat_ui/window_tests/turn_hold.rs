//! The row under the last row of a Thread whose turn a plugin that checks turns holds (`turn_hold`, b1508), in a window: why it is held, in the words that the
//! rail says; for an `ask` the question `Done?` with `Done anyway` and `Tell the agent`; a plain hold with no button. No agent and no plugin runs: the hold that
//! the window knows of is a cell that the test sets, as the workspace sets what the server told it (`Workspace::turn_hold_told`).

use super::*;
use crate::chat::Event;
use crate::wire::TurnHold;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

type Placed = (f32, f32, f32, f32);
type Boxes = BTreeMap<String, Placed>;

/// A turn that ended well: the person asked, the agent worked and said that it is green.
fn a_finished_turn() -> Vec<Event> {
    vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        Event::Said { text: "All green.".into(), fresh: true },
        Event::Done { how: chat::How::Fine, words: String::new(), secs: 4 },
    ]
}

/// The window drawn a few frames at `width` by `height`, and the boxes that are named in the last of them.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// Gives the Thread a place to ask which hold stands: the cell is what the window would have been told.
fn hold_cell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Rc<RefCell<Option<TurnHold>>> {
    let cell: Rc<RefCell<Option<TurnHold>>> = Rc::default();
    let said = cell.clone();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_hold_source(Rc::new(move |_: &gpui_kit::App| said.borrow().clone())))).unwrap();
    cell
}

fn held(ask: bool, reason: &str) -> Option<TurnHold> {
    Some(TurnHold { plugin: "Tests".into(), reason: reason.into(), ask })
}

fn lies_in(inner: Placed, outer: Placed) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 >= outer.1 - 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

fn names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("turn-hold")).collect()
}

#[gpui_kit::test]
fn a_hold_is_said_under_the_last_row_in_the_words_of_the_rail_and_a_plain_hold_has_no_button(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_finished_turn());
    let hold = hold_cell(cx, handle, &view);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(names(&boxes).is_empty(), "no hold, no row: {:?}", names(&boxes));

    *hold.borrow_mut() = held(false, "the suite is red");
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("turn-hold"), "the row is drawn: {:?}", names(&boxes));
    let says = format!("turn-hold-says-{}", crate::probe::slug("Held by Tests: the suite is red", String::new));
    assert!(boxes.contains_key(&says), "and says what the rail says: {:?}", names(&boxes));
    let (row, words) = (boxes["turn-hold"], boxes["turn-hold-words"]);
    assert!(lies_in(words, row), "the words are in the row: {words:?} in {row:?}");
    assert!(row.3 <= 28.0, "one line: {row:?}");
    assert!(
        !boxes.contains_key("turn-hold-done-anyway") && !boxes.contains_key("turn-hold-tell-agent") && !boxes.contains_key("turn-hold-question"),
        "a plain hold is words: {:?}",
        names(&boxes)
    );

    // The hold is gone from the window: so is the row, in its frame.
    *hold.borrow_mut() = None;
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(names(&boxes).is_empty(), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn an_ask_has_the_question_and_two_buttons_and_done_anyway_asks_the_window_to_let_the_turn_go(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_finished_turn());
    let hold = hold_cell(cx, handle, &view);
    let released = Rc::new(Cell::new(0u32));
    let count = released.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::TurnRelease) {
                count.set(count.get() + 1);
            }
        })
        .detach()
    });
    *hold.borrow_mut() = held(true, "Is 3 red tests fine?");
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    for name in ["turn-hold", "turn-hold-words", "turn-hold-question", "turn-hold-done-anyway", "turn-hold-tell-agent"] {
        assert!(boxes.contains_key(name), "{name} is drawn: {:?}", names(&boxes));
    }
    let row = boxes["turn-hold"];
    for name in ["turn-hold-words", "turn-hold-question", "turn-hold-done-anyway", "turn-hold-tell-agent"] {
        assert!(lies_in(boxes[name], row), "{name} is in the row: {:?} in {row:?}", boxes[name]);
    }
    let (question, done, tell) = (boxes["turn-hold-question"], boxes["turn-hold-done-anyway"], boxes["turn-hold-tell-agent"]);
    assert!(question.0 + question.2 <= done.0 + 1.0 && done.0 + done.2 <= tell.0 + 1.0, "in the order `Done?`, `Done anyway`, `Tell the agent`: {question:?} {done:?} {tell:?}");
    assert!(boxes["turn-hold-words"].1 + boxes["turn-hold-words"].3 <= question.1 + 1.0, "the question is under the reason");

    // `Done anyway` asks the window once; it sends nothing to the agent, and it is the window that asks the server.
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        click_on(window, cx, "turn-hold-done-anyway");
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(released.get(), 1, "one release");
    assert!(said_so().is_empty(), "nothing was said to the agent");
}

#[gpui_kit::test]
fn tell_the_agent_puts_the_reason_in_the_field_as_a_draft_and_sends_nothing_and_does_not_let_the_turn_go(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_finished_turn());
    let hold = hold_cell(cx, handle, &view);
    let released = Rc::new(Cell::new(0u32));
    let count = released.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::TurnRelease) {
                count.set(count.get() + 1);
            }
        })
        .detach()
    });
    *hold.borrow_mut() = held(true, "Two steps have no test");
    drawn(cx, handle, &view, 860.0, 900.0);
    let draft = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, "turn-hold-tell-agent");
            window.render_frame(cx);
            view.read(cx).draft(cx).to_string()
        })
        .unwrap();
    assert_eq!(draft, "Two steps have no test", "the plugin's reason, and nothing added to it");
    assert!(said_so().is_empty(), "a draft is never sent by itself");
    assert_eq!(released.get(), 0, "and the hold stays until the person sends it or says Done anyway");
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("turn-hold-done-anyway"), "the question stands: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_row_gives_way_to_the_line_of_a_turn_at_work_and_a_narrow_pane_keeps_the_buttons_whole(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_finished_turn());
    let hold = hold_cell(cx, handle, &view);
    *hold.borrow_mut() = held(true, "A long reason that says more than a narrow pane has room for, as plugins do when they explain");
    let boxes = drawn(cx, handle, &view, 300.0, 700.0);
    let row = boxes["turn-hold"];
    assert!(row.0 + row.2 <= 301.0, "the row is no wider than the pane: {row:?}");
    for name in ["turn-hold-question", "turn-hold-done-anyway", "turn-hold-tell-agent"] {
        assert!(lies_in(boxes[name], row), "{name} is whole in the row at 300 points: {:?} in {row:?}", boxes[name]);
    }
    assert!(lies_in(boxes["turn-hold-words"], row) && boxes["turn-hold-words"].3 < 30.0, "the words are cut, not wrapped: {:?}", boxes["turn-hold-words"]);
    // There is no room for the question and both buttons on one line: `Tell the agent` stands under `Done?` and `Done anyway`, and the room that the row keeps says so.
    let (question, done, tell) = (boxes["turn-hold-question"], boxes["turn-hold-done-anyway"], boxes["turn-hold-tell-agent"]);
    let middle = |at: (f32, f32, f32, f32)| at.1 + at.3 / 2.0;
    assert!(
        question.1 + question.3 <= tell.1 + 1.0 && (middle(question) - middle(done)).abs() < 1.0 && middle(tell) > middle(done) + 10.0,
        "`Done?` and `Done anyway` stand on one line and `Tell the agent` under them: {question:?} {done:?} {tell:?}"
    );
    let want = super::super::turn_hold::room(&held(true, "x").unwrap(), true) - 4.0;
    assert!((row.3 - want).abs() < 1.5, "the row is as high as the room it keeps ({want}): {row:?}");

    // The agent goes on before the server has said that the hold is gone: the line of the turn stands, and the stale row does not stand with it.
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[Event::User { text: "fix it".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }],
                cx,
            )
        });
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    drawn(cx, handle, &view, 860.0, 900.0);
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line"), "the line of the turn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-live")).collect::<Vec<_>>());
    assert!(names(&boxes).is_empty(), "the row is not drawn while the line is: {:?}", names(&boxes));
}
