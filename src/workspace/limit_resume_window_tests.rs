//! What the window does with a Thread that stopped for its agent's limit (`limit_resume.rs`): it is noted when the stop is certain and
//! left alone when it is not, told of once at the reset and never before, never for a person who is in front, a Thread that has gone on
//! or a switch that is off, and kept in the layout so that a restart still knows. A real window of GPUI's test platform; the Threads
//! are stand-in panes whose program told what an agent tells (nothing real is started, and nothing is posted to the system). The time
//! is handed to the window's look as an argument, as its tick hands it, so no test waits for a clock.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_resume::{Waits, CONTINUE};
use super::popover_kit;
use super::*;
use crate::chat::{Event, How};
use crate::config::LimitWait;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A moment, and the one at which the window reads a stop, and the one at which what it said resets (two hours after it read it).
const NOW: i64 = 1_790_000_000;
const STOPPED: i64 = NOW + 10;
const RESET: i64 = STOPPED + 7200;
const LIMIT: &str = "it failed: You've hit your usage limit. Try again in 2 hours.";

/// What the program of a Thread tells when it is up and has been asked to run the tests; each pane has a session of its own, so the
/// tests do not read each other's words.
fn told(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/limit/{pane}"), ready: true, session: Some(format!("limit-test-{pane}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

fn ends_well() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]
}

/// The end of a turn that ran into a limit, and what the person had asked it.
fn stops(words: &str) -> Vec<Event> {
    vec![
        Event::User { text: "go on".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: words.into(), secs: 4 },
    ]
}

/// A window of two tabs, a shell in front and the Thread of `pane` behind it, told `then` after it is up. Nobody is in the window: a
/// banner is told only then.
fn window_with_thread(cx: &mut TestAppContext, pane: PaneId, then: Vec<Event>) -> Opened {
    crate::notify::pretend_active(Some(false));
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane - 1], "shell", window, cx);
        tab_of(&mut ws, &[pane], "thread", window, cx);
        ws.active = 0;
        ws
    });
    hear(cx, &opened, pane, told(pane));
    hear(cx, &opened, pane, then);
    opened
}

/// The pane's program tells these, and the pane says that it changed, as it does when output has come in.
fn hear(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, events: Vec<Event>) {
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The window looks at its Threads at the time `now`, as its tick does.
fn look(cx: &mut TestAppContext, (_, handle, ws): &Opened, now: i64) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.look_at_limits_at(now, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Two looks with nothing new between them: what the Thread holds is read, and then it is known to be at rest.
fn settle(cx: &mut TestAppContext, opened: &Opened) {
    look(cx, opened, NOW);
    look(cx, opened, NOW + 1);
}

/// The Thread of `pane` runs into a limit with these words, and the window reads it at `now`.
fn runs_into(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, words: &str, now: i64) {
    hear(cx, opened, pane, stops(words));
    look(cx, opened, now);
}

/// What the window told the shell of a limit's reset: the kind of the note, its title and body, the pane, and the conversation.
type Told = Rc<RefCell<Vec<(crate::notify::Kind, String, String, PaneId, String)>>>;

fn listen(cx: &mut TestAppContext, opened: &Opened) -> (Told, gpui_kit::Subscription) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let log = told.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::LimitReset { note, thread, .. } = event {
                log.borrow_mut().push((note.kind, note.title.clone(), note.body.clone(), note.pane, thread.clone()));
            }
        })
    });
    (told, subscription)
}

/// The Threads that are waited for.
fn waiting(cx: &mut TestAppContext, opened: &Opened) -> Vec<LimitWait> {
    cx.update(|cx| opened.2.read(cx).limit_waits.saved())
}

/// The Threads that the layout file would keep.
fn kept_in_the_layout(cx: &mut TestAppContext, opened: &Opened) -> Vec<LimitWait> {
    cx.update(|cx| opened.2.read(cx).state(cx).limit_waits)
}

#[gpui_kit::test]
fn a_thread_that_stopped_for_a_limit_is_told_of_once_at_the_reset_and_not_before(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 91, ends_well());
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    assert!(waiting(cx, &opened).is_empty(), "a Thread that ended well is not waited for");

    runs_into(cx, &opened, 91, LIMIT, STOPPED);
    let wait = waiting(cx, &opened);
    assert_eq!(wait.len(), 1, "the stop is noted when it is read");
    assert_eq!((wait[0].thread.as_str(), wait[0].resets_at), ("limit-test-91", RESET), "two hours from the moment it was read");
    assert!(wait[0].row.is_some(), "and where in the Thread it is");
    assert_eq!(kept_in_the_layout(cx, &opened).len(), 1, "the layout file keeps it, so a restart still knows");
    assert!(told.borrow().is_empty());

    look(cx, &opened, RESET - 1);
    assert!(told.borrow().is_empty(), "never before the limit has reset");

    look(cx, &opened, RESET);
    {
        let said = told.borrow();
        assert_eq!(said.len(), 1, "told at the reset");
        let (kind, title, body, pane, thread) = &said[0];
        assert_eq!(*kind, crate::notify::Kind::Reset);
        // Mended to the new fact: the title is where the Thread is (its project and its tab), as the title of every banner of a pane is, and the body says what happened.
        assert!(!title.trim().is_empty(), "it says where the Thread is: {title}");
        assert!(!body.is_empty());
        assert_eq!((*pane, thread.as_str()), (91, "limit-test-91"));
    }
    assert!(waiting(cx, &opened).is_empty() && kept_in_the_layout(cx, &opened).is_empty(), "it is not waited for any more, here or in the layout");

    // Once: not at the next look, not when the Thread tells something else and stands where it stood, not a day later.
    look(cx, &opened, RESET + 1);
    hear(cx, &opened, 91, vec![Event::Note { text: "a note".into(), bad: false }]);
    look(cx, &opened, RESET + 2);
    look(cx, &opened, RESET + 86_400);
    assert_eq!(told.borrow().len(), 1);
    assert!(waiting(cx, &opened).is_empty(), "the same stop is not noted twice");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_stop_that_nothing_says_the_end_of_is_left_out_and_never_guessed(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 92, ends_well());
    settle(cx, &opened);
    // The words of a limit and no time, a clock time with no zone or in a zone that is none (one with its zone is read now, so it is waited for:
    // `limit_resume::tests`), an estimate, and a failure that is no limit: none is waited for.
    for (at, why) in [
        ("it failed: usage limit reached", "no time said"),
        ("it failed: 5-hour limit reached \u{b7} resets 3pm", "a clock time with no zone says no place"),
        ("it failed: 5-hour limit reached \u{b7} resets 3pm (Nowhere/Land)", "a zone that is none says no place"),
        ("it failed: usage limit reached. Try again in about 2 hours", "an estimate"),
        ("it failed: ECONNRESET. Try again in 2 hours", "no limit"),
    ] {
        runs_into(cx, &opened, 92, at, STOPPED);
        assert!(waiting(cx, &opened).is_empty(), "{why}: {at}");
    }
    // A turn that was only stopped is no failure, even with the words of a limit in it.
    hear(cx, &opened, 92, vec![
        Event::User { text: "once more".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Stopped, words: "usage limit reached. Try again in 2 hours".into(), secs: 1 },
    ]);
    look(cx, &opened, STOPPED);
    assert!(waiting(cx, &opened).is_empty(), "a stop is no failure");
    // And one that is certain is waited for, after all of those.
    runs_into(cx, &opened, 92, LIMIT, STOPPED);
    assert_eq!(waiting(cx, &opened).len(), 1);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_stop_that_says_a_clock_and_its_zone_is_waited_for_until_that_clock(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 102, ends_well());
    settle(cx, &opened);
    // STOPPED is 2026-09-21 14:13:30 UTC: the first 11pm in UTC after it is the same day's.
    runs_into(cx, &opened, 102, "it failed: 5-hour limit reached \u{b7} resets 11pm (UTC)", STOPPED);
    let kept = waiting(cx, &opened);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].resets_at, crate::zone::days_from_civil(2026, 9, 21) * crate::zone::DAY + 23 * 3600);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_stop_that_the_thread_already_held_when_the_window_came_to_it_is_no_news(cx: &mut TestAppContext) {
    // A window that is opened later, or finds a computer again, is told all of a Thread again: its stop is of a time that nothing here
    // knows, and a time counted from now would be later than the limit's own.
    let opened = window_with_thread(cx, 93, stops(LIMIT));
    look(cx, &opened, NOW);
    look(cx, &opened, NOW + 1);
    look(cx, &opened, NOW + 2);
    assert!(waiting(cx, &opened).is_empty(), "read, and not noted");

    // The agent starts again and the Thread is told again from its beginning, the same stop in it: it is not news either.
    hear(cx, &opened, 93, vec![Event::Reset]);
    look(cx, &opened, NOW + 3);
    hear(cx, &opened, 93, told(93));
    hear(cx, &opened, 93, stops(LIMIT));
    look(cx, &opened, NOW + 4);
    look(cx, &opened, NOW + 5);
    assert!(waiting(cx, &opened).is_empty(), "the Thread was told again and nothing happened");

    // What happens now is news: the person goes on, and the agent runs into its limit again.
    runs_into(cx, &opened, 93, LIMIT, NOW + 6);
    let wait = waiting(cx, &opened);
    assert_eq!(wait.len(), 1);
    assert_eq!(wait[0].resets_at, NOW + 6 + 7200);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_person_in_front_of_the_window_is_told_nothing_and_the_reset_is_not_kept_for_later(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 94, ends_well());
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    runs_into(cx, &opened, 94, LIMIT, STOPPED);
    assert_eq!(waiting(cx, &opened).len(), 1);

    // The person is in the window when the limit resets: they see the Thread, and a banner is only for a window that is away.
    crate::notify::pretend_active(Some(true));
    look(cx, &opened, RESET);
    assert!(told.borrow().is_empty());
    assert!(waiting(cx, &opened).is_empty(), "and it is not told when they leave later: a banner at the reset or none");
    crate::notify::pretend_active(Some(false));
    look(cx, &opened, RESET + 60);
    assert!(told.borrow().is_empty());
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_switches_of_the_page_keep_a_stop_from_being_noted_and_a_wait_from_being_told(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 95, ends_well());
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);

    // Off from the first: nothing is kept of the stop, in the table or in the layout.
    opened.2.update(cx, |ws, _| ws.config.notifications.limit_reset = false);
    runs_into(cx, &opened, 95, LIMIT, STOPPED);
    assert!(waiting(cx, &opened).is_empty() && kept_in_the_layout(cx, &opened).is_empty());

    // On again, the Thread holds that stop: nothing was read of it while the person did not want to be told, so it is no news, however
    // old. What happens from here on is.
    opened.2.update(cx, |ws, _| ws.config.notifications.limit_reset = true);
    look(cx, &opened, STOPPED + 5);
    look(cx, &opened, STOPPED + 6);
    assert!(waiting(cx, &opened).is_empty());
    runs_into(cx, &opened, 95, LIMIT, STOPPED + 7);
    assert_eq!(waiting(cx, &opened).len(), 1);

    // Off again before the reset: the wait is let go and it is never told.
    opened.2.update(cx, |ws, _| ws.config.notifications.limit_reset = false);
    look(cx, &opened, STOPPED + 7 + 7200);
    assert!(told.borrow().is_empty() && waiting(cx, &opened).is_empty());

    // The master switch of the banners is above it: with the banners off, there is none of this kind either, and a wait that comes due
    // while they are off is let go as well.
    opened.2.update(cx, |ws, _| {
        ws.config.notifications.limit_reset = true;
        ws.config.notifications.enabled = false;
        ws.limit_waits = Waits::load(&[LimitWait { thread: "limit-test-95".into(), name: "n".into(), resets_at: NOW + 50, row: None }], NOW);
    });
    look(cx, &opened, NOW + 100);
    assert!(told.borrow().is_empty() && waiting(cx, &opened).is_empty());
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_thread_that_has_gone_on_since_its_stop_is_not_told_of_when_the_limit_resets(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 96, ends_well());
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    runs_into(cx, &opened, 96, LIMIT, STOPPED);
    assert_eq!(waiting(cx, &opened).len(), 1);

    // The person went on by themselves (another account, a message of their own) and the turn ended well.
    hear(cx, &opened, 96, vec![
        Event::User { text: "never mind, do this".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Fine, words: "done".into(), secs: 5 },
    ]);
    look(cx, &opened, RESET);
    assert!(told.borrow().is_empty(), "the Thread is not where the limit left it");
    assert!(waiting(cx, &opened).is_empty());
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn nothing_is_told_for_a_conversation_that_no_pane_holds_and_a_terminal_has_none_to_read(cx: &mut TestAppContext) {
    // Pane 97 is a Terminal: no engine, no Thread. The table is told of a conversation that nothing holds (it was closed, say).
    let opened = window_with_thread(cx, 98, ends_well());
    let (told, _listening) = listen(cx, &opened);
    opened.2.update(cx, |ws, _| {
        ws.limit_waits = Waits::load(&[LimitWait { thread: "closed-long-ago".into(), name: "gone".into(), resets_at: NOW + 10, row: None }], NOW);
    });
    cx.update(|cx| assert!(opened.2.read(cx).panes[&97].terminal.read(cx).chat().is_none(), "a shell has no Thread"));
    settle(cx, &opened);
    look(cx, &opened, NOW + 20);
    assert!(told.borrow().is_empty(), "nothing holds that conversation, so there is nowhere to tell it");
    assert!(waiting(cx, &opened).is_empty(), "and it is not waited for any more");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_reset_that_passed_while_the_window_was_closed_is_not_told_at_the_start(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 99, stops(LIMIT));
    let (told, _listening) = listen(cx, &opened);
    // What the layout kept: two Threads that were waited for. The window is opened again after the first has reset.
    let kept = [
        LimitWait { thread: "limit-test-99".into(), name: "Thread".into(), resets_at: NOW + 100, row: None },
        LimitWait { thread: "other".into(), name: "Other".into(), resets_at: NOW + 9000, row: None },
    ];
    opened.2.update(cx, |ws, _| ws.limit_waits = Waits::load(&kept, NOW + 500));
    assert_eq!(waiting(cx, &opened).iter().map(|wait| wait.thread.as_str()).collect::<Vec<_>>(), ["other"], "only what can still be waited for");
    look(cx, &opened, NOW + 500);
    look(cx, &opened, NOW + 501);
    look(cx, &opened, NOW + 502);
    assert!(told.borrow().is_empty(), "what passed while it was closed is the past: the person is back and sees the Thread");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_wait_comes_back_after_a_restart_and_is_told_at_its_time_and_not_moved_by_what_the_thread_is_told_again(cx: &mut TestAppContext) {
    // The Thread holds its stop (as it is told again to a window that is opened later), and the layout kept the wait.
    let opened = window_with_thread(cx, 100, stops(LIMIT));
    let (told, _listening) = listen(cx, &opened);
    let kept = [LimitWait { thread: "limit-test-100".into(), name: "Thread".into(), resets_at: NOW + 3000, row: Some(4) }];
    opened.2.update(cx, |ws, _| ws.limit_waits = Waits::load(&kept, NOW));
    assert_eq!(waiting(cx, &opened)[0].row, None, "the row was a fact of the run that is over");
    look(cx, &opened, NOW);
    look(cx, &opened, NOW + 1);
    let wait = waiting(cx, &opened);
    assert_eq!((wait.len(), wait[0].resets_at), (1, NOW + 3000), "the stop it was told again did not put the wait later");
    look(cx, &opened, NOW + 2999);
    assert!(told.borrow().is_empty());
    look(cx, &opened, NOW + 3000);
    let said = told.borrow();
    assert_eq!(said.len(), 1, "a Thread that still stands at its limit, and whose limit has reset");
    assert_eq!((said[0].3, said[0].4.as_str()), (100, "limit-test-100"));
    assert_eq!(CONTINUE, "continue", "what the button says to it");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_kept_wait_is_not_told_for_a_thread_that_went_on_before_the_window_was_closed(cx: &mut TestAppContext) {
    // The Thread is told again with its stop and what came after it: the person went on, and the turn ended well.
    let mut after = stops(LIMIT);
    after.extend([Event::User { text: "never mind".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    let opened = window_with_thread(cx, 101, after);
    let (told, _listening) = listen(cx, &opened);
    let kept = [LimitWait { thread: "limit-test-101".into(), name: "Thread".into(), resets_at: NOW + 3000, row: None }];
    opened.2.update(cx, |ws, _| ws.limit_waits = Waits::load(&kept, NOW));
    settle(cx, &opened);
    look(cx, &opened, NOW + 3000);
    assert!(told.borrow().is_empty(), "it does not stand at the limit any more");
    assert!(waiting(cx, &opened).is_empty());
    crate::notify::pretend_active(None);
}
