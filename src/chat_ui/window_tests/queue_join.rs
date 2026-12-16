//! The lines that wait, picked to be combined into one and split apart again (`view_strips/queue_join.rs`), in a window of GPUI's test context. A line is picked by the name that the
//! program gave it, with the pointer (Command-click or Control-click adds a line, Shift-click runs the pick to the line pressed, the menu of a line has `Select`) or with the keys of the lines
//! (`x`, `c`, `u`, Escape), and nothing is asked of the program until `Combine` is pressed or `c` is. What the program would answer is told by hand: the lines that replace the picked ones,
//! or why it would not. The words of the field, the lines that were not picked and the order of the queue are read after each step. No agent runs.

use super::held_messages::hear;
use super::*;
use crate::chat::queue_join::{line_sum, QueueFact, Why, Words};
use crate::chat::{Event, Input};
use crate::reasons::{Reason, Spot};

fn waits(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() }
}

/// What the program tells of the lines that wait: the name of each, the sum of its words and files, how many messages a combination holds and whether it was changed.
fn named(lines: &[(u64, &str, &[&str], u32, bool)]) -> Event {
    Event::QueueFacts {
        lines: lines
            .iter()
            .map(|(id, text, files, parts, edited)| QueueFact {
                id: *id,
                sum: line_sum(text, &files.iter().map(|file| file.to_string()).collect::<Vec<_>>()),
                parts: *parts,
                edited: *edited,
            })
            .collect(),
        total: lines.len(),
    }
}

fn start() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue-join".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
    ]
}

/// A turn at work and four lines that wait for it, named: the second carries a file, and the first and the fourth say the same words.
fn four_wait() -> Vec<Event> {
    let mut said = start();
    said.extend([waits("one", &[]), waits("two", &["/tmp/proj/a.txt"]), waits("three", &[]), waits("one", &[])]);
    said.push(named(&[(11, "one", &[], 0, false), (12, "two", &["/tmp/proj/a.txt"], 0, false), (13, "three", &[], 0, false), (14, "one", &[], 0, false)]));
    said
}

/// The window with the app's keys bound and the keyboard in the field, drawn once, nothing told yet.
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

/// A press on the control that a script knows by this name, with these keys held.
fn click_with(window: &mut Window, cx: &mut App, name: &str, modifiers: gpui_kit::Modifiers) {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1 }), cx);
    window.render_frame(cx);
}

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

fn field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).composer.read(cx).value().to_string()).unwrap()
}

fn picked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Vec<u64> {
    cx.update_window(handle, |_, _, cx| view.read(cx).queue_picked(cx)).unwrap()
}

/// Where the keyboard is: in the field to write in, in the lines that wait, or elsewhere.
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> &'static str {
    cx.update_window(handle, |_, window, cx| {
        if view.read(cx).focus.is_focused(window) {
            "field"
        } else if view.read(cx).queue_focus.is_focused(window) {
            "lines"
        } else {
            "elsewhere"
        }
    })
    .unwrap()
}

/// The quiet lines that the Thread holds, in order.
fn quiet_lines(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, bad: false } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn joins_told() -> Vec<Vec<u64>> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::QueueJoin { ids } => Some(ids),
            _ => None,
        })
        .collect()
}

fn with_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, view, "chat-foot-chip-queue", 900.0)).unwrap()
}

// ---- the pointer ---------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_command_press_picks_a_line_and_a_shift_press_runs_the_pick_to_another_and_the_card_says_what_the_two_make_before_anything_is_asked(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, four_wait());
    let shut = with_card(cx, handle, &view);
    assert!(shut.contains_key("chat-queued-row-3") && !shut.contains_key("chat-queue-join"), "four lines, no pick: {:?}", names_with(&shut, "chat-queue"));

    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-1", held);
    })
    .unwrap();
    let one = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(picked(cx, handle, &view), [12], "the second line is picked, by its name");
    assert!(one.contains_key("chat-queue-pick-hint") && !one.contains_key("queue-join-go"), "one line says what to do next and has nothing to combine: {:?}", names_with(&one, "chat-queue"));

    cx.update_window(handle, |_, window, cx| click_with(window, cx, "chat-queued-row-2", gpui_kit::Modifiers::shift())).unwrap();
    let two = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(picked(cx, handle, &view), [12, 13], "the lines from the one picked first to the one pressed");
    for name in ["chat-queue-join", "chat-queue-join-words", "chat-queue-join-files", "queue-join-go", "queue-join-cancel", "chat-queue-picked-1", "chat-queue-picked-2"] {
        assert!(two.contains_key(name), "{name} is drawn with two lines picked: {:?}", names_with(&two, "chat-queue"));
    }
    assert!(!two.contains_key("chat-queue-picked-0") && !two.contains_key("chat-queue-picked-3"), "the lines that were not pressed are not picked");
    assert!(said_so().is_empty(), "nothing is asked of the program before Combine: {:?}", said_so());
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three", "one"], "the lines are as they were");
}

#[gpui_kit::test]
fn combine_asks_for_the_names_of_the_picked_lines_and_the_rows_change_only_when_the_program_answers_with_the_lines_that_replace_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, four_wait());
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-1", held);
        click_with(window, cx, "chat-queued-row-2", gpui_kit::Modifiers::shift());
        write(window, cx, &view, "half a thought");
    })
    .unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_with(window, cx, "queue-join-go", gpui_kit::Modifiers::none());
    })
    .unwrap();
    assert_eq!(joins_told(), [vec![12, 13]], "the program is asked by name, in the order of the queue: {:?}", said_so());
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three", "one"], "the window changes nothing of its own");
    assert!(picked(cx, handle, &view).is_empty(), "the pick is let go once it was asked");

    // The program answers: the two lines are one, where the first stood, and the others are as they were.
    hear(
        cx,
        handle,
        &terminal,
        vec![
            Event::QueueReplaced { at: 1, count: 2, with: vec![Words { text: "two\n\nthree".into(), files: vec!["/tmp/proj/a.txt".into()] }] },
            named(&[(11, "one", &[], 0, false), (15, "two\n\nthree", &["/tmp/proj/a.txt"], 2, false), (14, "one", &[], 0, false)]),
        ],
    );
    assert_eq!(waiting(cx, &terminal), ["one", "two\n\nthree", "one"], "the combination stands in the place of the first, and the lines around it are untouched");
    assert_eq!(field(cx, handle, &view), "half a thought", "what was written in the field and not sent is where it was");
    let after = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!after.contains_key("chat-queue-join") && after.contains_key("chat-queued-row-2"), "{:?}", names_with(&after, "chat-queue"));
}

/// The field has these words in it, and its flag of being empty is set as its change would set it.
fn write(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.empty = words.trim().is_empty();
    });
}

#[gpui_kit::test]
fn cancel_puts_the_pick_away_and_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, four_wait());
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-0", held);
        click_with(window, cx, "chat-queued-row-1", held);
    })
    .unwrap();
    assert_eq!(picked(cx, handle, &view), [11, 12]);
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_with(window, cx, "queue-join-cancel", gpui_kit::Modifiers::none());
    })
    .unwrap();
    let after = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(picked(cx, handle, &view).is_empty() && !after.contains_key("chat-queue-join"), "{:?}", names_with(&after, "chat-queue"));
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three", "one"]);
}

#[gpui_kit::test]
fn a_press_on_a_line_that_is_not_next_to_the_pick_begins_a_pick_again_so_that_no_line_is_left_out_between_two(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx, four_wait());
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-0", held);
        click_with(window, cx, "chat-queued-row-2", held);
    })
    .unwrap();
    assert_eq!(picked(cx, handle, &view), [13], "the third line stands alone: the second is between");
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-3", held);
    })
    .unwrap();
    assert_eq!(picked(cx, handle, &view), [13, 14], "the fourth is next to the third");
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-3", held);
    })
    .unwrap();
    assert_eq!(picked(cx, handle, &view), [13], "a line that is pressed again leaves the pick");
}

#[gpui_kit::test]
fn the_menu_of_a_line_picks_it_and_a_line_that_is_two_messages_has_split_in_its_menu_and_one_that_is_not_has_not(cx: &mut TestAppContext) {
    let mut said = start();
    said.extend([waits("one", &[]), waits("two\n\nthree", &[]), waits("four", &[])]);
    said.push(named(&[(21, "one", &[], 0, false), (22, "two\n\nthree", &[], 2, false), (23, "four", &[], 0, false)]));
    let (_guard, handle, _terminal, view) = opened(cx, said);
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-more-0", gpui_kit::Modifiers::none())).unwrap();
    cx.run_until_parked();
    let menu = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(menu.contains_key("queue-select-0") && !menu.contains_key("queue-split-0"), "a message has Select and no Split: {:?}", names_with(&menu, "queue-"));
    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-select-0", gpui_kit::Modifiers::none())).unwrap();
    cx.run_until_parked();
    assert_eq!(picked(cx, handle, &view), [21], "Select picks the line it was opened on");

    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-more-1", gpui_kit::Modifiers::none())).unwrap();
    cx.run_until_parked();
    let menu = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(menu.contains_key("queue-select-1") && menu.contains_key("queue-split-1"), "a combination has both: {:?}", names_with(&menu, "queue-"));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-split-1", gpui_kit::Modifiers::none())).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [Input::QueueSplit { id: 22, discard: false }], "the program is asked to split it, by its name");
}

#[gpui_kit::test]
fn a_combination_whose_words_were_changed_asks_before_it_is_split_and_keep_asks_nothing(cx: &mut TestAppContext) {
    let mut said = start();
    said.extend([waits("one", &[]), waits("two and a change", &[])]);
    said.push(named(&[(31, "one", &[], 0, false), (32, "two and a change", &[], 2, true)]));
    let (_guard, handle, terminal, view) = opened(cx, said);
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-more-1", gpui_kit::Modifiers::none())).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_with(window, cx, "queue-split-1", gpui_kit::Modifiers::none());
    })
    .unwrap();
    cx.run_until_parked();
    let ask = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(ask.contains_key("chat-queue-split-ask") && ask.contains_key("queue-split-go"), "the card asks first: {:?}", names_with(&ask, "chat-queue"));
    assert!(said_so().is_empty(), "a split that would put a change away is not asked of the program until it is said yes to: {:?}", said_so());
    // Keep: nothing happens.
    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-join-cancel", gpui_kit::Modifiers::none())).unwrap();
    let kept = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!kept.contains_key("chat-queue-split-ask"), "the question is put away: {:?}", names_with(&kept, "chat-queue"));
    assert!(said_so().is_empty());
    assert_eq!(waiting(cx, &terminal), ["one", "two and a change"]);
    // Split anyway: the change is let go, and the program is told so.
    cx.update_window(handle, |_, window, cx| click_with(window, cx, "queue-more-1", gpui_kit::Modifiers::none())).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_with(window, cx, "queue-split-1", gpui_kit::Modifiers::none());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_with(window, cx, "queue-split-go", gpui_kit::Modifiers::none());
    })
    .unwrap();
    assert_eq!(said_so(), [Input::QueueSplit { id: 32, discard: true }]);
}

// ---- the keys ------------------------------------------------------------------------------------

#[gpui_kit::test]
fn x_picks_the_lit_line_c_combines_and_escape_puts_the_pick_away_before_it_shuts_the_card_and_the_field_keeps_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, four_wait());
    // Words in the field with the caret at their start: Up is the lines' then.
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| {
            input.set_value("half a thought", window, cx);
            input.set_cursor_position(crate::chat_ui::end_of(""), window, cx);
        });
        view.update(cx, |view, _| view.empty = false);
        drawn_again(window, cx);
    })
    .unwrap();
    press(cx, handle, "up");
    assert_eq!(keyboard(cx, handle, &view), "lines");
    press(cx, handle, "x");
    assert_eq!(picked(cx, handle, &view), [14], "the lit line is the last: it is picked");
    press(cx, handle, "up");
    press(cx, handle, "up");
    press(cx, handle, "x");
    assert_eq!(picked(cx, handle, &view), [12], "the second line is not next to the fourth, so the pick began again at it");
    press(cx, handle, "down");
    press(cx, handle, "x");
    assert_eq!(picked(cx, handle, &view), [12, 13], "the third is next to the second: two are picked");
    forget_told();
    press(cx, handle, "c");
    assert_eq!(joins_told(), [vec![12, 13]], "c asks the program once, by name: {:?}", said_so());
    assert!(picked(cx, handle, &view).is_empty());
    assert_eq!(waiting(cx, &terminal), ["one", "two", "three", "one"], "the rows change when the program answers, not before");

    // Escape: the pick first, the card after.
    press(cx, handle, "x");
    assert!(!picked(cx, handle, &view).is_empty());
    let one = press(cx, handle, "escape");
    assert!(picked(cx, handle, &view).is_empty(), "the first Escape puts the pick away");
    assert!(one.contains_key("chat-queued-row-0"), "and leaves the card up: {:?}", names_with(&one, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "lines");
    let two = press(cx, handle, "escape");
    assert!(!two.contains_key("chat-queued-row-0"), "the second shuts the card: {:?}", names_with(&two, "chat-queue"));
    assert_eq!(keyboard(cx, handle, &view), "field");
    assert_eq!(field(cx, handle, &view), "half a thought", "the words that were written and not sent are where they were");
    assert!(!said_so().iter().any(|told| matches!(told, Input::Cancel | Input::Unqueue { .. })), "{:?}", said_so());
}

#[gpui_kit::test]
fn u_splits_the_lit_combination_and_means_nothing_on_a_message(cx: &mut TestAppContext) {
    let mut said = start();
    said.extend([waits("one", &[]), waits("two\n\nthree", &[])]);
    said.push(named(&[(41, "one", &[], 0, false), (42, "two\n\nthree", &[], 2, false)]));
    let (_guard, handle, _terminal, view) = opened(cx, said);
    press(cx, handle, "up");
    press(cx, handle, "up");
    forget_told();
    press(cx, handle, "u");
    assert!(said_so().is_empty(), "the first line is a message: there is nothing to split");
    press(cx, handle, "down");
    press(cx, handle, "u");
    assert_eq!(said_so(), [Input::QueueSplit { id: 42, discard: false }]);
    assert_eq!(keyboard(cx, handle, &view), "lines");
}

// ---- what the program tells and what the window will not use -------------------------------------

#[gpui_kit::test]
fn lines_that_have_no_name_or_whose_words_are_not_the_ones_the_program_named_are_not_picked(cx: &mut TestAppContext) {
    // No names told at all.
    let mut said = start();
    said.extend([waits("one", &[]), waits("two", &[])]);
    let (_guard, handle, terminal, view) = opened(cx, said);
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-0", held);
    })
    .unwrap();
    assert!(picked(cx, handle, &view).is_empty(), "a program that told no names cannot be asked to combine");
    // Names told for other words: the program's queue is not what the rows say now.
    hear(cx, handle, &terminal, vec![named(&[(51, "other", &[], 0, false), (52, "words", &[], 0, false)])]);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-0", held);
    })
    .unwrap();
    assert!(picked(cx, handle, &view).is_empty(), "names that are of other words are none of these rows'");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn a_pick_whose_lines_left_the_queue_is_gone_and_combine_asks_nothing_of_a_snapshot_that_is_stale(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx, four_wait());
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-1", held);
        click_with(window, cx, "chat-queued-row-2", held);
    })
    .unwrap();
    assert_eq!(picked(cx, handle, &view), [12, 13]);
    // The agent took the first line to run it (`Unqueued`), and the program tells the names of what is left: the picked are still there, one place up.
    hear(cx, handle, &terminal, vec![Event::Unqueued { at: 0 }, named(&[(12, "two", &["/tmp/proj/a.txt"], 0, false), (13, "three", &[], 0, false), (14, "one", &[], 0, false)])]);
    assert_eq!(picked(cx, handle, &view), [12, 13], "the lines are the same lines, wherever they stand");
    // A line that was picked is taken out of the queue, so the pick is not a pick any more.
    hear(cx, handle, &terminal, vec![Event::Unqueued { at: 0 }, named(&[(13, "three", &[], 0, false), (14, "one", &[], 0, false)])]);
    assert!(picked(cx, handle, &view).is_empty(), "one of the picked lines is gone");
    forget_told();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.queue_combine(cx))).unwrap();
    assert!(said_so().is_empty(), "nothing is asked of the program for lines that are not there: {:?}", said_so());
}

#[gpui_kit::test]
fn what_the_program_says_when_it_will_not_combine_is_said_once_in_a_quiet_line_and_no_news_is_not_said(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = opened(cx, four_wait());
    hear(cx, handle, &terminal, vec![Event::QueueRefused { split: false, why: Why::Few, id: 0 }]);
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(quiet_lines(cx, &terminal).is_empty(), "fewer than two lines is no news: {:?}", quiet_lines(cx, &terminal));
    hear(cx, handle, &terminal, vec![Event::QueueRefused { split: false, why: Why::Sending, id: 0 }]);
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(quiet_lines(cx, &terminal), [Reason::QueueJoinSending.at(Spot::Note)]);
    hear(cx, handle, &terminal, vec![Event::QueueRefused { split: false, why: Why::Sending, id: 0 }]);
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(quiet_lines(cx, &terminal).len(), 1, "the same words are not said twice in a row");
    hear(cx, handle, &terminal, vec![Event::QueueRefused { split: false, why: Why::Provider, id: 0 }]);
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(quiet_lines(cx, &terminal).last().map(String::as_str), Some(Reason::QueueJoinProvider.at(Spot::Note)));
}

// ---- a combination that is taken back to be changed ----------------------------------------------

#[gpui_kit::test]
fn a_combination_taken_back_to_be_changed_is_said_again_under_the_name_it_had_so_that_its_messages_come_back_with_it(cx: &mut TestAppContext) {
    let mut said = start();
    said.extend([waits("one", &[]), waits("two\n\nthree", &[]), waits("four", &[])]);
    said.push(named(&[(61, "one", &[], 0, false), (62, "two\n\nthree", &[], 2, false), (63, "four", &[], 0, false)]));
    let (_guard, handle, _terminal, view) = opened(cx, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        forget_told();
        view.update(cx, |view, cx| view.queue_edit(1, "two\n\nthree".into(), Vec::new(), window, cx));
        assert_eq!(said_so(), [Input::Unqueue { at: 1, text: "two\n\nthree".into() }], "it is taken out of the queue as any message is");
        forget_told();
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        let told = said_so();
        assert_eq!(told[0], Input::SayAgain { text: "two\n\nthree".into(), files: Vec::new(), was: 62 }, "said again under its name, which the program keeps its messages by: {told:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_taken_back_to_be_changed_is_said_as_it_always_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx, four_wait());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(2, "three".into(), Vec::new(), window, cx));
        forget_told();
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        let told = said_so();
        assert_eq!(told[0], Input::Say { text: "three".into(), files: Vec::new() }, "a plain message goes back as a plain message: {told:?}");
    })
    .unwrap();
}

// ---- the room -------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_buttons_of_the_card_are_inside_a_narrow_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx, four_wait());
    with_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers::secondary_key(cx);
        click_with(window, cx, "chat-queued-row-0", held);
        click_with(window, cx, "chat-queued-row-1", gpui_kit::Modifiers::shift());
        let narrow = drawn_at(window, cx, 360.0);
        for name in ["queue-join-go", "queue-join-cancel"] {
            let found = narrow.get(name).unwrap_or_else(|| panic!("{name} is drawn in a narrow pane: {:?}", names_with(&narrow, "queue-")));
            assert!(found.0 >= 0.0 && found.0 + found.2 <= 360.5, "{name} is inside the pane: {found:?}");
        }
    })
    .unwrap();
}
