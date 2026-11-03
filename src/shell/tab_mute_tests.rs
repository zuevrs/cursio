//! The shell's half of a muted tab (`build129`, t3, b676): what its Thread asks is told by no banner and no sound, and the number on the Dock icon
//! leaves it out, while the queue still holds the ask (the rail and the dot say it as before, and an answer from there still goes through it).
//! What the window does, the menu line, the bell and the saved list, is in `workspace/tab_mute_tests.rs`. The shell is GPUI's test platform over a
//! session that is closed, with the window away; the pane is a stand-in whose program tells what an agent tells, and a scripted shell only keeps
//! the record of what it would have said to the system, which is the shell's `report`.

use super::*;
use crate::chat::{AskKind, Detail, Event, How, Shape};
use crate::config::{Config, DockCounts, State};
use crate::session::Session;
use crate::terminal::TerminalEvent;
use crate::theme::Appearance;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The pane of the Thread: a number that the window's own first pane and the other tests of the shell do not use.
const PANE: u32 = 86;
const COMMAND: &str = "cargo test --release";

/// The window's shell over a workspace that starts nothing, with the badge counting as `counts` says, and the window away.
fn opened(cx: &mut TestAppContext, counts: Option<DockCounts>) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let config = Config { dock_badge_counts: counts, ..Config::default() };
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up and the person has said something.
fn told() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/tab-mute/{PANE}"), ready: true, session: Some(format!("tab-mute-test-{PANE}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// What the agent tells when it asks leave to run `COMMAND`: ask 1.
fn asks() -> Vec<Event> {
    let program = COMMAND.split(' ').next().unwrap_or(COMMAND);
    vec![
        Event::ToolBegan { id: "call-1".into(), title: program.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: program.into(),
            details: vec![Detail::Output(format!("$ {COMMAND}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ]
}

/// The Thread's pane is made in a tab of its own, behind the one in front, and its program tells these.
fn begin(cx: &mut TestAppContext, o: &Opened, events: Vec<Event>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(PANE, &events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The program of the Thread prints more, as `cursio acp` does into the pane.
fn prints(cx: &mut TestAppContext, o: &Opened, events: Vec<Event>) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The server says how the agent of the Thread is, as it does when the agent's hook or its engine reports.
fn says(cx: &mut TestAppContext, o: &Opened, state: AgentState, message: &str) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            let was = terminal.status.as_ref().map(|status| status.state);
            terminal.status = Some(PaneStatus {
                state,
                message: Some(message.to_string()),
                serial: 1,
                task: Some("run the tests".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: Some(format!("tab-mute-test-{PANE}")),
                doing: None,
            });
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The person mutes the tab of the Thread, or lets it speak again.
fn mute(cx: &mut TestAppContext, o: &Opened, on: bool) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.mute_tab_of_pane_for_test(PANE, on, cx)));
    cx.run_until_parked();
}

/// The shell's report, whose lines say what was told to the system and what the Dock icon would say.
fn report(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.report(cx))
}

/// The line of the report that begins with `key` and its colon, without them.
fn line(report: &str, key: &str) -> Option<String> {
    report.lines().find_map(|line| line.strip_prefix(&format!("{key}: "))).map(str::to_string)
}

/// The agent asks leave to run a program, in the tab behind, while the window is away.
fn asks_for_leave(cx: &mut TestAppContext, o: &Opened) {
    begin(cx, o, told());
    prints(cx, o, asks());
    says(cx, o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
}

/// The turn ends in the tab behind while the window is away.
fn ends_the_turn(cx: &mut TestAppContext, o: &Opened) {
    begin(cx, o, told());
    says(cx, o, AgentState::Working, "");
    prints(cx, o, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, o, AgentState::Done, "all the tests pass");
}

#[gpui_kit::test]
fn an_ask_of_a_tab_that_speaks_is_told_with_a_banner_and_counted_on_the_dock(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asks_for_leave(cx, &o);
    let said = report(cx, &o);
    assert_eq!(line(&said, "asking").as_deref(), Some("1"), "{said}");
    assert!(line(&said, "last").is_some(), "the ask reached the system with a banner: {said}");
    assert_eq!(line(&said, "dock").as_deref(), Some("1"), "and it is the number on the Dock icon: {said}");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn an_ask_of_a_muted_tab_is_told_by_no_banner_and_counted_by_no_number_while_the_queue_keeps_it(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    begin(cx, &o, told());
    mute(cx, &o, true);
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    let said = report(cx, &o);
    assert_eq!(line(&said, "asking").as_deref(), Some("1"), "the queue still holds the ask, so the rail and the dot say it: {said}");
    assert!(line(&said, "last").is_none(), "no banner was told: {said}");
    assert!(line(&said, "toned").is_none(), "and no sound was asked for: {said}");
    assert_eq!(line(&said, "dock").as_deref(), Some("-"), "and the Dock icon carries no number for it: {said}");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_tab_that_is_let_speak_again_is_counted_again_and_what_was_held_is_not_told_late(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    begin(cx, &o, told());
    mute(cx, &o, true);
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    assert_eq!(line(&report(cx, &o), "dock").as_deref(), Some("-"));
    mute(cx, &o, false);
    let said = report(cx, &o);
    assert_eq!(line(&said, "dock").as_deref(), Some("1"), "the ask is still there, and it counts again: {said}");
    assert!(line(&said, "last").is_none(), "nothing is told late for what was held back: {said}");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_finished_turn_that_nobody_saw_is_counted_on_the_dock_unless_its_tab_is_muted(cx: &mut TestAppContext) {
    let o = opened(cx, Some(DockCounts::WaitingAndDone));
    ends_the_turn(cx, &o);
    assert_eq!(line(&report(cx, &o), "dock").as_deref(), Some("1"), "a tab that ended unseen is counted when the badge counts finished tabs");
    mute(cx, &o, true);
    assert_eq!(line(&report(cx, &o), "dock").as_deref(), Some("-"), "a muted tab is not counted whatever it holds");
    mute(cx, &o, false);
    assert_eq!(line(&report(cx, &o), "dock").as_deref(), Some("1"), "and is again when it speaks");
    crate::notify::pretend_active(None);
}
