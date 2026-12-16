//! The window of an agent that was taken out of another window (`agent_window.rs`): a second window of the process with a workspace of its own that holds that agent and
//! nothing else, on the connection of the window it came from. These tests open both windows over a stand-in session and read what each holds and what each writes.

use super::agent_window::{Carried, open_agent_window};
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use crate::workspace::popover_kit;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::AnyWindowHandle;
use gpui_kit::test::TestWindowExt as _;
use std::cell::RefCell;

/// The name that the first window of these tests is for: a computer's layout has a file of its own, so what is written here is not what another test writes.
pub(super) const COMPUTER: &str = "agent-window-test";

pub(super) fn pane_info(id: PaneId) -> PaneInfo {
    PaneInfo { pid: id + 100, process: "cursio".to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) }
}

/// The words of a Thread that was answered, which make a stand-in terminal a conversation.
pub(super) fn a_conversation() -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
        crate::chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "Hello. This is an answer.".into(), fresh: true },
    ]
}

/// The first window: a workspace that writes its layout (`persist`), over a session of the test that keeps none, so that a write is the workspace's own doing and a test can tell
/// whose. The computer is named, for the reason `COMPUTER` gives.
pub(super) fn a_first_window(cx: &mut gpui_kit::TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    popover_kit::window(cx, |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        Workspace::build(scheme, Config::default(), session, &State::default(), true, Some(COMPUTER.to_string()), machines, window, cx)
    })
}

/// A tab of one pane in the first window, so that the window has a layout to save.
pub(super) fn give_a_tab(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let attached = ws.attach_pane(&pane_info(id), window, cx);
            ws.session.unregister(attached);
            let tab = ws.next_tab;
            ws.next_tab += 1;
            ws.tabs.push(Tab { id: tab, root: Node::Leaf(attached), focused: attached, name: None, kept_with: None, pinned: false, zoomed: None });
        })
    });
}

/// A pane that the server of the test never heard of, to be carried into a window: a Thread when `thread`.
pub(super) fn a_pane_to_carry(cx: &mut gpui_kit::TestAppContext, workspace: &Entity<Workspace>, id: PaneId, thread: bool) -> Carried {
    let events = a_conversation();
    cx.update(|cx| {
        let (session, palette) = (workspace.read(cx).session.clone(), workspace.read(cx).theme.term);
        let info = pane_info(id);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, palette, cx));
        session.unregister(id);
        if thread {
            terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        }
        Carried::of(id, terminal)
    })
}

/// Opens the window of an agent for `carried`, from the first window, as the window that has the agent would.
pub(super) fn open_for(
    cx: &mut gpui_kit::TestAppContext,
    handle: AnyWindowHandle,
    first: &Entity<Workspace>,
    carried: Carried,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let setup = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.agent_setup(window, cx))).expect("the first window is open");
    let Ok(opened) = cx.update(|cx| open_agent_window(setup, carried, cx)) else { panic!("the system made no window for the agent") };
    cx.run_until_parked();
    opened
}

/// Two frames of a window, as it is drawn while its pane is in front.
pub(super) fn draw(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
}

/// Mended to the new fact (rule 8): this was `the_window_of_an_agent_is_asked_for_on_the_screen_of_the_window_it_comes_from_where_a_window_has_to_be_told_it`, which pinned that no screen
/// was named on any system but Windows. A Mac counts the place of a new window from the corner of the screen it is told to open on, and opens it on the main screen where none is named, so the
/// window of an agent that came out of a window on another monitor opened on the main one at a place worked out for the other. It is asked for on that screen on every system. (A test platform
/// has the one screen and cannot show where the system puts a window, so this is what the window is asked for.)
#[gpui_kit::test]
fn the_window_of_an_agent_is_asked_for_on_the_screen_of_the_window_it_comes_from(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let (setup, on) = handle
        .update(cx, |_, window, cx| (first.update(cx, |ws, cx| ws.agent_setup(window, cx)), window.display(cx).map(|display| display.id())))
        .expect("the first window is open");
    assert!(on.is_some(), "the window of the test is on a screen");
    assert_eq!(setup.display, on, "the agent's window is asked for on the screen of the window it comes from");
}

/// A monitor that was unplugged leaves a window whose screen is none of the screens that there are (the system tells the window where it is now a moment later). The window of an agent that
/// comes out of it is not worked out against a screen that is gone: it is made whole on the main screen and asked for on it, and not left at a place that reaches past the edge of the screen.
#[gpui_kit::test]
fn the_window_of_an_agent_from_a_window_whose_monitor_is_gone_is_made_whole_on_the_main_screen(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let gone = handle.update(cx, |_, window, cx| window.display(cx).map(|display| display.id())).expect("the first window is open").expect("the window of the test is on a screen");
    // The window fills its screen, another monitor is plugged in, and the one that the window is on goes: the window still names the one that went.
    cx.simulate_window_resize(handle, gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1080.0)));
    cx.simulate_display_added(gpui_kit::DisplayId::new(2), None);
    cx.simulate_display_removed(gone);
    let (setup, own, main) = handle
        .update(cx, |_, window, cx| {
            let setup = first.update(cx, |ws, cx| ws.agent_setup(window, cx));
            (setup, window.display(cx).map(|display| display.id()), cx.primary_display().map(|display| (display.id(), display.visible_bounds())))
        })
        .expect("the first window is open");
    assert_eq!(own, None, "the screen of the window is not among the screens now: that is the case under test");
    let (main, room) = main.expect("a screen is left");
    assert_ne!(main, gone, "the screen that is left is another one");
    assert_eq!(setup.display, Some(main), "the agent's window is asked for on the main screen, the one that is there");
    let bounds = setup.bounds;
    assert!(
        bounds.left() >= room.left() && bounds.top() >= room.top() && bounds.right() <= room.right() && bounds.bottom() <= room.bottom(),
        "the agent's window is whole on the main screen: {bounds:?} in {room:?}"
    );
}

/// A window that is moved to a screen of another scale keeps the place that it has in points: the scale says how many device pixels a point is, and what a new window is asked for is counted
/// in points. A new window is asked for at the same place, the same size and on the same screen at each scale a screen can have.
#[gpui_kit::test]
fn the_place_that_the_window_of_an_agent_is_asked_for_does_not_change_with_the_scale_of_the_screen(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let ask = |cx: &mut gpui_kit::TestAppContext| {
        handle
            .update(cx, |_, window, cx| {
                let setup = first.update(cx, |ws, cx| ws.agent_setup(window, cx));
                (setup.bounds, setup.display, window.bounds())
            })
            .expect("the first window is open")
    };
    let at_one = ask(cx);
    for scale in [2.0, 1.5, 3.0, 1.0] {
        cx.simulate_window_scale_factor_change(handle, scale);
        assert_eq!(ask(cx), at_one, "the window of an agent is asked for as it was at a scale of {scale}");
    }
}

#[gpui_kit::test]
fn an_agent_is_taken_into_a_window_of_its_own_that_holds_it_and_nothing_else(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    cx.update(|cx| {
        let agent = agent.read(cx);
        assert_eq!(agent.tabs.len(), 1, "one tab");
        assert_eq!(agent.panes.keys().copied().collect::<Vec<_>>(), vec![7], "one pane, the agent's");
        assert!(agent.panes[&7].chat.is_some(), "the Thread is made in the new window, over the terminal that the agent already had");
        // Mended to the new fact (rule 8): the window of an agent was locked into Zen, the pane and its head and nothing else, and had no strip, no list and no panel. It is a window like
        // the first now (`agent_window.rs`), and Zen is a key there as it is there.
        assert!(!agent.zen_on(), "the window has the chrome of the first window: it is not in Zen");
        assert!(!agent.persist, "the window keeps no layout");
        // The first window has what it had: the new window did not take a tab of it.
        let first = first.read(cx);
        assert_eq!(first.tabs.len(), 1);
        assert_eq!(first.panes.keys().copied().collect::<Vec<_>>(), vec![1]);
        assert!(crate::workspace::agent_window::is_agent(agent_handle.window_id(), cx), "the process does not go on for this window alone");
        assert!(!crate::workspace::agent_window::is_agent(handle.window_id(), cx), "the first window is not one of them");
    });
    // Both windows draw, and the new one is named by the session that it holds.
    draw(cx, handle);
    draw(cx, agent_handle);
    cx.update(|cx| {
        let agent = agent.read(cx);
        let label = agent.tab_label(0, cx).0;
        assert!(!label.is_empty() && agent.last_window_title.contains(&label), "the title {:?} names the session {label:?}", agent.last_window_title);
    });
}

#[gpui_kit::test]
fn a_terminal_that_is_no_conversation_is_taken_into_a_window_too(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    let carried = a_pane_to_carry(cx, &first, 8, false);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    draw(cx, agent_handle);
    cx.update(|cx| {
        let agent = agent.read(cx);
        assert_eq!(agent.tabs.len(), 1);
        assert!(agent.panes[&8].chat.is_none(), "a screen stays a screen");
    });
}

#[gpui_kit::test]
fn the_window_of_an_agent_never_writes_the_layout_file_that_the_first_window_does(cx: &mut gpui_kit::TestAppContext) {
    let path = crate::config::state_path_for(Some(COMPUTER));
    let _ = std::fs::remove_file(&path);
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    // Everything that writes a layout asks the workspace: a change that is kept (`touch`, which hands the layout to the thread that writes), the end of the program and the
    // close of a window (`save_now`), and the quit that the first window answers by itself.
    let _ = agent_handle.update(cx, |_, _, cx| {
        agent.update(cx, |ws, cx| {
            ws.touch(cx);
            ws.save_soon(cx);
            ws.save_now(cx);
            ws.set_window_state(crate::config::WindowState { x: 10.0, y: 10.0, width: 800.0, height: 600.0, maximized: false }, cx);
        })
    });
    draw(cx, agent_handle);
    State::wait_for_saves();
    assert!(!path.exists(), "the window of an agent wrote the layout file of the first window");
    // The same asks of the first window do write it, so the test would have seen a write.
    cx.update(|cx| first.update(cx, |ws, cx| ws.save_now(cx)));
    State::wait_for_saves();
    assert!(path.exists(), "the first window writes its layout when asked, which is what the test reads");
    let _ = std::fs::remove_file(&path);
}

/// Mended to the new fact (rule 8): this was `nothing_ends_the_zen_of_the_window_of_an_agent`, which pinned the lock (the command, the button and two Escapes all left the window in
/// Zen, so that it had no way to the strip, the list or the panels). Zen is a toggle in the window of an agent as it is in the first window: the command takes it in and out, and the
/// two Escapes that the first window answers with are answered here.
#[gpui_kit::test]
fn zen_is_a_toggle_in_the_window_of_an_agent_as_it_is_in_the_first_window(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    let _ = agent_handle.update(cx, |_, window, cx| {
        agent.update(cx, |ws, cx| {
            assert!(!ws.zen_on(), "the window opens with its strip and its list, not in Zen");
            ws.toggle_zen(window, cx);
            assert!(ws.zen_on(), "the command takes it in");
            ws.leave_zen(window, cx);
            assert!(!ws.zen_on(), "and the way out that the first window has is there");
            ws.toggle_zen(window, cx);
            assert!(ws.zen_on());
            // Escape twice, the way out of Zen in the first window. Mended to the new fact: the pair is counted where a plain Escape is first heard (`zen_escape`), no longer by the key
            // handler that a pane can keep it from, and the call that this test made is the one that the window now makes.
            assert!(!ws.zen_escape(window, cx), "the first of two is the pane's own");
            assert!(ws.zen_escape(window, cx), "the second is the way out");
            assert!(!ws.zen_on(), "two Escapes leave it");
        })
    });
    draw(cx, agent_handle);
    cx.update(|cx| assert!(!agent.read(cx).zen_on()));
}

#[gpui_kit::test]
fn what_the_window_of_an_agent_cannot_do_is_told_again_by_the_window_it_came_from(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    let heard: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let _listening = cx.update(|cx| {
        let heard = heard.clone();
        cx.subscribe(&first, move |_, event: &WorkspaceEvent, _| {
            heard.borrow_mut().push(match event {
                WorkspaceEvent::Settings => "settings",
                WorkspaceEvent::Welcome => "welcome",
                WorkspaceEvent::Emptied => "emptied",
                _ => "other",
            })
        })
    });
    cx.update(|cx| agent.update(cx, |_, cx| cx.emit(WorkspaceEvent::Settings)));
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), vec!["settings"], "the shell hears the settings asked for from the window of an agent, from the window the agent came from");
    // The size of the letters is what the shell does not hand back to the window it hears it from: that window takes it itself.
    let before = cx.update(|cx| first.read(cx).font_size);
    let wanted = before + 2.0;
    cx.update(|cx| agent.update(cx, |ws, cx| ws.apply_font_size(wanted, cx)));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| first.read(cx).font_size), wanted, "the first window takes the size that the other window was zoomed to");
    // A window of an agent whose pane was closed has nothing left to show, and goes; it is told to nobody.
    heard.borrow_mut().clear();
    cx.update(|cx| agent.update(cx, |_, cx| cx.emit(WorkspaceEvent::Emptied)));
    cx.run_until_parked();
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window is gone");
    assert!(!cx.update(|cx| crate::workspace::agent_window::is_agent(agent_handle.window_id(), cx)), "and no longer counts as one that holds an agent");
    assert!(heard.borrow().is_empty(), "the first window was told nothing of it: {:?}", heard.borrow());
}
