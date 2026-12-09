//! The Thread in front asks Grok or omp for the limits of its plan by itself (`limit_near.rs`, `limits::usage_ask`): when it is up and at rest and Cursio is the app in front, once in ten minutes, and never
//! while a turn runs, behind another tab, for an agent that is not asked this way, where its program is not here or while another app is in front. A real window of GPUI's test platform; no program is
//! started (`answer_usage_in_test` says what one prints) and what was asked is kept in the test's own thread.

use super::limit_near_window_tests::{Opened, hear, window_with_thread};
use crate::chat::Event;
use crate::limits::{self, Limits, Window};
use crate::testkit::limits::{UsageWhich, answer_usage_in_test, usage_present_in_test};
use gpui_kit::TestAppContext;

/// What a program says when it is asked: the 5 hours and the week.
fn said() -> Limits {
    let now = limits::now();
    Limits { five_hour: Some(Window { used: 30.0, resets_at: now + 3 * 3600 }), week: Some(Window { used: 55.0, resets_at: now + 4 * 86_400 }), month: None, seen_at: now, plan: None }
}

/// Cursio is the app in front (or is not), for this test's own thread, until this is dropped.
struct Front;

impl Front {
    fn is(on: bool) -> Front {
        limits::pretend_front(Some(on));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        limits::pretend_front(None);
    }
}

/// The window asks, as its tick does, and says whether a question was started.
fn asks(cx: &mut TestAppContext, (_, handle, ws): &Opened) -> bool {
    let started = handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.ask_limits_in_front(cx))).expect("the window is open");
    cx.run_until_parked();
    started
}

#[gpui_kit::test]
fn a_grok_thread_in_front_at_rest_is_asked_once_and_what_it_said_is_shown(cx: &mut TestAppContext) {
    let _front = Front::is(true);
    let _here = usage_present_in_test(UsageWhich::Grok);
    let _answering = answer_usage_in_test(UsageWhich::Grok, Ok(said()));
    let opened = window_with_thread(cx, "Grok", 101, false);
    assert!(asks(cx, &opened), "the Thread is at rest and the program is here: it is asked");
    assert!(limits::shown().grok.is_some(), "what it said is what the card and the chip show");
    assert!(limits::shown().omp.is_none(), "and nothing is said for the other");
    assert!(!asks(cx, &opened), "it is not asked again before ten minutes have passed, whatever it said");
}

#[gpui_kit::test]
fn an_omp_thread_is_asked_the_same_way_and_a_failure_of_the_ask_is_quiet(cx: &mut TestAppContext) {
    let _front = Front::is(true);
    let _here = usage_present_in_test(UsageWhich::Omp);
    let _answering = answer_usage_in_test(UsageWhich::Omp, Err(crate::testkit::limits::AntigravityFailure::SignIn));
    let opened = window_with_thread(cx, "omp", 102, false);
    assert!(asks(cx, &opened), "it is asked");
    assert!(limits::shown().omp.is_none(), "it said no numbers");
    assert_eq!(limits::ask_state_for("omp"), limits::Ask::Idle, "and nobody pressed anything, so the card says nothing of it");
    assert!(!asks(cx, &opened), "a failure is kept for ten minutes too: a program that is not signed in is not started at every tick");
}

#[gpui_kit::test]
fn nothing_is_asked_of_a_thread_that_is_behind_or_busy_or_of_another_agent_or_while_another_app_is_in_front_or_where_the_program_is_not_here(cx: &mut TestAppContext) {
    let here = usage_present_in_test(UsageWhich::Grok);
    let _answering = answer_usage_in_test(UsageWhich::Grok, Ok(said()));
    {
        let _front = Front::is(true);
        // One window at a time: a window that is opened while another is held waits for itself.
        {
            let behind = window_with_thread(cx, "Grok", 103, true);
            assert!(!asks(cx, &behind), "a Thread that is behind a shell is not looked at");
        }
        {
            let busy = window_with_thread(cx, "Grok", 104, false);
            hear(cx, &busy, 104, vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
            assert!(!asks(cx, &busy), "a turn is running: nothing is asked in the middle of it");
        }
        {
            let claude = window_with_thread(cx, "Claude Code", 105, false);
            assert!(!asks(cx, &claude), "Claude Code is read from its own events, not asked");
        }
    }
    {
        let _front = Front::is(false);
        let away = window_with_thread(cx, "Grok", 106, false);
        assert!(!asks(cx, &away), "another app is in front: the window asks nothing");
    }
    drop(here);
    let _front = Front::is(true);
    let missing = window_with_thread(cx, "Grok", 107, false);
    assert!(!asks(cx, &missing), "the program is not here (or its service does not run): nothing is started for a limit");
    assert!(limits::shown().grok.is_none());
}
