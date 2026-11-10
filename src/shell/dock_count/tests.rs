//! The shell's half of the Dock badge that can count finished tabs (`build105`, t3): what the badge would say (`report`'s `dock:` line, which a
//! scripted window keeps because it touches no Dock icon) for a Thread whose agent ended its turn while nobody looked, with each setting. What
//! the window marks and what it clears is in `workspace/dock_count/tests.rs`, and the rules of the label are in `notify/dock_count_tests.rs`.
//! The shell is GPUI's test platform over a session that is closed; the pane is a stand-in whose program tells what an agent tells.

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
const PANE: u32 = 87;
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
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/dock-count/{PANE}"), ready: true, session: Some(format!("dock-count-test-{PANE}")) },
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
                session: Some(format!("dock-count-test-{PANE}")),
                doing: None,
            });
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// What the Dock icon would say: the `dock:` line of the shell's report.
fn dock(cx: &mut TestAppContext, o: &Opened) -> String {
    let report = o.shell.read_with(cx, |shell, cx| shell.report(cx));
    report.lines().find_map(|line| line.strip_prefix("dock: ")).expect("the report has a dock line").to_string()
}

/// The turn ends while the window is away.
fn ends_the_turn(cx: &mut TestAppContext, o: &Opened) {
    begin(cx, o, told());
    says(cx, o, AgentState::Working, "");
    prints(cx, o, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, o, AgentState::Done, "all the tests pass");
}

#[gpui_kit::test]
fn by_default_a_turn_that_ended_unseen_puts_no_number_on_the_dock_icon(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    assert_eq!(dock(cx, &o), "-");
    ends_the_turn(cx, &o);
    assert_eq!(dock(cx, &o), "-", "the asks are what the number counts, and nothing asks");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn with_waiting_and_done_the_tab_that_ended_unseen_is_counted_until_the_agent_goes_on(cx: &mut TestAppContext) {
    let o = opened(cx, Some(DockCounts::WaitingAndDone));
    assert_eq!(dock(cx, &o), "-", "nothing has happened");
    ends_the_turn(cx, &o);
    assert_eq!(dock(cx, &o), "1", "the agent finished and nobody looked");
    // The next message starts the agent again: nothing is wanted of the person now.
    prints(cx, &o, vec![Event::User { text: "and the lints".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    says(cx, &o, AgentState::Working, "");
    assert_eq!(dock(cx, &o), "-", "an agent at work is not counted");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_turn_that_failed_is_counted_too(cx: &mut TestAppContext) {
    let o = opened(cx, Some(DockCounts::WaitingAndDone));
    begin(cx, &o, told());
    prints(cx, &o, vec![Event::Done { how: How::Failed, words: "it failed: out of money".into(), secs: 5 }]);
    says(cx, &o, AgentState::Error, "it failed: out of money");
    assert_eq!(dock(cx, &o), "1");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn an_ask_is_counted_once_with_the_new_setting_as_with_the_old(cx: &mut TestAppContext) {
    // An agent that asks is in the queue of asks, and is not also a tab that ended.
    let o = opened(cx, Some(DockCounts::WaitingAndDone));
    begin(cx, &o, told());
    prints(cx, &o, asks());
    says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
    let asking = o.shell.read_with(cx, |shell, _| shell.asks.count());
    let as_before = notify::dock_label(true, asking, false).unwrap_or_else(|| "-".to_string());
    assert_eq!(dock(cx, &o), as_before, "the tab that asks is counted by the queue and not again as a tab that ended");
    crate::notify::pretend_active(None);
}

// ---- the number on the taskbar button of a window on Windows (`build209`, n5) ---------------------------------------------------------------
//
// The Dock icon of a Mac says how many agents ask for the person while the window is away; on Windows the taskbar button does, with a small picture
// laid over its icon (`os_taskbar`). The number is the Dock's own (`notify::dock_label`, from the same queue and the same setting), so what these read
// beside the picture is the line that the report keeps for the Dock. The shell touches the button through the one field `Shell::taskbar`, where these put
// a recorder, so no button of the computer that runs the test is touched.

#[cfg(windows)]
mod taskbar {
    use super::*;
    use crate::os_taskbar::{Badge, Button, Overlay, badge, read_out};
    use std::cell::RefCell;
    use std::rc::Rc;

    /// What the button was told, in order: a picture and the words that go with it, or none.
    type Told = Vec<Option<(Badge, String)>>;

    /// The button that keeps what it was told.
    #[derive(Clone, Default)]
    struct Recorder(Rc<RefCell<Told>>);

    impl Overlay for Recorder {
        fn put(&mut self, badge: Option<(&Badge, &str)>) -> Result<(), String> {
            self.0.borrow_mut().push(badge.map(|(badge, words)| (badge.clone(), words.to_string())));
            Ok(())
        }
    }

    impl Recorder {
        fn told(&self) -> Told {
            self.0.borrow().clone()
        }
    }

    /// A button of the shell that is the recorder's.
    fn with_a_button(cx: &mut TestAppContext, o: &Opened) -> Recorder {
        let recorder = Recorder::default();
        o.shell.update(cx, |shell, _| shell.taskbar = Some(Button::new(Box::new(recorder.clone()) as Box<dyn Overlay>)));
        recorder
    }

    /// The window is behind another program: the system says that it is not the one in front.
    fn behind_another_program(cx: &mut TestAppContext, o: &Opened) {
        gpui_kit::VisualTestContext::from_window(o.handle, cx).deactivate_window();
    }

    /// The person comes back to the window: it asks for the front, and the platform gives it.
    fn comes_back(cx: &mut TestAppContext, o: &Opened) {
        o.handle.update(cx, |_, window, _| window.activate_window()).expect("the window is open");
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_button_carries_the_number_that_the_dock_would_while_the_window_is_away_and_none_when_the_person_is_back(cx: &mut TestAppContext) {
        let o = opened(cx, None);
        let recorder = with_a_button(cx, &o);
        behind_another_program(cx, &o);
        begin(cx, &o, told());
        assert!(recorder.told().is_empty(), "nothing asks: the button has nothing put over it, and nothing taken from it");
        prints(cx, &o, asks());
        says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
        let number = dock(cx, &o);
        assert_eq!(number, "1", "what the Dock would say");
        let told = recorder.told();
        assert_eq!(told.len(), 1, "one ask, one picture");
        assert_eq!(told[0], Some((badge(&number), read_out(&number))), "the picture of that number, and the words for a screen reader");
        comes_back(cx, &o);
        assert_eq!(recorder.told().last(), Some(&None), "the person is back: the number is taken away");
        assert_eq!(recorder.told().len(), 2);
        crate::notify::pretend_active(None);
    }

    #[gpui_kit::test]
    fn with_the_badge_switched_off_the_button_carries_none(cx: &mut TestAppContext) {
        let o = opened(cx, None);
        let recorder = with_a_button(cx, &o);
        o.shell.update(cx, |shell, _| shell.config.dock_badge = Some(false));
        behind_another_program(cx, &o);
        begin(cx, &o, told());
        prints(cx, &o, asks());
        says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
        assert_eq!(o.shell.read_with(cx, |shell, _| shell.asks.count()), 1, "an agent asks");
        assert_eq!(dock(cx, &o), "-", "the Dock would say nothing");
        assert!(recorder.told().is_empty(), "and the button has nothing put over it");
        crate::notify::pretend_active(None);
    }

    #[gpui_kit::test]
    fn the_button_counts_what_the_setting_counts(cx: &mut TestAppContext) {
        // The same choice as the Dock's (`dock_badge_counts`): with `waiting_and_done` a tab whose agent ended unseen is counted too.
        let o = opened(cx, Some(DockCounts::WaitingAndDone));
        let recorder = with_a_button(cx, &o);
        behind_another_program(cx, &o);
        ends_the_turn(cx, &o);
        let number = dock(cx, &o);
        assert_eq!(number, "1", "the agent finished and nobody looked");
        assert_eq!(recorder.told().last(), Some(&Some((badge(&number), read_out(&number)))), "the button says what the Dock would");
        crate::notify::pretend_active(None);
    }

    #[gpui_kit::test]
    fn the_window_of_a_script_has_no_button_of_its_own(cx: &mut TestAppContext) {
        // No recorder was put in: this is the shell as a script has it, and it makes no button, so a run of the scripts never touches the taskbar of
        // whoever is at the machine (and never asks the system for the object that the buttons are asked of).
        let o = opened(cx, None);
        behind_another_program(cx, &o);
        begin(cx, &o, told());
        prints(cx, &o, asks());
        says(cx, &o, AgentState::Waiting, &format!("Permission: {COMMAND}"));
        comes_back(cx, &o);
        assert!(o.shell.read_with(cx, |shell, _| shell.taskbar.is_none()));
        crate::notify::pretend_active(None);
    }
}
