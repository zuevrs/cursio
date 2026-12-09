//! The window's side of the arranging verbs that came after the first seven (`arrange.rs`: `pane equalize`, `pane park`, `pane float`, `pane focus` with a way, `tab move`, `tab pin`, `tab unpin` and `tab reopen`): what each does to the
//! tabs, what it answers, who it leaves the keyboard with and which door it leaves shut. The first seven are in `arrange_window_tests.rs`. GPUI's test window; the panes are stand-ins that the server does not know, and the work is
//! handed to the window as the server hands it (`arrange_outcome`). What an answer says is asked of `pane_arrange::says`, where the command line has its words from, so that a test reads that the right thing was said and not how it was worded.
//! The tabs are along the top where a test moves or pins one (the list at the side orders its rows by project, which is the keys' own business and has its tests).

use super::float_window_tests::{open, run};
use super::*;
use crate::config::TabsLayout;
use crate::pane_arrange::says;
use crate::wire::{Arrange, Edge, Outcome, REFUSED, Toward, ZoomTo};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const A: PaneId = 8601;
const B: PaneId = 8602;
const C: PaneId = 8603;
const D: PaneId = 8604;
const E: PaneId = 8605;
const F: PaneId = 8606;

/// A pane that is in no tab of the window.
const NOWHERE: PaneId = 8699;

fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, what: Arrange) -> Outcome {
    run(cx, handle, view, |ws, window, cx| ws.arrange_outcome(&what, None, window, cx))
}

fn read<T>(cx: &mut TestAppContext, view: &Entity<Workspace>, look: impl FnOnce(&Workspace) -> T) -> T {
    cx.update(|cx| look(view.read(cx)))
}

/// The words of an answer that said something, and a failure for one that was held back.
fn said(outcome: Outcome) -> String {
    match outcome {
        Outcome::Done { said } => said.unwrap_or_default(),
        other => panic!("it was not done: {other:?}"),
    }
}

/// The words of an answer that held the work back, a rule of the person's (`refused:`) or the layout.
fn held_back(outcome: Outcome) -> String {
    match outcome {
        Outcome::Refused { why } => why,
        other => panic!("it was not held back: {other:?}"),
    }
}

/// The tiles of each tab, in the order of the tabs.
fn tabs_of(ws: &Workspace) -> Vec<Vec<PaneId>> {
    ws.tabs.iter().map(|tab| tab.root.leaves()).collect()
}

/// The tabs along the top, as a strip has them: a tab moves a place along it.
fn along_the_top(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    run(cx, handle, view, |ws, _, _| ws.config.tabs = TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn equalize_gives_every_divider_of_the_tab_an_even_share_and_the_person_stays_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C], &[D, E]]);
    // Dividers that a hand placed, far from even, in the tab in front and in the one behind it.
    run(cx, handle, &view, |ws, _, _| {
        ws.tabs[0].root.set_ratio(&[], 0.8);
        ws.tabs[0].root.set_ratio(&[true], 0.2);
        ws.tabs[1].root.set_ratio(&[], 0.9);
    });
    // The verb is about the tab that holds the pane, whichever of its panes names it.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Equalize { pane: C })), says::panes_equalized(C));
    let (outer, inner, behind, front, focused) =
        read(cx, &view, |ws| (ws.tabs[0].root.ratio_at(&[]), ws.tabs[0].root.ratio_at(&[true]), ws.tabs[1].root.ratio_at(&[]), ws.active, ws.tabs[0].focused));
    assert!((outer.expect("a split") - 1.0 / 3.0).abs() < 0.01, "one of three panes in a row has a third of it: {outer:?}");
    assert!((inner.expect("a split") - 0.5).abs() < 0.01, "the other two have half of the rest each: {inner:?}");
    assert_eq!(behind, Some(0.9), "the tab behind is not the one that was asked about");
    assert_eq!((front, focused), (0, A), "nothing moved the person");
    // A tab behind is the tab's own business, and the person stays in the tab in front.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Equalize { pane: E })), says::panes_equalized(E));
    let (behind, front) = read(cx, &view, |ws| (ws.tabs[1].root.ratio_at(&[]), ws.active));
    assert!((behind.expect("a split") - 0.5).abs() < 0.01, "{behind:?}");
    assert_eq!(front, 0);
}

#[gpui_kit::test]
fn equalize_leaves_a_float_as_it_is_and_has_nothing_to_do_for_a_tab_with_one_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C], &[D]]);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(C, window, cx)));
    run(cx, handle, &view, |ws, _, _| ws.tabs[0].root.set_ratio(&[], 0.7));
    assert_eq!(said(ask(cx, handle, &view, Arrange::Equalize { pane: A })), says::panes_equalized(A));
    let (ratio, floats, tiles) = read(cx, &view, |ws| (ws.tabs[0].root.ratio_at(&[]), ws.float.get(ws.tabs[0].id, C).is_some(), ws.tabs[0].root.leaves()));
    assert!((ratio.expect("a split") - 0.5).abs() < 0.01, "the two that are tiled have half each: {ratio:?}");
    assert!(floats, "a float is in no split and is still a float");
    assert_eq!(tiles, vec![A, B]);
    // A tab with one pane has no divider: the verb says so and changes nothing.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Equalize { pane: D })), says::nothing_to_equalize(D));
    assert_eq!(read(cx, &view, tabs_of), vec![vec![A, B], vec![D]]);
}

#[gpui_kit::test]
fn a_pane_that_is_parked_leaves_its_tab_and_keeps_its_program_and_the_person_stays_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B], &[C]]);
    assert_eq!(said(ask(cx, handle, &view, Arrange::Park { pane: B })), says::is_parked(B));
    let (tiles, parked, held, focused, front) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.is_parked(B), ws.panes.contains_key(&B), ws.tabs[0].focused, ws.active));
    assert_eq!(tiles, vec![A], "its split closes up");
    assert!(parked && held, "the pane is among the parked ones and the window still holds it, with its program");
    assert_eq!((focused, front), (A, 0), "the keyboard and the tab in front stay");
    // A pane that is parked is parked already.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Park { pane: B })), says::parked_already(B));
    // A pane that is alone in its tab takes the tab with it, as the window's own Park pane does, and the tab in front stays in front.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Park { pane: C })), says::is_parked(C));
    let (tabs, front, parked) = read(cx, &view, |ws| (tabs_of(ws), ws.active, ws.is_parked(C)));
    assert_eq!((tabs, front, parked), (vec![vec![A]], 0, true));
}

#[gpui_kit::test]
fn a_parked_pane_that_had_the_keyboard_leaves_it_with_its_neighbour_and_a_float_that_is_parked_stops_floating(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C]]);
    // A float is in no split: parking it ends its floating and leaves the split as it was.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(C, window, cx)));
    assert_eq!(said(ask(cx, handle, &view, Arrange::Park { pane: C })), says::is_parked(C));
    let (tiles, no_floats, parked) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.float.is_empty(), ws.is_parked(C)));
    assert_eq!((tiles, no_floats, parked), (vec![A, B], true, true));
    // The pane that has the keyboard is parked: the keyboard is left where the park put it, in the pane that was after it.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Park { pane: A })), says::is_parked(A));
    assert_eq!(read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.tabs[0].focused)), (vec![B], B));
}

#[gpui_kit::test]
fn a_pane_floats_over_its_tab_and_goes_back_into_the_split_and_the_keyboard_stays_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C], &[D, E, F]]);
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: B, on: Some(true) })), says::is_floating(B));
    let (tiles, floats, focused, front) = read(cx, &view, |ws| {
        let tab = &ws.tabs[0];
        (tab.root.leaves(), ws.float.get(tab.id, B).is_some(), tab.focused, ws.active)
    });
    assert_eq!(tiles, vec![A, C], "the tiles share the room that the float left");
    assert!(floats, "the pane floats");
    assert_eq!((focused, front), (A, 0), "the keyboard and the tab in front stay");
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: B, on: Some(true) })), says::floats_already(B));
    // Left to say which way, the verb does the other one of what the pane is now: a float goes back into the split.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: B, on: None })), says::is_docked(B));
    let (mut tiles, floating, focused) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), !ws.float.is_empty(), ws.tabs[0].focused));
    tiles.sort();
    assert_eq!((tiles, floating, focused), (vec![A, B, C], false, A));
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: B, on: Some(false) })), says::is_tiled_already(B));
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: B, on: None })), says::is_floating(B));
    // A tab behind is the tab's own business: the pane floats there, and the person stays in the tab in front with the keyboard where it was.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: E, on: Some(true) })), says::is_floating(E));
    let (behind, floats, front, focused) = read(cx, &view, |ws| (ws.tabs[1].root.leaves(), ws.float.get(ws.tabs[1].id, E).is_some(), ws.active, ws.tabs[0].focused));
    assert_eq!((behind, floats, front, focused), (vec![D, F], true, 0, A));
}

#[gpui_kit::test]
fn a_tab_keeps_one_pane_in_its_split_and_three_floats_at_most_and_the_verb_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C, D, E], &[F]]);
    // The one pane of a tab stays in its split.
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::Float { pane: F, on: Some(true) })), says::cannot_float(F));
    assert_eq!(read(cx, &view, |ws| (tabs_of(ws), ws.active)), (vec![vec![A, B, C, D, E], vec![F]], 0));
    for pane in [B, C, D] {
        assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane, on: Some(true) })), says::is_floating(pane));
    }
    // The fourth does not come out, and the pane is where it was.
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::Float { pane: E, on: Some(true) })), says::cannot_float(E));
    let (tiles, floats) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.float.of(ws.tabs[0].id).len()));
    assert_eq!((tiles, floats), (vec![A, E], 3));
    // A float that goes back makes room for the next to come out.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: B, on: Some(false) })), says::is_docked(B));
    assert_eq!(said(ask(cx, handle, &view, Arrange::Float { pane: E, on: Some(true) })), says::is_floating(E));
}

#[gpui_kit::test]
fn focus_with_a_way_goes_to_the_next_or_the_previous_pane_and_brings_its_tab_to_the_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C], &[D, E]]);
    // After a pane in the order that the keys step through, and before it, round the end of the tab.
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: A, toward: Toward::Next })), says::has_the_keyboard(B));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].focused), B);
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: A, toward: Toward::Previous })), says::has_the_keyboard(C));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].focused), C);
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: C, toward: Toward::Next })), says::has_the_keyboard(A));
    // It is a person's command, so it moves their view: a pane of the tab behind brings that tab to the front.
    assert_eq!(read(cx, &view, |ws| ws.active), 0);
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: D, toward: Toward::Next })), says::has_the_keyboard(E));
    assert_eq!(read(cx, &view, |ws| (ws.active, ws.tabs[1].focused)), (1, E));
}

#[gpui_kit::test]
fn focus_toward_a_side_goes_to_the_pane_that_lies_there_and_says_where_none_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: A, toward: Toward::Side(Edge::Right) })), says::has_the_keyboard(B));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].focused), B);
    // No pane lies beyond the last one of a row, or above it: nothing moves.
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::FocusToward { pane: B, toward: Toward::Side(Edge::Right) })), says::no_pane_lies_there(B, Edge::Right));
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::FocusToward { pane: B, toward: Toward::Side(Edge::Up) })), says::no_pane_lies_there(B, Edge::Up));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].focused), B);
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: B, toward: Toward::Side(Edge::Left) })), says::has_the_keyboard(A));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].focused), A);
}

#[gpui_kit::test]
fn focus_with_a_way_has_nowhere_to_go_from_a_pane_that_stands_alone_or_is_hidden_by_a_zoom_and_steps_through_the_floats(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B, C], &[D]]);
    // A pane alone in its tab has no other to go to.
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::FocusToward { pane: D, toward: Toward::Next })), says::no_other_pane_to_go_to(D));
    assert_eq!(read(cx, &view, |ws| (ws.active, ws.tabs[1].focused)), (0, D), "the person was not moved");
    // A tab that is zoomed shows one pane: no other is stepped to, and no side has a neighbour.
    assert_eq!(said(ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::On })), says::is_zoomed(A));
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::FocusToward { pane: B, toward: Toward::Next })), says::not_among_the_panes_to_step_to(B));
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::FocusToward { pane: A, toward: Toward::Side(Edge::Right) })), says::no_pane_lies_there(A, Edge::Right));
    assert_eq!(said(ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::Off })), says::back_among_the_panes(A));
    // The floats come after the tiles in the order of the keys, and a float's own sides lead to the pane it floats over.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(C, window, cx)));
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: B, toward: Toward::Next })), says::has_the_keyboard(C));
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: C, toward: Toward::Next })), says::has_the_keyboard(A));
    let owner = read(cx, &view, |ws| {
        let tab = &ws.tabs[0];
        ws.float.owner(tab, ws.float.get(tab.id, C).expect("the pane floats"))
    });
    assert_eq!(said(ask(cx, handle, &view, Arrange::FocusToward { pane: C, toward: Toward::Side(Edge::Left) })), says::has_the_keyboard(owner));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].focused), owner);
}

#[gpui_kit::test]
fn a_tab_goes_a_place_along_the_strip_and_the_tab_in_front_stays_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A], &[B], &[C]]);
    along_the_top(cx, handle, &view);
    // The tab in front moves, and is still in front where it went.
    assert_eq!(said(ask(cx, handle, &view, Arrange::MoveTab { pane: A, edge: Edge::Right })), says::tab_moved(A, false));
    assert_eq!(read(cx, &view, |ws| (tabs_of(ws), ws.tabs[ws.active].root.leaves())), (vec![vec![B], vec![A], vec![C]], vec![A]));
    // At the end of its row a tab stays and the words say so, whichever of the two words for the way was used.
    assert_eq!(said(ask(cx, handle, &view, Arrange::MoveTab { pane: C, edge: Edge::Down })), says::tab_stays(C, false));
    assert_eq!(said(ask(cx, handle, &view, Arrange::MoveTab { pane: B, edge: Edge::Up })), says::tab_stays(B, true));
    assert_eq!(read(cx, &view, tabs_of), vec![vec![B], vec![A], vec![C]], "nothing moved");
    // Another tab than the one in front moves, and the person stays in theirs.
    assert_eq!(said(ask(cx, handle, &view, Arrange::MoveTab { pane: C, edge: Edge::Left })), says::tab_moved(C, true));
    assert_eq!(read(cx, &view, |ws| (tabs_of(ws), ws.tabs[ws.active].root.leaves())), (vec![vec![B], vec![C], vec![A]], vec![A]));
}

#[gpui_kit::test]
fn a_tab_is_pinned_before_the_others_and_a_tab_that_is_not_pinned_does_not_pass_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A], &[B], &[C]]);
    along_the_top(cx, handle, &view);
    assert_eq!(said(ask(cx, handle, &view, Arrange::PinTab { pane: C, on: true })), says::pin_is_now(C, true));
    let (order, pinned, front) = read(cx, &view, |ws| (tabs_of(ws), ws.tabs.iter().map(|tab| tab.pinned).collect::<Vec<_>>(), ws.tabs[ws.active].root.leaves()));
    assert_eq!(order, vec![vec![C], vec![A], vec![B]], "a pinned tab stands before the others");
    assert_eq!(pinned, vec![true, false, false]);
    assert_eq!(front, vec![A], "the tab in front stays in front");
    assert_eq!(said(ask(cx, handle, &view, Arrange::PinTab { pane: C, on: true })), says::pin_is_so_already(C, true));
    // A tab that is not pinned stays behind the pinned ones.
    assert_eq!(said(ask(cx, handle, &view, Arrange::MoveTab { pane: A, edge: Edge::Left })), says::tab_stays(A, true));
    assert_eq!(read(cx, &view, tabs_of), vec![vec![C], vec![A], vec![B]]);
}

#[gpui_kit::test]
fn a_pin_is_taken_off_where_the_person_did_not_ask_to_be_asked_and_stays_where_they_did(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A], &[B]]);
    along_the_top(cx, handle, &view);
    assert_eq!(said(ask(cx, handle, &view, Arrange::PinTab { pane: B, on: true })), says::pin_is_now(B, true));
    // Where the person asked to be asked before a pin is taken off, a command that was typed puts no question to them: the pin stays and the words say whose rule held it.
    run(cx, handle, &view, |ws, _, _| ws.config.ask_before_unpin = true);
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::PinTab { pane: B, on: false })), format!("{REFUSED}{}", says::UNPIN_IS_ASKED_FIRST));
    assert_eq!(read(cx, &view, |ws| (tabs_of(ws), ws.tabs[0].pinned)), (vec![vec![B], vec![A]], true));
    // A tab that is pinned is pinned already, and one that is not is not.
    assert_eq!(said(ask(cx, handle, &view, Arrange::PinTab { pane: A, on: false })), says::pin_is_so_already(A, false));
    run(cx, handle, &view, |ws, _, _| ws.config.ask_before_unpin = false);
    assert_eq!(said(ask(cx, handle, &view, Arrange::PinTab { pane: B, on: false })), says::pin_is_now(B, false));
    assert_eq!(read(cx, &view, |ws| ws.tabs.iter().filter(|tab| tab.pinned).count()), 0);
    assert_eq!(said(ask(cx, handle, &view, Arrange::PinTab { pane: B, on: false })), says::pin_is_so_already(B, false));
}

// MENDED to the new fact, in the setup and not in the code: the folder of a closed tab is looked at when the tab is MADE again. A tab whose programs the server still keeps (`closed_kept`)
// comes back with those programs, whatever its folder, so its second half turns the keeping off and the tab is made again, which is where the folder is asked after.
#[gpui_kit::test]
fn a_tab_that_was_closed_comes_back_behind_the_tab_in_front_and_one_whose_folder_is_gone_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A], &[B]]);
    // The folder that a tab stands in is one that is there: a tab whose folder is gone is not brought back (`reopen_closed_tab`).
    run(cx, handle, &view, |ws, _, cx| {
        ws.panes[&A].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::env::temp_dir()));
        ws.active = 1;
    });
    assert_eq!(ask(cx, handle, &view, Arrange::ReopenTab), Outcome::Absent, "no tab was closed in this window, and the next window is asked");
    run(cx, handle, &view, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(read(cx, &view, |ws| (tabs_of(ws), ws.closed.len())), (vec![vec![B]], 1));
    assert_eq!(said(ask(cx, handle, &view, Arrange::ReopenTab)), says::THE_CLOSED_TAB_COMES_BACK);
    let (count, names, front) = read(cx, &view, |ws| (ws.tabs.len(), ws.tabs.iter().map(|tab| tab.name.clone()).collect::<Vec<_>>(), ws.tabs[ws.active].root.leaves()));
    assert_eq!(count, 2, "the tab is back");
    assert!(names.contains(&Some("tab 0".to_string())), "with the name it had: {names:?}");
    assert_eq!(front, vec![B], "and the tab in front stays in front");
    assert_eq!(ask(cx, handle, &view, Arrange::ReopenTab), Outcome::Absent, "the record of the tab was used up");
    // A tab whose folder is gone is not made in a place that is not there: the window says why in a note of its own and the verb says that no tab came back.
    run(cx, handle, &view, |ws, _, cx| {
        ws.panes[&B].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::env::temp_dir().join("arrange-reopen-no-such-folder-8602")));
    });
    run(cx, handle, &view, |ws, window, cx| {
        ws.config.closed_tab_keep_secs = 0;
        let front = ws.active;
        ws.request_close_tab(front, window, cx);
    });
    let before = read(cx, &view, |ws| ws.tabs.len());
    assert_eq!(held_back(ask(cx, handle, &view, Arrange::ReopenTab)), says::THE_CLOSED_TAB_COULD_NOT_COME_BACK);
    assert_eq!(read(cx, &view, |ws| ws.tabs.len()), before, "no tab was made");
}

#[gpui_kit::test]
fn a_pane_that_no_tab_holds_is_not_this_windows_to_arrange_and_the_next_window_is_asked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    for what in [
        Arrange::Equalize { pane: NOWHERE },
        Arrange::Park { pane: NOWHERE },
        Arrange::Float { pane: NOWHERE, on: None },
        Arrange::MoveTab { pane: NOWHERE, edge: Edge::Right },
        Arrange::PinTab { pane: NOWHERE, on: true },
        Arrange::FocusToward { pane: NOWHERE, toward: Toward::Next },
        // This window closed no tab, so it has none to bring back either.
        Arrange::ReopenTab,
    ] {
        assert_eq!(ask(cx, handle, &view, what.clone()), Outcome::Absent, "{what:?}");
    }
    assert_eq!(read(cx, &view, |ws| (tabs_of(ws), ws.active, ws.tabs[0].focused)), (vec![vec![A, B]], 0, A), "nothing changed");
}
