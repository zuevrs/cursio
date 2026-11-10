//! The shell's half of what happens when a Thread's agent ends its turn, asks, or fails while the window is away (minimized, or behind another
//! program): the window marks the pane and says it to the shell, and the shell tells the system, at once, with no frame drawn and not a tick
//! of the clock gone (`fix150`, b464; Tern 0.9.8 fixed an agent's notice that waited for its window). What the window itself does is in
//! `workspace/away_status_tests.rs`. The shell is GPUI's test platform over a session that is closed, in the offscreen shape; the pane is a
//! stand-in whose program told what an agent tells and then whose server said how the agent is, nothing is started, and no banner of the
//! system is posted (a scripted shell only keeps the record that it would have). What a real macOS does with a covered window (App Nap slows
//! its timers) is not in reach of a test: this pins that no timer of ours stands between the word of the server and the record.

use super::*;
use crate::chat::{AskKind, Detail, Event, How, Shape};
use crate::config::{Config, State};
use crate::notify::Kind;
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

/// The pane of the Thread, a number that the window's own first pane does not have (and that the other tests of the shell do not use).
const PANE: u32 = 88;
const COMMAND: &str = "cargo test --release";

/// The window's shell over a workspace that starts nothing, and the window away (or in front): a banner is told only while it is away.
fn opened(cx: &mut TestAppContext, away: bool) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(!away));
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up and the person has said something. What a Thread has written is kept under its session,
/// its pane and its folder (and by the whole test process), so these have a folder and a session of their own.
fn told() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/away-shell/{PANE}"), ready: true, session: Some(format!("away-shell-test-{PANE}")) },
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

/// The server says how the agent of the Thread is, as it does when the agent's hook or its engine reports (`Incoming::Info`): the word is set
/// and the window is told. What is ready to run runs, and the clock does not move: whatever is done for this, it is done at once.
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
                session: Some(format!("away-shell-test-{PANE}")),
                doing: None,
            });
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A second goes by, and what was due runs: the tick of the window looks at its agents, and the executor's timers fire.
fn a_second_goes_by(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
}

/// How many times the system was told, and the kind and the pane of the last.
fn so_far(cx: &mut TestAppContext, o: &Opened) -> (usize, Option<(Kind, u32)>) {
    o.shell.read_with(cx, |shell, _| (shell.notifier.count(), shell.notifier.last().map(|note| (note.kind, note.pane))))
}

#[gpui_kit::test]
fn a_turn_that_ends_in_a_window_that_is_away_is_told_to_the_system_at_once(cx: &mut TestAppContext) {
    let o = opened(cx, true);
    begin(cx, &o, told());
    says(cx, &o, AgentState::Working, "");
    assert_eq!(so_far(cx, &o), (0, None), "nothing is told while the agent works");
    prints(cx, &o, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, &o, AgentState::Done, "all the tests pass");
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Finished, PANE))), "the end of the turn reached the system with no timer run and no frame drawn");
    a_second_goes_by(cx);
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Finished, PANE))), "and it is told once");
}

#[gpui_kit::test]
fn an_agent_that_asks_in_a_window_that_is_away_is_told_to_the_system_at_once(cx: &mut TestAppContext) {
    let o = opened(cx, true);
    begin(cx, &o, told());
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Waiting, PANE))), "the ask reached the system with no timer run and no frame drawn");
    a_second_goes_by(cx);
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Waiting, PANE))), "and it is told once");
}

#[gpui_kit::test]
fn a_turn_that_fails_in_a_window_that_is_away_is_told_to_the_system_at_once(cx: &mut TestAppContext) {
    let o = opened(cx, true);
    begin(cx, &o, told());
    prints(cx, &o, vec![Event::Done { how: How::Failed, words: "it failed: out of money".into(), secs: 5 }]);
    says(cx, &o, AgentState::Error, "it failed: out of money");
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Failed, PANE))));
}

/// The other half of the same rule: a window in front tells the system nothing of a Thread behind its front tab.
#[gpui_kit::test]
fn the_same_turn_in_a_window_that_is_in_front_is_not_told_to_the_system(cx: &mut TestAppContext) {
    let o = opened(cx, false);
    begin(cx, &o, told());
    prints(cx, &o, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, &o, AgentState::Done, "all the tests pass");
    a_second_goes_by(cx);
    assert_eq!(so_far(cx, &o), (0, None));
}

// ---- the taskbar button of a window on Windows (`build209`, n4) ------------------------------------------------------------------------------
//
// What the Dock icon does on a Mac, the taskbar button does on Windows: an ask, or a failure, while the window is away flashes it, once for each
// bounce that the Dock would have had. The window calls GPUI (`Window::request_attention`) through the one field `Shell::flash`; these put a counter
// there, so that no button of the computer that runs the test is touched. The notifier's own half, with the cooldown, is in `notify/flash_tests.rs`.

#[cfg(windows)]
thread_local! {
    /// How many times the button was asked to flash in this test (each test has a thread of its own).
    static FLASHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(windows)]
fn count_the_flash(_: &Window) {
    FLASHED.with(|flashed| flashed.set(flashed.get() + 1));
}

#[cfg(windows)]
fn flashes() -> usize {
    FLASHED.with(std::cell::Cell::get)
}

/// `opened`, with the counter where GPUI would be called.
#[cfg(windows)]
fn opened_to_count_the_flashes(cx: &mut TestAppContext, away: bool) -> Opened {
    let o = opened(cx, away);
    FLASHED.with(|flashed| flashed.set(0));
    o.shell.update(cx, |shell, _| shell.flash = count_the_flash);
    o
}

#[cfg(windows)]
#[gpui_kit::test]
fn an_agent_that_asks_in_a_window_that_is_away_flashes_the_taskbar_button_once(cx: &mut TestAppContext) {
    let o = opened_to_count_the_flashes(cx, true);
    begin(cx, &o, told());
    assert_eq!(flashes(), 0, "nothing asks yet");
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Waiting, PANE))), "the ask was told to the system");
    assert_eq!(flashes(), 1, "and the button flashed with it");
    a_second_goes_by(cx);
    assert_eq!(flashes(), 1, "once");
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_turn_that_fails_in_a_window_that_is_away_flashes_the_taskbar_button(cx: &mut TestAppContext) {
    let o = opened_to_count_the_flashes(cx, true);
    begin(cx, &o, told());
    prints(cx, &o, vec![Event::Done { how: How::Failed, words: "it failed: out of money".into(), secs: 5 }]);
    says(cx, &o, AgentState::Error, "it failed: out of money");
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Failed, PANE))), "the failure was told to the system");
    assert_eq!(flashes(), 1, "and the button flashed with it");
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_turn_that_ends_in_a_window_that_is_away_flashes_nothing_for_it_asks_for_nothing(cx: &mut TestAppContext) {
    let o = opened_to_count_the_flashes(cx, true);
    begin(cx, &o, told());
    prints(cx, &o, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, &o, AgentState::Done, "all the tests pass");
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Finished, PANE))), "the finish was told to the system");
    assert_eq!(flashes(), 0, "and no flash went with it");
}

#[cfg(windows)]
#[gpui_kit::test]
fn the_same_ask_in_a_window_that_is_in_front_flashes_nothing(cx: &mut TestAppContext) {
    let o = opened_to_count_the_flashes(cx, false);
    begin(cx, &o, told());
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    a_second_goes_by(cx);
    assert_eq!(so_far(cx, &o), (0, None), "nothing was told: the window is in front");
    assert_eq!(flashes(), 0);
}

#[cfg(windows)]
#[gpui_kit::test]
fn the_window_of_a_script_leaves_the_taskbar_alone(cx: &mut TestAppContext) {
    // No counter was put in: this is the shell as a script has it, and what it would call is the empty one, so a run of the scripts never touches
    // the button of whoever is at the machine.
    let o = opened(cx, true);
    begin(cx, &o, told());
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    assert_eq!(so_far(cx, &o), (1, Some((Kind::Waiting, PANE))));
    let is_the_empty_one = o.shell.read_with(cx, |shell, _| std::ptr::fn_addr_eq(shell.flash, leave_alone as fn(&Window)));
    assert!(is_the_empty_one, "the shell of a script is given the call that does nothing");
}
