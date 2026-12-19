//! A turn that waits on a question while a command that has gone on for long is at work, and the row of that command in the line under the last row (`work_block.rs`): a press on it takes the
//! Thread to the command, where the last lines that it printed are under its row and follow it as more come; a command that ends on the way leaves the list where it is; and Back gives the list,
//! the keyboard and what was written beside the question and in its card back as they were, whether the row was pressed with the pointer or with a key, and after the Thread was told again.
//! Nothing is answered, picked or sent on the way. No agent runs: the window is told by hand what the engine would tell it, and the pane what the program says to a window that asks again.

use super::super::work_join::Key;
use super::edit_and_revert::{Boxes, click_named, drawn_at};
use super::follow_and_line;
use super::menus_and_slash::names_with;
use super::*;
use crate::chat::{AskKind, Detail, Event, Item, ToolState};
use crate::session::Incoming;
use std::time::Duration;

const CALL: &str = "c1";
const HEAD: &str = "chat-work-head";
const HALF: &str = "half a message";
const WORDS: &str = "fast enough for us";
/// How many lines the command has printed: more than the window is told of (`chat::LIVE_LINES`), so that the first of them are left out.
const PRINTED: usize = 150;
/// How many paragraphs the agent wrote after the command: more than a pane shows, so that the row of the command is a long way up from the end.
const AFTER: usize = 100;
/// The first row in sight at the end of the Thread is further down than this, and at a row near the top it is not.
const FAR: usize = 50;

/// Says what was not as it should be, and goes on, so that one run tells all of it.
macro_rules! expect {
    ($problems:expr, $holds:expr, $($why:tt)+) => {
        if !$holds {
            $problems.push(format!($($why)+));
        }
    };
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn tool(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "npm test".into(), kind: "execute".into(), parent: None, agent: None, args: None }
}

/// A question with a row for words of the person's own.
fn question(id: u64) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which screenshot?".into(),
        details: Vec::new(),
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape { free: Some("Other".into()), kept: true, ..chat::Shape::default() },
    }
}

fn paragraphs(count: usize) -> Vec<Event> {
    (0..count).map(|n| Event::Said { text: format!("Paragraph {n}. {}", "It goes on and on about the tests. ".repeat(6)), fresh: true }).collect()
}

fn line(prefix: &str, n: usize) -> String {
    format!("{prefix} {n} ... ok")
}

fn lines(prefix: &str, from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|n| line(prefix, n)).collect()
}

/// What the engine tells of a command at work that has printed `count` lines: the last of them that a box holds, and before them how many were left out (`chat::live_told`).
fn printed(id: &str, prefix: &str, count: usize) -> Event {
    let all: Vec<Detail> = (1..=count).map(|n| Detail::Output(line(prefix, n))).collect();
    Event::Output { id: id.into(), lines: chat::live_told(&all) }
}

fn ends(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: "npm test".into(), ok: true, details: vec![Detail::Output("Tests: all passed".into())], stopped: false }
}

/// The turn as the program holds it: the command that has printed a long way of lines, a long way of words after it, and the question that waits.
fn long_turn() -> Vec<Event> {
    let mut told = vec![user("run the tests"), tool(CALL), printed(CALL, "test", PRINTED)];
    told.extend(paragraphs(AFTER));
    told.extend([Event::Working { doing: Some("Reading".into()), secs: 4 }, question(31)]);
    told
}

/// The same with next to nothing after the command: all of it is in sight.
fn short_turn() -> Vec<Event> {
    vec![
        user("run the tests"),
        Event::Said { text: "I will run them.".into(), fresh: true },
        tool(CALL),
        printed(CALL, "test", PRINTED),
        Event::Working { doing: Some("Testing".into()), secs: 4 },
        question(31),
    ]
}

/// Two commands of the same words a long way apart, each with lines of its own: only the call that the agent gave each of them says which is which.
fn two_commands() -> Vec<Event> {
    let mut told = vec![user("run the tests"), tool("c1"), printed("c1", "first", PRINTED)];
    told.extend(paragraphs(40));
    told.extend([tool("c2"), printed("c2", "second", PRINTED)]);
    told.extend(paragraphs(60));
    told.extend([Event::Working { doing: Some("Reading".into()), secs: 4 }, question(31)]);
    told
}

/// A window over the turn, with the line of what it waits on to be shown at once and the card up over the field.
fn window_over(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update(|cx| view.update(cx, |view, _| view.work.long = Duration::ZERO));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(false);
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// The window drawn until it settles.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap()
}

/// The window at the end of a long Thread, which is eased into its place on the clock of the test (the caller holds the clock): the line under the last row drawn and opened by a press on its head.
fn open_the_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    follow_and_line::drawn(cx, handle, view);
    follow_and_line::pass(1000);
    let shut = follow_and_line::drawn(cx, handle, view);
    assert!(shut.contains_key(HEAD), "the head of the line is drawn at the end of the Thread: {:?}", names_with(&shut, "chat-"));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, HEAD)).unwrap();
    assert!(cx.update(|cx| view.read(cx).work_open()), "a press on the head opens the list");
    follow_and_line::pass(1000);
    follow_and_line::drawn(cx, handle, view)
}

/// The number of the row of the list that says it is doing this.
fn row_that_says(cx: &mut TestAppContext, view: &Entity<ChatView>, doing: &str) -> usize {
    let shown = cx.update(|cx| view.update(cx, |view, cx| view.work_shown(cx).map(|shown| shown.words())));
    let (_, rows) = shown.expect("the line stands");
    rows.iter().position(|(_, says)| says.as_deref() == Some(doing)).unwrap_or_else(|| panic!("no row says {doing:?}: {rows:?}"))
}

/// The first row of the list that is in sight.
fn place(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<usize> {
    cx.update(|cx| view.read(cx).spans.borrow().first_in_sight())
}

/// The command of this call as the Thread holds it, and the number of its row.
fn command(cx: &mut TestAppContext, terminal: &Entity<Terminal>, id: &str) -> (usize, chat::Tool) {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items
            .iter()
            .enumerate()
            .find_map(|(at, item)| match item {
                Item::Tool(tool) if tool.id == id => Some((at, tool.clone())),
                _ => None,
            })
            .expect("the command is in the Thread")
    })
}

/// What the shut row of a command at work shows under its line: the last five lines of what it printed.
fn tail(tool: &chat::Tool) -> Vec<String> {
    chat::tail_of(&tool.whole)
        .into_iter()
        .filter_map(|detail| match detail {
            Detail::Output(line) => Some(line),
            _ => None,
        })
        .collect()
}

fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
}

/// What the person said to the agent through the window since it was last forgotten (`forget_told`): an answer, a message, a Stop. What the window says of itself is no part of it.
fn said_by_the_person() -> Vec<chat::Input> {
    said_so()
        .into_iter()
        .filter(|input| {
            matches!(
                input,
                chat::Input::Answer { .. }
                    | chat::Input::Pick { .. }
                    | chat::Input::Reply { .. }
                    | chat::Input::Step { .. }
                    | chat::Input::Placed { .. }
                    | chat::Input::Say { .. }
                    | chat::Input::SayAgain { .. }
                    | chat::Input::SendNow { .. }
                    | chat::Input::Cancel
            )
        })
        .collect()
}

/// The press on the row of the command `id` as the row makes it, with the list at its end first: where the first row in sight was, and where it is after.
fn press_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, id: &str) -> (Option<usize>, Option<usize>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        drawn_at(window, cx, 700.0);
        let end = view.read(cx).spans.borrow().first_in_sight();
        view.update(cx, |view, cx| view.work_go(Key::Call(id.into()), "chat-work-item-1".into(), window, cx));
        drawn_at(window, cx, 700.0);
        let there = view.read(cx).spans.borrow().first_in_sight();
        (end, there)
    })
    .unwrap()
}

/// Back, and the window drawn after it. Whether it was this one's.
fn back(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let back = view.update(cx, |view, cx| view.cite_back(window, cx));
        window.render_frame(cx);
        back
    })
    .unwrap()
}

fn write_in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            window.focus(&view.focus, cx);
            view.typed_apart(words, window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

fn write_in_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text(words, window, cx)));
        window.render_frame(cx);
    })
    .unwrap();
}

/// Where a person leaves the keyboard.
#[derive(Clone, Copy, Debug)]
enum Keys {
    /// In the field of the message, with words in it.
    Field,
    /// In the card, after keys of its own.
    Card,
    /// In the line of the card for words of the person's own.
    Line,
}

fn put_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: Keys) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| match keys {
            Keys::Field => window.focus(&view.focus, cx),
            Keys::Card => window.focus(&view.ask.focus, cx),
            Keys::Line => {
                let line = view.ask.field.read(cx).focus.clone();
                window.focus(&line, cx);
            }
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// Where the keyboard is, in a word.
fn keyboard(view: &ChatView, window: &Window, cx: &App) -> &'static str {
    if view.ask.field.read(cx).focus.is_focused(window) {
        "the card's line"
    } else if view.ask.focus.is_focused(window) {
        "the card"
    } else if view.focus.is_focused(window) {
        "the field"
    } else {
        "elsewhere"
    }
}

/// What the window holds of the card and of the field beside it, and where the keyboard is: what Back has to give back as it was.
#[derive(Debug, PartialEq)]
struct Draft {
    of: Option<(u64, usize, u64)>,
    keys: bool,
    cursor: Option<usize>,
    picks: Vec<usize>,
    other: bool,
    shut: bool,
    in_the_card: String,
    in_the_field: String,
    keyboard: &'static str,
}

fn draft_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Draft {
    cx.update_window(handle, |_, window, cx| {
        let view = view.read(cx);
        Draft {
            of: view.ask.of,
            keys: view.ask.draft.keys,
            cursor: view.ask.draft.cursor,
            picks: view.ask.draft.picks.clone(),
            other: view.ask.draft.other,
            shut: view.ask.draft.shut,
            in_the_card: view.ask.field.read(cx).text().to_string(),
            in_the_field: view.draft(cx),
            keyboard: keyboard(view, window, cx),
        }
    })
    .unwrap()
}

/// The person writes beside the question and in its card, uses keys of the card's own there, and leaves the keyboard `keys`: what the window holds then.
fn written_by_the_person(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: Keys) -> Draft {
    write_in_field(cx, handle, view, HALF);
    write_in_card(cx, handle, view, WORDS);
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.ask.draft.keys = true;
            view.ask.draft.cursor = Some(1);
        })
    });
    put_keyboard(cx, handle, view, keys);
    frames(cx, handle);
    draft_of(cx, handle, view)
}

fn said(event: &Event) -> Incoming {
    Incoming::Chat(serde_json::to_string(event).expect("an event is words"))
}

/// What the pane hears from the server in one go (`handle_events`), as the window's pump hears one part of a burst; the Thread follows at the end of it.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, news: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(news, cx)));
    cx.run_until_parked();
}

fn program_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    hear(cx, terminal, events.iter().map(said).collect());
}

/// What the program says to a window that asks for the Thread again (`window_resend`): from its beginning, as it holds it.
fn told_again(held: &[Event]) -> Vec<Event> {
    let mut again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    again.extend(held.iter().cloned());
    again
}

/// The program tells the Thread again in parts of twenty events, as the pane's pump applies a long Thread (`flush_incoming_within`), and the window is drawn between the parts.
fn tell_the_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, again: &[Event]) {
    for part in again.chunks(20) {
        program_says(cx, terminal, part);
        frames(cx, handle);
    }
}

#[gpui_kit::test]
fn a_press_on_the_row_of_a_long_command_under_a_question_shows_the_last_lines_it_printed_and_they_follow_it(cx: &mut TestAppContext) {
    // The end of a long Thread is eased into its place, so the window is drawn until it has settled, on the clock of the test.
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = window_over(cx, long_turn());
    let open = open_the_line(cx, handle, &view);
    let row = row_that_says(cx, &view, "Running");
    let name = format!("chat-work-row-{row}");
    let (at, running) = command(cx, &terminal, CALL);
    let end = place(cx, &view);
    expect!(problems, open.contains_key(name.as_str()), "the row of the command is not drawn: {:?}", names_with(&open, "chat-work"));
    expect!(problems, end.is_some_and(|first| first > FAR), "the list is not at its end, far from the command: {end:?}");
    // The window was told the end of what the command printed, with a mark of how many lines were left out before it.
    expect!(problems, running.state == ToolState::Running, "the command is not at work: {:?}", running.state);
    expect!(problems, chat::live_left_out(&running.whole) == PRINTED - chat::LIVE_LINES, "the lines that were left out are not counted: {:?}", running.whole.first());
    expect!(problems, tail(&running) == lines("test", PRINTED - 4, PRINTED), "the row would show {:?}, which is not the last five lines", tail(&running));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name.as_str())).unwrap();
    let there = follow_and_line::drawn(cx, handle, &view);
    let first = place(cx, &view);
    expect!(problems, first.is_some_and(|first| first.abs_diff(at) <= 2), "the list is not at the command's row: {first:?}, the row is {at}");
    expect!(problems, cx.update(|cx| view.read(cx).cite_returns()), "Back has nowhere to put the list");
    expect!(problems, there.contains_key(format!("chat-tail-{at}").as_str()), "the last lines it printed are not under its row: {:?}", names_with(&there, "chat-tail-"));
    expect!(problems, cx.update(|cx| view.read(cx).ask_now(cx).is_some()), "the question does not wait any more");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    // More is printed while the person reads: the lines under the row move on to the end, and the list does not move.
    hears(cx, &terminal, &[printed(CALL, "test", PRINTED + 10)]);
    let more = follow_and_line::drawn(cx, handle, &view);
    let (_, running) = command(cx, &terminal, CALL);
    expect!(problems, tail(&running) == lines("test", PRINTED + 6, PRINTED + 10), "the row would show {:?}, which is not the last five lines of what came", tail(&running));
    expect!(problems, more.contains_key(format!("chat-tail-{at}").as_str()), "the lines went from under the row: {:?}", names_with(&more, "chat-tail-"));
    expect!(problems, place(cx, &view) == first, "the list moved when more came: {first:?}, then {:?}", place(cx, &view));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_that_ends_while_the_person_is_at_its_row_leaves_the_list_where_it_is_and_back_gives_the_draft_back(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = window_over(cx, long_turn());
    let before = written_by_the_person(cx, handle, &view, Keys::Line);
    let (at, _) = command(cx, &terminal, CALL);
    let (end, there) = press_the_row(cx, handle, &view, CALL);
    expect!(problems, end.is_some_and(|first| first > FAR), "the list is not at its end, far from the command: {end:?}");
    expect!(problems, there.is_some_and(|first| first.abs_diff(at) <= 2), "the list is not at the command's row: {there:?}, the row is {at}");
    expect!(problems, cx.update(|cx| view.read(cx).cite_returns()), "Back has nowhere to put the list");
    let boxes = frames(cx, handle);
    expect!(problems, boxes.contains_key(format!("chat-tail-{at}").as_str()), "the last lines it printed are not under its row: {:?}", names_with(&boxes, "chat-tail-"));
    let at_the_row = draft_of(cx, handle, &view);
    expect!(problems, at_the_row == before, "the press moved what was written or the keyboard: before {before:?}, at the row {at_the_row:?}");
    // The command ends while the person reads it: one line again, and the list is where it was.
    hears(cx, &terminal, &[ends(CALL)]);
    let over = frames(cx, handle);
    let (_, ended) = command(cx, &terminal, CALL);
    expect!(problems, ended.state == ToolState::Done, "the command is not over: {:?}", ended.state);
    expect!(problems, names_with(&over, "chat-tail-").is_empty(), "the lines of a command that is over are still under its row: {:?}", names_with(&over, "chat-tail-"));
    expect!(problems, place(cx, &view).is_some_and(|first| first.abs_diff(at) <= 2), "the list moved from the command's row when the command ended: {there:?}, then {:?}, the row is {at}", place(cx, &view));
    expect!(problems, cx.update(|cx| view.read(cx).cite_returns()), "Back lost its place when the command ended");
    let when_over = draft_of(cx, handle, &view);
    expect!(problems, when_over == before, "the end of the command moved what was written or the keyboard: before {before:?}, then {when_over:?}");
    // Back gives the list, the keyboard and what was written back.
    expect!(problems, back(cx, handle, &view), "Back was not this one's");
    frames(cx, handle);
    let after = draft_of(cx, handle, &view);
    expect!(problems, after == before, "Back did not give back what was written and the keyboard: before {before:?}, after {after:?}");
    expect!(problems, place(cx, &view).is_some_and(|first| first > FAR), "Back did not put the list at its end: {:?}", place(cx, &view));
    expect!(problems, !cx.update(|cx| view.read(cx).cite_returns()), "Back is not spent");
    expect!(problems, cx.update(|cx| view.read(cx).ask_now(cx).is_some()), "the question does not wait any more");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A press of the pointer on the row of the command, with words written beside the question and in its card and the keyboard `keys`: the pointer does not move the keyboard, and Back gives it
/// back to where it was and not to the row, with all that was written.
fn pointer_press(cx: &mut TestAppContext, keys: Keys) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, _terminal, view) = window_over(cx, short_turn());
    let before = written_by_the_person(cx, handle, &view, keys);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, HEAD);
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
    expect!(problems, cx.update(|cx| view.read(cx).work_open()), "{keys:?}: a press on the head did not open the list");
    let row = row_that_says(cx, &view, "Running");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, format!("chat-work-row-{row}").as_str())).unwrap();
    expect!(problems, cx.update(|cx| view.read(cx).cite_returns()), "{keys:?}: the press did not take the Thread to the command");
    let pressed = draft_of(cx, handle, &view);
    expect!(problems, pressed == before, "{keys:?}: the press moved what was written or the keyboard: before {before:?}, after {pressed:?}");
    expect!(problems, back(cx, handle, &view), "{keys:?}: Back was not this one's");
    let after = draft_of(cx, handle, &view);
    expect!(problems, after == before, "{keys:?}: Back did not give back what was written and the keyboard: before {before:?}, after {after:?}");
    expect!(problems, said_by_the_person().is_empty(), "{keys:?}: something was said: {:?}", said_by_the_person());
    problems
}

#[gpui_kit::test]
fn back_after_a_press_of_the_pointer_leaves_the_keyboard_in_the_field_where_it_was(cx: &mut TestAppContext) {
    let problems = pointer_press(cx, Keys::Field);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn back_after_a_press_of_the_pointer_leaves_the_keyboard_in_the_card_where_it_was(cx: &mut TestAppContext) {
    let problems = pointer_press(cx, Keys::Card);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn back_after_a_press_of_the_pointer_leaves_the_keyboard_in_the_line_of_the_card_where_the_answer_was_being_written(cx: &mut TestAppContext) {
    let problems = pointer_press(cx, Keys::Line);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_key_press_on_a_row_takes_the_keyboard_to_the_field_before_the_row_goes_out_of_sight_and_back_leaves_it_there(cx: &mut TestAppContext) {
    // The end of a long Thread is eased into its place, so the window is drawn until it has settled, on the clock of the test.
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = window_over(cx, long_turn());
    let open = open_the_line(cx, handle, &view);
    let row = row_that_says(cx, &view, "Running");
    let door = format!("chat-work-item-{row}");
    let (at, _) = command(cx, &terminal, CALL);
    expect!(problems, open.contains_key(format!("chat-work-row-{row}").as_str()), "the row of the command is not drawn: {:?}", names_with(&open, "chat-work"));
    // A Tab to the row: the keyboard is on its stop, as it is when a key is about to press the row.
    let on = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                let stop = view.stop_handle(&door, cx);
                window.focus(&stop, cx);
            });
            window.render_frame(cx);
            crate::controls::stop_here(window)
        })
        .unwrap();
    expect!(problems, on.as_deref() == Some(door.as_str()), "the keyboard is not on the row of the command: {on:?}");
    // Return presses the row as a click does: the Thread goes up to the command, and the line that the row is in stays under the last row.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.work_go(Key::Call(CALL.into()), door.clone(), window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    let there = follow_and_line::drawn(cx, handle, &view);
    let first = place(cx, &view);
    expect!(problems, first.is_some_and(|first| first.abs_diff(at) <= 2), "the list is not at the command's row: {first:?}, the row is {at}");
    expect!(problems, there.contains_key(format!("chat-tail-{at}").as_str()), "the last lines it printed are not under its row: {:?}", names_with(&there, "chat-tail-"));
    let (in_the_field, on_a_stop) = cx.update_window(handle, |_, window, cx| (view.read(cx).focus.is_focused(window), crate::controls::stop_here(window))).unwrap();
    expect!(problems, in_the_field, "the keyboard is not in the field, which is drawn: it is on {on_a_stop:?}, which is not drawn once the list has gone up");
    // The command ends while the person reads it, and the row that was pressed is gone with the list that held it.
    hears(cx, &terminal, &[ends(CALL)]);
    follow_and_line::drawn(cx, handle, &view);
    expect!(problems, back(cx, handle, &view), "Back was not this one's");
    follow_and_line::pass(1000);
    follow_and_line::drawn(cx, handle, &view);
    let after = cx.update_window(handle, |_, window, cx| keyboard(view.read(cx), window, cx)).unwrap();
    expect!(problems, after == "the field", "the keyboard is not in the field after Back: {after}");
    expect!(problems, cx.update(|cx| view.read(cx).ask_now(cx).is_some()), "the question does not wait any more");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn the_draft_and_the_commands_are_as_they_were_when_the_thread_is_told_again_at_a_command_and_a_press_goes_to_the_command_of_its_call(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let held = two_commands();
    let (_guard, handle, terminal, view) = window_over(cx, held.clone());
    let before = written_by_the_person(cx, handle, &view, Keys::Line);
    let (first, second) = (command(cx, &terminal, "c1"), command(cx, &terminal, "c2"));
    expect!(problems, second.0 > first.0 + 30, "the commands are not far apart: rows {} and {}", first.0, second.0);
    // The person is at the second command when the link breaks and is mended and the program tells the Thread again.
    let (_, there) = press_the_row(cx, handle, &view, "c2");
    expect!(problems, there.is_some_and(|row| row.abs_diff(second.0) <= 2), "the list is not at the second command: {there:?}, its row is {}", second.0);
    let boxes = frames(cx, handle);
    expect!(problems, names_with(&boxes, "chat-tail-") == [format!("chat-tail-{}", second.0)], "the lines under the row are not the second command's alone: {:?}", names_with(&boxes, "chat-tail-"));
    hear(cx, &terminal, vec![Incoming::Reconnecting]);
    frames(cx, handle);
    hear(cx, &terminal, vec![Incoming::Reconnected]);
    frames(cx, handle);
    tell_the_thread(cx, handle, &terminal, &told_again(&held));
    frames(cx, handle);
    // Each call is the command it was, with the lines it printed, and the rows are looked for again by the call.
    let (first, second) = (command(cx, &terminal, "c1"), command(cx, &terminal, "c2"));
    expect!(problems, first.1.state == ToolState::Running && second.1.state == ToolState::Running, "a command is not at work: {:?} {:?}", first.1.state, second.1.state);
    expect!(problems, tail(&first.1) == lines("first", PRINTED - 4, PRINTED), "the first command's lines are {:?}", tail(&first.1));
    expect!(problems, tail(&second.1) == lines("second", PRINTED - 4, PRINTED), "the second command's lines are {:?}", tail(&second.1));
    expect!(problems, cx.update(|cx| view.read(cx).cite_returns()), "Back lost its place when the Thread was told again");
    let told = draft_of(cx, handle, &view);
    expect!(problems, told == before, "telling the Thread again moved what was written or the keyboard: before {before:?}, after {told:?}");
    expect!(problems, back(cx, handle, &view), "Back was not this one's");
    frames(cx, handle);
    let after = draft_of(cx, handle, &view);
    expect!(problems, after == before, "Back did not give back what was written and the keyboard: before {before:?}, after {after:?}");
    // A press on the first command goes to its row and shows its lines, though the two are called the same.
    let (_, there) = press_the_row(cx, handle, &view, "c1");
    let boxes = frames(cx, handle);
    expect!(problems, there.is_some_and(|row| row.abs_diff(first.0) <= 2), "the list is not at the first command: {there:?}, its row is {}", first.0);
    expect!(problems, names_with(&boxes, "chat-tail-") == [format!("chat-tail-{}", first.0)], "the lines under the row are not the first command's alone: {:?}", names_with(&boxes, "chat-tail-"));
    expect!(problems, back(cx, handle, &view), "Back was not this one's");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}
