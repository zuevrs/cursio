//! What stands in the way of the ring's tray buttons, said in the tray and in the Thread, in a window (`compact_by_name.rs`): a tray that stays open follows the Thread and says what it waits for, a press made
//! on what was drawn before the agent went busy, ended or was changed is asked of the Thread again and refused with one quiet line, a press that was sent is not sent twice, and only the command goes. No agent
//! runs: what the window says to the agent is read from `said_so`, and what the agent would say is told to the pane by hand.

use super::model_notes::{lines, press, reds, seen};
use super::*;
use crate::chat_ui::cursor::{Buttons, Compact};
use crate::chat_ui::{Blocker, CompactDoor};
use crate::reasons::{Reason, Spot};
use std::time::Duration;

/// A Thread of `who` in the folder `/w` with one turn done, its context 80 per cent full (the ring stands in the bar), and the commands that the agent advertises.
fn thread(cx: &mut TestAppContext, who: &str, advertised: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) },
        Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() },
        Event::Usage { used: 80_000, size: 100_000, cost: None },
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    (guard, handle, terminal, view)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

fn said_text(text: &str) -> chat::Input {
    chat::Input::Say { text: text.to_string(), files: Vec::new() }
}

fn turn_begins() -> Vec<Event> {
    vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }]
}

fn turn_ends() -> Vec<Event> {
    vec![Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]
}

fn buttons(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Buttons {
    cx.update(|cx| view.read(cx).tray_buttons(cx))
}

fn door(cx: &mut TestAppContext, view: &Entity<ChatView>) -> CompactDoor {
    cx.update(|cx| view.read(cx).compact_door(cx))
}

/// A press that was drawn answered and is made some time later, as the tray's button makes it.
fn pressed(cx: &mut TestAppContext, view: &Entity<ChatView>, word: &'static str) -> bool {
    cx.update(|cx| view.update(cx, |view, cx| view.press_compact(word, cx)))
}

#[gpui_kit::test]
fn a_tray_that_stays_open_follows_the_thread_and_says_what_it_waits_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "Claude Code", &["compact"]);
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-compact"), "the tray has the button: {:?}", names_with(&open, "chat-usage"));
    assert!(!open.contains_key("chat-usage-why"), "nothing waits at rest, and nothing is said under the button");

    hear(cx, &terminal, &view, turn_begins());
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-used"), "the tray is open still: {:?}", names_with(&open, "chat-usage"));
    assert!(open.contains_key("chat-usage-why"), "a turn began while it was open: the button waits, and the tray says what for");
    assert_eq!(buttons(cx, &view).compact, Compact::Row { wait: Some(Blocker::Responding), word: "compact" });

    hear(cx, &terminal, &view, turn_ends());
    let open = seen(cx, handle);
    assert!(!open.contains_key("chat-usage-why"), "the turn ended: the button is answered again, and the line is gone");
    assert_eq!(buttons(cx, &view).compact, Compact::Row { wait: None, word: "compact" });
}

#[gpui_kit::test]
fn each_thing_that_stands_in_the_way_is_what_the_tray_and_the_palettes_question_say(cx: &mut TestAppContext) {
    for (what, told, blocker) in [
        ("a turn at work", turn_begins(), Blocker::Responding),
        ("a compaction that the agent says it is at", vec![Event::Started, Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 2 }], Blocker::Compacting),
        ("a session that ended", vec![Event::Over], Blocker::Ended),
        ("an agent that is not up", vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("live-0001".into()) }], Blocker::NotConnected),
    ] {
        let (_guard, _handle, terminal, view) = thread(cx, "Claude Code", &["compact", "context"]);
        hear(cx, &terminal, &view, told);
        assert_eq!(door(cx, &view), CompactDoor::Waits(blocker), "{what}: what the palette's row asks");
        let row = if blocker == Blocker::Compacting { Compact::Busy } else { Compact::Row { wait: Some(blocker), word: "compact" } };
        assert_eq!(buttons(cx, &view).compact, row, "{what}: what the tray's button is");
    }
}

#[gpui_kit::test]
fn a_press_on_a_tray_that_was_drawn_before_the_agent_went_busy_is_refused_and_says_why_once(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, terminal, view) = thread(cx, "Claude Code", &["compact"]);
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-compact") && !open.contains_key("chat-usage-why"), "the button was drawn answered");
    forget_told();
    // The agent goes busy and no frame is drawn before the press: the button under the pointer is the one that was drawn answered.
    hear(cx, &terminal, &view, turn_begins());
    press(cx, handle, "chat-usage-compact");
    cx.run_until_parked();
    assert!(said_so().is_empty(), "nothing is sent to an agent that is at work: {:?}", said_so());
    let said = lines(cx, &terminal);
    assert_eq!(said.last().map(String::as_str), Some(Reason::CompactNeedsIdleAgent.at(Spot::Note)), "the Thread says why, in one quiet line: {said:?}");
    // The same press again says it once: it is not twice in a row.
    assert!(!pressed(cx, &view, "compact"));
    assert_eq!(lines(cx, &terminal), said, "the line is not said twice in a row");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn a_press_that_was_drawn_for_another_agent_than_the_one_the_thread_has_now_is_refused(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, terminal, view) = thread(cx, "Claude Code", &["compact"]);
    forget_told();
    hear(cx, &terminal, &view, vec![Event::Hello { who: "Gemini CLI".into(), cwd: "/w".into(), ready: true, session: Some("live-0002".into()) }]);
    assert_eq!(door(cx, &view), CompactDoor::Nothing, "the agent that the Thread has now has no command to compact by");
    assert!(!pressed(cx, &view, "compact"));
    assert!(said_so().is_empty(), "nothing is told to an agent that has no such command: {:?}", said_so());
    let said = lines(cx, &terminal);
    assert_eq!(said.last().map(String::as_str), Some(Reason::NoAgentToCompact.at(Spot::Note)), "{said:?}");
}

#[gpui_kit::test]
fn a_press_for_a_word_that_the_agent_does_not_compact_by_is_refused(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, _terminal, view) = thread(cx, "Hermes Agent", &["compress"]);
    forget_told();
    assert!(!pressed(cx, &view, "compact"), "the button was drawn for `/compact`, and this agent compacts by `/compress`");
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert!(pressed(cx, &view, "compress"));
    assert_eq!(said_so(), [said_text("/compress")]);
}

#[gpui_kit::test]
fn a_press_that_was_sent_is_not_sent_again_until_the_agent_answers_or_ten_seconds_go_by(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact"]);
    forget_told();
    press(cx, handle, "chat-usage");
    seen(cx, handle);
    press(cx, handle, "chat-usage-compact");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/compact")], "the press is sent");
    assert_eq!(door(cx, &view), CompactDoor::Waits(Blocker::Compacting), "and the agent is waited for");
    assert_eq!(buttons(cx, &view).compact, Compact::Busy);

    // The same press made again at once: a double press, or a tray that was drawn before the first press was made.
    assert!(!pressed(cx, &view, "compact"));
    assert_eq!(said_so().len(), 1, "it is not sent a second time: {:?}", said_so());

    // Ten seconds on, with nothing heard, the wait is let go and the person may press again; the window sends nothing by itself.
    crate::widgets::advance_clock(Duration::from_secs(11));
    assert_eq!(door(cx, &view), CompactDoor::Ready("compact"));
    assert_eq!(said_so().len(), 1, "nothing was sent by the window: {:?}", said_so());
    assert!(pressed(cx, &view, "compact"));
    assert_eq!(said_so().len(), 2);
}

#[gpui_kit::test]
fn the_wait_for_a_press_ends_with_the_first_sign_of_an_answer_a_failure_or_the_end_of_the_session(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for (what, told, then) in [
        ("the agent says something", vec![Event::Said { text: "Compacted.".into(), fresh: true }], CompactDoor::Ready("compact")),
        ("the agent refuses in a red note", vec![Event::Note { text: "The agent could not compact".into(), bad: true }], CompactDoor::Ready("compact")),
        ("a turn begins", turn_begins(), CompactDoor::Waits(Blocker::Responding)),
        ("the session ends", vec![Event::Over], CompactDoor::Waits(Blocker::Ended)),
    ] {
        let (_guard, _handle, terminal, view) = thread(cx, "Claude Code", &["compact"]);
        assert!(pressed(cx, &view, "compact"), "{what}: the press is sent");
        assert_eq!(door(cx, &view), CompactDoor::Waits(Blocker::Compacting), "{what}: and waited for");
        hear(cx, &terminal, &view, told);
        assert_eq!(door(cx, &view), then, "{what}");
    }
}

#[gpui_kit::test]
fn a_press_that_could_not_be_sent_is_not_waited_for_and_is_never_tried_again_by_the_window(cx: &mut TestAppContext) {
    // No link: the Thread says in a red note that nothing was sent.
    let (_guard, _handle, terminal, view) = thread(cx, "Claude Code", &["compact"]);
    forget_told();
    assert!(!pressed(cx, &view, "compact"), "the link is down: it is not sent");
    assert_eq!(said_so().len(), 1, "one attempt: {:?}", said_so());
    assert_eq!(door(cx, &view), CompactDoor::Ready("compact"), "nothing is waited for, and the person may press again");
    crate::widgets::advance_clock(Duration::from_secs(30));
    cx.run_until_parked();
    assert_eq!(said_so().len(), 1, "and the window does not try again by itself: {:?}", said_so());
    assert!(!reds(cx, &terminal).is_empty(), "and the Thread says so, in a red note");

    // The link comes up, the person presses again: sent once.
    let _link = crate::terminal::pretend_link_up();
    assert!(pressed(cx, &view, "compact"));
    assert_eq!(said_so().len(), 2);
}

#[gpui_kit::test]
fn the_press_sends_the_command_alone_and_leaves_what_is_written_in_the_field_where_it_is(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact"]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("a half written message", window, cx)));
    })
    .unwrap();
    forget_told();
    press(cx, handle, "chat-usage");
    seen(cx, handle);
    press(cx, handle, "chat-usage-compact");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/compact")], "only the command goes: no words of the field, no file");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "a half written message", "and the field keeps what was written in it");
}
