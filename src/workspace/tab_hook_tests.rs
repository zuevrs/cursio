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

type Opened = (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window with the tabs `tabs`, each a row of the panes it names, the first in front, and the tabs down the side of the window, as the list that a tab is carried in. The
/// panes of `agents` run an agent. The window is made with the list in its place: a list that is put at the side after the window is made comes in by a glide from the edge of
/// the window where the window moves (the system has not asked for less motion, `widgets::moves`), and until the clock has gone past the glide its rows stand outside the window,
/// where a press at the middle of a row finds no row and no carry begins.
fn open(cx: &mut TestAppContext, size: (f32, f32), tabs: &[&[PaneId]], agents: &[PaneId]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (ix, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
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
    (guard, handle, workspace, clock)
}

/// How many times the end of a hold drew the window again: one for a pointer that stayed, none for one that left.
fn hold_ends(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> u32 {
    cx.update(|cx| workspace.read(cx).sidebar.hold_ends)
}

/// The pointer is over the row at `at` of the list, `rel` down it, and the tab at `from` is carried.
fn over(cx: &mut TestAppContext, opened: &Opened, from: usize, at: usize, rel: f32) {
    let (_, handle, workspace, _) = opened;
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
    let (_, handle, workspace, _) = opened;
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
    widgets::advance_clock(Duration::from_millis(1));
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

/// The same list for the rule that puts an added agent into its Manager's tab, `helpers_open = "beside"` (the default is that it stays a tab
/// of its own, listed under its Manager's row).
fn beside_world(cx: &mut TestAppContext, base: PaneId) -> World {
    let world = world(cx, base);
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, _| ws.config.orchestration.helpers_open = crate::config::HelpersOpen::Beside);
        window.render_frame(cx);
    })
    .unwrap();
    world
}

/// The helpers under `manager` listed, as a person who wants to press or carry one of their rows opens them: the list folds a Manager's helpers once every one of
/// them is at rest, and a row that is folded away is not drawn.
fn open_helpers_of(cx: &mut TestAppContext, world: &World, manager: PaneId) {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| ws.toggle_family((None, manager), true, cx));
        window.render_frame(cx);
    })
    .unwrap();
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

/// Where the hole of the carry is drawn: a tab that is carried leaves its row, and its place is the hole, where a drop would put it (`list_gap.rs`).
fn hole_of(cx: &mut TestAppContext, world: &World) -> [f32; 4] {
    let spots = super::super::popover_kit::spots(cx, world.handle(), "side-hole");
    *spots.get("side-hole").unwrap_or_else(|| panic!("no hole is drawn; what is: {:?}", spots.keys().collect::<Vec<_>>()))
}

/// The place `rel` down the hole, in the middle of its width.
fn at_hole(cx: &mut TestAppContext, world: &World, rel: f32) -> (f32, f32) {
    let [x, y, w, h] = hole_of(cx, world);
    (x + w * 0.5, y + h * rel)
}

/// The clock goes past the glide of the hole (it is less than a hold), and the next frame has the rows where the glide ends.
fn settle(cx: &mut TestAppContext, world: &World) {
    widgets::advance_clock(Duration::from_millis(400));
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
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
    // Mended for b3346: the hole that opens under the Manager's row is what shows where the tab would stand, so the line is not drawn there.
    assert!(drawn(cx, &world, "side-line-").is_empty(), "the hole is the place, there is no line");
    settle(cx, &world);
    let (hole, row) = (hole_of(cx, &world), row_of(cx, &world, 0));
    assert!(hole[1] >= row[1] + row[3] - 0.5, "the hole is under the Manager's row: {hole:?} under {row:?}");
    assert_eq!(pill(cx, &world), slug(&format!("Hold to add to {lead}")));
    assert!(drawn(cx, &world, "side-crown-lit-").is_empty(), "the row is not lit yet");
    assert!(matches!(hook_now(cx, &world), Some(Hook::Holds { after: true, line: true, .. })), "{:?}", hook_now(cx, &world));
}

#[gpui_kit::test]
fn the_hole_is_above_the_row_in_its_upper_half_and_under_it_in_the_lower(cx: &mut TestAppContext) {
    // Mended for b3346: the hole that the carried tab leaves is the place now, where the line was drawn. The pin of the line's thickness ("two points thick") is deleted
    // with the line: it pinned a look of a line that is not drawn here any more.
    let world = world(cx, 9240);
    pick_up(cx, &world, 3);
    let upper = at_row(cx, &world, 1, 0.3);
    glide(cx, &world, upper);
    settle(cx, &world);
    let (above, row) = (hole_of(cx, &world), row_of(cx, &world, 1));
    assert!(above[1] + above[3] <= row[1] + 0.5, "the hole is above the row: {above:?} over {row:?}");
    let lower = at_row(cx, &world, 1, 0.7);
    glide(cx, &world, lower);
    settle(cx, &world);
    let (under, row) = (hole_of(cx, &world), row_of(cx, &world, 1));
    assert!(under[1] >= row[1] + row[3] - 0.5, "the hole is under the row: {under:?} under {row:?}");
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
    // Into the next place (the carried tab's own, which is the hole now, b3346), and back after the half of a hold: a new clock, and the half that went is not counted.
    let next = at_hole(cx, &world, 0.5);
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
    // Mended for b3346: the hole opens above the shell's row, where the line was.
    assert!(drawn(cx, &world, "side-line-").is_empty(), "the hole is the place, there is no line");
    settle(cx, &world);
    let (hole, row) = (hole_of(cx, &world), row_of(cx, &world, 3));
    assert!(hole[1] + hole[3] <= row[1] + 0.5, "the hole is above the shell's row: {hole:?} over {row:?}");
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
    // Mended for b3346: the carried tab's own place is the hole now, and a row that is carried is not drawn.
    let own = at_hole(cx, &world, 0.5);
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
    open_helpers_of(cx, &world, world.lead);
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
    // Mended for b3346: the hole opens above the first row, where the line was.
    assert!(drawn(cx, &world, "side-line-").is_empty(), "the hole is the place, there is no line");
    settle(cx, &world);
    let (hole, row) = (hole_of(cx, &world), row_of(cx, &world, 0));
    assert!(hole[1] + hole[3] <= row[1] + 0.5, "the hole is above the first row: {hole:?} over {row:?}");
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
    // Mended for b3346: where a line was drawn, the hole opens above the row, and where the line went away the hole goes home to the place of the carried tab.
    settle(cx, &world);
    let (hole, row) = (hole_of(cx, &world), row_of(cx, &world, 1));
    assert!(hole[1] + hole[3] <= row[1] + 0.5, "the hole is above the row: {hole:?} over {row:?}");
    glide(cx, &world, (900.0, 500.0));
    settle(cx, &world);
    assert!(drawn(cx, &world, "side-line-").is_empty());
    assert_eq!(pill(cx, &world), "plain");
    let (hole, last) = (hole_of(cx, &world), row_of(cx, &world, 2));
    assert!(hole[1] >= last[1] + last[3] - 0.5, "the hole is back at the end of the list, where the carried tab stood: {hole:?} under {last:?}");
}

// The drop: a move, an add, a Manager made and an add, and what comes of the answer of the server.

/// The tab at `from` is carried to `rel` down the row at `at`, rests there (`held`: until the hold is over) and is let go.
fn drop_on(cx: &mut TestAppContext, world: &World, from: usize, at: usize, rel: f32, held: bool) {
    pick_up(cx, world, from);
    // The place of the carried tab itself is its hole (b3346): a row that is carried is not drawn.
    let spot = if at == from { at_hole(cx, world, rel) } else { at_row(cx, world, at, rel) };
    glide(cx, world, spot);
    if held {
        widgets::advance_clock(HOLD);
    }
    release(cx, world, spot);
}

/// The pane that has the keyboard in each tab, in the order of the list.
fn order(cx: &mut TestAppContext, world: &World) -> Vec<PaneId> {
    cx.update(|cx| world.workspace().read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

/// The panes of the tab at `ix`, as they lie.
fn panes_of(cx: &mut TestAppContext, world: &World, ix: usize) -> Vec<PaneId> {
    cx.update(|cx| world.workspace().read(cx).tabs[ix].root.leaves())
}

/// What the window asked the server to put under what (`adopt_under`), if it is waiting for the answer.
fn asking(cx: &mut TestAppContext, world: &World) -> Option<(PaneId, PaneId)> {
    cx.update(|cx| world.workspace().read(cx).adopting.map(|(pane, manager, _)| (pane, manager)))
}

/// The note at the foot of the pane that has the keyboard in the tab in front.
fn note(cx: &mut TestAppContext, world: &World) -> Option<String> {
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        let pane = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&pane)?.note.as_ref().map(|note| note.text.clone())
    })
}

fn is_manager(cx: &mut TestAppContext, world: &World, pane: PaneId) -> bool {
    cx.update(|cx| world.workspace().read(cx).session.is_manager(pane))
}

/// The server says that `pane` is under `manager` now, as it does to every window when an add is done.
fn tell_parent(cx: &mut TestAppContext, world: &World, pane: PaneId, manager: PaneId) {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| {
            ws.session.set_parent_for_test(pane, Some(manager));
            ws.parent_heard(pane, window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// The server says that it refused to put a pane under `manager`.
fn tell_refused(cx: &mut TestAppContext, world: &World, manager: PaneId) {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| ws.adoption_refused(manager, cx));
        window.render_frame(cx);
    })
    .unwrap();
}

fn in_front(cx: &mut TestAppContext, world: &World, ix: usize) {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| {
            ws.active = ix;
            ws.focus_current(window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_drop_in_the_gap_moves_the_tab_to_where_the_line_was(cx: &mut TestAppContext) {
    let world = world(cx, 9400);
    drop_on(cx, &world, 3, 1, 0.05, false);
    assert_eq!(order(cx, &world), vec![world.lead, world.shell, world.codex, world.plain]);
    assert_eq!(asking(cx, &world), None, "a move asks the server nothing");
}

#[gpui_kit::test]
fn a_drop_under_a_row_moves_the_tab_after_it(cx: &mut TestAppContext) {
    let world = world(cx, 9410);
    drop_on(cx, &world, 0, 2, 0.95, false);
    assert_eq!(order(cx, &world), vec![world.codex, world.plain, world.lead, world.shell]);
}

#[gpui_kit::test]
fn a_drop_on_a_manager_before_the_hold_only_moves_the_tab(cx: &mut TestAppContext) {
    let world = world(cx, 9420);
    drop_on(cx, &world, 2, 0, 0.65, false);
    assert_eq!(order(cx, &world), vec![world.lead, world.plain, world.codex, world.shell], "it stands under the Manager's row, as a move");
    assert_eq!(asking(cx, &world), None);
    cx.update(|cx| assert_eq!(world.workspace().read(cx).session.parent_pane(world.plain), None));
}

#[gpui_kit::test]
fn a_drop_on_the_carried_tab_itself_changes_nothing(cx: &mut TestAppContext) {
    let world = world(cx, 9430);
    drop_on(cx, &world, 1, 1, 0.5, true);
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell]);
    assert_eq!(asking(cx, &world), None);
    assert_eq!(note(cx, &world), None);
}

#[gpui_kit::test]
fn a_drop_where_no_pointer_was_seen_is_the_old_drop_on_a_row(cx: &mut TestAppContext) {
    let world = world(cx, 9440);
    cx.update_window(world.handle(), |_, _, cx| {
        world.workspace().update(cx, |ws, cx| {
            let carried = DraggedTab { id: ws.tabs[3].id, from: 3, label: "shell".into() };
            ws.hook_drop(&carried, 1, cx);
        });
    })
    .unwrap();
    assert_eq!(order(cx, &world), vec![world.lead, world.shell, world.codex, world.plain]);
}

#[gpui_kit::test]
fn a_drop_on_a_manager_after_the_hold_asks_the_server_and_moves_nothing_yet(cx: &mut TestAppContext) {
    let world = world(cx, 9450);
    drop_on(cx, &world, 1, 0, 0.5, true);
    assert_eq!(asking(cx, &world), Some((world.codex, world.lead)));
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell], "the server has not said yes: nothing changes here");
    cx.update(|cx| assert!(world.workspace().read(cx).sidebar.asked.is_some_and(|asked| !asked.made), "the list of the tabs asked, and made no Manager"));
}

#[gpui_kit::test]
fn with_the_default_the_answer_of_yes_moves_no_pane_and_the_list_shows_the_tab_under_its_manager(cx: &mut TestAppContext) {
    let world = world(cx, 9650);
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell], "a helper is a tab of its own: nothing moved");
    assert_eq!(panes_of(cx, &world, 0), vec![world.lead], "and the Manager's tab holds its own pane only");
    assert_eq!(panes_of(cx, &world, 1), vec![world.codex]);
    assert_eq!(drawn(cx, &world, "side-nest-count-"), vec!["side-nest-count-0".to_string()], "the Manager's row says that it has a helper now");
    cx.update(|cx| assert!(world.workspace().read(cx).sidebar.asked.is_none(), "the add is done"));
}

#[gpui_kit::test]
fn the_answer_of_yes_puts_the_pane_beside_its_manager_and_the_manager_keeps_the_keyboard(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9460);
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(order(cx, &world), vec![world.lead, world.plain, world.shell], "the tab of the agent went into the Manager's");
    assert_eq!(panes_of(cx, &world, 0), vec![world.lead, world.codex], "to the right of it");
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        assert!(matches!(&ws.tabs[0].root, Node::Split { axis: Axis::Columns, .. }), "side by side");
        assert_eq!(ws.tabs[0].focused, world.lead, "the Manager keeps the keyboard");
        assert_eq!(ws.active, 0);
        assert!(ws.sidebar.asked.is_none(), "the add is done");
    });
    assert!(is_manager(cx, &world, world.lead));
    assert!(!is_manager(cx, &world, world.codex), "and the pane that was added is no Manager and has no mark of its own");
}

/// Whether the palette is open and its field has the keyboard.
fn palette_has_the_keyboard(cx: &mut TestAppContext, world: &World) -> bool {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().read(cx).palette.as_ref().is_some_and(|palette| palette.read(cx).focus_handle(cx).is_focused(window))
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_answer_of_yes_leaves_the_keyboard_in_the_palette_that_a_person_is_typing_in(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9660);
    drop_on(cx, &world, 1, 0, 0.5, true);
    // The search is opened while the answer of the server is on its way.
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| ws.toggle_palette(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    assert!(palette_has_the_keyboard(cx, &world), "the key does not open the palette with the keyboard in its field");
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(panes_of(cx, &world, 0), vec![world.lead, world.codex], "the pane stands beside its Manager all the same");
    assert!(palette_has_the_keyboard(cx, &world), "the pane that came beside its Manager took the keyboard from the palette");
}

#[gpui_kit::test]
fn a_second_agent_stands_under_the_first_that_stands_beside_the_manager(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9470);
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.codex, world.lead);
    // The list is now: the Manager's tab, `plain`, `shell`.
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.plain, world.lead);
    assert_eq!(order(cx, &world), vec![world.lead, world.shell]);
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        let Node::Split { axis: Axis::Columns, first, second, .. } = &ws.tabs[0].root else { panic!("the Manager has the left half: {:?}", ws.tabs[0].root) };
        assert!(matches!(**first, Node::Leaf(pane) if pane == world.lead));
        assert!(matches!(&**second, Node::Split { axis: Axis::Rows, .. }), "and the right half is a column of two");
        assert_eq!(ws.tabs[0].root.leaves(), vec![world.lead, world.codex, world.plain]);
    });
}

#[gpui_kit::test]
fn the_person_keeps_the_tab_in_front_when_another_tab_is_added(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9480);
    in_front(cx, &world, 2);
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.codex, world.lead);
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        assert_eq!(ws.tabs[ws.active].focused, world.plain, "the tab that was in front is in front still, one place higher");
    });
}

#[gpui_kit::test]
fn the_person_goes_with_the_tab_that_was_in_front_when_it_is_the_one_that_went(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9490);
    in_front(cx, &world, 1);
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.codex, world.lead);
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        assert_eq!(ws.active, 0, "the Manager's tab, where the agent is now");
        assert_eq!(ws.tabs[0].focused, world.lead);
    });
}

#[gpui_kit::test]
fn an_answer_to_another_door_moves_no_pane(cx: &mut TestAppContext) {
    let world = world(cx, 9500);
    // The pane's own menu (or the Sessions panel) asks: the add is made by `adopt_under`, with no mark of the list of the tabs.
    cx.update_window(world.handle(), |_, _, cx| world.workspace().update(cx, |ws, cx| ws.adopt_under(world.codex, world.lead, cx))).unwrap();
    assert_eq!(asking(cx, &world), Some((world.codex, world.lead)));
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell], "the pane stays a tab of its own, as it always did");
}

// A block of chosen tabs (`block_of`) carried onto a Manager: every agent of it is added, as the agent of one tab is (b4000).

/// The tabs at `a` and `b` are chosen together, as a Cmd-click chooses them: the one at `a` is the one in front of the choice.
fn choose_two(cx: &mut TestAppContext, world: &World, a: usize, b: usize) {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, _| {
            let (front, other) = (ws.tabs[a].id, ws.tabs[b].id);
            ws.chosen.toggle(other, front);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_block_of_agents_carried_onto_a_manager_is_added_under_it_one_after_the_other_as_one_tab_is(cx: &mut TestAppContext) {
    let world = world(cx, 9700);
    let lead = name_of(cx, &world, world.lead);
    choose_two(cx, &world, 1, 2);
    pick_up(cx, &world, 1);
    assert_eq!(drawn(cx, &world, "side-crown-"), vec!["side-crown-0".to_string()], "the Manager that could take them has the faint crown, as it has for one tab");
    let middle = at_row(cx, &world, 0, 0.5);
    glide(cx, &world, middle);
    assert_eq!(pill(cx, &world), slug(&format!("Hold to add to {lead}")), "before the hold the pill says to hold");
    widgets::advance_clock(HOLD);
    cx.update_window(world.handle(), |_, window, cx| window.render_frame(cx)).unwrap();
    assert_eq!(pill(cx, &world), slug(&format!("Add to {lead}")), "and after it, that a drop adds");
    assert_eq!(drawn(cx, &world, "side-crown-lit-"), vec!["side-crown-lit-0".to_string()], "the row of the Manager is the one that takes them");
    release(cx, &world, middle);
    assert_eq!(asking(cx, &world), Some((world.codex, world.lead)), "the first of them is asked for, and nothing moves yet");
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell]);
    // The server says that the first is under the Manager: the next of the block is asked for, and when it is under too there is nothing more to ask.
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(asking(cx, &world), Some((world.plain, world.lead)), "the answer for the first asks for the second");
    tell_parent(cx, &world, world.plain, world.lead);
    assert_eq!(asking(cx, &world), None, "and that is all of them");
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        assert_eq!(ws.session.parent_pane(world.codex), Some(world.lead));
        assert_eq!(ws.session.parent_pane(world.plain), Some(world.lead));
        assert!(ws.sidebar.asked.is_none(), "the add is done");
    });
}

#[gpui_kit::test]
fn a_block_added_where_helpers_open_beside_stands_beside_its_manager_in_the_order_of_the_list(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9710);
    choose_two(cx, &world, 1, 2);
    drop_on(cx, &world, 1, 0, 0.5, true);
    tell_parent(cx, &world, world.codex, world.lead);
    tell_parent(cx, &world, world.plain, world.lead);
    assert_eq!(order(cx, &world), vec![world.lead, world.shell], "both tabs went into the Manager's");
    assert_eq!(panes_of(cx, &world, 0), vec![world.lead, world.codex, world.plain], "as two added one after the other stand");
}

#[gpui_kit::test]
fn a_shell_in_a_block_that_is_added_stays_where_it_is_and_the_agent_of_the_block_joins(cx: &mut TestAppContext) {
    let world = world(cx, 9720);
    choose_two(cx, &world, 1, 3);
    drop_on(cx, &world, 1, 0, 0.5, true);
    assert_eq!(asking(cx, &world), Some((world.codex, world.lead)), "the agent of the block is asked for, and the shell is not");
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(asking(cx, &world), None, "a shell is no agent: nothing more is asked");
    cx.update(|cx| assert_eq!(world.workspace().read(cx).session.parent_pane(world.shell), None));
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell], "no tab moved");
}

#[gpui_kit::test]
fn a_block_held_over_an_agent_that_is_no_manager_only_moves_and_makes_no_manager(cx: &mut TestAppContext) {
    let world = world(cx, 9730);
    choose_two(cx, &world, 1, 3);
    drop_on(cx, &world, 1, 2, 0.5, true);
    assert!(!is_manager(cx, &world, world.plain), "no Manager is made for a block");
    assert_eq!(asking(cx, &world), None);
}

#[gpui_kit::test]
fn a_drop_after_the_hold_over_a_shell_says_it_is_not_an_agent_and_moves_nothing(cx: &mut TestAppContext) {
    let world = world(cx, 9510);
    drop_on(cx, &world, 1, 3, 0.5, true);
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell]);
    assert_eq!(asking(cx, &world), None);
    assert_eq!(note(cx, &world).as_deref(), Some("Not added: there is no agent in that tab"));
}

#[gpui_kit::test]
fn a_drop_after_the_hold_over_an_agent_makes_it_a_manager_and_asks_the_server_to_add(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9520);
    assert!(!is_manager(cx, &world, world.plain));
    drop_on(cx, &world, 1, 2, 0.5, true);
    assert!(is_manager(cx, &world, world.plain), "the mark is made");
    assert_eq!(asking(cx, &world), Some((world.codex, world.plain)));
    cx.update(|cx| assert!(world.workspace().read(cx).sidebar.asked.is_some_and(|asked| asked.made)));
    tell_parent(cx, &world, world.codex, world.plain);
    assert_eq!(panes_of(cx, &world, 1), vec![world.plain, world.codex], "and the pane stands beside it");
    assert!(is_manager(cx, &world, world.plain), "the mark stays");
}

#[gpui_kit::test]
fn a_drop_before_the_hold_over_an_agent_that_is_no_manager_only_moves_and_marks_nothing(cx: &mut TestAppContext) {
    let world = world(cx, 9530);
    // Mended for b3346: the pointer comes down from the tab's own place and the hole stays above the agent's row while the pointer is in its middle, so the drop goes where
    // the hole is (the tab's own place) and moves nothing; it marks nothing and asks nothing all the same.
    drop_on(cx, &world, 1, 2, 0.5, false);
    assert!(!is_manager(cx, &world, world.plain));
    assert_eq!(asking(cx, &world), None);
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell]);
}

#[gpui_kit::test]
fn a_drop_in_the_middle_of_an_agents_row_before_the_hold_goes_where_the_hole_stands(cx: &mut TestAppContext) {
    let world = world(cx, 9990);
    pick_up(cx, &world, 1);
    // On to the top edge of the shell's row, which opens the hole there, under the agent's row; and back up into the middle of the agent's row.
    let beyond = at_row(cx, &world, 3, 0.05);
    glide(cx, &world, beyond);
    settle(cx, &world);
    let middle = at_row(cx, &world, 2, 0.5);
    glide(cx, &world, middle);
    // The row does not move from under the pointer and the hole stays under it: the drop puts the tab there, and makes no Manager.
    release(cx, &world, middle);
    assert!(!is_manager(cx, &world, world.plain));
    assert_eq!(asking(cx, &world), None);
    assert_eq!(order(cx, &world), vec![world.lead, world.plain, world.codex, world.shell]);
}

#[gpui_kit::test]
fn a_make_that_would_be_a_circle_marks_nothing_and_says_so(cx: &mut TestAppContext) {
    let world = world(cx, 9540);
    // `plain` is under `codex` already, so `codex` cannot go under `plain`: it would be a circle.
    cx.update(|cx| world.workspace().read(cx).session.set_parent_for_test(world.plain, Some(world.codex)));
    open_helpers_of(cx, &world, world.codex);
    drop_on(cx, &world, 1, 2, 0.5, true);
    assert!(!is_manager(cx, &world, world.plain), "no Manager is made for an add that cannot be");
    assert_eq!(asking(cx, &world), None);
    let said = note(cx, &world).expect("the foot says why");
    assert!(said.starts_with("Not added: ") && said.contains(" is under "), "{said}");
}

#[gpui_kit::test]
fn a_make_over_an_agent_with_all_its_agents_marks_nothing_and_says_where_the_settings_are(cx: &mut TestAppContext) {
    let world = world(cx, 9550);
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        ws.session.set_parent_for_test(world.shell, Some(world.plain));
        // Mended to the new fact (fix94, t2: the cap counts the helpers AT WORK, in the window as at the server): the one pane under `plain` was
        // a plain shell, which counted as a live child and no longer takes a place. It is an agent that has said nothing yet now, which does.
        ws.panes[&world.shell].terminal.clone().update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
    });
    cx.update_window(world.handle(), |_, _, cx| world.workspace().update(cx, |ws, _| ws.config.orchestration.max_children = 1)).unwrap();
    drop_on(cx, &world, 1, 2, 0.5, true);
    assert!(!is_manager(cx, &world, world.plain));
    assert_eq!(asking(cx, &world), None);
    let said = note(cx, &world).expect("the foot says why");
    assert!(said.contains("1 agent already") && said.contains("Settings"), "{said}");
}

// The cap as the window counts it before a drop (fix94, t2): the window's tests of each side, a Manager full of helpers at work and one full of
// helpers that are done, in a file of their own.
#[path = "tab_hook_caps_tests.rs"]
mod caps;

#[gpui_kit::test]
fn a_manager_that_leads_agents_is_not_added_under_another_and_the_note_says_the_levels(cx: &mut TestAppContext) {
    let world = world(cx, 9560);
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        ws.session.set_manager(world.codex, true);
        ws.session.set_parent_for_test(world.shell, Some(world.codex));
    });
    drop_on(cx, &world, 1, 0, 0.5, true);
    assert_eq!(asking(cx, &world), None);
    let said = note(cx, &world).expect("the foot says why");
    assert!(said.contains("one level only"), "{said}");
}

#[gpui_kit::test]
fn a_refusal_that_comes_after_the_mark_and_names_a_reason_keeps_the_mark_and_says_the_reason(cx: &mut TestAppContext) {
    let world = world(cx, 9570);
    drop_on(cx, &world, 1, 2, 0.5, true);
    assert!(is_manager(cx, &world, world.plain));
    crate::asked::record_refusal(world.plain, "max_children (6) reached: already started 6");
    tell_refused(cx, &world, world.plain);
    crate::asked::clear_refusal(world.plain);
    assert!(is_manager(cx, &world, world.plain), "a reason can be named, so the mark stays: the person made a Manager on purpose");
    let said = note(cx, &world).expect("the foot says why");
    assert!(said.starts_with("Not added to ") && said.contains("6 agents already"), "{said}");
    cx.update(|cx| assert!(world.workspace().read(cx).sidebar.asked.is_none()));
}

#[gpui_kit::test]
fn a_refusal_that_comes_after_the_mark_and_names_no_reason_takes_the_mark_away_again(cx: &mut TestAppContext) {
    let world = world(cx, 9580);
    drop_on(cx, &world, 1, 2, 0.5, true);
    assert!(is_manager(cx, &world, world.plain));
    crate::asked::clear_refusal(world.plain);
    tell_refused(cx, &world, world.plain);
    assert!(!is_manager(cx, &world, world.plain), "no reason to show for the mark: it is not left behind");
    let said = note(cx, &world).expect("the foot says so");
    assert!(said.starts_with("Not added to ") && said.ends_with("no Manager again"), "{said}");
}

#[gpui_kit::test]
fn a_refusal_of_an_add_that_marked_nothing_leaves_the_marks_as_they_are(cx: &mut TestAppContext) {
    let world = world(cx, 9590);
    drop_on(cx, &world, 1, 0, 0.5, true);
    crate::asked::clear_refusal(world.lead);
    tell_refused(cx, &world, world.lead);
    assert!(is_manager(cx, &world, world.lead), "a Manager that was a Manager before the drop is not unmade by a refusal");
}

// The line of the menu of a tab: the way of the keyboard to the same add.

/// The menu of the tab at `ix` is opened where a right click would open it, and the places of its lines are read.
fn menu_of(cx: &mut TestAppContext, world: &World, ix: usize) -> std::collections::BTreeMap<String, [f32; 4]> {
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| {
            let tab = ws.tabs[ix].id;
            ws.open_tab_menu(tab, point(200.0, 120.0), window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    super::super::popover_kit::spots(cx, world.handle(), "tab-menu-")
}

#[gpui_kit::test]
fn the_menu_of_an_agents_tab_has_the_line_between_mark_agent_and_pin_tab(cx: &mut TestAppContext) {
    let world = world(cx, 9600);
    let lines = menu_of(cx, &world, 1);
    let (mark, adopt, pin) = (lines.get("tab-menu-mark"), lines.get("tab-menu-adopt"), lines.get("tab-menu-pin"));
    let (Some(mark), Some(adopt), Some(pin)) = (mark, adopt, pin) else { panic!("the lines of the menu: {:?}", lines.keys().collect::<Vec<_>>()) };
    assert!(mark[1] < adopt[1] && adopt[1] < pin[1], "after Mark agent and before Pin tab: {mark:?} {adopt:?} {pin:?}");
    assert!(adopt[3] >= 24.0, "a line of a menu is as high as a control: {adopt:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_manager_a_shell_or_a_list_with_no_manager_has_no_such_line(cx: &mut TestAppContext) {
    let world = world(cx, 9610);
    // The only Manager has none to go under, and a shell has no agent to add.
    assert!(!menu_of(cx, &world, 0).contains_key("tab-menu-adopt"), "the Manager's own tab");
    assert!(!menu_of(cx, &world, 3).contains_key("tab-menu-adopt"), "a shell's tab");
    // With the mark taken away there is no Manager at all.
    cx.update(|cx| world.workspace().read(cx).session.set_manager(world.lead, false));
    assert!(!menu_of(cx, &world, 1).contains_key("tab-menu-adopt"), "no Manager to add it to");
}

#[gpui_kit::test]
fn the_menu_of_a_tab_whose_agent_is_under_the_only_manager_has_no_such_line(cx: &mut TestAppContext) {
    let world = world(cx, 9620);
    cx.update(|cx| world.workspace().read(cx).session.set_parent_for_test(world.codex, Some(world.lead)));
    open_helpers_of(cx, &world, world.lead);
    assert!(!menu_of(cx, &world, 1).contains_key("tab-menu-adopt"), "it is under the only Manager already");
}

#[gpui_kit::test]
fn the_line_opens_the_list_of_managers_and_the_first_key_adds_the_agent_beside_its_manager(cx: &mut TestAppContext) {
    let world = beside_world(cx, 9630);
    menu_of(cx, &world, 1);
    super::super::popover_kit::click(cx, world.handle(), "tab-menu-", "tab-menu-adopt");
    cx.update(|cx| {
        let ws = world.workspace().read(cx);
        assert!(matches!(ws.pick.as_ref().map(|pick| &pick.send), Some(Send::Adopt(pane)) if *pane == world.codex), "the list of Managers is open");
        assert_eq!(ws.pick.as_ref().map(|pick| pick.choices.len()), Some(1), "one Manager to pick");
        assert!(ws.sidebar.menu.is_none(), "the menu is closed");
    });
    cx.update_window(world.handle(), |_, window, cx| {
        window.render_frame(cx);
        window.press("1", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(asking(cx, &world), Some((world.codex, world.lead)), "key 1 picks the first Manager");
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(panes_of(cx, &world, 0), vec![world.lead, world.codex], "and the pane stands beside it, as after a drop");
    cx.update(|cx| assert_eq!(world.workspace().read(cx).tabs[0].focused, world.lead));
}

#[gpui_kit::test]
fn a_list_that_is_closed_with_none_picked_leaves_nothing_that_moves_a_pane(cx: &mut TestAppContext) {
    let world = world(cx, 9640);
    menu_of(cx, &world, 1);
    super::super::popover_kit::click(cx, world.handle(), "tab-menu-", "tab-menu-adopt");
    cx.update_window(world.handle(), |_, window, cx| {
        world.workspace().update(cx, |ws, cx| ws.close_pick(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.update(|cx| assert!(world.workspace().read(cx).sidebar.asked.is_none(), "the wish of the line went with the list"));
    // The pane's own list adds it later: that door never moved a pane.
    cx.update_window(world.handle(), |_, _, cx| world.workspace().update(cx, |ws, cx| ws.adopt_under(world.codex, world.lead, cx))).unwrap();
    tell_parent(cx, &world, world.codex, world.lead);
    assert_eq!(order(cx, &world), vec![world.lead, world.codex, world.plain, world.shell]);
}
