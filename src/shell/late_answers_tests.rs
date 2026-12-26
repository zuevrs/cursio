//! A Computer's connection comes in when ssh answers, which may be long after the person went on to another window. It is for the Computer of that name (`Shell::connected`) and for no other: it does not
//! take the front from the window that the person is in, a Computer that was closed while it was being reached opens nothing when it answers, and the Computer that was in front when the window was last
//! closed comes to the front when it is reached only while the person has not chosen. The shell is GPUI's test platform over sessions that are closed (as `start_on_tests`): a Computer is "reached" by
//! handing the shell its connection as ssh would.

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

/// The shell of a person who keeps the vertical list, whose last window had the Computer called `last_front` in front (none: this Mac).
fn opened(cx: &mut TestAppContext, last_front: Option<&str>) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let config = Config { tabs: TabsLayout::Vertical, ..Config::default() };
    let state = State { machine: last_front.map(str::to_string), ..State::default() };
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, state, true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The Computer as the shell has it while ssh is asked: its chip and its slot, with no window yet.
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

/// The person picks the window at `ix` of the list.
fn go_to(cx: &mut TestAppContext, o: &Opened, ix: usize) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.select(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The person lets go of the Computer at `ix` of the list.
fn close(cx: &mut TestAppContext, o: &Opened, ix: usize) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_machine(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Which window is in front, by its place in the list.
fn front(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.active)
}

/// The windows of the list, by name, this Mac's first.
fn names(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, _| shell.list.iter().map(|machine| machine.name.clone()).collect())
}

/// What the Computer called `name` is: being reached, open or failed.
fn state_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> &'static str {
    o.shell.read_with(cx, |shell, _| match shell.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
        Some(Slot::Connecting { .. }) => "connecting",
        Some(Slot::Ready { .. }) => "open",
        Some(Slot::Failed(_)) => "failed",
        None => "gone",
    })
}

/// The window that the Computer called `name` has, once it is open.
fn window_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> gpui_kit::EntityId {
    o.shell.read_with(cx, |shell, _| match shell.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
        Some(Slot::Ready { workspace, .. }) => workspace.entity_id(),
        _ => panic!("{name} is not open"),
    })
}

/// The choice of a cell as the window of this Mac tells it, aimed at the Computer called `name` (`Shell::start_on`).
fn start(cx: &mut TestAppContext, o: &Opened, name: &str, id: &str) {
    let start = PageStart { id: id.to_string(), folder: None, words: String::new() };
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.start_on(name, start, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// A press on an agent of the Computer called `name` on the rail, while it is not open: the pane waits for it (`Shell::reveal_when_open`).
fn press_on_agent(cx: &mut TestAppContext, o: &Opened, name: &str, pane: u32) {
    o.shell.update(cx, |shell, _| shell.far.wait_to_reveal(name, pane, None));
}

/// How many tabs the window of the Computer at `ix` has.
fn tabs_of(cx: &mut TestAppContext, o: &Opened, ix: usize) -> usize {
    let workspace = o.shell.read_with(cx, |shell, _| match &shell.list[ix].slot {
        Slot::Ready { workspace, .. } => workspace.clone(),
        _ => panic!("computer {ix} is not open"),
    });
    cx.update(|cx| workspace.update(cx, |workspace, cx| workspace.far_tabs(cx)).len())
}

#[gpui_kit::test]
fn a_computer_that_answers_after_the_person_went_on_to_another_opens_behind_it_and_leaves_the_front_alone(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asked(cx, &o, "alpha");
    asked(cx, &o, "beta");
    go_to(cx, &o, 1);
    go_to(cx, &o, 2);
    answered(cx, &o, "alpha", true);
    assert_eq!(front(cx, &o), 2, "the person is on beta, which is still being reached: alpha's late answer does not take the front");
    assert_eq!((state_of(cx, &o, "alpha"), state_of(cx, &o, "beta")), ("open", "connecting"));
    answered(cx, &o, "beta", true);
    assert_eq!(front(cx, &o), 2, "beta, when it answers, is in front where the person is");
    assert_eq!((state_of(cx, &o, "alpha"), state_of(cx, &o, "beta")), ("open", "open"));
}

#[gpui_kit::test]
fn the_computer_that_was_in_front_when_the_window_was_closed_comes_to_the_front_when_it_is_reached(cx: &mut TestAppContext) {
    let o = opened(cx, Some("beta"));
    asked(cx, &o, "alpha");
    asked(cx, &o, "beta");
    answered(cx, &o, "alpha", true);
    assert_eq!(front(cx, &o), 0, "alpha was not the one in front last time: this Mac stays in front");
    answered(cx, &o, "beta", true);
    assert_eq!(front(cx, &o), 2, "beta was: it comes to the front the moment it is reached");
}

#[gpui_kit::test]
fn the_computer_of_the_last_time_does_not_take_the_front_from_a_window_the_person_chose_meanwhile(cx: &mut TestAppContext) {
    let o = opened(cx, Some("beta"));
    asked(cx, &o, "alpha");
    asked(cx, &o, "beta");
    go_to(cx, &o, 1);
    answered(cx, &o, "beta", true);
    assert_eq!(front(cx, &o), 1, "the person chose alpha while beta was being reached: beta opens behind it");
    assert_eq!(state_of(cx, &o, "beta"), "open");
}

#[gpui_kit::test]
fn a_connection_that_comes_for_a_computer_closed_meanwhile_opens_nothing_and_moves_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asked(cx, &o, "alpha");
    asked(cx, &o, "beta");
    go_to(cx, &o, 2);
    close(cx, &o, 1);
    let kept = names(cx, &o);
    assert_eq!(kept.len(), 2, "this Mac and beta: {kept:?}");
    assert_eq!(front(cx, &o), 1, "beta is in front, one place up the list");

    answered(cx, &o, "alpha", true);
    answered(cx, &o, "alpha", false);
    assert_eq!(names(cx, &o), kept, "neither an answer nor a refusal that comes late for alpha makes it a window again");
    assert_eq!(front(cx, &o), 1);
    assert_eq!(state_of(cx, &o, "beta"), "connecting", "and beta, which has not answered, is as it was");
}

#[gpui_kit::test]
fn a_refusal_from_one_computer_leaves_another_that_is_open_as_it_was(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asked(cx, &o, "alpha");
    asked(cx, &o, "beta");
    answered(cx, &o, "beta", true);
    let before = window_of(cx, &o, "beta");
    answered(cx, &o, "alpha", false);
    assert_eq!((state_of(cx, &o, "alpha"), state_of(cx, &o, "beta")), ("failed", "open"));
    assert_eq!(window_of(cx, &o, "beta"), before, "beta's window is the one it had");
    assert_eq!(front(cx, &o), 0, "this Mac is still in front");
}

#[gpui_kit::test]
fn what_waited_for_a_computer_is_dropped_when_the_person_closes_it_before_it_answers(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asked(cx, &o, "plain-box");
    answered(cx, &o, "plain-box", true);
    let base = tabs_of(cx, &o, 1);
    // A choice aimed at a Computer that is being reached waits for it, and so does the press on one of its agents on the rail.
    asked(cx, &o, "slow-box");
    start(cx, &o, "slow-box", "terminal");
    press_on_agent(cx, &o, "slow-box", 7);
    // The person lets go of it before it answers, and goes back to this Mac.
    close(cx, &o, 2);
    go_to(cx, &o, 0);
    // It is opened again later, for no such reason: it opens with what it opens with, and the person is where they were.
    asked(cx, &o, "slow-box");
    answered(cx, &o, "slow-box", true);
    assert_eq!(tabs_of(cx, &o, 2), base, "no tab is made for a choice that was given up with the Computer");
    assert_eq!(front(cx, &o), 0, "and no press from before takes the front");
}

#[gpui_kit::test]
fn a_press_on_an_agent_that_waited_for_a_computer_that_failed_is_not_kept_for_when_it_is_reached_later(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asked(cx, &o, "alpha");
    press_on_agent(cx, &o, "alpha", 7);
    answered(cx, &o, "alpha", false);
    assert_eq!((state_of(cx, &o, "alpha"), front(cx, &o)), ("failed", 0));
    // It is reached later, by a retry of the person's: the press of before is no word of this one.
    answered(cx, &o, "alpha", true);
    assert_eq!(front(cx, &o), 0, "the Computer opens behind the window that the person is in");
}

#[gpui_kit::test]
fn a_banner_pressed_while_connecting_keeps_its_thread_for_that_computer_only(cx: &mut TestAppContext) {
    let o = opened(cx, None);
    asked(cx, &o, "alpha");
    let anchor = notify::address::Anchor { project: Some("/w/api".into()), thread: Some("build-thread".into()), recipient: None };
    o.handle.update(cx, |_, window, cx| {
        o.shell.update(cx, |shell, cx| {
            shell.config.machines.push(MachineConfig {
                name: "alpha".into(), host: "alpha.example.org".into(), command: None, ssh_args: Vec::new(), watch: false,
            });
            shell.reveal_pane_as(&Some("alpha".to_string()), 7, Some(&anchor), window, cx);
            assert_eq!(shell.far.take_reveal("beta"), None);
            assert_eq!(shell.far.take_reveal("alpha"), Some((7, Some(anchor.clone()))));
            assert_eq!(shell.far.take_reveal("alpha"), None);
        })
    }).expect("the window is open");
}
