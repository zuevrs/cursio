//! The keyboard among the lines that wait (Cursor's `queueRow*` commands): Up from the field goes into the card of the queue at its last line, the arrows walk the lines,
//! Escape goes back to the field,
//! Right takes a line back into the field,
//! Command-Backspace takes it out of the queue,
//! Shift-Up and Shift-Down move it one place,
//! and Enter says it now.
//! The keys are pressed as a hand presses them, through the window's own keymap; what is read is what stands on the screen (the line that is lit), where the keyboard is, and what the program was asked.
//! The rule of where an arrow goes is `view_strips::queue_walk`'s own tests.

use super::*;
use crate::chat::{Event, Input};

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

/// A turn at work and three lines that wait for it, as the engine holds them.
fn three_wait() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue-keys".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        queued("one"),
        queued("two"),
        queued("three"),
    ]
}

/// The window with the app's keys bound and the keyboard in the field to write in, drawn once, and nothing told yet.
fn opened(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        drawn_at(window, cx, 900.0);
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// A key, and the frames that follow it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

/// Command-Backspace, which is Control-Backspace on a PC: the key that takes a line out of the queue.
fn remove_key() -> &'static str {
    if crate::keymap::windows::windows_keys() { "ctrl-backspace" } else { "cmd-backspace" }
}

/// Which of the lines is lit: the row whose box is the box of the lit mark.
fn lit(boxes: &Boxes) -> Option<usize> {
    let mark = boxes.get("chat-queue-lit")?;
    let same = |a: &(f32, f32, f32, f32), b: &(f32, f32, f32, f32)| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5 && (a.2 - b.2).abs() < 0.5 && (a.3 - b.3).abs() < 0.5;
    (0..8).find(|n| boxes.get(format!("chat-queued-row-{n}").as_str()).is_some_and(|row| same(row, mark)))
}

/// What the Thread has as waiting, in order.
fn waiting(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::User { text, queued: true, .. } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Where the keyboard is: in the field to write in, in the lines that wait, or elsewhere.
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> &'static str {
    cx.update_window(handle, |_, window, cx| {
        if view.read(cx).focus.is_focused(window) {
            "field"
        } else if view.read(cx).keyboard_in_a_field(window, cx) {
            "lines"
        } else {
            "elsewhere"
        }
    })
    .unwrap()
}

/// What is in the field.
fn field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).composer.read(cx).value().to_string()).unwrap()
}

// ---- the arrows ---------------------------------------------------------------------------------

#[gpui_kit::test]
fn up_from_the_empty_field_opens_the_card_and_lights_the_last_line_and_the_arrows_walk_the_lines(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx, three_wait());
    assert_eq!(keyboard(cx, handle, &view), "field");
    let shut = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!shut.contains_key("chat-queued-row-0") && lit(&shut).is_none(), "the card of the queue is shut: {:?}", names_with(&shut, "chat-queue"));

    let first = press(cx, handle, "up");
    assert!(first.contains_key("chat-queued-row-2"), "Up opens the card of the queue: {:?}", names_with(&first, "chat-queue"));
    assert_eq!(lit(&first), Some(2), "and lights the last line, the one nearest to the field: {:?}", names_with(&first, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "lines", "the keyboard is on the lines, and the pane knows that it is the keyboard's");
    for (key, row) in [("up", Some(1)), ("up", Some(0)), ("up", Some(0)), ("down", Some(1)), ("down", Some(2))] {
        let boxes = press(cx, handle, key);
        assert_eq!(lit(&boxes), row, "{key} goes to line {row:?}");
        assert_eq!(keyboard(cx, handle, &view), "lines");
    }
    let past = press(cx, handle, "down");
    assert_eq!(lit(&past), None, "Down from the last line lights none");
    assert_eq!(keyboard(cx, handle, &view), "field", "and gives the keyboard back to the field");
    assert!(past.contains_key("chat-queued-row-2"), "the card stays up for the person to look at");
    assert!(said_so().is_empty(), "a walk asks nothing of the program: {:?}", said_so());
}

#[gpui_kit::test]
fn up_with_words_in_the_field_and_the_caret_at_their_end_is_the_editors_and_opens_no_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx, three_wait());
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| {
            input.set_value("a draft", window, cx);
            input.set_cursor_position(crate::chat_ui::end_of("a draft"), window, cx);
        });
        drawn_again(window, cx);
    })
    .unwrap();
    let after = press(cx, handle, "up");
    assert!(lit(&after).is_none() && !after.contains_key("chat-queued-row-0"), "Up with words in the field and the caret at their end does not go into the lines: {:?}", names_with(&after, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "field");
}

#[gpui_kit::test]
fn up_where_nothing_waits_is_the_historys_and_brings_the_last_message_back(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "an earlier message".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }];
    let (_guard, handle, _terminal, view) = opened(cx, said);
    let after = press(cx, handle, "up");
    assert!(lit(&after).is_none() && !after.contains_key("chat-queue-lit"), "nothing waits, so no line is lit: {:?}", names_with(&after, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "field");
    assert_eq!(field(cx, handle, &view), "an earlier message", "the arrow brought the last message back, as it always did");
}

// ---- Escape -------------------------------------------------------------------------------------

#[gpui_kit::test]
fn escape_shuts_the_card_gives_the_field_the_keyboard_and_does_not_stop_the_agent_or_take_a_line_out(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, three_wait());
    let up = press(cx, handle, "up");
    assert_eq!(lit(&up), Some(2));
    let after = press(cx, handle, "escape");
    assert!(lit(&after).is_none() && !after.contains_key("chat-queued-row-0"), "Escape puts the lines away: {:?}", names_with(&after, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "field", "the keyboard is the field's again");
    assert!(said_so().is_empty(), "Escape in an empty field stops a turn that is at work, and here it did not: {:?}", said_so());
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three"], "no line was taken out");
    // The next Escape is the field's own: it stops the turn, as it always did.
    press(cx, handle, "escape");
    assert!(said_so().iter().any(|told| matches!(told, Input::Cancel)), "the field's Escape is not lost: {:?}", said_so());
}

// ---- Right --------------------------------------------------------------------------------------

#[gpui_kit::test]
fn right_takes_the_lit_line_back_into_the_field_to_be_changed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, three_wait());
    press(cx, handle, "up");
    press(cx, handle, "up");
    forget_told();
    let after = press(cx, handle, "right");
    assert_eq!(said_so(), [Input::Unqueue { at: 1, text: "two".into() }], "the line that was lit was taken out of the queue, and the program was asked which");
    assert_eq!(waiting(cx, &terminal), ["one", "three"]);
    assert_eq!(field(cx, handle, &view), "two", "its words are in the field, to be changed");
    assert_eq!(keyboard(cx, handle, &view), "field");
    assert!(lit(&after).is_none(), "no line is lit once the keyboard has left them: {:?}", names_with(&after, "chat-queue"));
}

// ---- Command-Backspace --------------------------------------------------------------------------

#[gpui_kit::test]
fn command_backspace_takes_the_lit_line_out_of_the_queue_and_lights_the_one_that_came_up_or_the_one_above(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, three_wait());
    press(cx, handle, "up");
    press(cx, handle, "up");
    forget_told();
    let after = press(cx, handle, remove_key());
    assert_eq!(said_so(), [Input::Unqueue { at: 1, text: "two".into() }], "the line was taken out, and the program was asked which");
    assert_eq!(waiting(cx, &terminal), ["one", "three"]);
    assert_eq!(lit(&after), Some(1), "the line that came up into its row is lit: {:?}", names_with(&after, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "lines", "the keyboard stays among the lines");
    let last = press(cx, handle, remove_key());
    assert_eq!(waiting(cx, &terminal), ["one"]);
    assert_eq!(lit(&last), Some(0), "the last line was taken: the one above is lit");
    assert_eq!(field(cx, handle, &view), "", "a line taken out is not put into the field: that is Right");
    let none = press(cx, handle, remove_key());
    assert!(waiting(cx, &terminal).is_empty());
    assert!(lit(&none).is_none());
    assert_eq!(keyboard(cx, handle, &view), "field", "with no line left the keyboard is the field's");
}

// ---- Shift-Up and Shift-Down --------------------------------------------------------------------

#[gpui_kit::test]
fn shift_up_and_shift_down_move_the_lit_line_one_place_and_the_keyboard_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, three_wait());
    press(cx, handle, "up");
    forget_told();
    let up = press(cx, handle, "shift-up");
    assert_eq!(said_so(), [Input::QueueMove { from: 2, to: 1, text: Some("three".into()) }], "the program was asked to move the line that was lit, by its words");
    assert_eq!(waiting(cx, &terminal), ["one", "three", "two"]);
    assert_eq!(lit(&up), Some(1), "the keyboard went with the line: {:?}", names_with(&up, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "lines");
    press(cx, handle, "shift-up");
    assert_eq!(waiting(cx, &terminal), ["three", "one", "two"]);
    forget_told();
    let top = press(cx, handle, "shift-up");
    assert!(said_so().is_empty(), "nothing is above the first line, and nothing was asked: {:?}", said_so());
    assert_eq!(lit(&top), Some(0));
    let down = press(cx, handle, "shift-down");
    assert_eq!(waiting(cx, &terminal), ["one", "three", "two"]);
    assert_eq!(lit(&down), Some(1), "Shift-Down takes the line back down, and the keyboard stays on it");
}

// ---- Enter --------------------------------------------------------------------------------------

#[gpui_kit::test]
fn enter_and_space_say_the_lit_line_now_and_the_others_stay_as_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = opened(cx, three_wait());
    press(cx, handle, "up");
    press(cx, handle, "up");
    press(cx, handle, "up");
    forget_told();
    let after = press(cx, handle, "enter");
    // MENDED to the new fact: the settings say nothing, which is `interrupt`, so the press stops the turn (`SendNowStopping`) where it used to be the plain `SendNow`.
    assert_eq!(said_so(), [Input::SendNowStopping { at: 0, text: "one".into() }], "the first line is asked to go first");
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three"], "the window moves nothing itself: the program says what changed");
    assert_eq!(lit(&after), Some(0), "the keyboard stays on the line until the program has taken it");
    forget_told();
    press(cx, handle, "down");
    press(cx, handle, "space");
    assert_eq!(said_so(), [Input::SendNowStopping { at: 1, text: "two".into() }], "Space does what Enter does");
}
