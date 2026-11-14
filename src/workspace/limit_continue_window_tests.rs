//! The limit line's way on with another agent (`build109`, t2). A Thread whose agent stopped at a limit that no account of the same agent gets round is
//! offered `Continue with Codex` where Codex is here, signed in and has room (`chat_states::continue_with`): the button stands in the place of
//! `Try again`, and a press goes on in the same pane with the old messages above the quiet note `Continued with Codex` (`pick_agent`, the list of
//! agents' own choice). `Switch account` stays first where an account is ready, and where no agent is ready the retry stays. The cases that a person
//! meets by accident are the next file's (`limit_continue_hostile_window_tests.rs`), which takes the scene from here.
//!
//! Nothing here starts an agent: the catalogue is the test's own (`sh` is a program that is here, the other name is one that is not) and the
//! Thread is told what a session would tell it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, window};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat::{Event, How, Item};
use crate::config::AcpAgentConfig;
use crate::limits;
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The pane that shows the Thread.
pub(super) const PANE: PaneId = 96;

/// What the agent said when its turn stopped: a limit of its plan, and when it resets.
pub(super) const LIMIT: &str = "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h";

/// An agent that is not on this computer.
pub(super) const NOT_HERE: &str = "no-such-agent-limit-continue-4c1e";

/// The agents of the usual scene: the one the Thread is with, one that is here, and one that is not.
pub(super) const THREE: [(&str, &str); 3] = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)];

/// What a test holds while its window is open: the lock on the registry of controls, the window, the pane's model and the home whose project
/// folder the Thread works in (a folder that is gone is a switch that does not go on).
pub(super) struct Scene {
    pub(super) _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) ws: Entity<Workspace>,
    pub(super) _home: TestHome,
}

pub(super) fn own(name: &str, command: &str) -> AcpAgentConfig {
    AcpAgentConfig { name: name.to_string(), command: command.to_string(), ..Default::default() }
}

/// An empty store of accounts for the test's own thread: the person's real store is never read or written, and no account of any agent is ready.
pub(super) fn no_accounts(name: &str) -> impl Drop {
    // `fresh` keeps the folder until the thread of the test ends. Its name is leaked (a few bytes) so that the guard borrows nothing that this
    // function owns: the guard of `accounts_dir_for_test` is typed as borrowing its argument.
    let store: &'static std::path::Path = Box::leak(crate::testkit::scratch::fresh(name).into_boxed_path());
    crate::accounts::accounts_dir_for_test(store)
}

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with one tab whose pane is a Thread of `who` in the project folder of a made home. It has said something (`asked`) or nothing, and
/// its last turn ended in the limit. `far` makes the window the window of a Computer. The catalogue is the window's own: `agents` and nothing else.
pub(super) fn at_its_limit(cx: &mut TestAppContext, name: &str, who: &str, agents: &[(&str, &str)], far: bool, asked: bool) -> Scene {
    at_its_limit_after(cx, name, who, agents, far, asked.then_some("Now the tests"))
}

/// The same, where `written` is what the person wrote before the limit (none: nothing was said).
pub(super) fn at_its_limit_after(cx: &mut TestAppContext, name: &str, who: &str, agents: &[(&str, &str)], far: bool, written: Option<&str>) -> Scene {
    at_its_failure_after(cx, name, who, agents, far, written, LIMIT)
}

/// The same for a turn that ended with any `words` (`fix182`: a refusal of the agent's provider is told with the words of its own).
pub(super) fn at_its_failure_after(cx: &mut TestAppContext, name: &str, who: &str, agents: &[(&str, &str)], far: bool, written: Option<&str>, words: &str) -> Scene {
    let home = TestHome::new(name);
    let project = home.project();
    let entries: Vec<AcpAgentConfig> = agents.iter().map(|(agent, command)| own(agent, command)).collect();
    let folder = project.clone();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if far {
            ws.machine = Some("devbox".to_string());
        }
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = entries;
        // What the Mac the test runs on remembers of its own projects is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    let hello = Event::Hello { who: who.into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some(format!("{name}-thread")) };
    let mut said = vec![Event::Reset, hello];
    if let Some(text) = written {
        said.push(Event::User { text: text.into(), queued: false, files: Vec::new() });
        said.push(Event::Said { text: "Running them.".into(), fresh: true });
        said.push(Event::Started);
    }
    said.push(Event::Done { how: How::Failed, words: words.into(), secs: 1 });
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
    });
    settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).panes[&PANE].shows_chat()), "the pane shows a Thread");
    Scene { _guard: guard, handle, ws, _home: home }
}

/// What the window draws, as the names of its controls. The Thread is told to draw again first: what it reads of the window and of the limits
/// is read when it draws.
pub(super) fn controls(cx: &mut TestAppContext, scene: &Scene) -> String {
    redraw(cx, scene);
    crate::probe::forget();
    settle(cx, scene.handle);
    crate::probe::all()
}

pub(super) fn redraw(cx: &mut TestAppContext, scene: &Scene) {
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            for pane in ws.panes.values() {
                if let Some(chat) = &pane.chat {
                    chat.update(cx, |_, cx| cx.notify());
                }
            }
            cx.notify();
        });
    });
    settle(cx, scene.handle);
}

/// What the error lines of the Thread in the focused pane say (`error 5: <words> | <button>`).
pub(super) fn errors(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let pane = &ws.panes[&ws.tabs[0].focused];
        pane.chat.as_ref().map(|chat| chat.read(cx).errors_describe(cx)).unwrap_or_default()
    })
}

/// The Thread of the window's one tab: its pane and its rows.
pub(super) fn thread_now(cx: &mut TestAppContext, scene: &Scene) -> (PaneId, Vec<Item>) {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let id = ws.tabs[0].focused;
        (id, ws.panes[&id].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default())
    })
}

/// The words of the button for an agent, as the card of the agent has them.
pub(super) fn continue_with(name: &str) -> String {
    format!("Continue with {}", crate::vendors::by_name(name).expect("an agent of the cards").spec().display_name)
}

#[gpui_kit::test]
fn the_limit_line_offers_the_agent_that_is_ready_and_a_press_goes_on_in_the_same_pane_with_the_old_messages_above_the_note(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-offer");
    let scene = at_its_limit(cx, "limit-continue-offer", "Claude Code", &THREE, false, true);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-continue:"), "no account is ready and Codex is: the line offers the way on:\n{seen}");
    assert!(!seen.contains("chat-retry:"), "it stands in the place of the retry:\n{seen}");
    assert!(!seen.contains("chat-error-switch-account:"), "and there is no account to switch to:\n{seen}");
    let said = errors(cx, &scene);
    assert!(said.iter().any(|line| line.contains(&format!("| {}", continue_with("Codex")))), "the button says the agent's name: {said:?}");

    let (before, rows) = thread_now(cx, &scene);
    assert_eq!(before, PANE);
    click(cx, scene.handle, "chat-limit", "chat-limit-continue");
    // The brief is made away from the window and the pane is given the new agent when it is there.
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (after, now_rows) = thread_now(cx, &scene);
    let panes = cx.update(|cx| scene.ws.read(cx).panes.len());
    assert_eq!(panes, 1, "the Thread goes on in its own pane: no tab and no pane is added (it is {before} and was {after})");
    let first = now_rows.iter().position(|item| matches!(item, Item::User { text, .. } if text == "Now the tests"));
    let note = now_rows.iter().position(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("Continued with Codex")));
    assert!(first.is_some(), "the old messages are not lost (they were {} rows): {now_rows:?}", rows.len());
    assert!(note.is_some(), "the quiet note says where the Thread went on: {now_rows:?}");
    assert!(first < note, "the old messages are above the note: {now_rows:?}");
}

#[gpui_kit::test]
fn where_an_account_of_the_same_agent_is_ready_switch_account_stays_and_no_other_agent_is_offered(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("limit-continue-accounts");
    let _store = crate::accounts::accounts_dir_for_test(&store);
    let now = limits::now();
    crate::accounts::add_in(&store, Product::Claude, "alpha", now).unwrap();
    crate::accounts::add_in(&store, Product::Claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Claude, "alpha", now).unwrap();
    let scene = at_its_limit(cx, "limit-continue-accounts", "Claude Code", &THREE, false, true);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-error-switch-account:"), "an account is ready: Switch account is the button:\n{seen}");
    assert!(!seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "and it is the only one:\n{seen}");
    // The dump of the lines (`chat` step) leaves the accounts out and says what it always said; it never names another agent where one is ready.
    assert!(errors(cx, &scene).iter().all(|line| !line.contains("Continue with")), "{:?}", errors(cx, &scene));
}

#[gpui_kit::test]
fn where_no_agent_is_ready_the_retry_stays(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-continue-none");
    let scene = at_its_limit(cx, "limit-continue-none", "Claude Code", &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)], false, true);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-retry:"), "no other agent is here: Try again is the button, as it was:\n{seen}");
    assert!(!seen.contains("chat-limit-continue:"), "{seen}");
    assert!(errors(cx, &scene).iter().any(|line| line.contains("| Try again")), "{:?}", errors(cx, &scene));
}

// A789b: the card that says an agent is not signed in has the limit line's way on, `Continue with Codex`, where Codex is here and signed in, and a press goes on in the same pane (`pick_agent`).
// The card is a question that nobody asked, so it does not hold the Thread at work, and it is no message: the Thread of the other agent is empty.
#[gpui_kit::test]
fn the_sign_in_card_offers_the_agent_that_is_ready_and_a_press_gives_the_pane_to_its_empty_thread(cx: &mut TestAppContext) {
    use crate::chat::{AskKind, Shape};
    let _store = no_accounts("sign-in-continue");
    let scene = at_its_limit(cx, "sign-in-continue", "Claude Code", &THREE, false, false);
    let card = Event::Ask {
        id: 9,
        what: AskKind::Question,
        title: "Claude Code is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Sign in".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    };
    cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[card], cx)));
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-continue-with:"), "Codex is here and signed in: the card has the way on beside Sign in:\n{seen}");
    let (before, _) = thread_now(cx, &scene);
    click(cx, scene.handle, "chat-continue-with", "chat-continue-with");
    // The brief is made away from the window, if there is one, and the pane is given the new agent when it is there.
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (after, rows) = thread_now(cx, &scene);
    let (panes, who) = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        (ws.panes.len(), ws.panes[&after].terminal.read(cx).chat().map(|log| log.who.clone()))
    });
    assert_eq!(panes, 1, "the Thread goes on in its own pane: no tab and no pane is added");
    assert_ne!(after, before, "the pane that held the card is given to the other agent");
    assert_eq!(who.as_deref(), Some("Codex"), "the Thread is Codex's now");
    assert!(rows.iter().all(|item| !matches!(item, Item::Ask(_) | Item::User { .. })), "the card is not carried over: {rows:?}");
}
