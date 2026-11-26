//! A start that names a Computer happens THERE (`Shell::start_on`, from `WorkspaceEvent::StartOnComputer`, the owner's A979i): a Computer that is
//! open comes to the front and its own window makes the tab; one that is being reached waits for it, and the tab is made the moment it is there; one that cannot be
//! reached is shown as it is, and nothing waits on for the next. The shell is GPUI's test platform over sessions that are closed (as `far_tabs_tests`), so nothing is
//! started or reached: a computer is "reached" by handing the shell its connection as ssh would.

use super::*;
use crate::config::{Config, State, TabsLayout};
use crate::session::{Held, Session};
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The shell of a person who keeps the vertical list, with this Mac's window only.
fn opened(cx: &mut TestAppContext) -> Opened {
    opened_with(cx, Config { tabs: TabsLayout::Vertical, ..Config::default() })
}

fn opened_with(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The computer as the shell has it while ssh is asked: its chip and its slot, with no window yet.
fn asked(cx: &mut TestAppContext, o: &Opened, name: &str) {
    o.handle
        .update(cx, |_, _, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
            });
        })
        .expect("the window is open");
}

/// Its connection comes in as it does when ssh answers, or ssh does not.
fn answered(cx: &mut TestAppContext, o: &Opened, name: &str, ok: bool) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let outcome = if ok {
                    let session = Session::connect(false).expect("test session");
                    session.close();
                    Ok(Held::new(session))
                } else {
                    Err(std::io::Error::other("ssh said no"))
                };
                shell.connected(name, outcome, window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The choice of a cell as the window of this Mac tells it: the cell, the folder chosen for it and the words typed.
fn start(cx: &mut TestAppContext, o: &Opened, name: &str, id: &str, folder: Option<&str>, words: &str) {
    let start = PageStart { id: id.to_string(), folder: folder.map(PathBuf::from), words: words.to_string() };
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.start_on(name, start, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Which window is in front, by its place in the list.
fn front(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.active)
}

/// How many tabs the window of the computer at `ix` has (it tells them as it does for the list of tabs).
fn tabs_of(cx: &mut TestAppContext, o: &Opened, ix: usize) -> usize {
    let workspace = o.shell.read_with(cx, |shell, _| match &shell.list[ix].slot {
        Slot::Ready { workspace, .. } => workspace.clone(),
        _ => panic!("computer {ix} is not open"),
    });
    cx.update(|cx| workspace.update(cx, |workspace, cx| workspace.far_tabs(cx)).len())
}

#[gpui_kit::test]
fn a_choice_aimed_at_a_computer_that_is_open_brings_it_to_the_front_and_its_window_makes_the_tab(cx: &mut TestAppContext) {
    let o = opened(cx);
    asked(cx, &o, "build-box");
    answered(cx, &o, "build-box", true);
    assert_eq!(front(cx, &o), 0, "this Mac is in front");
    let before = tabs_of(cx, &o, 1);
    start(cx, &o, "build-box", "terminal", Some("/srv/web"), "");
    assert_eq!(front(cx, &o), 1, "the Computer is in front");
    assert_eq!(tabs_of(cx, &o, 1), before + 1, "and its own window made the tab");
}

#[gpui_kit::test]
fn a_choice_aimed_at_a_computer_that_is_being_reached_waits_for_it_and_one_that_fails_starts_nothing_anywhere(cx: &mut TestAppContext) {
    let o = opened(cx);
    asked(cx, &o, "plain-box");
    answered(cx, &o, "plain-box", true);
    let base = tabs_of(cx, &o, 1);
    // A Computer that is being reached: the window goes to it at once, and the tab is made the moment it is there.
    asked(cx, &o, "slow-box");
    start(cx, &o, "slow-box", "terminal", None, "");
    assert_eq!(front(cx, &o), 2, "the window is on the Computer while it is reached");
    answered(cx, &o, "slow-box", true);
    assert_eq!(tabs_of(cx, &o, 2), base + 1, "its window made the tab when it was there");
    // A Computer that cannot be reached starts nothing, and what waited for it does not wait for the next one that opens.
    asked(cx, &o, "gone-box");
    start(cx, &o, "gone-box", "terminal", None, "");
    answered(cx, &o, "gone-box", false);
    asked(cx, &o, "next-box");
    answered(cx, &o, "next-box", true);
    assert_eq!(tabs_of(cx, &o, 4), base, "a Computer that opens later has only what it opens with");
}

#[gpui_kit::test]
fn new_tab_on_a_computer_comes_as_a_choice_that_names_no_agent_and_its_window_makes_the_tab_that_its_plus_makes(cx: &mut TestAppContext) {
    let config = Config { tabs: TabsLayout::Vertical, new_tab: Some(crate::config::NewTabOpens::Terminal), ..Config::default() };
    let o = opened_with(cx, config);
    asked(cx, &o, "build-box");
    answered(cx, &o, "build-box", true);
    let before = tabs_of(cx, &o, 1);
    // `New tab on build-box`: no agent, no folder and no words (`agent_list::NEW_TAB`).
    start(cx, &o, "build-box", crate::chat_ui::agent_list::NEW_TAB, None, "");
    assert_eq!(front(cx, &o), 1, "the Computer is in front");
    assert_eq!(tabs_of(cx, &o, 1), before + 1, "and its own window made the tab that its plus makes");
    // A Computer that is being reached is waited for, as it is for a cell: it opens with what it opens with, and the tab is made the moment it is there.
    asked(cx, &o, "slow-box");
    start(cx, &o, "slow-box", crate::chat_ui::agent_list::NEW_TAB, None, "");
    assert_eq!(front(cx, &o), 2, "the window is on the Computer while it is reached");
    answered(cx, &o, "slow-box", true);
    assert_eq!(tabs_of(cx, &o, 2), before + 1, "its window made the tab when it was there");
}
