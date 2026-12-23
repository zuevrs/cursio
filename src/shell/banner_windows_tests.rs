//! What the shell does with its own window, and what it tells the system, when Threads that are called alike live in more than one window: its own and the windows of the
//! agents that were taken out of it (`reveal_pane_as`, `told_apart`). The shell is GPUI's test platform over a session that is closed and a scripted one, so no call that puts
//! a window in front of a person is made; the window that the platform has in front, and whether the first window was shown, are what is read. The notifier is the one that
//! only keeps the record (no system is told). The window's own half is in `workspace/banner_windows_tests.rs`.

use super::*;
use crate::chat::{AskKind, Detail, Event, Shape};
use crate::config::{Config, State};
use crate::notify::address::Anchor;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The Thread of `api` in `work`, and the one of `api` in `oss` that is taken out into a window of its own: two panes that no other test of the shell has.
const WORK: u32 = 87;
const OSS: u32 = 88;
const API_WORK: &str = "/w/work/api";
const API_OSS: &str = "/w/oss/api";

/// The window's shell over a workspace that starts nothing, with the window away: a banner is told only then.
fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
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

/// What the program of a Thread tells when it is up. What a Thread has written is kept under its session, its pane and its folder (and by the whole test process), so these have
/// a folder and a session of their own.
fn told(pane: u32) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/twin-shell/{pane}"), ready: true, session: Some(format!("twin-shell-test-{pane}")) },
        Event::User { text: "fix login".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The agent asks leave to run `command`.
fn asks_to_run(command: &str) -> Vec<Event> {
    let program = command.split(' ').next().unwrap_or(command);
    vec![
        Event::ToolBegan { id: "call-1".into(), title: program.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: program.into(),
            details: vec![Detail::Output(format!("$ {command}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ]
}

fn before(line: &str, first: &str, second: &str) -> bool {
    matches!((line.find(first), line.find(second)), (Some(at), Some(later)) if at < later)
}

/// Two Threads in tabs of the window, both named `thread`, in the projects `work/api` and `oss/api`.
fn two_threads(cx: &mut TestAppContext, o: &Opened) {
    for (pane, root) in [(WORK, API_WORK), (OSS, API_OSS)] {
        o.handle
            .update(cx, |_, window, cx| {
                o.shell.update(cx, |shell, cx| {
                    shell.local().update(cx, |ws, cx| {
                        ws.thread_for_test(pane, &told(pane), window, cx);
                        ws.keep_with_for_test(pane, root);
                    })
                })
            })
            .expect("the window is open");
    }
    cx.run_until_parked();
}

/// The agent of the Thread `pane` is taken out into a window of its own: the window, and its workspace.
fn taken_out(cx: &mut TestAppContext, o: &Opened, pane: u32) -> (AnyWindowHandle, Entity<Workspace>) {
    let window = o
        .handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.take_out_for_test(pane, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
    let agent = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).agent_window_workspaces().into_iter().next()).expect("a window of an agent");
    (window.expect("the agent is out in a window of its own"), agent)
}

/// The Thread in `pane` finishes, in the window that holds it (`window` is that window's, `workspace` its workspace).
fn finishes_in(cx: &mut TestAppContext, window: AnyWindowHandle, workspace: &Entity<Workspace>, pane: u32) {
    cx.update_window(window, |_, window, cx| workspace.update(cx, |ws, cx| ws.finished_for_test(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The pane, the first line and what it kept of the last banner that was told.
fn last_banner(cx: &mut TestAppContext, o: &Opened) -> (u32, String, Option<Anchor>) {
    o.shell.read_with(cx, |shell, _| {
        let note = shell.notifier.last().expect("a banner was told");
        (note.pane, note.title.clone(), note.anchor.clone())
    })
}

/// What a press on a banner of the system asks of the shell: `Command::Open`, which is this.
fn presses(cx: &mut TestAppContext, o: &Opened, pane: u32, anchor: Option<&Anchor>) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.reveal_pane_as(&None, pane, anchor, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn away(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| shell.visible = false);
}

fn shown(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.visible)
}

fn in_front(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.update(|cx| cx.active_window())
}

fn front_pane(cx: &mut TestAppContext, o: &Opened) -> Option<u32> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test())
}

// ---- what the system is told -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_banner_of_a_finish_tells_its_project_from_a_twin_that_lives_in_a_window_of_an_agent(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let (agent_window, agent) = taken_out(cx, &o, OSS);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    finishes_in(cx, o.handle, &local, WORK);
    let (pane, title, _) = last_banner(cx, &o);
    assert_eq!(pane, WORK);
    assert!(before(&title, "api", "work") && before(&title, "work", "thread"), "the Thread of the first window says which `api` it is: {title}");
    finishes_in(cx, agent_window, &agent, OSS);
    let (pane, title, anchor) = last_banner(cx, &o);
    assert_eq!(pane, OSS, "the news of the window of the agent comes to the shell as any other");
    assert!(before(&title, "api", "oss") && before(&title, "oss", "thread"), "and so does the Thread that lives there: {title}");
    assert_eq!(anchor.and_then(|anchor| anchor.project), Some(std::path::PathBuf::from(API_OSS)), "and keeps the project of its own window's tab");
}

#[gpui_kit::test]
fn the_banner_of_an_ask_tells_its_project_from_a_twin_that_lives_in_a_window_of_an_agent(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let _ = taken_out(cx, &o, OSS);
    // The agent of the first window asks leave to run a command.
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(WORK).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&asks_to_run("cargo test --release"), cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
    let (pane, title, anchor) = last_banner(cx, &o);
    assert_eq!(pane, WORK);
    assert!(before(&title, "api", "work"), "the ask of a Thread in a tab says which `api` it is, with a twin in a window of an agent: {title}");
    assert_eq!(anchor.and_then(|anchor| anchor.thread), Some(format!("twin-shell-test-{WORK}")), "and keeps its Thread");
}

// ---- what a press does to the windows ----------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_the_banner_of_an_agent_in_a_window_of_its_own_brings_that_window_and_leaves_the_first_one_where_it_is(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let (agent_window, agent) = taken_out(cx, &o, OSS);
    assert_ne!(agent_window, o.handle, "a window of its own");
    finishes_in(cx, agent_window, &agent, OSS);
    let (pane, _, anchor) = last_banner(cx, &o);
    // The first window is away (in the Dock, or the tray) while the banner is pressed.
    away(cx, &o);
    presses(cx, &o, pane, anchor.as_ref());
    assert_eq!(in_front(cx), Some(agent_window), "the window of the agent is the one that came forward, and nothing was put in front of it");
    assert!(!shown(cx, &o), "the first window was not brought back for a Thread that is not in it");
}

#[gpui_kit::test]
fn a_press_on_the_banner_of_a_tab_brings_the_first_window_back_to_the_pane_as_it_did(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let _ = taken_out(cx, &o, OSS);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    finishes_in(cx, o.handle, &local, WORK);
    let (pane, _, anchor) = last_banner(cx, &o);
    away(cx, &o);
    presses(cx, &o, pane, anchor.as_ref());
    assert!(shown(cx, &o), "the first window is shown");
    assert_eq!(front_pane(cx, &o), Some(WORK), "at the Thread that the banner was about");
}

#[gpui_kit::test]
fn a_banner_that_names_a_pane_that_is_closed_comes_to_the_window_that_holds_its_thread(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let (agent_window, agent) = taken_out(cx, &o, OSS);
    finishes_in(cx, agent_window, &agent, OSS);
    let (_, _, anchor) = last_banner(cx, &o);
    away(cx, &o);
    // The banner was told for a pane that is closed since; the Thread it was about is the one in the window of the agent.
    presses(cx, &o, 99, anchor.as_ref());
    assert_eq!(in_front(cx), Some(agent_window), "the window that holds the Thread is the one in front");
    assert!(!shown(cx, &o), "and the first window, which has nothing of it, is not");
}

#[gpui_kit::test]
fn a_press_on_a_banner_that_kept_nothing_for_an_agent_that_is_out_comes_to_its_window_and_not_the_first(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let (agent_window, _agent) = taken_out(cx, &o, OSS);
    away(cx, &o);
    presses(cx, &o, OSS, None);
    assert_eq!(in_front(cx), Some(agent_window));
    assert!(!shown(cx, &o));
}

#[gpui_kit::test]
fn once_the_window_of_the_agent_is_closed_a_press_on_its_banner_brings_the_first_window_back(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let (agent_window, agent) = taken_out(cx, &o, OSS);
    finishes_in(cx, agent_window, &agent, OSS);
    let (pane, _, anchor) = last_banner(cx, &o);
    // The red button gives the agent back as a tab of the first window: nothing of the window that went is left to be brought forward.
    assert!(gpui_kit::VisualTestContext::from_window(agent_window, cx).simulate_close(), "the window is let close");
    let _ = cx.update_window(agent_window, |_, window, _| window.remove_window());
    cx.run_until_parked();
    away(cx, &o);
    presses(cx, &o, pane, anchor.as_ref());
    assert!(shown(cx, &o), "the first window is shown");
    assert_eq!(front_pane(cx, &o), Some(OSS), "at the Thread, which is a tab of it again");
}

#[gpui_kit::test]
fn the_same_banner_pressed_twice_comes_to_the_same_window_both_times(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let (agent_window, agent) = taken_out(cx, &o, OSS);
    finishes_in(cx, agent_window, &agent, OSS);
    let (pane, _, anchor) = last_banner(cx, &o);
    away(cx, &o);
    let was_in_front = front_pane(cx, &o);
    presses(cx, &o, pane, anchor.as_ref());
    presses(cx, &o, pane, anchor.as_ref());
    assert_eq!(in_front(cx), Some(agent_window));
    assert!(!shown(cx, &o), "a banner that is pressed again, late, changes no more than it did");
    assert_eq!(front_pane(cx, &o), was_in_front, "and the tab in front of the first window is the one that was there");
}

#[gpui_kit::test]
fn a_banner_for_a_thread_that_moved_does_not_raise_the_other_agent_in_its_old_pane(cx: &mut TestAppContext) {
    let o = opened(cx);
    two_threads(cx, &o);
    let _ = taken_out(cx, &o, OSS);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    finishes_in(cx, o.handle, &local, WORK);
    let (_, _, anchor) = last_banner(cx, &o);
    away(cx, &o);
    // The Thread now lives in WORK. Its former pane number belongs to an agent in a different project and window.
    presses(cx, &o, OSS, anchor.as_ref());
    assert!(shown(cx, &o));
    assert_eq!(front_pane(cx, &o), Some(WORK));
}
