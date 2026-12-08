//! The lines that wait, taken by hand and moved to the side (b2065, N09): a line of the queue is taken anywhere on it and let go on another, a blue line over the edge of the
//! line that the pointer is over says where it would land, and the lines between shift by one; the menu of a line has `Move to side`, which asks the line's words on the side
//! and takes the line out of the queue. The pointer is moved with the button down, as a hand does it, so what is tried is the kit's own drag. The rule of where a line may
//! land and the steps of a move are `view_strips::queue_drag`'s own tests.

use super::*;
use crate::chat::{Event, Input};
use gpui_kit::InputEvent as _;

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

/// A turn at work and three lines that wait for it, as the engine holds them.
fn three_wait() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        queued("one"),
        queued("two"),
        queued("three"),
    ]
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

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

fn middle(boxes: &Boxes, name: &str) -> (f32, f32) {
    let found = boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-queue")));
    (found.0 + found.2 / 2.0, found.1 + found.3 / 2.0)
}

fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place, with the button down.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// The button is let go where the pointer is.
fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The line named `from` is taken in the middle, carried a little way and then to the middle of the line named `to`: what is drawn with the pointer there.
fn carry_to(cx: &mut TestAppContext, handle: AnyWindowHandle, boxes: &Boxes, from: &str, to: &str) -> ((f32, f32), Boxes) {
    let (start, end) = (middle(boxes, from), middle(boxes, to));
    down(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 8.0, start.1 + 8.0));
    let over = glide(cx, handle, end);
    (end, over)
}

fn moves_told() -> Vec<(usize, usize)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::QueueMove { from, to, .. } => Some((from, to)),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn a_line_that_waits_is_taken_by_hand_and_let_go_on_another_which_it_goes_before_with_a_blue_line_where_it_lands(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    for n in 0..3 {
        assert!(boxes.contains_key(format!("chat-queue-grip-{n}").as_str()), "the sign of line {n} is the arrow and the grip: {:?}", names_with(&boxes, "chat-queue"));
    }
    assert!(!boxes.contains_key("chat-queue-landing"), "no blue line while nothing is carried");
    forget_told();
    // The third goes to the place of the first: from below, so it lands over the first's top edge.
    let (end, over) = carry_to(cx, handle, &boxes, "chat-queued-row-2", "chat-queued-row-0");
    let (line, first) = (over.get("chat-queue-landing").copied().unwrap_or_else(|| panic!("the blue line shows where it lands: {:?}", names_with(&over, "chat-queue"))), over["chat-queued-row-0"]);
    assert!((line.1 + line.3 / 2.0 - first.1).abs() <= 2.0, "it is over the top edge of the line it would go before: line {line:?}, line {first:?}");
    assert!(over.contains_key("chat-queue-ghost"), "the words of the line follow the pointer: {:?}", names_with(&over, "chat-queue"));
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three"], "nothing moved while the line is carried");
    release(cx, handle, end);
    assert_eq!(waiting(cx, &terminal), ["three", "one", "two"], "the line took the place of the first and the lines between shifted by one");
    assert_eq!(moves_told(), [(2, 1), (1, 0)], "the program is told one place at a time, so that no line is put out of its order");
    let after = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 900.0)).unwrap();
    assert!(!after.contains_key("chat-queue-landing"), "no blue line once it was let go");
}

#[gpui_kit::test]
fn a_line_carried_down_lands_after_the_one_it_is_over_and_the_blue_line_is_at_its_lower_edge(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    forget_told();
    let (end, over) = carry_to(cx, handle, &boxes, "chat-queued-row-0", "chat-queued-row-2");
    let (line, last) = (over.get("chat-queue-landing").copied().unwrap_or_else(|| panic!("the blue line shows where it lands: {:?}", names_with(&over, "chat-queue"))), over["chat-queued-row-2"]);
    assert!((line.1 + line.3 / 2.0 - (last.1 + last.3)).abs() <= 2.0, "it is at the lower edge of the line it would go after: line {line:?}, line {last:?}");
    release(cx, handle, end);
    assert_eq!(waiting(cx, &terminal), ["two", "three", "one"]);
    assert_eq!(moves_told(), [(0, 1), (1, 2)]);
}

#[gpui_kit::test]
fn a_line_let_go_on_itself_or_outside_every_line_stays_where_it_was_and_leaves_no_blue_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    forget_told();
    // On itself: carried a little way and back.
    let (end, over) = carry_to(cx, handle, &boxes, "chat-queued-row-1", "chat-queued-row-1");
    assert!(!over.contains_key("chat-queue-landing"), "no line over the line that is carried: {:?}", names_with(&over, "chat-queue"));
    release(cx, handle, end);
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three"]);
    // Outside: carried away from the card and let go there.
    let start = middle(&boxes, "chat-queued-row-2");
    down(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 8.0, start.1 + 8.0));
    glide(cx, handle, (5.0, 5.0));
    release(cx, handle, (5.0, 5.0));
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three"], "nothing moved");
    assert!(moves_told().is_empty(), "nothing was told to the program: {:?}", moves_told());
    let after = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 900.0)).unwrap();
    assert!(!after.contains_key("chat-queue-landing"), "and no blue line is left behind");
}

/// The third of three lines is taken and carried to the edge of the first; before it is let go the program says what became of the queue meanwhile (`meanwhile`), and then it is let go there.
/// Gives what waits at the end, and what the program was told.
fn carried_while(cx: &mut TestAppContext, meanwhile: Event) -> (Vec<String>, Vec<(usize, usize)>) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    forget_told();
    let (end, _) = carry_to(cx, handle, &boxes, "chat-queued-row-2", "chat-queued-row-0");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[meanwhile], cx)));
    release(cx, handle, end);
    (waiting(cx, &terminal), moves_told())
}

#[gpui_kit::test]
fn a_line_that_was_moved_by_the_program_while_it_was_carried_is_not_moved_from_the_place_it_was_taken_from(cx: &mut TestAppContext) {
    // The third line went up to the second place on the program's own word: the third place, where the hand took it from, is the line "two"'s now.
    let (waits, told) = carried_while(cx, Event::QueueMoved { from: 2, to: 1 });
    assert!(told.is_empty(), "a move from the place where another line stands would carry that line: {told:?} was told");
    assert_eq!(waits, ["one", "three", "two"], "the lines stand as the program put them");
}

#[gpui_kit::test]
fn a_line_let_go_after_the_first_line_left_the_queue_is_not_moved_from_a_place_that_the_queue_has_not_any_more(cx: &mut TestAppContext) {
    // The program took the first line to run it: the third line stands second now, and the third place, where the hand took it from, is no line's.
    let (waits, told) = carried_while(cx, Event::Unqueued { at: 0 });
    assert!(told.is_empty(), "the program is told no move of a place that its queue has not got: {told:?} was told");
    assert_eq!(waits, ["two", "three"], "the lines that wait keep their order");
}

#[gpui_kit::test]
fn a_menu_that_was_opened_before_the_queue_moved_does_not_take_back_the_line_that_stands_at_its_place_now(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    // The menu of the third line is open and is read.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "queue-more-2")).unwrap();
    cx.run_until_parked();
    let menu = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(menu.contains_key("queue-remove-2"), "the menu has its row for taking the line back: {:?}", names_with(&menu, "queue-"));
    // The program takes the first line to run it, so that the third line is the second now, and the third place is no line's.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Unqueued { at: 0 }], cx)));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "queue-remove-2")).unwrap();
    cx.run_until_parked();
    assert!(said_so().iter().all(|input| !matches!(input, Input::Unqueue { .. })), "no line is taken back from a place that was left: {:?}", said_so());
    assert_eq!(waiting(cx, &terminal), ["two", "three"], "and the lines that wait are as the program has them");
}

#[gpui_kit::test]
fn the_lines_that_wait_for_the_agent_to_come_up_are_carried_among_themselves_whole(cx: &mut TestAppContext) {
    // A Thread that has a message already (a person's own, above) keeps every line that waits in the strip: the first words stand as a row of the Thread only in a
    // Thread that begins (`show_first_words`), so this is the strip that listed all that waited, and the three lines are its own.
    let said = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None },
        Event::User { text: "an earlier message".into(), queued: false, files: Vec::new() },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    forget_told();
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            for words in ["one", "two", "three"] {
                view.update(cx, |view, cx| {
                    view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
                    view.empty = false;
                    view.send(window, cx);
                });
            }
            frames_with_card(window, cx, &view, "chat-foot-chip-queue")
        })
        .unwrap();
    let (end, over) = carry_to(cx, handle, &boxes, "chat-queued-row-2", "chat-queued-row-0");
    assert!(over.contains_key("chat-queue-landing"), "the blue line shows here too: {:?}", names_with(&over, "chat-queue"));
    release(cx, handle, end);
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["three", "one", "two"], "the line that waits for the agent went to the first place of the strip, whole");
    assert!(moves_told().is_empty(), "the program has none of them: it is not up");
}

#[gpui_kit::test]
fn the_menu_of_a_line_has_move_to_side_where_the_thread_may_have_one_and_the_line_goes_to_the_side_and_leaves_the_queue(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = super::side::thread(cx, true);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Started, queued("and then check the docs")], cx)
        })
    });
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    assert!(boxes.contains_key("queue-more-0"), "the line has its menu: {:?}", names_with(&boxes, "queue-"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "queue-more-0")).unwrap();
    cx.run_until_parked();
    let menu = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(menu.contains_key("queue-side-0"), "Move to side is a row of the menu: {:?}", names_with(&menu, "queue-"));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "queue-side-0")).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "a side opened");
    let field = cx.update(|cx| view.read(cx).side_field(cx).map(|field| field.read(cx).value().to_string()));
    assert_eq!(field.as_deref(), Some("and then check the docs"), "the line's words are the question of the side");
    assert!(waiting(cx, &terminal).is_empty(), "and the line is not in the queue any more: {:?}", waiting(cx, &terminal));
    assert!(said_so().iter().any(|input| matches!(input, Input::Unqueue { at: 0, text } if text == "and then check the docs")), "the program was told to let the line go: {:?}", said_so());
}

#[gpui_kit::test]
fn there_is_no_move_to_side_where_the_agent_cannot_fork_or_the_line_carries_files_or_a_side_is_open_already(cx: &mut TestAppContext) {
    // An agent that did not say it can fork has no side to offer: the menu would promise what a press could not do.
    let (_guard, handle, terminal, view, _standing) = super::side::thread(cx, false);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "run".into(), queued: false, files: Vec::new() }, Event::Started, queued("later")], cx)));
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    assert!(boxes.contains_key("queue-more-0"), "{:?}", names_with(&boxes, "queue-"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "queue-more-0")).unwrap();
    cx.run_until_parked();
    let menu = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(menu.contains_key("queue-edit-0") || menu.keys().any(|name| name.starts_with("queue-remove")), "the menu is open: {:?}", names_with(&menu, "queue-"));
    assert!(!menu.contains_key("queue-side-0"), "an agent that cannot fork has no Move to side: {:?}", names_with(&menu, "queue-"));
}

#[gpui_kit::test]
fn the_blue_line_goes_when_the_line_that_is_carried_is_no_longer_at_the_place_it_was_taken_from(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    let boxes = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    forget_told();
    let (end, over) = carry_to(cx, handle, &boxes, "chat-queued-row-2", "chat-queued-row-0");
    assert!(over.contains_key("chat-queue-landing"), "the blue line shows where it would land: {:?}", names_with(&over, "chat-queue"));
    // The program moves the line itself while the hand carries it: the third place, where the hand took it from, is the line "two"'s now, and letting go would move nothing.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::QueueMoved { from: 2, to: 1 }], cx)));
    // Mended to the test's own premise: a name that the frames of the carrying recorded stays in the probe until a frame draws it again or something forgets it, and the blue line that is not drawn any
    // more is drawn by no frame, so the box of the line over the first row is still in the table; the frames after the move are asked alone.
    crate::probe::forget();
    let over = glide(cx, handle, (end.0 + 1.0, end.1));
    assert!(!over.contains_key("chat-queue-landing"), "a blue line that promises a move that will not be made is not drawn: {:?}", names_with(&over, "chat-queue"));
    release(cx, handle, (end.0 + 1.0, end.1));
    assert!(moves_told().is_empty(), "and nothing was told to the program: {:?}", moves_told());
    assert_eq!(waiting(cx, &terminal), ["one", "three", "two"], "the lines stand as the program put them");
}
