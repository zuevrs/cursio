//! A float that is put away (`float/minimize.rs`, `float/strip.rs`, `b681`): it leaves the screen and stands as a chip in the strip along the foot of
//! the tab, it is still one of the tab's panes (its program goes on, the rail and the tab's dot tell how it stands), the keyboard is never left in it,
//! and a press on its chip brings it back to the box it had. GPUI's test window and the real key map; the strip over time is run by
//! `float_minimize_gui.sh` in the real window.

use super::door_tests::quiet_workspace;
use super::float::model::Size;
use super::float::{Corner, Float, Hand};
use super::float_window_tests::{Scene, open, run, settle, with_a_float};
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::config::{FloatState, TabState};
use crate::palette::{Choice, Command};
use crate::wire::{AgentState, PaneStatus};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window `width` points wide and 700 high, drawn.
pub(super) fn sized(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// What an agent says with its state, as a pane's terminal keeps it.
fn saying(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: Some("Which file?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The names that the float layer has drawn now (`float-2`, `float-chip-2`, `float-strip` ...).
pub(super) fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "float-")
}

/// The point a menu is opened at: nothing is under it that the menu needs.
fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0))
}

/// Opens the menu of the chip of the float `id`, as a right press on it does.
fn open_chip_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: PaneId) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_chip_menu(id, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn a_float_that_is_put_away_is_still_a_pane_of_its_tab_with_its_program_and_is_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    assert!(names(cx, handle).contains(&"float-2".to_string()), "the float is drawn before");
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        assert!(ws.float.is_minimized(tab.id, 2));
        // It is in the model still, with its place: every walker that asks a tab for its panes finds it.
        assert_eq!(ws.float.panes(tab), vec![1, 3, 2], "the tab's panes are the tiled ones and then its floats, the one put away too");
        assert_eq!(ws.float.of(tab.id).len(), 1);
        assert!(ws.panes.contains_key(&2), "its program is the window's still");
        assert_eq!(ws.tab_of_pane(2), Some(0));
        assert_eq!(ws.float_hand(2), Hand::Return, "it is still a float: it can go back into the split");
        // What is not in it is the drawn set.
        assert_eq!(ws.float.drawn(tab.id).count(), 0);
        assert_eq!(ws.float.minimized(tab.id).count(), 1);
        assert_eq!(tab.focused, 3, "the keyboard went to the pane that it floats over");
    });
    let seen = names(cx, handle);
    for gone in ["float-2", "float-head-2", "float-drag-2", "float-return-2", "float-close-2", "float-minimize-2"] {
        assert!(!seen.contains(&gone.to_string()), "{gone} is drawn: {seen:?}");
    }
    assert!(seen.contains(&"float-strip".to_string()) && seen.contains(&"float-chip-2".to_string()), "a chip stands for it: {seen:?}");
}

#[gpui_kit::test]
fn describe_says_that_a_float_is_put_away_and_the_pane_stays_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(said.contains("pane 2:") && said.contains("[floating bottom-right, minimized]"), "{said}");
    // Mended to the new fact: a float comes out at the size of its tile (`float_size_of_tile`), so the line gives that size and not `default size`.
    assert!(said.contains("float pane 2 at bottom-right over pane 3, size ") && said.contains("%, minimized\n"), "{said}");
}

#[gpui_kit::test]
fn a_chip_brings_the_float_back_to_the_very_box_it_had_and_gives_it_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    // A float in another corner and resized by hand: what is kept is what was chosen, not the first place.
    run(cx, handle, &view, |ws, _, _| {
        let tab = ws.tabs[0].id;
        let float = ws.float.get_mut(tab, 2).expect("floating");
        float.corner = Corner::TopLeft;
        float.size = Some(Size { w: 0.3, h: 0.25 });
    });
    let before: Float = cx.update(|cx| *view.read(cx).float.get(view.read(cx).tabs[0].id, 2).expect("floating"));
    let box_before = spots(cx, handle, "float-")["float-2"];
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    assert!(!spots(cx, handle, "float-").contains_key("float-2"));
    click(cx, handle, "float-", "float-chip-2");
    settle(cx, handle);
    assert_eq!(spots(cx, handle, "float-")["float-2"], box_before, "the same box, to the point");
    cx.update(|cx| {
        let ws = view.read(cx);
        let float = *ws.float.get(ws.tabs[0].id, 2).expect("still a float");
        assert_eq!(float, Float { minimized: false, ..before }, "the corner, the size, the owner and the home are what they were");
        assert_eq!(ws.tabs[0].focused, 2, "it comes back with the keyboard");
    });
    assert!(!names(cx, handle).contains(&"float-strip".to_string()), "and the strip is gone with its last chip");
}

#[gpui_kit::test]
fn the_minus_in_the_head_of_a_float_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    // It is a button of the head: after the name that picks the float up and before Return and Close.
    let seen = spots(cx, handle, "float-");
    let (drag, minus, back, close) = (seen["float-drag-2"], seen["float-minimize-2"], seen["float-return-2"], seen["float-close-2"]);
    assert!(
        drag[0] < minus[0] && minus[0] + minus[2] <= back[0] + 0.5 && back[0] + back[2] <= close[0] + 0.5,
        "drag {drag:?}, minimize {minus:?}, return {back:?}, close {close:?}"
    );
    click(cx, handle, "float-", "float-minimize-2");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_minimized(ws.tabs[0].id, 2));
        assert_eq!(ws.tabs[0].focused, 3);
    });
    assert!(names(cx, handle).contains(&"float-chip-2".to_string()));
}

#[gpui_kit::test]
fn a_float_that_is_put_away_is_closed_from_the_menu_of_its_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    open_chip_menu(cx, handle, &view, 2);
    let lines = drawn(cx, handle, "pane-menu-");
    for line in ["pane-menu-float-show", "pane-menu-float-return", "pane-menu-close"] {
        assert!(lines.contains(&line.to_string()), "{line} is in the menu of a chip: {lines:?}");
    }
    cx.update(|cx| {
        let ws = view.read(cx);
        let says = ws.pane_menu.as_ref().map(|menu| menu.says.clone()).unwrap_or_default();
        assert_eq!(says, "Show pane, Dock pane, Close pane");
        assert_eq!(ws.tabs[0].focused, 3, "opening the menu did not give the keyboard to a pane that is not drawn");
    });
    click(cx, handle, "pane-menu-", "pane-menu-close");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty(), "no float is left");
        assert!(!ws.panes.contains_key(&2), "its program was ended with it");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
        assert_eq!(ws.tabs[0].focused, 3);
        assert!(ws.pane_menu.is_none());
    });
    assert!(names(cx, handle).is_empty(), "nothing of it is left on the screen, the chip included");
}

#[gpui_kit::test]
fn the_menu_of_a_chip_shows_the_pane_or_puts_it_back_in_the_split(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    open_chip_menu(cx, handle, &view, 2);
    click(cx, handle, "pane-menu-", "pane-menu-float-show");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.float.is_minimized(ws.tabs[0].id, 2) && ws.float.get(ws.tabs[0].id, 2).is_some(), "Show pane brings the float back as a float");
        assert_eq!(ws.tabs[0].focused, 2);
    });
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    open_chip_menu(cx, handle, &view, 2);
    click(cx, handle, "pane-menu-", "pane-menu-float-return");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty(), "Dock pane takes it out of the floats");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3], "and puts it where it left");
    });
}

#[gpui_kit::test]
fn a_float_that_is_put_away_and_asks_for_the_person_says_so_on_its_chip_in_the_rail_and_in_the_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| {
        ws.panes[&2].terminal.update(cx, |terminal, _| terminal.status = Some(saying(AgentState::Waiting)));
        assert!(ws.minimize_float(2, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        // The chip carries the dot of its pane, the one its head had.
        let chips = ws.chips(tab, cx);
        assert_eq!(chips.len(), 1);
        assert_eq!((chips[0].pane, chips[0].look.status), (2, Some(mark::Status::Needs)), "the dot of an agent that asks");
        // The rail lists the agent, as one that waits.
        let agents = ws.agents(cx);
        let agent = agents.iter().find(|agent| agent.key.1 == 2).expect("the rail lists the agent of a float that is put away");
        assert_eq!(agent.look, rail::Look::Waiting);
        // The tab's own dot is the one of the pane of it that most wants a look, this one among them.
        let badges = ws.badges_told_by_program(&ws.float.panes(tab), &agents, cx);
        assert_eq!(mark::Status::most_pressing(badges.iter().map(|badge| badge.status())), Some(mark::Status::Needs));
        assert!(ws.tab_has_agent(0, &agents, cx), "the tab has an agent: it is on the Board");
    });
    // An agent that failed says it on its chip as well, until the failure was seen (as for the head of a float and the tab: a failure that was seen is over).
    run(cx, handle, &view, |ws, _, cx| {
        ws.panes[&2].terminal.update(cx, |terminal, _| terminal.status = Some(saying(AgentState::Error)));
        ws.panes.get_mut(&2).expect("the pane").attention = true;
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.chips(&ws.tabs[0], cx)[0].look.status, Some(mark::Status::Failed));
    });
}

#[gpui_kit::test]
fn the_keyboard_is_never_given_to_a_float_that_is_not_drawn_and_a_pane_that_is_asked_for_comes_back_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    // The key that steps from pane to pane does not stop at a chip.
    let mut stood: Vec<PaneId> = Vec::new();
    for _ in 0..3 {
        run(cx, handle, &view, |ws, window, cx| ws.step_pane(1, window, cx));
        cx.update(|cx| stood.push(view.read(cx).tabs[0].focused));
    }
    assert!(!stood.contains(&2), "stepping went over {stood:?}");
    cx.update(|cx| assert!(view.read(cx).float.is_minimized(view.read(cx).tabs[0].id, 2), "stepping brought nothing back"));
    // A menu that notes where the keyboard is leaves it alone.
    run(cx, handle, &view, |ws, _, cx| ws.note_focus(2, cx));
    cx.update(|cx| assert_ne!(view.read(cx).tabs[0].focused, 2));
    // The rail, a disc, a bell: a pane named by its number is shown first and then has the keyboard.
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.float.is_minimized(ws.tabs[0].id, 2));
        assert_eq!(ws.tabs[0].focused, 2);
    });
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    run(cx, handle, &view, |ws, window, cx| ws.reveal(2, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.float.is_minimized(ws.tabs[0].id, 2), "a notification that is clicked brings the float back");
        assert_eq!(ws.tabs[0].focused, 2);
    });
}

#[gpui_kit::test]
fn the_commands_put_away_the_float_with_the_keyboard_or_every_float_of_the_tab_and_have_no_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4], &[5]]);
    let offered = |cx: &mut TestAppContext| -> (bool, bool) {
        cx.update(|cx| {
            let entries = view.read(cx).palette_entries(cx);
            let has = |command: Command| entries.iter().any(|entry| entry.choice == Choice::Command(command));
            (has(Command::MinimizeFloatingPane), has(Command::MinimizeAllFloatingPanes))
        })
    };
    assert_eq!(offered(cx), (false, false), "a tab with no float has nothing to put away");
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert!(ws.pop_out(3, window, cx));
        ws.focus_pane(1, window, cx);
    });
    assert_eq!(offered(cx), (false, true), "the keyboard is in a pane of the split: only the whole is offered");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(3, window, cx));
    assert_eq!(offered(cx), (true, true));
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::MinimizeFloatingPane, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = ws.tabs[0].id;
        assert!(ws.float.is_minimized(tab, 3) && !ws.float.is_minimized(tab, 2), "the float with the keyboard is put away, the other is not");
        assert!(!ws.float.is_minimized(tab, ws.tabs[0].focused), "and the keyboard is not in it");
    });
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::MinimizeAllFloatingPanes, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = ws.tabs[0].id;
        assert_eq!(ws.float.drawn(tab).count(), 0, "every float is put away");
        assert_eq!(ws.float.minimized(tab).count(), 2);
        assert!(ws.float.holds(&ws.tabs[0], 2) && ws.float.holds(&ws.tabs[0], 3));
    });
    // Mended to the new fact (b2272): nothing is drawn, but the press put two away, so its row is the way back (`Show all floating panes`); the single one has nothing to put away.
    assert_eq!(offered(cx), (false, true), "nothing is left to put away, and the press has two floats to bring back");
    // A pane that is no float is told so, in a note; nothing changes.
    run(cx, handle, &view, |ws, window, cx| {
        ws.focus_pane(1, window, cx);
        ws.run_command(Command::MinimizeFloatingPane, window, cx);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.float.minimized(ws.tabs[0].id).count(), 2);
        assert_eq!(ws.panes[&1].note.as_ref().map(|note| note.text.as_str()), Some("Only a floating pane can be minimized"));
    });
    // The words are the task's, and there is no key.
    assert_eq!((Command::MinimizeFloatingPane.title(), Command::MinimizeFloatingPane.shortcut()), ("Minimize floating pane", None));
    assert_eq!((Command::MinimizeAllFloatingPanes.title(), Command::MinimizeAllFloatingPanes.shortcut()), ("Minimize all floating panes", None));
}

#[gpui_kit::test]
fn a_float_that_is_put_away_still_counts_among_the_three_a_tab_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        assert_eq!(ws.minimize_all_floats(window, cx), 3);
        assert_eq!(ws.float_hand(5), Hand::Cannot("A tab keeps three floating panes at most"), "the three chips are three floats");
        // Putting away what is put away already does nothing.
        assert!(!ws.minimize_float(2, window, cx));
        assert_eq!(ws.minimize_all_floats(window, cx), 0);
    });
}

/// A second window on the server that runs the panes 1, 2 and 3 (as `float_lives_tests` has it), whose saved layout has pane 2 floating in
/// the top-left corner, put away or not, with the keyboard in `focused`.
fn window_on_a_saved_float(cx: &mut TestAppContext, put_away: bool, focused: PaneId) -> Scene {
    let live: Vec<PaneInfo> = [1, 2, 3].iter().map(|id| PaneInfo { pid: id + 100, cwd: Some("/tmp".to_string()), ..pane_info_for_test(*id) }).collect();
    let session = Session::from_panes_for_test(43, live);
    let tiled = Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(1)), second: Box::new(Node::Leaf(3)) };
    let state = State {
        server_id: 43,
        tabs: vec![TabState {
            root: tiled.to_state(&|_| None),
            focused,
            name: None,
            kept_with: None,
            pinned: false,
            marks: Default::default(),
            zoomed: None,
            managers: Vec::new(),
            agents: Default::default(),
            floats: vec![FloatState { pane: 2, cwd: Some("/tmp".to_string()), corner: "top-left".to_string(), size: Some((0.4, 0.3)), owner: Some(3), home: None, minimized: put_away }],
            panel: None,
        }],
        active: 0,
        ..State::default()
    };
    let scene = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.session = session;
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.persist = false;
        ws.session.unregister(1);
        ws.session.unregister(2);
        ws.session.unregister(3);
        ws
    });
    settle(cx, scene.1);
    scene
}

#[gpui_kit::test]
fn a_float_that_is_put_away_is_saved_so_and_a_second_window_has_it_put_away_too(cx: &mut TestAppContext) {
    let (guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    let state = cx.update(|cx| view.read(cx).state(cx));
    let saved = &state.tabs[0];
    assert_eq!(saved.floats.len(), 1);
    assert!(saved.floats[0].minimized, "the layout says that the float is put away");
    assert_eq!(saved.focused, 3, "and the keyboard is saved where it is, in a pane that is drawn");
    drop(guard);
    let (_guard, handle, view) = window_on_a_saved_float(cx, true, 3);
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        assert_eq!(ws.float.minimized(tab.id).map(|float| float.pane).collect::<Vec<_>>(), vec![2], "the float came back put away");
        assert_eq!(ws.chips(tab, cx).len(), 1);
        assert_eq!(tab.focused, 3);
    });
    let seen = names(cx, handle);
    assert!(seen.contains(&"float-chip-2".to_string()) && !seen.contains(&"float-2".to_string()), "{seen:?}");
}

#[gpui_kit::test]
fn a_saved_layout_that_has_the_keyboard_in_a_float_it_puts_away_shows_the_float(cx: &mut TestAppContext) {
    // Written by hand, or by a window that was killed between two saves: the keyboard is never in a pane that is not drawn, so the float is.
    let (_guard, handle, view) = window_on_a_saved_float(cx, true, 2);
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        assert_eq!(ws.float.minimized(tab.id).count(), 0, "a pane with the keyboard is not put away");
        assert!(ws.float.get(tab.id, 2).is_some());
        assert_eq!(tab.focused, 2);
    });
    assert!(names(cx, handle).contains(&"float-2".to_string()));
}

#[gpui_kit::test]
fn a_tab_too_narrow_for_floats_docks_the_floats_that_are_drawn_and_keeps_a_chip_for_the_one_put_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert!(ws.pop_out(3, window, cx));
        assert!(ws.minimize_float(3, window, cx));
    });
    sized(cx, handle, 480.0);
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        let tree = ws.float.docked_tree(tab, Rect::new(0.0, 0.0, 440.0, 600.0));
        let mut leaves = tree.leaves();
        leaves.sort();
        assert_eq!(leaves, vec![1, 2, 4], "the float that is drawn is a pane of the narrow layout, the one put away is not");
    });
    let seen = names(cx, handle);
    assert!(seen.contains(&"float-chip-3".to_string()) && !seen.contains(&"float-2".to_string()), "a narrow tab docks the float and keeps the chip, which is the way back: {seen:?}");
    // Wide again: the float that is drawn takes its corner, and the chip stays.
    sized(cx, handle, 1000.0);
    let seen = names(cx, handle);
    assert!(seen.contains(&"float-2".to_string()) && seen.contains(&"float-chip-3".to_string()) && !seen.contains(&"float-3".to_string()), "{seen:?}");
}

#[gpui_kit::test]
fn the_last_tiled_pane_closed_docks_a_float_that_is_drawn_before_one_that_is_put_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert!(ws.pop_out(3, window, cx));
        // Pane 2 popped out first and is put away; pane 3 is drawn.
        assert!(ws.minimize_float(2, window, cx));
        ws.close_pane_by_id(1, window, cx);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        assert_eq!(tab.root.leaves(), vec![3], "the float that was drawn is the tab's split now");
        assert!(ws.float.is_minimized(tab.id, 2), "and the one that was put away is still a chip");
    });
}