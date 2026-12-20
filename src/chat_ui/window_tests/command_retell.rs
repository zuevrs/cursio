//! A command that holds the answer and is listed under the last row once it has gone on for a pause (`work_block.rs`, `work_join.rs`), when the Thread is told again from its start: after a link that
//! broke is mended the program tells all of it again, a long Thread in parts with a frame between them, and in a frame between two parts nothing is open. The command that was listed is listed again as the
//! telling ends and keeps the time it was first seen; a command that was never seen is counted from when it is seen; a command of another turn, session or agent is not given the time of the one that was
//! seen; a command that ended while the link was down, or ends after, leaves nothing behind; and Back gives the keyboard back to the bar of the find. No agent runs: the window is told by hand what the
//! program would tell it, in the order of `window_resend`, and the pane what the server says of the link.

use super::edit_and_revert::{Boxes, click_named, drawn_at};
use super::follow_and_line;
use super::*;
use crate::chat::{Detail, Event, How};
use crate::session::Incoming;
use std::time::Duration;

const CALL: &str = "c1";
const HEAD: &str = "chat-work-head";
/// What the head of the line says while the command is the one thing that the turn waits on.
const ONE: &str = "Waiting on 1 item";
/// How long a command goes before it is listed (`work_join::LONG_CALL`), in milliseconds: the tests keep the pause as it is and move the clock of the test across it.
const LONG: u64 = 5000;
/// How many events of a Thread are applied before the window is drawn, as the pane's pump applies a long Thread (`flush_incoming_within`).
const PART: usize = 20;
/// How long the telling of one part takes, in milliseconds.
const GAP: u64 = 40;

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

fn ends(id: &str, ok: bool) -> Event {
    Event::ToolEnded { id: id.into(), title: "npm test".into(), ok, details: vec![Detail::Output("Tests: done".into())], stopped: false }
}

fn working() -> Event {
    Event::Working { doing: Some("Testing".into()), secs: 4 }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 2 }
}

fn paragraphs(count: usize) -> Vec<Event> {
    (0..count).map(|n| Event::Said { text: format!("Paragraph {n}. {}", "It goes on and on about the tests. ".repeat(4)), fresh: true }).collect()
}

/// A turn at work whose command is open: the message, the command, a long way of words after it and the word that the agent is at work. Told again, it comes in several parts.
fn turn() -> Vec<Event> {
    let mut told = vec![user("run the tests"), tool(CALL)];
    told.extend(paragraphs(100));
    told.push(working());
    told
}

fn said(event: &Event) -> Incoming {
    Incoming::Chat(serde_json::to_string(event).expect("an event is words"))
}

/// What the pane hears from the server in one go (`handle_events`), as the window's pump hears one part of a burst.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, news: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(news, cx)));
    cx.run_until_parked();
}

fn program_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    hear(cx, terminal, events.iter().map(said).collect());
}

/// What the program says to a window that asks for the Thread again (`window_resend`): from its beginning, as it holds it, as the agent `who` in the session `session`.
fn told_again_by(who: &str, session: &str, held: &[Event]) -> Vec<Event> {
    let mut again = vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }];
    again.extend(held.iter().cloned());
    again
}

fn told_again(held: &[Event]) -> Vec<Event> {
    told_again_by("Claude", "s1", held)
}

/// A window over the Thread as the program holds it, with the pause of a command as it is (it is not shortened) and nothing said yet.
fn window_over(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    forget_told();
    (guard, handle, terminal, view)
}

/// The window drawn until it settles.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap()
}

/// What the head of the line under the last row says now, and none where there is no line.
fn waiting(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.update(cx, |view, cx| view.work_shown(cx).map(|shown| shown.words().0)))
}

/// The clock of the test goes on by `ms`, the window is drawn, and the line is read.
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) -> Option<String> {
    follow_and_line::pass(ms);
    frames(cx, handle);
    waiting(cx, view)
}

/// The program tells the Thread again in parts of twenty events, the window is drawn after each and a moment goes by: what the line said after each part. The last is what a person sees as the telling ends.
fn tell_the_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, again: &[Event]) -> Vec<Option<String>> {
    let mut heads = Vec::new();
    for part in again.chunks(PART) {
        program_says(cx, terminal, part);
        frames(cx, handle);
        heads.push(waiting(cx, view));
        follow_and_line::pass(GAP);
    }
    heads
}

/// The link breaks and is mended, the window drawn on each side of it: the Thread that was told stays as it was, and the program is asked for it again (`Incoming::Reconnected`). What the line said while
/// the link was down for `down` milliseconds.
fn link_breaks_and_mends(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, down: u64) -> Option<String> {
    hear(cx, terminal, vec![Incoming::Reconnecting]);
    let while_down = after(cx, handle, view, down);
    hear(cx, terminal, vec![Incoming::Reconnected]);
    frames(cx, handle);
    while_down
}

/// A window over the turn in which the command has gone on for the pause: the line under the last row says that the turn waits on it.
fn listed(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = window_over(cx, turn());
    after(cx, handle, &view, 0);
    let head = after(cx, handle, &view, LONG + 100);
    assert_eq!(head.as_deref(), Some(ONE), "the command that has gone on for the pause is not listed");
    (guard, handle, terminal, view)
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

#[gpui_kit::test]
fn a_command_that_was_listed_is_listed_again_as_the_thread_is_told_in_parts_after_the_link_is_mended(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    // A command is first seen when the window is first drawn, and is not listed before it has gone on for the pause.
    let (_guard, handle, terminal, view) = window_over(cx, turn());
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.is_none(), "a command that was only just seen is listed: {head:?}");
    let head = after(cx, handle, &view, LONG - 100);
    expect!(problems, head.is_none(), "a command that has gone on for less than the pause is listed: {head:?}");
    let head = after(cx, handle, &view, 200);
    expect!(problems, head.as_deref() == Some(ONE), "a command that has gone on for the pause is not listed: {head:?}");
    // The link breaks: the Thread stays as it was told, and so does the line, for as long as the link is down.
    let while_down = link_breaks_and_mends(cx, handle, &terminal, &view, 30_000);
    expect!(problems, while_down.as_deref() == Some(ONE), "the line went while the link was down: {while_down:?}");
    // The link is mended, and the program tells the Thread again in parts, with the window drawn after each.
    let heads = tell_the_thread(cx, handle, &terminal, &view, &told_again(&turn()));
    expect!(problems, heads.iter().all(|head| head.as_deref().is_none_or(|head| head == ONE)), "the line says something else while the Thread is told: {heads:?}");
    expect!(problems, heads.last().and_then(|head| head.as_deref()) == Some(ONE), "the command is not listed as the telling ends: {heads:?}");
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.as_deref() == Some(ONE), "the command is not listed after the telling: {head:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_that_was_listed_is_listed_when_the_thread_is_told_again_in_one_go(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = listed(cx);
    link_breaks_and_mends(cx, handle, &terminal, &view, 3000);
    program_says(cx, &terminal, &told_again(&turn()));
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.as_deref() == Some(ONE), "the command is not listed after the Thread was told again in one go: {head:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_first_seen_when_the_window_opened_is_listed_after_the_pause_from_then_though_the_thread_is_told_again_on_the_way(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = window_over(cx, turn());
    // The window was opened over a Thread that was told at once: how long the command had gone on before is not known, so it is counted from now.
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.is_none(), "a command that was only just seen is listed: {head:?}");
    let head = after(cx, handle, &view, 2000);
    expect!(problems, head.is_none(), "a command that has gone on for two seconds is listed: {head:?}");
    // The Thread is told again on the way, in parts.
    link_breaks_and_mends(cx, handle, &terminal, &view, 100);
    let heads = tell_the_thread(cx, handle, &terminal, &view, &told_again(&turn()));
    expect!(problems, heads.last().is_some_and(|head| head.is_none()), "the command is listed as the telling ends, though it has gone on for about two seconds: {heads:?}");
    let head = after(cx, handle, &view, 2300);
    expect!(problems, head.is_none(), "the command is listed before the pause is over from when it was first seen: {head:?}");
    // The pause is counted from when it was first seen, and not from when the telling ended.
    let head = after(cx, handle, &view, 500);
    expect!(problems, head.as_deref() == Some(ONE), "the command is not listed once the pause is over from when it was first seen: {head:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The command that was listed when the link broke, and the Thread told again as `told` says it, by `who` in `session`: the line as the telling ends, and as the pause goes by that the command in it has to go
/// on for, counted from when it was told. The clock of the test is held by the caller.
fn counted_from_the_telling(cx: &mut TestAppContext, who: &str, session: &str, told: Vec<Event>) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = window_over(cx, vec![user("run the tests"), tool(CALL), working()]);
    after(cx, handle, &view, 0);
    let head = after(cx, handle, &view, LONG + 100);
    expect!(problems, head.as_deref() == Some(ONE), "{who} {session}: the command is not listed before the link breaks: {head:?}");
    link_breaks_and_mends(cx, handle, &terminal, &view, 3000);
    let heads = tell_the_thread(cx, handle, &terminal, &view, &told_again_by(who, session, &told));
    expect!(problems, heads.last().is_some_and(|head| head.is_none()), "{who} {session}: a command that was not seen before is listed as the telling ends: {heads:?}");
    let head = after(cx, handle, &view, LONG - 400);
    expect!(problems, head.is_none(), "{who} {session}: the command is listed before its pause is over, with the time of the one that was seen: {head:?}");
    let head = after(cx, handle, &view, 500);
    expect!(problems, head.as_deref() == Some(ONE), "{who} {session}: the command is not listed once it has gone on for the pause from when it was told: {head:?}");
    expect!(problems, said_by_the_person().is_empty(), "{who} {session}: something was said: {:?}", said_by_the_person());
    problems
}

/// The Thread as it is when one more message of the person began another turn, in which a command has the call id that the command of the first turn had.
fn next_turn() -> Vec<Event> {
    let mut told = vec![user("run the tests"), tool(CALL)];
    told.extend(paragraphs(40));
    told.extend([ends(CALL, true), done(), user("and again"), tool(CALL), working()]);
    told
}

/// The same turn as the one that was seen, with as many events as it takes to be told in several parts.
fn same_turn() -> Vec<Event> {
    let mut told = vec![user("run the tests"), tool(CALL)];
    told.extend(paragraphs(40));
    told.push(working());
    told
}

#[gpui_kit::test]
fn a_command_of_the_next_turn_with_the_call_id_of_the_one_that_was_seen_is_counted_from_when_it_is_told(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let problems = counted_from_the_telling(cx, "Claude", "s1", next_turn());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_of_another_session_with_the_call_id_of_the_one_that_was_seen_is_counted_from_when_it_is_told(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let problems = counted_from_the_telling(cx, "Claude", "s2", same_turn());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_of_another_agent_with_the_call_id_of_the_one_that_was_seen_is_counted_from_when_it_is_told(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let problems = counted_from_the_telling(cx, "Codex", "s1", same_turn());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_call_that_is_told_twice_is_one_command_that_keeps_its_pause_live_and_when_the_thread_is_told_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = listed(cx);
    // The agent says that the call began once more while it runs: the same command, and its pause is not begun again.
    program_says(cx, &terminal, &[tool(CALL)]);
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.as_deref() == Some(ONE), "a call that was told again while it runs is not one listed command: {head:?}");
    // And the program tells it twice in the Thread that it tells again.
    link_breaks_and_mends(cx, handle, &terminal, &view, 3000);
    let mut twice = turn();
    twice.insert(40, tool(CALL));
    let heads = tell_the_thread(cx, handle, &terminal, &view, &told_again(&twice));
    expect!(problems, heads.last().and_then(|head| head.as_deref()) == Some(ONE), "a call that is told twice is not one listed command as the telling ends: {heads:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_that_failed_while_the_link_was_down_is_not_listed_and_the_next_turn_that_has_its_call_id_starts_from_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = listed(cx);
    link_breaks_and_mends(cx, handle, &terminal, &view, 3000);
    // The command failed while the link was down: the Thread that is told again says so, and the turn goes on.
    let mut failed = vec![user("run the tests"), tool(CALL)];
    failed.extend(paragraphs(40));
    failed.extend([ends(CALL, false), working()]);
    let heads = tell_the_thread(cx, handle, &terminal, &view, &told_again(&failed));
    expect!(problems, heads.iter().all(Option::is_none), "a command that failed is listed, or a line is kept for it: {heads:?}");
    expect!(problems, cx.update(|cx| view.read(cx).work_kept()) == 0, "a command that failed left a line of its own");
    let head = after(cx, handle, &view, 30_000);
    expect!(problems, head.is_none(), "a command that failed is listed a while after: {head:?}");
    // The next message begins another turn, in which a command has the id that the failed one had: it is a command that has just begun.
    program_says(cx, &terminal, &[done(), user("and again"), tool(CALL), working()]);
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.is_none(), "a command that has just begun is listed: {head:?}");
    let head = after(cx, handle, &view, LONG - 100);
    expect!(problems, head.is_none(), "a command that has gone on for less than the pause is listed, with the time of the one that failed: {head:?}");
    let head = after(cx, handle, &view, 200);
    expect!(problems, head.as_deref() == Some(ONE), "a command that has gone on for the pause is not listed: {head:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_command_that_ends_after_the_thread_was_told_again_leaves_the_line_and_nothing_brings_it_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = listed(cx);
    link_breaks_and_mends(cx, handle, &terminal, &view, 3000);
    let heads = tell_the_thread(cx, handle, &terminal, &view, &told_again(&turn()));
    expect!(problems, heads.last().and_then(|head| head.as_deref()) == Some(ONE), "the command is not listed as the telling ends: {heads:?}");
    // The command ends, late: the line goes with it and nothing is kept for it.
    follow_and_line::pass(3000);
    program_says(cx, &terminal, &[ends(CALL, true)]);
    let head = after(cx, handle, &view, 0);
    expect!(problems, head.is_none(), "the line stays after the command ended: {head:?}");
    expect!(problems, cx.update(|cx| view.read(cx).work_kept()) == 0, "a command that ended left a line of its own");
    let head = after(cx, handle, &view, 30_000);
    expect!(problems, head.is_none(), "the line comes back after the command ended: {head:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_telling_that_is_cut_by_another_break_of_the_link_leaves_the_command_the_time_it_was_first_seen(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = listed(cx);
    link_breaks_and_mends(cx, handle, &terminal, &view, 3000);
    // The telling gets as far as three parts of it and the link breaks again.
    let again = told_again(&turn());
    for part in again[..3 * PART].chunks(PART) {
        program_says(cx, &terminal, part);
        frames(cx, handle);
        follow_and_line::pass(GAP);
    }
    link_breaks_and_mends(cx, handle, &terminal, &view, 2000);
    let heads = tell_the_thread(cx, handle, &terminal, &view, &again);
    expect!(problems, heads.last().and_then(|head| head.as_deref()) == Some(ONE), "the command is not listed as the second telling ends: {heads:?}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The window over a short turn whose command is listed (its pause shortened, for it is where the keyboard goes that is looked at), the list of the line opened by a press on its head, and the number of the
/// row of the command in it.
fn list_open(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, usize) {
    let (guard, handle, terminal, view) = window_over(cx, vec![user("run the tests"), tool(CALL), working()]);
    cx.update(|cx| view.update(cx, |view, _| view.work.long = Duration::ZERO));
    frames(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, HEAD);
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
    assert!(cx.update(|cx| view.read(cx).work_open()), "a press on the head opens the list");
    let shown = cx.update(|cx| view.update(cx, |view, cx| view.work_shown(cx).map(|shown| shown.words())));
    let (_, rows) = shown.expect("the line stands");
    let row = rows.iter().position(|(_, says)| says.as_deref() == Some("Running")).unwrap_or_else(|| panic!("no row says Running: {rows:?}"));
    (guard, handle, terminal, view, row)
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

/// Whether the bar of the find is open and has the keyboard.
fn in_the_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).find_has_keyboard(window, cx)).unwrap()
}

/// The bar of the find opened with the keyboard in it, and the row of the command pressed with the pointer, which does not move the keyboard: whether the press took the Thread to the command, and whether the bar
/// still has the keyboard.
fn press_the_row_from_the_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, row: usize, problems: &mut Vec<String>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
    let before = in_the_bar(cx, handle, view);
    expect!(problems, before, "the keyboard is not in the bar of the find before the press");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, format!("chat-work-row-{row}").as_str())).unwrap();
    expect!(problems, cx.update(|cx| view.read(cx).cite_returns()), "the press did not take the Thread to the command");
    let pressed = in_the_bar(cx, handle, view);
    expect!(problems, pressed, "a press of the pointer on the row took the keyboard from the bar of the find");
}

#[gpui_kit::test]
fn back_after_a_press_of_the_pointer_gives_the_keyboard_back_to_the_bar_of_the_find_where_it_was(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, _terminal, view, row) = list_open(cx);
    press_the_row_from_the_bar(cx, handle, &view, row, &mut problems);
    expect!(problems, back(cx, handle, &view), "Back was not this one's");
    let report = cx.update_window(handle, |_, window, cx| view.read(cx).find_report(window, cx)).unwrap();
    expect!(problems, in_the_bar(cx, handle, &view), "Back took the keyboard from the bar of the find: {report}");
    expect!(problems, !cx.update(|cx| view.read(cx).cite_returns()), "Back is not spent");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn back_after_the_bar_of_the_find_was_shut_meanwhile_leaves_the_keyboard_in_the_field(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, _terminal, view, row) = list_open(cx);
    press_the_row_from_the_bar(cx, handle, &view, row, &mut problems);
    // The bar is shut while the person reads the command: the keyboard goes to the field then, and Back has no bar to give it back to.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.close_find(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    expect!(problems, back(cx, handle, &view), "Back was not this one's");
    let (in_the_field, report) = cx.update_window(handle, |_, window, cx| (view.read(cx).focus.is_focused(window), view.read(cx).find_report(window, cx))).unwrap();
    expect!(problems, in_the_field, "the keyboard is not in the field after Back: {report}");
    expect!(problems, !in_the_bar(cx, handle, &view), "Back gave the keyboard to a bar that was shut: {report}");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_keyboard_on_a_row_of_the_line_is_in_the_field_when_the_command_ends_and_the_row_is_not_drawn_any_more(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view, row) = list_open(cx);
    let door = format!("chat-work-item-{row}");
    // A Tab to the row: the keyboard is on its stop.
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
    // The command ends and the line goes with it: a window whose focused handle is in no frame sends every key to its root.
    program_says(cx, &terminal, &[ends(CALL, true)]);
    frames(cx, handle);
    let head = waiting(cx, &view);
    expect!(problems, head.is_none(), "the line stays after the command ended: {head:?}");
    let (in_the_field, on_a_stop) = cx.update_window(handle, |_, window, cx| (view.read(cx).focus.is_focused(window), crate::controls::stop_here(window))).unwrap();
    expect!(problems, in_the_field, "the keyboard is not in the field, which is drawn: it is on {on_a_stop:?}, which is not");
    expect!(problems, said_by_the_person().is_empty(), "something was said: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}
