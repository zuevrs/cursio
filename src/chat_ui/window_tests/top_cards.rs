//! The two cards that stick to the top of a Thread while an answer is read: the message that is being answered (`chat-sticky-prompt`) and, under it, the drawer of the to-dos of the turn
//! (`chat-todos-drawer`). The settings may leave either out (`sticky_prompt` and `sticky_todos`, both on unless the file says they are off): the one that is left out is not drawn at any place the
//! list is read at, and the other is drawn as it was, so that a person who does not want a card over what is read can have the list of to-dos and not the message, or the message and not the list.
//! A Thread that is open and is told the switches after it was made is `live` below. A stand-in session, never a real agent.

use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};
use crate::chat::How;
use crate::config::Config;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The window: shorter than the answers, so that the list is read in the middle of one.
const WINDOW: (f32, f32) = (860.0, 520.0);
/// How far a turn of the wheel takes the reader, and how many turns there are: the three answers, read from their end up to their start.
const STEP: f32 = 29.0;
const STEPS: usize = 46;

/// Three turns, each with an answer of paragraphs and fenced code, and the list of to-dos that the last turn told.
fn conversation() -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..3 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing, and show the code"), queued: false, files: Vec::new() });
        let mut text = format!("Answer {turn}\n\n");
        for part in 0..8 {
            text.push_str(&format!("A paragraph of the answer, part {part}, which goes on a little.\n\n```rust\nfn part_{part}() {{\n    let x = {part};\n}}\n```\n\n"));
        }
        said.push(Event::Said { text, fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let todo = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
    let tasks = vec![todo("Split the lexer", TodoStatus::InProgress), todo("Add the tests", TodoStatus::Pending)];
    said.push(Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks }] });
    said
}

/// A turn of the wheel over the list: `up` points towards the start of the Thread.
fn wheel(window: &mut Window, cx: &mut App, up: f32) {
    let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(430.0), px(260.0)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(event, cx);
}

/// Frames until the list has settled (what sticks is made of what the frame before drew), then the boxes of the last one.
fn frames(window: &mut Window, cx: &mut App) -> Boxes {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// At how many of the places that the list is read at there is the card of the message, the drawer of to-dos, and the block they stand on.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    card: usize,
    drawer: usize,
    ground: usize,
}

/// The list read from its end up to its start, a turn of the wheel at a time.
fn read_up(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Seen {
    window.resize(gpui_kit::size(px(WINDOW.0), px(WINDOW.1)));
    window.bounds_changed(cx);
    view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
    let mut seen = Seen { card: 0, drawer: 0, ground: 0 };
    for step in 0..STEPS {
        if step > 0 {
            wheel(window, cx, STEP);
        }
        let boxes = frames(window, cx);
        seen.card += usize::from(boxes.contains_key("chat-sticky-prompt"));
        seen.drawer += usize::from(boxes.contains_key("chat-todos-drawer"));
        seen.ground += usize::from(boxes.contains_key("chat-sticky-ground"));
    }
    seen
}

/// A Thread that is made under this file, read from its end up to its start.
fn made_under(cx: &mut TestAppContext, file: &str) -> Seen {
    let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
    let (_guard, handle, _terminal, view) = with_test_config(config, || chat_window(cx, true, conversation()));
    cx.update_window(handle, |_, window, cx| read_up(window, cx, &view)).expect("the window is open")
}

/// What it takes to say that a card stood while the list was read: the places it stood at (of `STEPS`) are many, so a pass of one place is not luck.
const MANY: usize = 15;

#[gpui_kit::test]
fn a_file_that_says_nothing_has_both_cards_as_every_thread_had_them(cx: &mut TestAppContext) {
    for file in ["", "sticky_prompt = true\nsticky_todos = true"] {
        let seen = made_under(cx, file);
        assert!(seen.card >= MANY && seen.drawer >= MANY && seen.ground >= MANY, "{file:?}: both cards stand over the list at many of the {STEPS} places: {seen:?}");
    }
}

#[gpui_kit::test]
fn a_file_that_leaves_one_card_out_has_the_other_alone_and_one_that_leaves_both_out_has_none(cx: &mut TestAppContext) {
    let no_message = made_under(cx, "sticky_prompt = false");
    assert_eq!(no_message.card, 0, "without the message the card of the message is not drawn at any of the {STEPS} places: {no_message:?}");
    assert!(no_message.drawer >= MANY, "and the drawer of to-dos is, as it was: {no_message:?}");

    let no_todos = made_under(cx, "sticky_todos = false");
    assert_eq!(no_todos.drawer, 0, "without the to-dos the drawer is not drawn at any of the {STEPS} places: {no_todos:?}");
    assert!(no_todos.card >= MANY, "and the card of the message is, as it was: {no_todos:?}");

    let neither = made_under(cx, "sticky_prompt = false\nsticky_todos = false");
    assert_eq!(neither, Seen { card: 0, drawer: 0, ground: 0 }, "with both left out nothing sticks to the top, and the block they stand on is not drawn either");
}

/// A Thread that is open takes the two switches with no restart, and has the cards again when they are back on.
#[gpui_kit::test]
fn a_thread_that_is_open_takes_the_two_switches_with_no_restart_and_has_the_cards_again_when_they_are_back_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, conversation());
    let read = |cx: &mut TestAppContext| -> Seen { cx.update_window(handle, |_, window, cx| read_up(window, cx, &view)).expect("the window is open") };
    let both = read(cx);
    assert!(both.card >= MANY && both.drawer >= MANY, "a Thread that is made under a file that says nothing has both cards: {both:?}");
    cx.update(|cx| view.update(cx, |view, cx| view.set_sticky_cards(false, true, cx)));
    let drawer_only = read(cx);
    assert_eq!(drawer_only.card, 0, "told that the message is left out, its card is gone: {drawer_only:?}");
    assert!(drawer_only.drawer >= MANY, "and the drawer is as it was: {drawer_only:?}");
    cx.update(|cx| view.update(cx, |view, cx| view.set_sticky_cards(true, false, cx)));
    let card_only = read(cx);
    assert_eq!(card_only.drawer, 0, "told that the to-dos are left out, the drawer is gone: {card_only:?}");
    assert!(card_only.card >= MANY, "and the card is back: {card_only:?}");
    cx.update(|cx| view.update(cx, |view, cx| view.set_sticky_cards(true, true, cx)));
    let again = read(cx);
    assert!(again.card >= MANY && again.drawer >= MANY && again.ground >= MANY, "told that both are on, both stand again: {again:?}");
}
