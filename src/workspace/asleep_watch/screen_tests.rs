//! The sleep of an agent on its own screen in a terminal pane, in a window (`screen_driver.rs`, `g_asleep_terminal`): the exit line typed for an agent that finished and stayed quiet, the
//! shell's prompt that has to be back before it counts, the keys that wait for the agent, and every fact that keeps an agent awake. The rule is `screen.rs`'s own tests (one for each
//! reason to stay); here the panes are stand-ins on GPUI's test platform, and what the server says of them is fed in as it says it (`Terminal::info_is`). No agent runs: a pane that "has an
//! agent" is a pane that was told one, and what is typed into it is read from what the pane was asked to send. Time is the window's own clock, so nothing waits.

use super::screen::{self, Stage};
use crate::config::SavedAgent;
use crate::sessions::Product;
use crate::terminal::Terminal;
use crate::testkit::steps::with;
use crate::wire::{AgentState, PaneStatus, Request, Subagent};
use crate::workspace::asleep_watch_tests::{a_thread, hear, minutes, thread_window};
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane that holds the agent; pane 91 beside it has the keyboard.
const AGENT: PaneId = 92;

/// A session of Claude Code as its hooks tell it.
const SESSION: &str = "0e9b53a1-7c2d-4f3a-9a0e-1d2c3b4a5f60";

/// The person works somewhere else for the length of a test, as the settings expect them to be when a tab sleeps; their presence is put back at its end.
struct Away;

impl Away {
    fn new() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

thread_local! {
    /// The number of the last word that the stand-in hooks said: each word has one of its own, above the last, as the hooks number theirs.
    static SERIAL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn next_serial() -> u64 {
    SERIAL.with(|serial| {
        serial.set(serial.get() + 1);
        serial.get()
    })
}

fn status(state: AgentState, agent: &str, session: Option<&str>) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: next_serial(),
        task: None,
        activity: None,
        agent: Some(agent.to_string()),
        subagents: Vec::new(),
        session: session.map(str::to_string),
        doing: None,
    }
}

/// Runs `run` on the terminal of the pane that holds the agent.
fn on_terminal<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, run: impl FnOnce(&mut Terminal, &mut Context<Terminal>) -> R) -> R {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&AGENT].terminal.clone();
        terminal.update(cx, run)
    })
}

/// What the server says of the pane that holds the agent: the program in front of it, and what the agent's hooks say.
fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, process: &str, status: Option<PaneStatus>) {
    on_terminal(cx, workspace, |terminal, cx| terminal.info_is(process, Some("/tmp/project"), status, cx));
}

/// Claude Code in the pane, in `state`, at `SESSION`.
fn claude_is(cx: &mut TestAppContext, workspace: &Entity<Workspace>, state: AgentState) {
    says(cx, workspace, "claude", Some(status(state, "Claude Code", Some(SESSION))));
}

/// The shell of the pane is in front again and the agent says nothing: what the server tells when the agent has ended.
fn shell_is_back(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    says(cx, workspace, "zsh", None);
}

/// A window with one tab of two panes (stand-ins: nothing runs in them), the keyboard in the first. The second holds Claude Code on its own screen, finished, and every agent's program is on
/// the computer. The person is away.
fn scene(cx: &mut TestAppContext) -> (Away, Scene) {
    let away = Away::new();
    let (guard, handle, workspace) = thread_window(cx, &[91, AGENT]);
    with(cx, handle, &workspace, |ws, _window, _cx| {
        ws.found = Product::all().iter().map(|product| product.binary().to_string()).collect();
    });
    claude_is(cx, &workspace, AgentState::Done);
    (away, (guard, handle, workspace))
}

/// The look that the timer makes about once a second.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    with(cx, handle, workspace, |ws, window, cx| ws.let_idle_threads_sleep(window, cx));
}

/// A look that learns what the panes are, a quiet 31 minutes (the setting is half an hour), and the look that finds what is to be let go of.
fn after_a_quiet_hour(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    look(cx, handle, workspace);
    minutes(31);
    look(cx, handle, workspace);
}

fn seconds(count: u64) {
    widgets::advance_clock(Duration::from_secs(count));
}

/// What the window asked its server to type for an agent's end, with whether the record that brings the agent back was kept when it did.
fn typed_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(Request, bool)> {
    cx.update(|cx| workspace.read(cx).idle.typed.clone())
}

fn stage_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Stage> {
    cx.update(|cx| workspace.read(cx).idle.screens.get(&AGENT).map(|screen| screen.stage))
}

/// What the window keeps to bring the agent back by.
fn record_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<SavedAgent> {
    cx.update(|cx| workspace.read(cx).pending_carry_on.get(&AGENT).cloned())
}

/// The session that the saved layout would name for the pane: what a window that is opened again finds there.
fn layout_session(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).state(cx).tabs.iter().find_map(|tab| tab.agents.get(&AGENT).and_then(|saved| saved.session.clone())))
}

/// What the pane was asked to send, one entry for each call.
fn written(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).written_bytes())
}

/// What the pane keeps of the person's typing while the agent is away: none when it keeps nothing.
fn kept(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).kept_for_wake())
}

/// The person types `keys` into the pane that holds the agent.
fn types(cx: &mut TestAppContext, workspace: &Entity<Workspace>, keys: &'static [u8]) {
    cx.update(|cx| {
        workspace.read(cx).panes[&AGENT].terminal.read(cx).write(keys);
    });
}

/// What a restart types for Claude Code at `SESSION`: the line that brings the agent back.
fn resume_line() -> Vec<u8> {
    format!("{}\r", Product::Claude.resume_with_args(SESSION, &[] as &[&str]).expect("Claude Code can go back to a session")).into_bytes()
}

/// A pane whose agent finished, was typed its exit line, and whose shell is back: it sleeps.
fn asleep_scene(cx: &mut TestAppContext) -> (Away, Scene) {
    let (away, scene) = scene(cx);
    after_a_quiet_hour(cx, scene.1, &scene.2);
    shell_is_back(cx, &scene.2);
    look(cx, scene.1, &scene.2);
    assert_eq!(stage_of(cx, &scene.2), Some(Stage::Asleep { in_front_since: None }), "the shell is back: the agent sleeps");
    (away, scene)
}

#[gpui_kit::test]
fn an_agent_that_finished_and_stayed_quiet_is_typed_its_own_exit_line_and_sleeps_when_the_shell_is_back(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    look(cx, handle, &workspace);
    assert_eq!(stage_of(cx, &workspace), Some(Stage::Awake), "the first look only learns what the pane is");
    minutes(29);
    look(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "29 minutes are not 30");
    minutes(2);
    look(cx, handle, &workspace);
    // The line is the one of the agent's card, typed as a person types it, and the record that brings the agent back was kept when it was typed (the `true`).
    assert_eq!(typed_lines(cx, &workspace), [(screen::exit_request(AGENT, "/exit"), true)], "31 minutes of quiet, finished, at a session of its own");
    assert!(matches!(stage_of(cx, &workspace), Some(Stage::Exiting { .. })));
    assert!(with(cx, handle, &workspace, |ws, _window, _cx| ws.is_going_to_sleep(AGENT)), "the program that ends now was asked to: no banner says it finished");
    let record = record_of(cx, &workspace).expect("the record of the way back");
    assert_eq!((record.product, record.session.as_deref(), record.chat), (Some(Product::Claude), Some(SESSION), false), "it is the agent's own screen, at its session");
    assert_eq!(layout_session(cx, &workspace).as_deref(), Some(SESSION), "and the layout that is saved names it");
    // The shell's prompt is not back: the agent is not asleep, nothing of what a person types is kept, and the line is not typed again.
    seconds(10);
    look(cx, handle, &workspace);
    assert!(matches!(stage_of(cx, &workspace), Some(Stage::Exiting { .. })));
    assert_eq!(kept(cx, &workspace), None, "an agent that has not gone is not asleep");
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "typed once");
    // The agent ends itself and the shell is back: only now does it count.
    shell_is_back(cx, &workspace);
    look(cx, handle, &workspace);
    assert_eq!(stage_of(cx, &workspace), Some(Stage::Asleep { in_front_since: None }));
    assert!(!with(cx, handle, &workspace, |ws, _window, _cx| ws.is_going_to_sleep(AGENT)), "it is asleep, not going");
    assert_eq!(kept(cx, &workspace), Some(Vec::new()), "what is typed from now on waits for the agent");
    assert_eq!(layout_session(cx, &workspace).as_deref(), Some(SESSION), "a window that is closed now brings it back at its next start");
}

#[gpui_kit::test]
fn the_first_key_wakes_it_with_the_line_a_restart_types_and_the_keys_go_in_behind_it(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = asleep_scene(cx);
    types(cx, &workspace, b"x");
    assert_eq!(kept(cx, &workspace), Some(b"x".to_vec()), "the key waits for the agent and is not the shell's");
    look(cx, handle, &workspace);
    assert!(matches!(stage_of(cx, &workspace), Some(Stage::Waking { .. })), "the first key wakes it at once");
    types(cx, &workspace, b"y");
    assert_eq!(kept(cx, &workspace), Some(b"xy".to_vec()), "and what follows waits in order");
    // The agent's screen is not up yet: the shell is in front, and nothing is let through.
    look(cx, handle, &workspace);
    seconds(5);
    look(cx, handle, &workspace);
    assert_eq!(kept(cx, &workspace), Some(b"xy".to_vec()), "the keys are held until the agent's prompt is up");
    // The agent is up and says so; once its screen has stood a moment the keys go in, in order.
    claude_is(cx, &workspace, AgentState::Done);
    look(cx, handle, &workspace);
    assert_eq!(kept(cx, &workspace), Some(b"xy".to_vec()), "a screen that has just shown is not a prompt that reads");
    seconds(2);
    look(cx, handle, &workspace);
    assert_eq!(kept(cx, &workspace), None, "the hold is over");
    // Asked to send, in order: the first key (held), the line that brings the agent back, the second key (held), and at the end the two keys that were held, in one piece, behind the line.
    assert_eq!(written(cx, &workspace), [b"x".to_vec(), resume_line(), b"y".to_vec(), b"xy".to_vec()]);
    assert_eq!(stage_of(cx, &workspace), Some(Stage::Awake), "an agent like any other again");
    assert!(record_of(cx, &workspace).is_none(), "and the record is not needed any more");
    minutes(1);
    look(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "it is not let go of again before it has been quiet for as long as the setting says");
}

#[gpui_kit::test]
fn a_tab_that_stood_in_front_for_two_seconds_wakes_it_and_one_that_went_by_does_not(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = asleep_scene(cx);
    with(cx, handle, &workspace, |ws, _window, _cx| ws.tabs[0].focused = AGENT);
    crate::notify::pretend_active(Some(true));
    look(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_millis(1500));
    // The person goes to another window before the two seconds: the tab was only in front on the way.
    crate::notify::pretend_active(Some(false));
    look(cx, handle, &workspace);
    crate::notify::pretend_active(Some(true));
    look(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_millis(1900));
    look(cx, handle, &workspace);
    assert!(matches!(stage_of(cx, &workspace), Some(Stage::Asleep { in_front_since: Some(_) })), "1.9 seconds since they came back are not two");
    assert!(written(cx, &workspace).is_empty(), "nothing was typed");
    widgets::advance_clock(Duration::from_millis(200));
    look(cx, handle, &workspace);
    assert!(matches!(stage_of(cx, &workspace), Some(Stage::Waking { .. })), "two seconds in front, and it wakes with no key");
    assert_eq!(written(cx, &workspace), [resume_line()], "with the line a restart types");
}

#[gpui_kit::test]
fn an_agent_that_is_at_work_waits_for_an_answer_or_failed_is_not_asked_to_go(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    for state in [AgentState::Working, AgentState::Waiting, AgentState::Error] {
        claude_is(cx, &workspace, state);
        after_a_quiet_hour(cx, handle, &workspace);
        assert!(typed_lines(cx, &workspace).is_empty(), "{state:?}: only a finished agent is asked to go");
        assert!(record_of(cx, &workspace).is_none(), "{state:?}: and nothing is kept for it");
    }
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "the same agent, finished and quiet: it is");
}

#[gpui_kit::test]
fn an_agent_whose_hooks_told_no_session_is_not_asked_to_go(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    says(cx, &workspace, "claude", Some(status(AgentState::Done, "Claude Code", None)));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "no session to come back by");
    says(cx, &workspace, "claude", Some(status(AgentState::Done, "Claude Code", Some("--dangerously-skip-permissions"))));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "a word that is no session id (it reads as a flag) is none");
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "a session of its own: it is");
}

#[gpui_kit::test]
fn an_agent_with_a_helper_at_work_is_not_asked_to_go_and_one_whose_helpers_finished_is(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    let helper = |done: bool| Subagent { id: "h1".into(), name: "Explore".into(), task: None, activity: None, done };
    let with_helper = |done: bool| PaneStatus { subagents: vec![helper(done)], ..status(AgentState::Done, "Claude Code", Some(SESSION)) };
    says(cx, &workspace, "claude", Some(with_helper(false)));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "a helper is at work: its end would cut it short");
    says(cx, &workspace, "claude", Some(with_helper(true)));
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "a helper that finished is no reason");
}

#[gpui_kit::test]
fn an_agent_that_was_typed_to_since_it_finished_is_not_asked_to_go_and_one_that_finished_after_the_typing_is(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).typed_for_test(Duration::ZERO));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the person typed into the pane after the agent finished: a draft is no one's to cut");
    // A new turn that ends is a Done after the typing.
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).typed_for_test(Duration::from_secs(30)));
    claude_is(cx, &workspace, AgentState::Working);
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "the last key is older than the Done: it is");
}

#[gpui_kit::test]
fn the_person_at_the_pane_is_never_asked_to_wait_for_an_exit_and_the_quiet_begins_when_they_leave(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    with(cx, handle, &workspace, |ws, _window, _cx| ws.tabs[0].focused = AGENT);
    crate::notify::pretend_active(Some(true));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the window is in front and the pane has the keyboard: the person is there");
    crate::notify::pretend_active(Some(false));
    look(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the time that they were there is not quiet time: it begins when they go");
    minutes(29);
    look(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty());
    minutes(2);
    look(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "31 minutes after they went");
}

#[gpui_kit::test]
fn off_leaves_every_agent_alone(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    let config = Config::parse("thread_sleep = \"off\"").expect("a file that the config reads");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config = config));
    look(cx, handle, &workspace);
    minutes(600);
    look(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "Off is the person's word");
    assert!(record_of(cx, &workspace).is_none());
}

#[gpui_kit::test]
fn a_pane_that_is_no_plain_shell_or_is_on_another_computer_is_left_alone(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    // A program in the place of the shell: the agent's end would be the pane's end.
    on_terminal(cx, &workspace, |terminal, _| terminal.program = Some(vec!["claude".to_string()]));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the pane runs the agent and no shell: nothing to come back to");
    on_terminal(cx, &workspace, |terminal, _| terminal.program = None);
    // A pane of another computer is asked nothing from here.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    claude_is(cx, &workspace, AgentState::Working);
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the window types into its own server's shell and nobody else's");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = None));
    claude_is(cx, &workspace, AgentState::Working);
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "the same pane on this computer, a shell: it is");
}

#[gpui_kit::test]
fn a_thread_is_not_a_screen_and_keeps_nothing_here(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    // The agent beside it is at work, so that it is not the one that is asked.
    claude_is(cx, &workspace, AgentState::Working);
    hear(cx, &workspace, 91, &a_thread(91));
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the Thread's own rule is its engine's, and types nothing");
    cx.update(|cx| assert!(!workspace.read(cx).idle.screens.contains_key(&91), "nothing is kept for a Thread's pane in the table of screens"));
}

#[gpui_kit::test]
fn an_agent_whose_card_names_no_line_to_end_it_is_never_asked(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    // Pi's own screen lists a quit line that did not end the program; dsh documents none: neither sleeps.
    for product in [Product::Pi, Product::Dsh] {
        assert!(product.spec().exit_line.is_none(), "{product:?}: the card names none");
        says(cx, &workspace, product.binary(), Some(status(AgentState::Done, product.name(), Some(SESSION))));
        after_a_quiet_hour(cx, handle, &workspace);
        assert!(typed_lines(cx, &workspace).is_empty(), "{product:?}: no line, no sleep");
        assert!(record_of(cx, &workspace).is_none(), "{product:?}: and nothing is kept");
    }
}

#[gpui_kit::test]
fn every_agent_that_has_a_line_is_typed_that_line_and_no_other(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    let mut asked = 0;
    for &product in Product::all() {
        let Some(line) = product.spec().exit_line else { continue };
        says(cx, &workspace, product.binary(), Some(status(AgentState::Done, product.name(), Some(SESSION))));
        after_a_quiet_hour(cx, handle, &workspace);
        asked += 1;
        let typed = typed_lines(cx, &workspace);
        assert_eq!(typed.len(), asked, "{product:?}: asked once");
        assert_eq!(typed[asked - 1], (screen::exit_request(AGENT, line), true), "{product:?}: its own line, with the record kept");
        // It does not go (a stand-in): the wait is over and it is let be.
        seconds(46);
        look(cx, handle, &workspace);
        assert_eq!(stage_of(cx, &workspace), Some(Stage::Awake), "{product:?}: still there after the wait");
    }
    let named = crate::vendors::VendorId::ALL.into_iter().filter(|id| id.spec().exit_line.is_some()).count();
    assert_eq!(asked, named, "every card that names a line was asked, and each of them is an agent that keeps sessions");
    assert!(asked > 0, "the loop asked someone");
}

#[gpui_kit::test]
fn an_agent_that_is_still_there_after_the_wait_is_not_asked_again_until_it_says_something_new(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1);
    seconds(46);
    look(cx, handle, &workspace);
    assert_eq!(stage_of(cx, &workspace), Some(Stage::Awake), "it did not take the line");
    assert!(record_of(cx, &workspace).is_none(), "and the record that was made for it is taken away");
    assert_eq!(kept(cx, &workspace), None, "nothing of the person's is held");
    minutes(31);
    look(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "an agent that did not go is not asked again");
    // It says something new: a turn that ends. Quiet again, it may be asked again.
    claude_is(cx, &workspace, AgentState::Working);
    look(cx, handle, &workspace);
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 2, "a new word of its own, and it is quiet again");
}

#[gpui_kit::test]
fn an_agent_whose_session_is_not_on_its_disk_is_not_asked_to_go_and_the_disk_is_not_looked_at_again_until_it_says_something_new(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    let gone = crate::workspace::carry_on::sessions_on_disk(&[]);
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "there would be nothing to come back to");
    assert!(record_of(cx, &workspace).is_none(), "and no record is made for it");
    // The session shows up on the disk. The look at the disk is the dearest one and is not made again for an agent that has said nothing new.
    drop(gone);
    let _there = crate::workspace::carry_on::sessions_on_disk(&[SESSION]);
    minutes(31);
    look(cx, handle, &workspace);
    assert!(typed_lines(cx, &workspace).is_empty(), "the disk was looked at for this word of the agent's");
    // A word of its own again: the look is made again, and now there is a way back.
    claude_is(cx, &workspace, AgentState::Working);
    claude_is(cx, &workspace, AgentState::Done);
    after_a_quiet_hour(cx, handle, &workspace);
    assert_eq!(typed_lines(cx, &workspace).len(), 1, "a new word, and a way back that is there: it is");
}

#[gpui_kit::test]
fn a_wake_whose_session_was_taken_away_types_nothing_and_gives_the_keys_to_the_shell(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = asleep_scene(cx);
    // While it slept the agent's session was removed.
    let _gone = crate::workspace::carry_on::sessions_on_disk(&[]);
    types(cx, &workspace, b"x");
    look(cx, handle, &workspace);
    assert_eq!(written(cx, &workspace), [b"x".to_vec(), b"x".to_vec()], "no line is typed for a session that is not there: the key is asked once as typed and once as given to the shell");
    assert_eq!(kept(cx, &workspace), None, "the hold is over");
    assert_eq!(stage_of(cx, &workspace), Some(Stage::Awake));
    assert!(record_of(cx, &workspace).is_none(), "and the record of a session that is gone goes");
}

#[gpui_kit::test]
fn a_wake_with_no_record_types_nothing_and_gives_the_keys_to_the_shell(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = asleep_scene(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.pending_carry_on.remove(&AGENT)));
    types(cx, &workspace, b"x");
    look(cx, handle, &workspace);
    assert_eq!(written(cx, &workspace), [b"x".to_vec(), b"x".to_vec()], "nothing brings the agent back: nothing is typed for it");
    assert_eq!(kept(cx, &workspace), None);
    assert_eq!(stage_of(cx, &workspace), Some(Stage::Awake));
}

#[gpui_kit::test]
fn a_shell_that_was_given_a_program_while_the_agent_slept_is_not_woken_and_its_keys_are_free(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = asleep_scene(cx);
    // Somebody started the agent by hand (or anything else) in the shell.
    claude_is(cx, &workspace, AgentState::Working);
    look(cx, handle, &workspace);
    assert_eq!(kept(cx, &workspace), None, "a program stands in the shell: what is typed is for it");
    assert!(record_of(cx, &workspace).is_none(), "and the record of the old session is not ours to use");
    assert_eq!(stage_of(cx, &workspace), None, "nothing is kept for the pane");
    assert!(written(cx, &workspace).is_empty(), "nothing was typed");
}

#[gpui_kit::test]
fn a_pane_that_closes_while_its_agent_sleeps_keeps_nothing(cx: &mut TestAppContext) {
    let (_away, (_guard, _handle, workspace)) = asleep_scene(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.idle_pane_gone(AGENT)));
    assert!(record_of(cx, &workspace).is_none(), "a pane that is closed does not bring its agent back");
    assert_eq!(stage_of(cx, &workspace), None);
}

#[gpui_kit::test]
fn a_pane_whose_program_ended_while_its_agent_was_going_keeps_nothing(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    after_a_quiet_hour(cx, handle, &workspace);
    assert!(record_of(cx, &workspace).is_some(), "the line was typed");
    on_terminal(cx, &workspace, |terminal, _| terminal.exited = Some(0));
    look(cx, handle, &workspace);
    assert!(record_of(cx, &workspace).is_none(), "a pane that has ended brings nothing back");
    assert_eq!(stage_of(cx, &workspace), None);
}

#[gpui_kit::test]
fn typing_is_held_in_order_and_whole_while_the_agent_is_away_and_what_is_not_typing_goes_out(cx: &mut TestAppContext) {
    let (_away, (_guard, _handle, workspace)) = scene(cx);
    assert_eq!(kept(cx, &workspace), None, "a pane that is not asleep holds nothing");
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).hold_typing_for_wake());
    types(cx, &workspace, b"a");
    types(cx, &workspace, b"b");
    assert_eq!(kept(cx, &workspace), Some(b"ab".to_vec()), "in the order it was typed");
    // The window's report that the pane gained focus is nobody's typing: it goes to the shell as before.
    types(cx, &workspace, b"\x1b[I");
    assert_eq!(kept(cx, &workspace), Some(b"ab".to_vec()), "a report of focus is not held");
    // More than the pane keeps is dropped whole, as a pane that waits for its shell drops it.
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).write(vec![b'z'; 10 * 1024]));
    let held = kept(cx, &workspace).expect("held").len();
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).write(vec![b'z'; 10 * 1024]));
    assert_eq!(kept(cx, &workspace).expect("held").len(), held, "what does not fit is dropped whole, not cut");
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).release_wake_hold());
    assert_eq!(kept(cx, &workspace), None, "released, and nothing is held after it");
    let last = written(cx, &workspace).pop().expect("what was held went out");
    assert!(last.starts_with(b"ab"), "in the order it was typed, in one piece");
}

#[gpui_kit::test]
fn typing_that_no_stage_holds_is_let_go_by_the_look_of_the_window_that_has_the_pane(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = scene(cx);
    // A pane that came here from a window where its agent slept: typing is held in it, and a key waits.
    cx.update(|cx| workspace.read(cx).panes[&AGENT].terminal.read(cx).hold_typing_for_wake());
    types(cx, &workspace, b"x");
    assert_eq!(kept(cx, &workspace), Some(b"x".to_vec()));
    look(cx, handle, &workspace);
    assert_eq!(kept(cx, &workspace), None, "no stage of this window holds the keys: they are the shell's");
    assert_eq!(written(cx, &workspace), [b"x".to_vec(), b"x".to_vec()], "asked once as typed and once as given to the shell");
}

#[gpui_kit::test]
fn a_pane_that_sleeps_and_goes_out_to_a_window_of_its_own_takes_its_agent_with_it(cx: &mut TestAppContext) {
    let (_away, (_guard, handle, workspace)) = asleep_scene(cx);
    let out = with(cx, handle, &workspace, |ws, window, cx| ws.release_pane(AGENT, window, cx));
    let (carried, _) = out.expect("the pane went out");
    let typed = cx.update(|cx| carried.terminal.read(cx).written_bytes());
    assert_eq!(typed, [resume_line()], "the line that brings the agent back was typed before the pane went");
    assert!(record_of(cx, &workspace).is_none(), "this window keeps nothing of a pane that is not its own");
    assert_eq!(stage_of(cx, &workspace), None);
}
