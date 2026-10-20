//! The window tests of a tab carried over the list of the tabs (`tab_hook.rs`), one for each moment of the design: the pointer picks the tab
//! up, rests over a Manager before and after the hold, over a shell, over the tab itself and over its own Manager, in the gap, and the drop
//! that moves, adds, makes a Manager and adds. A window of GPUI's test platform holds a workspace whose panes are stand-ins (a closed
//! session, nothing is spawned); an agent is a pane whose terminal says `claude` is in front, and the server's answers (`News::Parent`,
//! `News::Refused`) are told to the window by hand.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

type Opened = (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs `tabs`, each a row of the panes it names, the first in front. The panes of `agents` run an agent.
fn open(cx: &mut TestAppContext, size: (f32, f32), tabs: &[&[PaneId]], agents: &[PaneId]) -> Opened {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (ix, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        for pane in agents {
            workspace.read(cx).panes[pane].terminal.clone().update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        }
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
        workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, workspace)
}

/// The tabs go down the side of the window, as the list that a tab is carried in.
fn in_the_sidebar(cx: &mut TestAppContext, opened: &Opened) {
    let (_, handle, workspace) = opened;
    cx.update_window(*handle, |_, window, cx| {
        workspace.update(cx, |ws, _| ws.config.tabs = crate::config::TabsLayout::Vertical);
        window.render_frame(cx);
    })
    .unwrap();
}

/// How many times the end of a hold drew the window again: one for a pointer that stayed, none for one that left.
fn hold_ends(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> u32 {
    cx.update(|cx| workspace.read(cx).sidebar.hold_ends)
}

/// The pointer is over the row at `at` of the list, `rel` down it, and the tab at `from` is carried.
fn over(cx: &mut TestAppContext, opened: &Opened, from: usize, at: usize, rel: f32) {
    let (_, handle, workspace) = opened;
    cx.update_window(*handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let (carried, tab) = (ws.tabs[from].id, ws.tabs[at].id);
            ws.hook_over(carried, tab, at, true, rel, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// The pointer is not in the row at `at` any more.
fn out_of(cx: &mut TestAppContext, opened: &Opened, from: usize, at: usize) {
    let (_, handle, workspace) = opened;
    cx.update_window(*handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let (carried, tab) = (ws.tabs[from].id, ws.tabs[at].id);
            ws.hook_over(carried, tab, at, false, 0.5, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// Where the pointer rests, as the window keeps it.
fn resting(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Over> {
    cx.update(|cx| workspace.read(cx).sidebar.carry.as_ref().and_then(|carry| carry.over))
}

#[gpui_kit::test]
fn the_row_that_has_the_pointer_says_where_it_rests_and_the_row_it_left_says_it_is_gone(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9101], &[9102], &[9103]], &[]);
    over(cx, &opened, 0, 1, 0.3);
    let rest = resting(cx, &opened.2).expect("the pointer is on the second row");
    assert_eq!((rest.at, rest.rel, rest.armed), (1, 0.3, false));
    assert!(rest.since.is_some(), "0.3 down a row is its middle: the hold has begun");
    // Every row hears every move: the others say they do not hold the pointer, and the one that rests keeps it.
    out_of(cx, &opened, 0, 2);
    assert_eq!(resting(cx, &opened.2).map(|over| over.at), Some(1));
    out_of(cx, &opened, 0, 1);
    assert_eq!(resting(cx, &opened.2), None, "the row that had it says it is gone");
}

#[gpui_kit::test]
fn the_gap_of_a_row_has_no_clock_and_the_middle_has_one(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9111], &[9112], &[9113]], &[]);
    over(cx, &opened, 0, 1, 0.05);
    assert_eq!(resting(cx, &opened.2).map(|over| over.since), Some(None), "the top fifth is the gap");
    over(cx, &opened, 0, 1, 0.5);
    let started = resting(cx, &opened.2).and_then(|over| over.since).expect("the middle has a clock");
    // Moving about in the middle keeps it.
    over(cx, &opened, 0, 1, 0.7);
    assert_eq!(resting(cx, &opened.2).and_then(|over| over.since), Some(started));
    // Into the gap and back: a new clock.
    over(cx, &opened, 0, 1, 0.95);
    assert_eq!(resting(cx, &opened.2).map(|over| over.since), Some(None));
    over(cx, &opened, 0, 1, 0.5);
    assert_ne!(resting(cx, &opened.2).and_then(|over| over.since), Some(started));
}

#[gpui_kit::test]
fn a_pointer_that_rests_in_the_middle_is_drawn_again_once_when_the_hold_ends(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9121], &[9122], &[9123]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    // More moves inside the middle: no second timer.
    over(cx, &opened, 0, 1, 0.45);
    over(cx, &opened, 0, 1, 0.55);
    cx.executor().advance_clock(HOLD / 2);
    cx.run_until_parked();
    assert_eq!(hold_ends(cx, &opened.2), 0, "nothing is due before the hold is over");
    cx.executor().advance_clock(HOLD);
    cx.run_until_parked();
    assert_eq!(hold_ends(cx, &opened.2), 1, "the end of the hold is drawn, once");
    cx.executor().advance_clock(HOLD * 3);
    cx.run_until_parked();
    assert_eq!(hold_ends(cx, &opened.2), 1, "and not again");
}

#[gpui_kit::test]
fn a_hold_that_was_left_is_not_drawn_when_its_time_comes(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9131], &[9132], &[9133]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    // The pointer goes down to the next row, into its gap, before the time is up.
    over(cx, &opened, 0, 2, 0.95);
    cx.executor().advance_clock(HOLD * 2);
    cx.run_until_parked();
    assert_eq!(hold_ends(cx, &opened.2), 0, "the clock that was stopped draws nothing");
}

#[gpui_kit::test]
fn the_hold_is_over_by_the_clock_of_the_window_when_the_pointer_has_not_moved(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9141], &[9142]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    let rest = resting(cx, &opened.2).expect("rests");
    let now = widgets::now();
    assert!(!rest.armed_at(now), "it has only begun");
    widgets::advance_clock(HOLD);
    assert!(rest.armed_at(widgets::now()), "the clock of the window has gone past the hold");
}

#[gpui_kit::test]
fn a_new_carry_forgets_the_rest_of_the_one_before(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9151], &[9152], &[9153]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    assert!(resting(cx, &opened.2).is_some());
    // Another tab is carried now: the pointer that rested for the first one rests for none.
    out_of(cx, &opened, 2, 0);
    assert_eq!(resting(cx, &opened.2), None);
    cx.update(|cx| assert_eq!(opened.2.read(cx).sidebar.carry.as_ref().map(|carry| carry.tab), opened.2.read(cx).tabs.get(2).map(|tab| tab.id)));
}

// What a person sees of a carry: the list of the sidebar, and the pill and the rows as they are drawn. The pointer goes through the real
// input path of the window (a press, moves with the button down, a release), and the controls that were drawn are read by their names.

use gpui_kit::{InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};

/// The list of the design: a Manager (`lead`), an agent that is carried (`codex`), an agent that is no Manager (`plain`) and a shell.
struct World {
    opened: Opened,
    lead: PaneId,
    codex: PaneId,
    plain: PaneId,
    shell: PaneId,
}

impl World {
    fn handle(&self) -> gpui_kit::AnyWindowHandle {
        self.opened.1
    }

    fn workspace(&self) -> &Entity<Workspace> {
        &self.opened.2
    }
}

/// The tabs `lead`, `codex`, `plain` and `shell` in the sidebar (at 0 to 3, in this order), the three agents running, the first a Manager.
fn world(cx: &mut TestAppContext, base: PaneId) -> World {
    let (lead, codex, plain, shell) = (base + 1, base + 2, base + 3, base + 4);
    let opened = open(cx, (1320.0, 836.0), &[&[lead], &[codex], &[plain], &[shell]], &[lead, codex, plain]);
    in_the_sidebar(cx, &opened);
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, _| {
            ws.session.set_manager(lead, true);
            assert!(ws.session.is_manager(lead), "the session keeps a Manager's mark");
        });
        window.render_frame(cx);
    })
    .unwrap();
    World { opened, lead, codex, plain, shell }
}

fn point(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// Where the row of the tab at `ix` is drawn: its left and top edge, its width and its height.
fn row_of(cx: &mut TestAppContext, world: &World, ix: usize) -> [f32; 4] {
    let spots = super::super::popover_kit::spots(cx, world.handle(), "side-tab-");
    *spots.get(&format!("side-tab-{ix}")).unwrap_or_else(|| panic!("row {ix} is not drawn; what is: {:?}", spots.keys().collect::<Vec<_>>()))
}

/// The place `rel` down the row at `ix` (0 at its top, 1 at its bottom), in the middle of its width.
fn at_row(cx: &mut TestAppContext, world: &World, ix: usize, rel: f32) -> (f32, f32) {
    let [x, y, w, h] = row_of(cx, world, ix);
    (x + w * 0.5, y + h * rel)
}

fn press(cx: &mut TestAppContext, world: &World, (x, y): (f32, f32)) {
    cx.update_window(world.handle(), |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// The pointer goes to the place, with the button down.
fn glide(cx: &mut TestAppContext, world: &World, (x, y): (f32, f32)) {
    cx.update_window(world.handle(), |_, window, cx| {
        let event = MouseMoveEvent { position: point(x, y), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// The button is let go where the pointer is.
fn release(cx: &mut TestAppContext, world: &World, (x, y): (f32, f32)) {
    cx.update_window(world.handle(), |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The tab at `ix` is picked up in the middle of its row and carried a little way: the carry has begun.
fn pick_up(cx: &mut TestAppContext, world: &World, ix: usize) {
    let start = at_row(cx, world, ix, 0.5);
    press(cx, world, start);
    glide(cx, world, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, world, (start.0 + 8.0, start.1 + 8.0));
}

/// The names of what was drawn that start with `prefix`.
fn drawn(cx: &mut TestAppContext, world: &World, prefix: &str) -> Vec<String> {
    super::super::popover_kit::drawn(cx, world.handle(), prefix)
}

/// The words of the pill, as its name says them (`side-ghost-hold-to-add-to-claude`), or `plain` when it says none.
fn pill(cx: &mut TestAppContext, world: &World) -> String {
    let names = drawn(cx, world, "side-ghost-");
    assert_eq!(names.len(), 1, "one pill follows the pointer: {names:?}");
    names[0].trim_start_matches("side-ghost-").to_string()
}

fn name_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> String {
    cx.update(|cx| world.workspace().read(cx).pane_name(pane, cx))
}

/// What a drop at the place of the pointer would do now.
fn hook_now(cx: &mut TestAppContext, world: &World) -> Option<Hook> {
    cx.update(|cx| world.workspace().read(cx).hook_now(cx))
}

fn slug(words: &str) -> String {
    crate::probe::slug(words, || "plain".to_string())
}

#[gpui_kit::test]
fn picking_up_an_agent_puts_a_faint_crown_on_each_manager_that_could_take_it(cx: &mut TestAppContext) {
    let world = world(cx, 9200);
    pick_up(cx, &world, 1);
    let crowns = drawn(cx, &world, "side-crown-");
    assert_eq!(crowns, vec!["side-crown-0".to_string()], "the Manager has one, the agent that is no Manager and the shell have none");
    assert_eq!(pill(cx, &world), "plain", "the pill has the name of the tab and no words where the pointer is over no row");
}

#[gpui_kit::test]
fn picking_up_a_shell_puts_no_crown_anywhere(cx: &mut TestAppContext) {
    let world = world(cx, 9210);
    pick_up(cx, &world, 3);
    assert!(drawn(cx, &world, "side-crown-").is_empty(), "a shell cannot go under a Manager");
}

#[gpui_kit::test]
fn the_pointer_let_go_ends_the_carry_and_takes_the_crowns_away(cx: &mut TestAppContext) {
    let world = world(cx, 9220);
    pick_up(cx, &world, 1);
    assert!(!drawn(cx, &world, "side-crown-").is_empty());
    // Let go over the panes, where no row takes it.
    release(cx, &world, (900.0, 500.0));
    let _ = row_of(cx, &world, 0);
    assert!(drawn(cx, &world, "side-crown-").is_empty());
    assert!(drawn(cx, &world, "side-line-").is_empty());
    cx.update(|cx| assert!(world.workspace().read(cx).sidebar.carry.is_none(), "nothing is carried now"));
}

#[gpui_kit::test]
fn over_a_manager_at_once_a_line_shows_where_the_tab_would_stand_and_the_pill_says_to_hold(cx: &mut TestAppContext) {
    let world = world(cx, 9230);
    let lead = name_of(cx, &world, world.lead);
    pick_up(cx, &world, 2);
    let lower = at_row(cx, &world, 0, 0.65);
    glide(cx, &world, lower);
    assert_eq!(drawn(cx, &world, "side-line-"), vec!["side-line-0".to_string()], "the line is on the Manager's row");
    assert_eq!(pill(cx, &world), slug(&format!("Hold to add to {lead}")));
    assert!(drawn(cx, &world, "side-crown-lit-").is_empty(), "the row is not lit yet");
    assert!(matches!(hook_now(cx, &world), Some(Hook::Holds { after: true, line: true, .. })), "{:?}", hook_now(cx, &world));
}

#[gpui_kit::test]
fn the_line_is_above_the_row_in_its_upper_half_and_under_it_in_the_lower(cx: &mut TestAppContext) {
    let world = world(cx, 9240);
    pick_up(cx, &world, 3);
    let upper = at_row(cx, &world, 1, 0.3);
    glide(cx, &world, upper);
    let above = super::super::popover_kit::spots(cx, world.handle(), "side-line-")["side-line-1"];
    let row = row_of(cx, &world, 1);
    assert!(above[1] + above[3] <= row[1] + 0.5, "the line is above the row: {above:?} over {row:?}");
    assert_eq!(above[3], 2.0, "two points thick");
    let lower = at_row(cx, &world, 1, 0.7);
    glide(cx, &world, lower);
    let under = super::super::popover_kit::spots(cx, world.handle(), "side-line-")["side-line-1"];
    assert!(under[1] >= row[1] + row[3] - 0.5, "the line is under the row: {under:?} under {row:?}");
}

#[gpui_kit::test]
fn over_a_manager_after_the_hold_the_row_is_lit_with_a_full_crown_and_no_line(cx: &mut TestAppContext) {
    let world = world(cx, 9250);
    let lead = name_of(cx, &world, world.lead);
    pick_up(cx, &world, 1);
    let middle = at_row(cx, &world, 0, 0.5);
    glide(cx, &world, middle);
    assert_eq!(pill(cx, &world), slug(&format!("Hold to add to {lead}")));
    // The pointer stays: the clock of the window goes past the hold, and the next frame has the row lit.
    widgets::advance_clock(HOLD);
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(pill(cx, &world), slug(&format!("Add to {lead}")));
    assert_eq!(drawn(cx, &world, "side-crown-lit-"), vec!["side-crown-lit-0".to_string()]);
    assert!(drawn(cx, &world, "side-line-").is_empty(), "a hook has no line: the row is the place");
    assert!(matches!(hook_now(cx, &world), Some(Hook::Takes(pane, _)) if pane == world.lead));
}

#[gpui_kit::test]
fn a_pointer_that_moves_on_before_the_hold_is_over_does_not_have_it(cx: &mut TestAppContext) {
    let world = world(cx, 9260);
    pick_up(cx, &world, 1);
    let middle = at_row(cx, &world, 0, 0.5);
    glide(cx, &world, middle);
    widgets::advance_clock(HOLD / 2);
    // Into the next row, and back after the half of a hold: a new clock, and the half that went is not counted.
    let next = at_row(cx, &world, 1, 0.5);
    glide(cx, &world, next);
    widgets::advance_clock(HOLD / 2 + Duration::from_millis(10));
    glide(cx, &world, middle);
    assert!(matches!(hook_now(cx, &world), Some(Hook::Holds { .. })), "{:?}", hook_now(cx, &world));
}

#[gpui_kit::test]
fn over_a_shell_a_drop_moves_until_the_hold_and_then_the_pill_says_it_is_not_an_agent(cx: &mut TestAppContext) {
    let world = world(cx, 9270);
    pick_up(cx, &world, 0);
    let upper = at_row(cx, &world, 3, 0.35);
    glide(cx, &world, upper);
    assert_eq!(pill(cx, &world), "move-here");
    assert_eq!(drawn(cx, &world, "side-line-"), vec!["side-line-3".to_string()]);
    widgets::advance_clock(HOLD);
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(pill(cx, &world), "not-an-agent");
    assert!(drawn(cx, &world, "side-line-").is_empty(), "a refusal has no line");
    assert!(drawn(cx, &world, "side-crown-lit-").is_empty());
    assert!(matches!(hook_now(cx, &world), Some(Hook::Refuses(Why::NotAgent))));
    cx.update(|cx| assert_eq!(world.workspace().read(cx).tabs[3].focused, world.shell, "the row is the shell's"));
}

#[gpui_kit::test]
fn over_an_agent_that_is_no_manager_the_hold_offers_to_make_it_one(cx: &mut TestAppContext) {
    let world = world(cx, 9280);
    pick_up(cx, &world, 1);
    let middle = at_row(cx, &world, 2, 0.5);
    glide(cx, &world, middle);
    assert_eq!(pill(cx, &world), "hold-to-make-manager");
    widgets::advance_clock(HOLD);
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(pill(cx, &world), "make-manager-and-add");
    assert_eq!(drawn(cx, &world, "side-crown-lit-"), vec!["side-crown-lit-2".to_string()], "the row lights, as the Manager's does");
    assert!(matches!(hook_now(cx, &world), Some(Hook::Makes(pane, _)) if pane == world.plain));
}

#[gpui_kit::test]
fn over_the_carried_tab_itself_there_are_no_words_and_no_line(cx: &mut TestAppContext) {
    let world = world(cx, 9290);
    pick_up(cx, &world, 1);
    let own = at_row(cx, &world, 1, 0.5);
    glide(cx, &world, own);
    assert_eq!(pill(cx, &world), "plain");
    assert!(drawn(cx, &world, "side-line-").is_empty());
    widgets::advance_clock(HOLD);
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(pill(cx, &world), "plain");
    assert!(drawn(cx, &world, "side-crown-lit-").is_empty());
}

#[gpui_kit::test]
fn over_its_own_manager_the_pill_says_so_at_once_and_the_row_is_not_lit(cx: &mut TestAppContext) {
    let world = world(cx, 9300);
    let lead = name_of(cx, &world, world.lead);
    cx.update(|cx| world.workspace().read(cx).session.set_parent_for_test(world.codex, Some(world.lead)));
    pick_up(cx, &world, 1);
    assert!(drawn(cx, &world, "side-crown-").is_empty(), "the Manager that it is under cannot take it, so it has no crown");
    let middle = at_row(cx, &world, 0, 0.5);
    glide(cx, &world, middle);
    assert_eq!(pill(cx, &world), slug(&format!("Already under {lead}")));
    assert!(drawn(cx, &world, "side-line-").is_empty());
    assert!(drawn(cx, &world, "side-crown-lit-").is_empty());
}

#[gpui_kit::test]
fn the_gap_at_the_edge_of_a_row_only_moves_even_when_the_pointer_has_stayed(cx: &mut TestAppContext) {
    let world = world(cx, 9310);
    pick_up(cx, &world, 3);
    let edge = at_row(cx, &world, 0, 0.05);
    glide(cx, &world, edge);
    assert_eq!(pill(cx, &world), "move-here");
    assert_eq!(drawn(cx, &world, "side-line-"), vec!["side-line-0".to_string()]);
    widgets::advance_clock(HOLD * 2);
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(pill(cx, &world), "move-here", "held in the gap, it is still a move");
    assert!(drawn(cx, &world, "side-crown-lit-").is_empty());
}

#[gpui_kit::test]
fn a_hold_that_is_over_keeps_the_wider_middle_and_loses_it_in_the_gap(cx: &mut TestAppContext) {
    let world = world(cx, 9320);
    let lead = name_of(cx, &world, world.lead);
    pick_up(cx, &world, 1);
    let middle = at_row(cx, &world, 0, 0.5);
    glide(cx, &world, middle);
    widgets::advance_clock(HOLD);
    // 15 % down the row is the gap for a pointer that has just come, and still the middle for one that has stayed.
    let band = at_row(cx, &world, 0, 0.15);
    glide(cx, &world, band);
    assert_eq!(pill(cx, &world), slug(&format!("Add to {lead}")));
    let edge = at_row(cx, &world, 0, 0.05);
    glide(cx, &world, edge);
    assert_eq!(pill(cx, &world), "move-here", "the edge is a move");
    glide(cx, &world, band);
    assert_eq!(pill(cx, &world), "move-here", "and the hold has to be waited for again");
}

#[gpui_kit::test]
fn the_pointer_that_leaves_the_rows_takes_the_words_and_the_line_away(cx: &mut TestAppContext) {
    let world = world(cx, 9330);
    pick_up(cx, &world, 3);
    let upper = at_row(cx, &world, 1, 0.3);
    glide(cx, &world, upper);
    assert_eq!(drawn(cx, &world, "side-line-").len(), 1);
    glide(cx, &world, (900.0, 500.0));
    assert!(drawn(cx, &world, "side-line-").is_empty());
    assert_eq!(pill(cx, &world), "plain");
}
