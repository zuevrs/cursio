//! The time under the answers of a Thread that was told its session again (build225 item 1, his hand check C123).
//!
//! A Thread that came back from the agent's own screen is told what was said in its session, and a replay has no footer (`ChatLog::history`: a
//! replay is no turn, and the turns in it are read as over). What the buttons and the time under the last answer of a turn that is over were
//! read from was that footer, so the Thread that left had both under its last answer and the Thread that came back had neither. Since his A933g
//! no button stands for good under the last answer (they come with the pointer under every answer, `strip_fade.rs`), and what is pinned here is
//! the time that is left of it: each test is told to the window as the program of the pane tells it, in the way that one agent replays (no agent
//! runs), and reads what `strip_facts` says of the answers and of the messages. The times are the file's: the rows of the preview carry them
//! (`PreviewRow::at`).

use super::omp_field_stays::{Begins, omp_window};
use super::replay_times::{answered, asked, clock_of, file_time, hear, settle, timed_preview};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::cards::strip_facts;
use crate::widgets;

fn hello_of(who: &str, ready: bool) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready, session: Some("s-1".into()) }
}

/// What a tool says of itself when the session is told again: it began and it ended well, one after the other.
fn tool(n: usize) -> Vec<Event> {
    let (id, title) = (format!("t{n}"), "Read src/main.rs".to_string());
    vec![
        Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id, title, ok: true, details: Vec::new(), stopped: false },
    ]
}

fn user(n: usize) -> Event {
    Event::User { text: asked(n), queued: false, files: Vec::new() }
}

fn said(text: String) -> Event {
    Event::Said { text, fresh: true }
}

/// Claude Code's replay of an exchange (`session/load` through its adapter): what the person said, what it thought, a tool that it ran, and the
/// answer.
fn claude(n: usize) -> Vec<Event> {
    [vec![user(n), Event::Thought { text: "Let me look at the file first.".into() }], tool(n), vec![said(answered(n))]].concat()
}

/// Codex's: it says a line before it works, and the answer is the second thing that it says in the turn, so the first is one that it goes on from.
fn codex(n: usize) -> Vec<Event> {
    [vec![user(n), said("I will read the file before I answer.".into())], tool(n), vec![said(answered(n))]].concat()
}

/// omp's, from `get_messages`: no thought, a tool and its result, the answer, and, after the last of them, the notice that omp puts there when its
/// session is loaded (the rows that the last turn ends with are not the answer).
fn omp(n: usize) -> Vec<Event> {
    [vec![user(n)], tool(n), vec![said(answered(n))]].concat()
}

/// The place of the answer of the exchange `n` among the items of the Thread, and of what the person said to begin it.
fn answer_at(terminal: &Entity<Terminal>, n: usize, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Said(text) if *text == answered(n))).expect("the answer is in the Thread"))
}

fn message_at(terminal: &Entity<Terminal>, n: usize, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::User { text, .. } if *text == asked(n))).expect("the message is in the Thread"))
}

/// What the strip under the item `ix` says of its time: the time of day under it, none where none is made up.
fn facts(view: &Entity<ChatView>, terminal: &Entity<Terminal>, ix: usize, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix).cloned()).expect("the item is in the Thread");
        strip_facts(ix, &item, &view.downgrade(), cx).expect("the conversation is there").stamp
    })
}

/// The window over a Thread whose session was gone back to: the file's three exchanges are the preview, and the agent tells them again with `shape`,
/// says that it is up and that it told them. `extra` is what is told after that, and nothing in the Thread is of this window yet.
fn comes_back(
    cx: &mut TestAppContext,
    who: &str,
    shape: fn(usize) -> Vec<Event>,
    extra: Vec<Event>,
) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello_of(who, false), timed_preview(0..3)]);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 12 }]);
    hear(cx, &terminal, &view, (0..3).flat_map(shape).collect());
    hear(cx, &terminal, &view, extra);
    hear(cx, &terminal, &view, vec![hello_of(who, true), Event::Resumed { loaded: true, told: 0 }]);
    settle(cx, handle);
    (guard, handle, terminal, view)
}

/// Every answer of the three has the time that the file gave it, the last as an older one has, and so do the messages: the Thread that comes back is the
/// Thread that left (a footer is no part of it: the replay has none).
fn the_turns_have_their_times(cx: &mut TestAppContext, who: &str, shape: fn(usize) -> Vec<Event>, extra: Vec<Event>, what: &str) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, _handle, terminal, view) = comes_back(cx, who, shape, extra);
    assert!(
        cx.update(|cx| !terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Footer { .. }))),
        "{what}: the replay is closed by no footer, and nothing of it is a turn that was lived here"
    );
    for n in 0..3 {
        let time = facts(&view, &terminal, answer_at(&terminal, n, cx), cx);
        assert_eq!(time, Some(clock_of(file_time(n))), "{what}: the answer {n} has the time that the file gave it, read after the replay took the rows' place");
        let box_time = facts(&view, &terminal, message_at(&terminal, n, cx), cx);
        assert_eq!(box_time, Some(clock_of(file_time(n))), "{what}: and the message {n} has its time as it had");
    }
    assert!(cx.update(|cx| view.read(cx).stamps.is_empty()), "{what}: none of it is stamped with the moment that the window loaded it");
}

#[gpui_kit::test]
fn the_last_answer_of_a_session_that_claude_code_told_again_has_its_time_as_an_older_one_has(cx: &mut TestAppContext) {
    the_turns_have_their_times(cx, "Claude Code", claude, Vec::new(), "claude code");
}

#[gpui_kit::test]
fn the_last_answer_of_a_session_that_codex_told_again_has_its_time_and_the_line_before_its_work_has_none(cx: &mut TestAppContext) {
    the_turns_have_their_times(cx, "Codex", codex, Vec::new(), "codex");
    // The first thing that it said in a turn is a line that it goes on from: it has no end of a turn to be stamped with.
    let _clock = widgets::step_clock_in_test();
    let (_guard, _handle, terminal, view) = comes_back(cx, "Codex", codex, Vec::new());
    let line = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Said(text) if text.starts_with("I will read"))).unwrap());
    assert_eq!(facts(&view, &terminal, line, cx), None, "the agent goes on from it");
}

#[gpui_kit::test]
fn the_last_answer_of_a_session_that_omp_told_again_has_its_time_too_with_its_notice_after_it(cx: &mut TestAppContext) {
    // omp puts a notice after the last answer when its session is loaded: the last row of the replay is not the answer, and the turn still ends there.
    let notice = Event::Note { text: "Connected to MCP servers: node_repl, context7, hindsight.".into(), bad: false };
    the_turns_have_their_times(cx, "omp", omp, vec![notice], "omp");
}

#[gpui_kit::test]
fn a_turn_that_is_still_at_work_on_the_agents_side_when_the_session_is_loaded_is_not_closed_and_is_when_the_agent_says_its_end(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // omp says, after it is up, that the turn that the replay ended with goes on (`get_state` says that it streams): no answer of it is the end of a turn.
    let at_work = vec![Event::Started, Event::Working { doing: None, secs: 5 }];
    let (_guard, handle, terminal, view) = comes_back(cx, "omp", omp, Vec::new());
    hear(cx, &terminal, &view, at_work);
    settle(cx, handle);
    let last = answer_at(&terminal, 2, cx);
    assert_eq!(facts(&view, &terminal, last, cx), None, "the turn goes on: its last answer is no end, and has no time under it as a lived turn has none");
    assert_eq!(facts(&view, &terminal, answer_at(&terminal, 1, cx), cx), Some(clock_of(file_time(1))), "an older turn is over, and has its time");
    assert!(cx.update(|cx| !terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Footer { .. }))), "no footer is made for it");
    // The agent says its end: the footer is the end of that turn, as it was before a replay was read by the strip, and the answer under which the time
    // stands is the last that was said.
    hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: String::new(), secs: 9 }]);
    settle(cx, handle);
    assert!(facts(&view, &terminal, last, cx).is_some(), "the turn ended: its last answer has the time of its end, which is the moment that the window heard it");
}

#[gpui_kit::test]
fn a_replay_that_no_file_was_read_for_has_no_time_made_up_and_a_turn_lived_after_it_is_stamped_when_it_ends(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello_of("omp", false)]);
    hear(cx, &terminal, &view, (0..3).flat_map(omp).collect());
    hear(cx, &terminal, &view, vec![hello_of("omp", true), Event::Resumed { loaded: true, told: 0 }]);
    settle(cx, handle);
    let last = answer_at(&terminal, 2, cx);
    assert_eq!(facts(&view, &terminal, last, cx), None, "no time is made up for the last answer: no file gave one");
    // The person goes on in this window: the turn that they live is stamped when it ends.
    hear(cx, &terminal, &view, vec![Event::User { text: "and now this".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]);
    hear(cx, &terminal, &view, vec![said("The new answer.".into())]);
    settle(cx, handle);
    let live = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Said(text) if text == "The new answer.")).unwrap());
    assert_eq!(facts(&view, &terminal, live, cx), None, "it goes on: no end yet");
    hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
    settle(cx, handle);
    assert!(facts(&view, &terminal, live, cx).is_some(), "its end is a footer that the window stamped as it came");
    assert_eq!(facts(&view, &terminal, last, cx), None, "and the answer that was told again has no time made up for it still");
}
