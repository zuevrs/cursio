//! What holds the update that goes by itself back (`update_window.rs`, `Busy`): the new build is started only at a quiet moment, so an install never cuts a turn in half. A turn that runs, a question
//! or a permission that waits for the person, a command that an agent runs, a message that waits in a queue, and a key or a click of the person in the last three minutes each count as busy, for the switch
//! (`install_updates`, on unless the file says `false`) and for `Update when idle` alike. The rule of each pane is pure (`pane_busy`) and is tried on real logs of a Thread; the windows are GPUI's
//! test platform on folders of the test's own with no zip and no build in them: a step that is begun stops at once and says why, so nothing here opens a file of the person who runs the tests or starts a
//! program, and the panes are never ended. Time is the window's own clock (`widgets::advance_clock`).

use super::asleep_watch::from_log;
use super::asleep_watch_tests::{a_thread, hear};
use super::popover_kit::click_at;
use super::update_auto_window_tests::{open, phase, settle};
use super::update_window::{AWAY_AFTER, Busy, Phase, may_go, pane_busy, since_touch, touch, touched_lately};
use super::*;
use crate::chat::{AskKind, ChatLog, Event, How};
use crate::wire::{AgentState, PaneStatus};
use crate::win_install::says::Language;
use gpui_kit::{Entity, TestAppContext};
use std::time::Duration;

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn up() -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

/// What the agent says of a command that it keeps running after its turn: a job that its roster says runs apart. MENDED to the new fact: a call that nobody said the end of is stopped by the good end of
/// its turn (`ChatLog::settle_plain_calls`), so that call holds nothing back any more.
fn server_job(status: crate::acp::plan::AgentStatus) -> Event {
    let job = crate::acp::plan::Subagent {
        id: "srv".into(),
        index: 0,
        agent: "shell".into(),
        description: "Run the dev server".into(),
        status,
        parent_call: Some("srv".into()),
        detached: true,
        ..Default::default()
    };
    Event::Subagents { items: vec![job] }
}

fn server() -> Event {
    server_job(crate::acp::plan::AgentStatus::Running)
}

fn server_ended() -> Event {
    server_job(crate::acp::plan::AgentStatus::Completed)
}

fn ask() -> Event {
    Event::Ask { id: 1, what: AskKind::Permission, title: "Run the tests?".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() }
}

/// What the Thread that these events made holds back.
fn thread_busy(events: Vec<Event>) -> Busy {
    pane_busy(Some(&from_log(&log_of(events))), None)
}

#[test]
fn nothing_holds_the_update_back_only_when_each_reason_is_absent() {
    assert!(Busy::default().idle(), "a window with nothing in it is quiet");
    let reasons = [
        ("a turn", Busy { working: true, ..Busy::default() }),
        ("a question", Busy { asking: true, ..Busy::default() }),
        ("a command", Busy { running: true, ..Busy::default() }),
        ("the person", Busy { touched: true, ..Busy::default() }),
        ("review comments", Busy { unsent: true, ..Busy::default() }),
        ("the message of a call", Busy { call: true, ..Busy::default() }),
    ];
    for (name, busy) in reasons {
        assert!(!busy.idle(), "{name} holds the update back");
        // However the switch and the window stand, a busy moment starts nothing.
        for (switch, in_sight, asked) in [(true, false, false), (false, false, true), (false, true, true), (true, false, true), (true, true, true)] {
            assert!(!may_go(switch, in_sight, asked, !busy.idle()), "{name}: switch {switch}, in sight {in_sight}, asked {asked}");
        }
    }
    // Quiet, the same moments go.
    assert!(may_go(true, false, false, !Busy::default().idle()));
    assert!(may_go(false, true, true, !Busy::default().idle()));
}

#[test]
fn a_key_or_a_click_counts_for_three_minutes_and_not_after() {
    assert_eq!(AWAY_AFTER, Duration::from_secs(180), "the words of the template and of the reference say three minutes");
    assert!(!touched_lately(None), "nobody touched anything yet");
    assert!(touched_lately(Some(Duration::ZERO)));
    assert!(touched_lately(Some(AWAY_AFTER - Duration::from_secs(1))));
    assert!(!touched_lately(Some(AWAY_AFTER)), "three minutes of quiet are enough");
    assert!(!touched_lately(Some(AWAY_AFTER + Duration::from_secs(60))));
    // The words that tell the person say the same number.
    let template = crate::config::TEMPLATE.replace("\n# ", " ");
    assert!(template.contains("typed or clicked for three minutes"), "the template of the file does not say how long the person must be away");
}

#[test]
fn a_thread_holds_the_update_back_while_a_turn_runs_a_question_waits_a_command_runs_or_a_message_is_queued() {
    // A Thread that has said its last word and waits for the person: quiet.
    assert!(pane_busy(Some(&from_log(&log_of(a_thread(1)))), None).idle(), "a Thread that finished its turn holds nothing back");
    // A turn runs.
    let turn = thread_busy(vec![up(), Event::Started]);
    assert!(turn.working && !turn.idle(), "{turn:?}");
    // The agent asks for a permission: it waits for the person's answer.
    let asking = thread_busy(vec![up(), Event::Started, ask()]);
    assert!(asking.asking && !asking.idle(), "{asking:?}");
    // The turn is over but a command that the agent started still runs: its end would cut it short.
    let command = thread_busy(vec![up(), Event::Started, server(), done()]);
    assert_eq!(command, Busy { running: true, ..Busy::default() }, "the turn is over, and the command still runs");
    // The command ends: nothing is left.
    assert!(thread_busy(vec![up(), Event::Started, server(), done(), server_ended()]).idle(), "the command ended");
    // A message that waits in the queue is work that has not begun.
    let queued = thread_busy(vec![up(), Event::Started, Event::User { text: "next".into(), queued: true, files: Vec::new() }, done()]);
    assert!(queued.working && !queued.idle(), "{queued:?}");
}

#[test]
fn a_terminal_holds_the_update_back_while_its_agent_says_it_works_or_waits_for_the_person() {
    assert!(pane_busy(None, Some(AgentState::Working)).working);
    assert!(pane_busy(None, Some(AgentState::Waiting)).asking);
    assert!(!pane_busy(None, Some(AgentState::Waiting)).idle());
    for state in [AgentState::Done, AgentState::Error] {
        assert!(pane_busy(None, Some(state)).idle(), "{state:?}: the agent has nothing in hand");
    }
    assert!(pane_busy(None, None).idle(), "a pane that says nothing holds nothing");
}

fn status(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The window says that it can be seen, or cannot (what the platform tells it when it is minimized, hidden or behind every other window).
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>, in_sight: bool) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(in_sight, cx)));
}

fn look_again(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
}

/// The wait that the window looks again after (two seconds).
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

fn press(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.install_update_when_idle(cx)));
}

const READY: Phase = Phase::Ready(Language::Same);

#[gpui_kit::test]
fn the_switch_waits_for_a_turn_a_question_and_a_command_and_starts_the_build_at_the_first_quiet_moment(cx: &mut TestAppContext) {
    let cases: [(&str, Vec<Event>, Vec<Event>); 3] = [
        ("turn", vec![Event::Started], vec![done()]),
        ("question", vec![Event::Started, ask()], vec![Event::Answered { id: 1, label: Some("Allow".into()), ok: true }, done()]),
        ("command", vec![Event::Started, server(), done()], vec![server_ended()]),
    ];
    for (name, busy, quiet) in cases {
        let (_guard, handle, view) = open(cx, name, "install_updates = true\n", Some(READY), true);
        hear(cx, &view, 1, &a_thread(1));
        hear(cx, &view, 1, &busy);
        // Out of sight, which is when the switch goes: but something is busy, so the build waits, and the window looks again by itself.
        seen(cx, &view, false);
        assert_eq!(phase(cx, &view), Some(READY), "{name}: the window cannot be seen, and still the build waits");
        tick(cx);
        assert_eq!(phase(cx, &view), Some(READY), "{name}: it was looked at again, and it is still busy");
        // The work ends. Nothing tells the window, so its own look finds it.
        hear(cx, &view, 1, &quiet);
        tick(cx);
        settle(cx, handle);
        // The folders of the test hold no build: the step stops and says why, which shows that it began. No pane is ended.
        assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{name}: the build was started at the first quiet moment ({:?})", phase(cx, &view));
        assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)), "{name}: the panes are not ended");
    }
}

#[gpui_kit::test]
fn the_switch_waits_for_a_terminal_whose_agent_works_or_asks_and_goes_for_one_that_has_finished(cx: &mut TestAppContext) {
    for (name, state, holds) in
        [("works", AgentState::Working, true), ("asks", AgentState::Waiting, true), ("finished", AgentState::Done, false), ("failed", AgentState::Error, false)]
    {
        let (_guard, handle, view) = open(cx, name, "install_updates = true\n", Some(READY), true);
        cx.update(|cx| {
            view.update(cx, |ws, cx| {
                let pane = ws.panes.get_mut(&1).expect("the first pane of the window");
                pane.terminal.update(cx, |terminal, _| terminal.status = Some(status(state)));
            })
        });
        seen(cx, &view, false);
        look_again(cx, &view);
        settle(cx, handle);
        if holds {
            assert_eq!(phase(cx, &view), Some(READY), "{name}: the agent is in the middle of something, so the build waits");
        } else {
            assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{name}: nothing is in hand, so the build was started ({:?})", phase(cx, &view));
        }
    }
}

#[gpui_kit::test]
fn a_person_who_pressed_a_key_or_clicked_in_the_last_three_minutes_holds_the_switch_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "away", "install_updates = true\n", Some(READY), true);
    // The person was at work a moment ago, in this window or another one of Cursio.
    touch();
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(READY), "the window cannot be seen, but the person was just at work");
    // Two minutes and a half of quiet are not enough, and the window keeps looking.
    crate::widgets::advance_clock(Duration::from_secs(150));
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "{:?} ago is still the last three minutes", since_touch());
    // Past the three minutes the next look starts the build.
    crate::widgets::advance_clock(Duration::from_secs(31));
    tick(cx);
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the person has been away for more than three minutes ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn the_command_waits_for_the_quiet_too_and_a_window_in_sight_does_not_make_it_go_sooner(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "command", "install_updates = false\n", Some(READY), true);
    hear(cx, &view, 1, &a_thread(1));
    hear(cx, &view, 1, &[Event::Started, ask()]);
    press(cx, &view);
    assert_eq!(phase(cx, &view), Some(READY), "an agent asks the person something: the build waits, though the window can be seen");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "still waiting for the answer");
    hear(cx, &view, 1, &[Event::Answered { id: 1, label: Some("Allow".into()), ok: true }, done()]);
    touch();
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "the question is answered, but the person is at the keys");
    crate::widgets::advance_clock(AWAY_AFTER + Duration::from_secs(1));
    tick(cx);
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "quiet at last: the build was started ({:?})", phase(cx, &view));
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_none()), "a step that stopped is the person's to press again, so nothing looks any more");
}

#[gpui_kit::test]
fn a_key_typed_in_the_window_counts_as_the_person_being_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, "key", "install_updates = true\n", None, false);
    crate::widgets::advance_clock(Duration::from_secs(600));
    assert!(!since_touch().is_some_and(|ago| ago < Duration::from_secs(1)), "nothing was typed for ten minutes");
    cx.simulate_keystrokes(handle, "a");
    assert!(since_touch().is_some_and(|ago| ago < Duration::from_secs(1)), "a key typed in the window is heard: {:?}", since_touch());
}

#[gpui_kit::test]
fn a_click_in_the_window_counts_as_the_person_being_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, "click", "install_updates = true\n", None, false);
    crate::widgets::advance_clock(Duration::from_secs(600));
    assert!(!since_touch().is_some_and(|ago| ago < Duration::from_secs(1)), "nothing was clicked for ten minutes");
    // MENDED: the press is in the middle of the window and not at its corner, where a plain press is also a press on the place that drags the window (`drag_window`: `start_window_move`), which GPUI's
    // test window cannot do and stops the test for. The window hears a press wherever it is made.
    click_at(cx, handle, 500.0, 400.0);
    assert!(since_touch().is_some_and(|ago| ago < Duration::from_secs(1)), "a click in the window is heard: {:?}", since_touch());
}
