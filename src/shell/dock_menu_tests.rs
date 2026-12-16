//! The menu on the app's icon from the shell's side (`shell/dock_menu.rs`, b2579): what it lists as the rail changes, and what a press on a line does in the window. A scripted window gives nothing to the
//! Dock, and keeps what it would have given (`Shell::dock_lines`). The shell is GPUI's test platform over a session that is closed; the pane of the agent is a stand-in whose program tells what an agent tells.

use super::*;
use crate::chat::{AskKind, Detail, Event, Shape};
use crate::config::{Config, State};
use crate::dock_menu::{Act, Line};
use crate::open_door::{self, Asked};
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
const PANE: u32 = 91;

fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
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

/// What the program of a Thread tells when it is up and the person has said something.
fn told() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/dock-menu/{PANE}"), ready: true, session: Some(format!("dock-menu-test-{PANE}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// What the agent tells when it asks leave to run a command.
fn asks() -> Vec<Event> {
    vec![
        Event::ToolBegan { id: "call-1".into(), title: "cargo".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "cargo".into(),
            details: vec![Detail::Output("$ cargo test".to_string())],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ]
}

/// The Thread's pane is made in a tab of its own, behind the one in front, and its program tells these.
fn begin(cx: &mut TestAppContext, o: &Opened) {
    let events = told();
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(PANE, &events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The server says how the agent of the Thread is.
fn says(cx: &mut TestAppContext, o: &Opened, state: AgentState) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            let was = terminal.status.as_ref().map(|status| status.state);
            terminal.status = Some(PaneStatus {
                state,
                message: None,
                serial: 1,
                task: Some("run the tests".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: Some(format!("dock-menu-test-{PANE}")),
                doing: None,
            });
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        });
    });
    cx.run_until_parked();
}

fn asking(cx: &mut TestAppContext, o: &Opened) {
    begin(cx, o);
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&asks(), cx);
            cx.notify();
        });
    });
    says(cx, o, AgentState::Waiting);
}

fn lines(cx: &mut TestAppContext, o: &Opened) -> Vec<Line> {
    o.shell.read_with(cx, |shell, _| shell.dock_lines().to_vec())
}

/// The acts of the entries that say an agent waits.
fn agents_in(lines: &[Line]) -> Vec<Act> {
    lines.iter().filter_map(|line| match line { Line::Entry { act: act @ Act::Agent { .. }, .. } => Some(act.clone()), _ => None }).collect()
}

fn press(cx: &mut TestAppContext, o: &Opened, act: Act) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.dock_picked(act, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn tabs_and_front(cx: &mut TestAppContext, o: &Opened) -> (usize, Option<u32>) {
    o.shell.read_with(cx, |shell, cx| {
        let ws = shell.local().read(cx);
        (ws.tab_count_for_test(), ws.front_pane_for_test())
    })
}

#[gpui_kit::test]
fn the_menu_starts_with_the_two_tasks_and_lists_an_agent_that_waits_until_it_is_answered_and_then_one_at_work_until_it_ends(cx: &mut TestAppContext) {
    let o = opened(cx);
    let first = lines(cx, &o);
    assert!(matches!(&first[0], Line::Entry { act: Act::NewThread, .. }) && matches!(&first[1], Line::Entry { act: Act::NewTerminal, .. }), "{first:?}");
    assert!(agents_in(&first).is_empty(), "nothing asks yet: {first:?}");
    asking(cx, &o);
    let asked = lines(cx, &o);
    assert_eq!(agents_in(&asked), vec![Act::Agent { machine: None, pane: PANE }], "{asked:?}");
    let words = asked.iter().find_map(|line| match line { Line::Entry { words, act: Act::Agent { .. } } => Some(words.clone()), _ => None }).expect("the agent is listed");
    assert!(words.starts_with("Claude Code"), "it is told by what it is: {words:?}");
    // The agent goes on: it is no longer one that waits, and the menu lists it among those at work (mended to the NEW fact, b5153: it listed nothing for an agent at work).
    says(cx, &o, AgentState::Working);
    let working = lines(cx, &o);
    assert_eq!(agents_in(&working), vec![Act::Agent { machine: None, pane: PANE }], "{working:?}");
    assert!(working.contains(&Line::Heading(rail::Look::Working.word().to_string())), "{working:?}");
    assert!(!working.contains(&Line::Heading(rail::Look::Waiting.word().to_string())), "it waits no more: {working:?}");
    // It finishes: it is in neither group, and the menu is what it was.
    says(cx, &o, AgentState::Done);
    assert_eq!(lines(cx, &o), first);
}

#[gpui_kit::test]
fn a_press_on_an_agent_that_waits_takes_the_window_to_its_pane(cx: &mut TestAppContext) {
    let o = opened(cx);
    asking(cx, &o);
    let (tabs, front) = tabs_and_front(cx, &o);
    assert_ne!(front, Some(PANE), "the Thread's tab is behind the one in front ({tabs} tabs)");
    press(cx, &o, Act::Agent { machine: None, pane: PANE });
    assert_eq!(tabs_and_front(cx, &o), (tabs, Some(PANE)), "no tab was made, and the pane of the agent is the one in front");
    assert!(o.shell.read_with(cx, |shell, _| shell.visible), "the window came to the person");
}

#[gpui_kit::test]
fn a_press_on_a_task_makes_a_tab_in_the_window_that_is_in_front_and_brings_the_window_forward(cx: &mut TestAppContext) {
    let o = opened(cx);
    o.shell.update(cx, |shell, _| shell.visible = false);
    let (tabs, _) = tabs_and_front(cx, &o);
    press(cx, &o, Act::NewTerminal);
    let (more, front) = tabs_and_front(cx, &o);
    assert_eq!(more, tabs + 1, "New Terminal made a tab");
    assert!(front.is_some());
    assert!(o.shell.read_with(cx, |shell, _| shell.visible), "the window came forward");
}

#[gpui_kit::test]
fn a_press_on_a_project_opens_it_as_a_tab_as_a_folder_that_is_handed_over_is(cx: &mut TestAppContext) {
    let o = opened(cx);
    let folder = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-dock-menu-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let (tabs, _) = tabs_and_front(cx, &o);
    press(cx, &o, Act::Project(folder.clone()));
    let (more, _) = tabs_and_front(cx, &o);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(more, tabs + 1, "the project opened as a tab");
}

#[gpui_kit::test]
fn a_task_asked_over_the_door_by_its_number_is_done_and_a_number_that_no_line_has_is_refused(cx: &mut TestAppContext) {
    let o = opened(cx);
    let door = |cx: &mut TestAppContext, number: usize| {
        let line = open_door::question(&Asked::Dock(number));
        o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.door_answer(&line, window, cx))).expect("the window is open")
    };
    let (tabs, _) = tabs_and_front(cx, &o);
    // Task 1 of a window with nothing that waits is New Terminal.
    assert_eq!(door(cx, 1), "opened\n");
    assert_eq!(tabs_and_front(cx, &o).0, tabs + 1);
    let said = door(cx, 40);
    assert!(said.starts_with("cursio: ") && said.matches('\n').count() == 1, "{said:?}");
    assert_eq!(tabs_and_front(cx, &o).0, tabs + 1, "nothing was opened for it");
}

// ---- a press on an agent, with two windows (Windows) ------------------------------------------------------------------------------------------
//
// The jump list of the taskbar, a banner and the keys all end in `reveal_pane`. An agent that was taken out into a window of its own is brought forward in that window, and the first
// window, which has no pane of it, is not put in front of it (or brought back from the tray for it). The calls that put a window in front of a person are the ones of a window that is
// not a script's, and the taskbar's button is a stand-in's, so that nothing of the computer that runs the test is touched.

/// The window is a person's now: the calls that bring a window in front of someone are made, and the taskbar button is a stand-in that takes anything and keeps nothing.
#[cfg(windows)]
fn as_a_person(cx: &mut TestAppContext, o: &Opened) {
    struct Nothing;
    impl crate::os_taskbar::Overlay for Nothing {
        fn put(&mut self, _: Option<(&crate::os_taskbar::Badge, &str)>) -> Result<(), String> {
            Ok(())
        }
    }
    o.shell.update(cx, |shell, _| {
        shell.taskbar = Some(crate::os_taskbar::Button::new(Box::new(Nothing) as Box<dyn crate::os_taskbar::Overlay>));
        shell.scripted = false;
    });
}

/// The agent of the Thread is taken out into a window of its own, which is the one returned.
#[cfg(windows)]
fn taken_out(cx: &mut TestAppContext, o: &Opened) -> AnyWindowHandle {
    let window = o
        .handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.take_out_for_test(PANE, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
    window.expect("the agent is out in a window of its own")
}

/// The red button of a window, as the system then removes the window.
#[cfg(windows)]
fn closed_by_its_red_button(cx: &mut TestAppContext, window: AnyWindowHandle) {
    assert!(gpui_kit::VisualTestContext::from_window(window, cx).simulate_close(), "the window is let close");
    let _ = cx.update_window(window, |_, window, _| window.remove_window());
    cx.run_until_parked();
}

/// The window that the system has in front.
#[cfg(windows)]
fn in_front(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.update(|cx| cx.active_window())
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_press_on_an_agent_that_is_out_in_a_window_of_its_own_brings_that_window_forward_and_leaves_the_first_one_where_it_is(cx: &mut TestAppContext) {
    let o = opened(cx);
    asking(cx, &o);
    let agent = taken_out(cx, &o);
    assert_ne!(agent, o.handle, "a window of its own");
    // The first window went to the tray before the press.
    o.shell.update(cx, |shell, _| shell.visible = false);
    as_a_person(cx, &o);
    press(cx, &o, Act::Agent { machine: None, pane: PANE });
    assert_eq!(in_front(cx), Some(agent), "the window of the agent is the one that came forward, and nothing was put in front of it");
    assert!(!o.shell.read_with(cx, |shell, _| shell.visible), "the first window was not brought back for a pane that is not in it");
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_press_on_an_agent_in_a_tab_brings_the_first_window_forward_from_the_tray_as_it_did(cx: &mut TestAppContext) {
    let o = opened(cx);
    asking(cx, &o);
    o.shell.update(cx, |shell, _| shell.visible = false);
    as_a_person(cx, &o);
    press(cx, &o, Act::Agent { machine: None, pane: PANE });
    assert_eq!(in_front(cx), Some(o.handle), "the first window is the one in front");
    assert!(o.shell.read_with(cx, |shell, _| shell.visible), "and it is shown");
    assert_eq!(tabs_and_front(cx, &o).1, Some(PANE), "at the pane of the agent");
}

#[cfg(windows)]
#[gpui_kit::test]
fn once_the_window_of_the_agent_is_closed_a_press_on_the_agent_brings_the_first_window_forward_again(cx: &mut TestAppContext) {
    let o = opened(cx);
    asking(cx, &o);
    let agent = taken_out(cx, &o);
    // The red button gives the agent back as a tab: nothing of the window that went is left to be brought forward.
    closed_by_its_red_button(cx, agent);
    o.shell.update(cx, |shell, _| shell.visible = false);
    as_a_person(cx, &o);
    press(cx, &o, Act::Agent { machine: None, pane: PANE });
    assert_eq!(in_front(cx), Some(o.handle), "the first window is the one in front");
    assert!(o.shell.read_with(cx, |shell, _| shell.visible), "and it is shown");
    assert_eq!(tabs_and_front(cx, &o).1, Some(PANE), "the agent is a tab of it again, in front");
}
