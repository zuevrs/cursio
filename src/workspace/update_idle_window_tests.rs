//! `Update when idle` (b3538; Rex's `client.update.accept_when_idle`): the person says that the update that waits may go on as soon as nothing of the window is at work, asks or runs and the
//! person has been away a few minutes, and the window does it by itself, with the switch for updates that go by themselves off (each test says `install_updates = false`, since the switch is on
//! unless the file says so), and whether the window can be seen or not. A build of another language is never taken this way (the
//! card asks first), a build that cannot install itself and a window with nothing newer say so and wait for nothing, and what stopped is the person's to press again. The windows are
//! GPUI's test platform on folders of the test's own with no zip and no build in them: a step that is begun stops at once and says why, so nothing here opens a file of the person who
//! runs the tests or starts a program, and the panes are never ended.

use super::update_auto_window_tests::{NEWEST, open, phase, settle};
use super::update_window::{Phase, may_go};
use super::*;
use crate::palette::{Choice, Command};
use crate::update_check::{self, Record};
use crate::win_install::says::Language;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{Entity, TestAppContext};
use std::time::Duration;

fn status() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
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

/// The agent of the first pane is at work, or is not.
fn working(cx: &mut TestAppContext, view: &Entity<Workspace>, at_work: bool) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.panes.get_mut(&1).expect("the first pane of the window");
            pane.terminal.update(cx, |terminal, _| terminal.status = at_work.then(status));
        })
    });
}

/// What the window tells the person in a line at the foot (`WorkspaceEvent::Tell`), from now on.
fn told_from_now_on(cx: &mut TestAppContext, view: &Entity<Workspace>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

fn press(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.install_update_when_idle(cx)));
}

/// The wait that the window looks again after (the update that waits for no agent to be at work looks every two seconds).
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

fn armed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).update.when_idle.is_some())
}

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::InstallUpdateWhenIdle)))
}

/// Mended to the new fact (the switch went whenever the window could not be seen, whatever the agents did): the switch and the command both wait for a quiet moment now (`busy`: a turn, a question,
/// a command or a key or a click of the person, see `Busy`), so an agent at work holds the switch back even where the window cannot be seen.
#[test]
fn the_window_goes_when_the_switch_is_on_and_it_cannot_be_seen_or_when_it_was_asked_and_nothing_holds_it_back() {
    // Nothing asked and the switch off: it never goes by itself.
    for (in_sight, busy) in [(true, true), (true, false), (false, true), (false, false)] {
        assert!(!may_go(false, in_sight, false, busy), "in sight {in_sight}, busy {busy}");
    }
    // The switch on: it goes when the window cannot be seen and nothing holds it back.
    assert!(may_go(true, false, false, false));
    assert!(!may_go(true, false, false, true), "an agent at work holds the switch back even where the window cannot be seen");
    assert!(!may_go(true, true, false, true));
    assert!(!may_go(true, true, false, false), "the switch alone waits for the window to be out of sight, quiet or not");
    // Asked: it goes when nothing holds it back, whether the window can be seen or not, and not before.
    assert!(may_go(false, true, true, false));
    assert!(may_go(false, false, true, false));
    assert!(!may_go(false, true, true, true));
    assert!(!may_go(false, false, true, true), "an agent at work holds it back even where the window cannot be seen");
    // Both: either lets it go, and nothing at all goes while something is busy.
    assert!(may_go(true, false, true, false));
    assert!(may_go(true, true, true, false));
    assert!(!may_go(true, false, true, true));
    assert!(!may_go(true, true, true, true));
}

#[gpui_kit::test]
fn an_idle_request_cannot_authorize_a_different_release(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "idle-refresh", "install_updates = false\n", Some(Phase::Ready(Language::Same)), true);
    working(cx, &view, true);
    press(cx, &view);
    assert!(armed(cx, &view));
    cx.update(|cx| view.update(cx, |ws, _| {
        let mut record = ws.update.record.clone();
        ws.update.learn(record.clone());
        assert!(ws.update.when_idle.is_some());
        record.newest = format!("{NEWEST}.7");
        ws.update.learn(record);
        assert!(ws.update.inside.is_none());
    }));
    assert!(!armed(cx, &view));
}

#[gpui_kit::test]
fn with_an_agent_at_work_the_ready_build_waits_and_is_started_once_it_has_stopped(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-wait", "install_updates = false\n", Some(Phase::Ready(Language::Same)), true);
    working(cx, &view, true);
    let told = told_from_now_on(cx, &view);
    assert!(offered(cx, &view), "the command is in the palette while there is an update to wait for");
    press(cx, &view);
    assert_eq!(told.borrow().len(), 1, "one line says what the window will do: {:?}", told.borrow());
    assert!(!told.borrow()[0].is_empty());
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "an agent is at work: nothing is started, and the window can be seen the whole time");
    assert!(armed(cx, &view), "the window looks again for the end of the work");
    assert!(!offered(cx, &view), "and it is no longer offered: it is under way");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "still at work after the wait");
    working(cx, &view, false);
    tick(cx);
    // The folders of the test hold no build: the step stops and says why. Nothing is started, no pane is ended, and the wait is over.
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "no agent at work: the new build was made current ({:?})", phase(cx, &view));
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)), "the panes are not ended");
    assert!(!armed(cx, &view), "a step that stopped is the person's to press again, so nothing looks any more");
    assert_eq!(told.borrow().len(), 1, "nothing more was said");
}

#[gpui_kit::test]
fn with_no_agent_at_work_the_ready_build_is_started_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-now", "install_updates = false\n", Some(Phase::Ready(Language::Same)), true);
    let told = told_from_now_on(cx, &view);
    press(cx, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing is at work: the new build is being made current");
    assert_eq!(told.borrow().len(), 1);
    assert!(!told.borrow()[0].is_empty());
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)), "the panes are not ended");
    assert!(!armed(cx, &view));
}

#[gpui_kit::test]
fn a_file_that_is_whole_is_opened_by_the_command_with_the_switch_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-begin", "install_updates = false\n", None, true);
    working(cx, &view, true);
    // Deliberate change (a press looks at the file again before it opens anything): the window of the test has no `curl` that starts and no file in the folder of the downloads.
    cx.update(|cx| view.update(cx, |ws, _| ws.update.program = Some("/no/such/curl".into())));
    press(cx, &view);
    assert_eq!(phase(cx, &view), Some(Phase::File), "the file is looked at before the zip is opened beside the build that runs, as a press of Update does, with an agent at work or not");
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "there is no file in the folder of the test: {:?}", phase(cx, &view));
    assert!(!armed(cx, &view), "and a stop is not begun again by itself");
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)));
}

#[gpui_kit::test]
fn a_build_that_speaks_another_language_is_never_taken_and_the_card_asks_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-another", "install_updates = false\n", Some(Phase::Ready(Language::Another { theirs: 99 })), true);
    let told = told_from_now_on(cx, &view);
    assert!(!offered(cx, &view), "the panes would end: the palette does not offer to do it when it is quiet");
    press(cx, &view);
    tick(cx);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Another { theirs: 99 })), "left as it was, idle or not");
    assert!(!armed(cx, &view), "nothing waits: the person decides on the card");
    assert!(cx.update(|cx| !view.read(cx).update.card.is_empty()), "the card that asks is up");
    assert_eq!(told.borrow().len(), 1, "and the line says why");
}

#[gpui_kit::test]
fn a_build_that_cannot_install_itself_and_a_window_with_nothing_newer_say_so_and_wait_for_nothing(cx: &mut TestAppContext) {
    // A newer version that this build cannot bring in by itself (a Mac, a build that does not run from the folders of an install): the row opens the page.
    let cannot = {
        let (_guard, _handle, view) = open(cx, "idle-page", "install_updates = false\n", None, true);
        cx.update(|cx| {
            view.update(cx, |ws, _| {
                ws.update.install = None;
                ws.update.learn(Record { answered: update_check::now(), newest: NEWEST.to_string(), ..Record::default() });
            })
        });
        let told = told_from_now_on(cx, &view);
        assert!(!offered(cx, &view), "the build cannot do what the command says");
        press(cx, &view);
        assert_eq!(phase(cx, &view), None, "nothing was begun");
        assert!(!armed(cx, &view));
        assert_eq!(told.borrow().len(), 1);
        let cannot = told.borrow()[0].clone();
        assert!(!cannot.is_empty());
        cannot
    };
    // Nothing newer: nothing to wait for, said in other words than the one before.
    let (_guard, handle, quiet) = open(cx, "idle-none", "install_updates = false\n", None, false);
    cx.update(|cx| quiet.update(cx, |ws, _| ws.update.learn(Record { answered: update_check::now(), ..Record::default() })));
    let told = told_from_now_on(cx, &quiet);
    assert!(!offered(cx, &quiet), "nothing is newer");
    press(cx, &quiet);
    assert!(!armed(cx, &quiet));
    assert_eq!(told.borrow().len(), 1);
    assert!(!told.borrow()[0].is_empty() && told.borrow()[0] != cannot, "each says its own reason: {:?} and {cannot:?}", told.borrow());
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_look_turned_off_drops_the_wait_and_the_command_then_says_that_updates_are_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-off", "install_updates = false\n", Some(Phase::Ready(Language::Same)), true);
    working(cx, &view, true);
    press(cx, &view);
    assert!(armed(cx, &view));
    let off = Config::parse("check_updates = false\n").expect("a config");
    cx.update(|cx| view.update(cx, |ws, cx| ws.apply_config(&off, cx)));
    assert!(!armed(cx, &view), "the look turned off lets go of what was found, and of the wait for it");
    working(cx, &view, false);
    tick(cx);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), None, "nothing is started, however quiet the agents are");
    press(cx, &view);
    assert!(!armed(cx, &view), "and the command waits for nothing while the look is off");
    assert_eq!(phase(cx, &view), None);
}
