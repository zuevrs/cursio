//! The computer coming back, in a window (`returns`, `returned.rs`, `live_line::return_stall`): a Thread whose turn is at work when the computer wakes or the network returns says so once, counts the
//! agent's silence from then, and offers the person's own press only after half a minute, never over a command that still runs. It sends nothing, asks the agent nothing, starts nothing and
//! replays nothing, keeps the draft, its files and the reading position as they were, and what it knows of the return goes with the turn: a word of the agent, the end of the turn, another session or
//! another agent end it. No agent runs: the Thread is told by hand, a return is made by hand (`returns::make_one`, and the three signals that coalesce into one), and time is the window's motion clock.
//! A Thread hears the returns of its own Computer and the Mac's wake, and not another Computer's: Threads on two Computers are made beside the window's (`thread_at_work_on`) and asked for what they
//! read of a return in their next frame (`frame`), which is the call that the window's drawing makes.

use super::live_line::{at_send, began, drawn, hear, pass};
use super::*;
use crate::chat::{Item, How};
use crate::returns::{self, Signal};
use std::time::Duration;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

const FIX: &str = "Here is the fix.";

fn says(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-quiet-says-"))
}

/// The agent says nothing for `secs` seconds, with its heartbeat, and the window draws the last of them.
fn silent_for(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, secs: u64) -> Boxes {
    crate::widgets::advance_clock(Duration::from_secs(secs));
    hear(cx, handle, terminal, view, vec![Event::Beat, Event::Working { doing: None, secs }])
}

fn at_work(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, [at_send(), told].concat());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    (guard, handle, terminal, view)
}

fn rows(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

fn answers(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.iter().filter(|item| matches!(item, Item::Said(said) if said.contains(FIX))).count()))
}

fn nothing_went_out() {
    assert!(said_so().is_empty(), "nothing is said to the agent by a return: {:?}", said_so());
}

/// A Thread of its own beside the window's, on `computer` (`None`: this Mac), at a turn that began `secs` seconds ago and has had no word of the agent since. It is made as the window makes one
/// (`computer_words::thread_on`) and is not drawn: what it knows of a return is what its next frame reads (`frame`).
fn thread_at_work_on(cx: &mut TestAppContext, handle: AnyWindowHandle, computer: Option<&str>, id: u32, secs: u64) -> Entity<ChatView> {
    thread_and_session_at_work_on(cx, handle, computer, id, secs).0
}

/// The same, with the terminal that tells the Thread what the agent does and the session of its Computer, which says what the link does (`session::stand_in_condition`).
fn thread_and_session_at_work_on(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    computer: Option<&str>,
    id: u32,
    secs: u64,
) -> (Entity<ChatView>, Entity<Terminal>, Session) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    if let Some(computer) = computer {
        session.set_machine_for_test(computer);
    }
    let theme = Theme::new(Appearance::Dark);
    let (view, terminal) = cx
        .update_window(handle, |_, window, cx| {
            let terminal = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, id, Some(PathBuf::from("/w-returned")), None, 100, theme.term, cx);
                t.set_size(80, 24, 8.0, 16.0);
                t.hears(
                    &[
                        Event::Reset,
                        Event::Hello { who: "Claude".into(), cwd: "/w-returned".into(), ready: true, session: Some(format!("s{id}")) },
                        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
                        Event::Started,
                        Event::Working { doing: None, secs },
                    ],
                    cx,
                );
                t
            });
            (cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), computer.is_none(), window, cx)), terminal)
        })
        .unwrap();
    (view, terminal, session)
}

/// What the Thread reads of a return in its next frame (`ChatView::returned_now`): how many things the agent had told when the computer came back, while the Thread has a record of it.
fn frame(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<u64> {
    cx.update(|cx| view.update(cx, |view, cx| view.returned_now(cx)))
}

#[gpui_kit::test]
fn a_return_in_a_turn_at_work_is_said_once_and_the_press_comes_after_half_a_minute_and_nothing_is_sent(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    returns::start_over();
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, terminal, view) = at_work(cx, Vec::new());
    forget_told();
    let before = silent_for(cx, handle, &terminal, &view, 5);
    assert_eq!(says(&before), None, "an agent that was heard a moment ago has no notice");
    // One wake that three notices tell, and a network that comes and goes ten times in the same seconds, are one return.
    returns::note(Signal::Woke);
    returns::note(Signal::Woke);
    for _ in 0..10 {
        returns::link("devbox", false);
        returns::link("devbox", true);
    }
    assert_eq!(returns::back().map(|back| back.number), Some(1), "one return, whoever told it");
    let back = silent_for(cx, handle, &terminal, &view, 1);
    assert!(says(&back).is_some_and(|words| words.contains("computer-is-back")), "the line says that the computer is back: {:?}", says(&back));
    assert!(back.contains_key("chat-live-stop") && !back.contains_key("chat-live-send-again"), "the Stop is there and nothing is offered yet");
    let record = cx.update(|cx| view.read(cx).returned_record()).expect("the turn that was at work is the one the return found");
    returns::note(Signal::Woke);
    silent_for(cx, handle, &terminal, &view, 1);
    assert_eq!(cx.update(|cx| view.read(cx).returned_record()), Some(record), "a notice that came after the return is the same return");
    let early = silent_for(cx, handle, &terminal, &view, crate::chat_ui::live_line::RETURNED_FOR - 3);
    assert!(!early.contains_key("chat-live-send-again"), "no press before the half minute");
    let late = silent_for(cx, handle, &terminal, &view, 2);
    assert!(late.contains_key("chat-live-send-again") && late.contains_key("chat-live-stop"), "after it: the person's own press beside the Stop");
    assert!(says(&late).is_some_and(|words| words.contains("no-word-from-the-agent")), "and the words say that no word has come: {:?}", says(&late));
    nothing_went_out();
}

#[gpui_kit::test]
fn a_command_that_still_runs_after_a_return_is_left_alone_and_the_line_says_why_there_is_no_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    returns::start_over();
    let (_guard, handle, terminal, view) = at_work(cx, vec![began("b", "cargo build --release", "execute")]);
    forget_told();
    returns::make_one(Signal::Woke);
    silent_for(cx, handle, &terminal, &view, 1);
    let long = silent_for(cx, handle, &terminal, &view, 900);
    assert!(!long.contains_key("chat-live-send-again"), "a build that goes on for a quarter of an hour is not a hang");
    assert!(long.contains_key("chat-live-stop"), "the Stop is the person's, as it always is");
    assert!(long.contains_key("chat-live-why-says-a-tool-is-still-running"), "and the line says why there is no press: {:?}", long.keys().filter(|name| name.starts_with("chat-live")).collect::<Vec<_>>());
    nothing_went_out();
}

#[gpui_kit::test]
fn a_completed_answer_after_a_return_is_one_row_and_the_notice_goes_with_the_word_and_the_end_of_the_turn(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    returns::start_over();
    let (_guard, handle, terminal, view) = at_work(cx, Vec::new());
    forget_told();
    returns::make_one(Signal::Woke);
    let back = silent_for(cx, handle, &terminal, &view, 10);
    assert!(says(&back).is_some_and(|words| words.contains("computer-is-back")));
    let rows_then = rows(cx, &terminal);
    let word = hear(cx, handle, &terminal, &view, vec![Event::Said { text: FIX.into(), fresh: true }]);
    assert!(says(&word).is_none_or(|words| !words.contains("computer-is-back")), "the first word of the agent takes the notice away in its frame: {:?}", says(&word));
    hear(cx, handle, &terminal, &view, vec![Event::Done { how: How::Fine, words: String::new(), secs: 12 }]);
    drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(answers(cx, &terminal), 1, "the answer is drawn once");
    assert_eq!(rows(cx, &terminal), rows_then + 2, "the answer and the end of the turn, and nothing is told twice");
    assert_eq!(cx.update(|cx| view.read(cx).returned_record()), None, "a turn that is over has nothing to be told of");
    nothing_went_out();
    // A turn that begins after the return is not the one that it found, and says nothing of it.
    hear(cx, handle, &terminal, &view, vec![Event::User { text: "and the docs".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]);
    let next = silent_for(cx, handle, &terminal, &view, 5);
    assert!(says(&next).is_none_or(|words| !words.contains("computer-is-back")), "no notice of an old return in a new turn: {:?}", says(&next));
}

#[gpui_kit::test]
fn a_session_that_is_another_one_and_an_agent_that_is_another_end_what_the_thread_knows_of_the_return(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    returns::start_over();
    for (what, told) in [
        ("the session of an account that was changed", Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }),
        ("an agent that is another", Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }),
    ] {
        let (_guard, handle, terminal, view) = at_work(cx, Vec::new());
        forget_told();
        returns::make_one(Signal::Online);
        silent_for(cx, handle, &terminal, &view, 2);
        assert!(cx.update(|cx| view.read(cx).returned_record()).is_some(), "{what}: the return found the turn at work");
        let rows_then = rows(cx, &terminal);
        let after = hear(cx, handle, &terminal, &view, vec![told, Event::Working { doing: None, secs: 4 }]);
        assert!(says(&after).is_none_or(|words| !words.contains("computer-is-back")), "{what}: the notice is not of this session: {:?}", says(&after));
        assert_eq!(cx.update(|cx| view.read(cx).returned_record()), None, "{what}: and the Thread has let go of the record");
        assert_eq!(rows(cx, &terminal), rows_then, "{what}: no row was made by it");
        nothing_went_out();
    }
}

#[gpui_kit::test]
fn a_manual_reconnect_at_the_same_time_as_a_return_and_a_change_of_account_make_no_second_prompt_and_no_stale_notice(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    returns::start_over();
    let (_guard, handle, terminal, view) = at_work(cx, Vec::new());
    forget_told();
    // The wake is heard in a frame of its own; then the person's own Reconnect (the agent tells the Thread again from its start) and the account that was changed (another session) arrive
    // together. What the Thread knew of the return was of the turn of the first session.
    returns::make_one(Signal::Woke);
    silent_for(cx, handle, &terminal, &view, 2);
    assert!(cx.update(|cx| view.read(cx).returned_record()).is_some(), "the return found the turn at work");
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 1 },
    ];
    let boxes = hear(cx, handle, &terminal, &view, told);
    assert!(says(&boxes).is_none_or(|words| !words.contains("computer-is-back")), "what was told again is the session of the other account: {:?}", says(&boxes));
    assert_eq!(cx.update(|cx| view.read(cx).returned_record()), None, "the record of the first session is let go");
    let later = silent_for(cx, handle, &terminal, &view, 60);
    assert!(says(&later).is_none_or(|words| !words.contains("computer-is-back") && !words.contains("no-word-from-the-agent-since")), "and it stays so: {:?}", says(&later));
    nothing_went_out();
}

#[gpui_kit::test]
fn what_the_person_had_written_and_where_they_read_stay_as_they_were_and_a_message_that_waits_stays_waiting(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    returns::start_over();
    let waiting = Event::User { text: "and the docs too".into(), queued: true, files: Vec::new() };
    let (_guard, handle, terminal, view) = at_work(cx, vec![waiting]);
    let file = crate::testkit::scratch::dir("returned-draft").join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    cx.update_window(handle, |_, window, cx| {
        let focus = gpui_kit::Focusable::focus_handle(&view.read(cx).composer, cx);
        window.focus(&focus, cx);
        view.update(cx, |view, cx| {
            view.type_text("what about the loaders?", window, cx);
            view.attach(std::slice::from_ref(&file), cx);
        });
    })
    .unwrap();
    forget_told();
    let first = drawn(cx, handle, &view, 860.0, 900.0).get("msg-box-0").copied();
    let (draft, files) = cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).attached()));
    returns::make_one(Signal::Woke);
    silent_for(cx, handle, &terminal, &view, 40);
    assert_eq!(cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).attached())), (draft, files), "the draft and its files are as they were");
    assert_eq!(drawn(cx, handle, &view, 860.0, 900.0).get("msg-box-0").copied(), first, "the first row is where it was: the reading place did not move");
    let waits = cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::User { queued: true, .. }))));
    assert!(waits, "the message that waited for its turn waits still: whether it arrived is not guessed");
    nothing_went_out();
}

#[gpui_kit::test]
fn of_two_computers_one_returns_and_only_the_thread_on_it_is_told_and_a_late_word_of_the_other_changes_nothing(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("returned-computers");
    returns::start_over();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    forget_told();
    // Two Threads at work, one on each of two Computers.
    let devbox = thread_at_work_on(cx, handle, Some("devbox"), 7, 30);
    let minibox = thread_at_work_on(cx, handle, Some("minibox"), 8, 30);
    assert_eq!(frame(cx, &devbox), None, "nothing has come back yet");
    // The link of devbox goes and comes back. The link of minibox never went: its agent was not away.
    returns::link("devbox", false);
    assert!(returns::link("devbox", true), "a return of devbox");
    let told = frame(cx, &devbox);
    assert!(told.is_some(), "the Thread on the Computer that came back finds its turn at work");
    assert_eq!(frame(cx, &minibox), None, "the Thread on the other Computer hears nothing of it");
    assert_eq!(cx.update(|cx| minibox.read(cx).returned_record()), None, "and has no record of it");
    // A Thread that is made now, on either Computer, is made after that return.
    let after = thread_at_work_on(cx, handle, Some("devbox"), 9, 30);
    let beside = thread_at_work_on(cx, handle, Some("minibox"), 10, 30);
    assert_eq!(frame(cx, &after), None, "a return that was before the Thread is none of its business");
    assert_eq!(frame(cx, &beside), None);
    // The link of minibox goes and comes back, and the window hears of it late: it is a return of minibox alone.
    let known = cx.update(|cx| devbox.read(cx).returned_record());
    returns::link("minibox", false);
    assert!(returns::link("minibox", true), "a return of minibox");
    assert!(frame(cx, &minibox).is_some(), "the Thread on minibox is told of the return of its own Computer");
    assert!(frame(cx, &beside).is_some(), "and so is the one that was made after the return of the other");
    assert_eq!(frame(cx, &devbox), told, "the Thread on devbox has the record that it had");
    assert_eq!(cx.update(|cx| devbox.read(cx).returned_record()), known, "and it is as it was");
    assert_eq!(frame(cx, &after), None, "the new Thread on devbox hears nothing of the return of minibox");
    assert_eq!(cx.update(|cx| after.read(cx).returned_record()), None);
    nothing_went_out();
}

#[gpui_kit::test]
fn a_thread_that_looks_late_at_a_return_takes_it_up_only_for_the_turn_that_was_at_work_then(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("returned-late");
    returns::start_over();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    forget_told();
    // Two Threads that nobody is in front of: one at a turn that began five seconds ago, the other at one that began five minutes ago.
    let new_turn = thread_at_work_on(cx, handle, None, 7, 5);
    let old_turn = thread_at_work_on(cx, handle, None, 8, 300);
    // The Mac woke a minute ago, and they are looked at now.
    returns::make_one_ago(Signal::Woke, Duration::from_secs(60));
    assert_eq!(frame(cx, &new_turn), None, "a turn that began after the return is not the one that it found");
    assert!(frame(cx, &old_turn).is_some(), "a turn that was at work when it came is");
    assert_eq!(frame(cx, &new_turn), None, "and the return is not looked at again");
    nothing_went_out();
}

#[gpui_kit::test]
fn a_turn_that_began_after_the_link_came_back_and_before_the_window_looked_is_not_the_one_it_found(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("returned-between");
    returns::start_over();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    forget_told();
    // Two Threads on devbox at a turn that has been at work for half a minute. Nothing has looked at either since the link went.
    let (steady, _, session) = thread_and_session_at_work_on(cx, handle, Some("devbox"), 7, 30);
    let (between, between_terminal, _) = thread_and_session_at_work_on(cx, handle, Some("devbox"), 8, 30);
    // The link is cut and mended: the session says so as it happens, and not through the window, which gets to it later.
    crate::session::stand_in_condition(&session, crate::session::Condition::Mending { tries: 1 });
    crate::session::stand_in_condition(&session, crate::session::Condition::Up);
    // In the second Thread the turn ends and another begins, after the link came back and before the window has looked at it.
    std::thread::sleep(Duration::from_millis(20));
    cx.update(|cx| {
        between_terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Done { how: How::Fine, words: String::new(), secs: 30 },
                    Event::User { text: "and the docs".into(), queued: false, files: Vec::new() },
                    Event::Started,
                    Event::Working { doing: None, secs: 0 },
                ],
                cx,
            )
        })
    });
    std::thread::sleep(Duration::from_millis(20));
    assert!(frame(cx, &steady).is_some(), "the turn that was at work when the link came back is told");
    assert_eq!(frame(cx, &between), None, "a turn that began after it is not the one that it found, however soon after");
    assert_eq!(cx.update(|cx| between.read(cx).returned_record()), None, "and has no record of it");
    nothing_went_out();
}
