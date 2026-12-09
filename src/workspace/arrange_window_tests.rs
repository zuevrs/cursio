//! The window's side of arranging panes from outside (`arrange.rs`): what each piece of work does to the tabs, what it answers, and that it leaves the person where they were. GPUI's test window; the panes are stand-ins that
//! the server does not know, and the work is handed to the window as the server hands it (`arrange_outcome`, with the new pane of a split where the server gives one).

use super::door_tests::pane_info;
use super::split_motion_window_tests::{A, B, C, open};
use super::*;
use crate::wire::{Arrange, Edge, Goes, Outcome, Resizing, ZoomTo};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane that a split made, which the server started.
const NEW: PaneId = 120;

fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, what: Arrange, new: Option<PaneInfo>) -> Outcome {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let outcome = ws.arrange_outcome(&what, new.as_ref(), window, cx);
            if let Some(info) = &new {
                ws.session.unregister(info.id);
            }
            outcome
        })
    })
    .expect("the window is open")
}

fn read<T>(cx: &mut TestAppContext, view: &Entity<Workspace>, look: impl FnOnce(&Workspace) -> T) -> T {
    cx.update(|cx| look(view.read(cx)))
}

fn allow_focus(cx: &mut TestAppContext, view: &Entity<Workspace>, allowed: bool) {
    cx.update(|cx| view.update(cx, |ws, _| ws.config.agents_may_focus = allowed));
}

fn split_of(pane: PaneId, edge: Edge, share: Option<u32>) -> Arrange {
    Arrange::Split { pane, edge, input: None, name: None, cwd: None, share }
}

/// The words of an answer that said something, and none for one that did not.
fn said(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Done { said } => said.clone().unwrap_or_default(),
        other => panic!("it was not done: {other:?}"),
    }
}

fn why(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Refused { why } => why.clone(),
        other => panic!("it was not refused: {other:?}"),
    }
}

#[gpui_kit::test]
fn a_pane_with_room_is_split_where_the_edge_says_and_the_keyboard_and_the_tab_in_front_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A], &[B]]);
    let what = split_of(A, Edge::Right, Some(30));
    // The room is asked first and nothing is made for the question.
    assert_eq!(ask(cx, handle, &view, what.clone(), None), Outcome::Done { said: None });
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].root.leaves()), vec![A]);
    // The pane that the server started is put where the split says.
    assert_eq!(ask(cx, handle, &view, what, Some(pane_info(NEW))), Outcome::Done { said: None });
    let (leaves, focused, active, ratio, held) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.tabs[0].focused, ws.active, ws.tabs[0].root.ratio_at(&[]), ws.panes.contains_key(&NEW)));
    assert_eq!(leaves, vec![A, NEW], "the new pane stands at the right of the pane it was split from");
    assert_eq!((focused, active), (A, 0), "the keyboard stays where the person had it");
    assert!((ratio.expect("a split") - 0.7).abs() < 0.001, "the new pane has 30 per cent: {ratio:?}");
    assert!(held, "the window holds the pane");
}

#[gpui_kit::test]
fn a_pane_split_above_stands_first_and_has_a_half_where_no_share_is_said(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    ask(cx, handle, &view, split_of(A, Edge::Up, None), Some(pane_info(NEW)));
    let (root, ratio) = read(cx, &view, |ws| (ws.tabs[0].root.clone(), ws.tabs[0].root.ratio_at(&[])));
    assert_eq!(root.leaves(), vec![NEW, A]);
    assert!((ratio.expect("a split") - 0.5).abs() < 0.001, "a half where no share is said");
}

#[gpui_kit::test]
fn a_pane_that_has_no_room_for_the_share_is_not_split_and_the_words_say_why(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    // Ninety-five per cent of a pane leaves the old one five per cent: under the least a pane keeps, whatever the window's size.
    let refused = why(&ask(cx, handle, &view, split_of(A, Edge::Right, Some(95)), None));
    assert!(refused.starts_with("no room to split pane"), "{refused}");
    assert!(!refused.starts_with("refused:"), "no room is a fact of the layout and not a rule: {refused}");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].root.leaves()), vec![A], "nothing changed");
}

#[gpui_kit::test]
fn a_split_of_a_zoomed_tab_keeps_the_zoom_and_says_that_the_new_pane_waits_behind_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    cx.update(|cx| view.update(cx, |ws, _| ws.tabs[0].zoomed = Some(A)));
    let what = split_of(B, Edge::Down, None);
    let words = said(&ask(cx, handle, &view, what.clone(), None));
    assert!(words.contains("zoomed on pane") && words.contains(&A.to_string()), "{words}");
    ask(cx, handle, &view, what, Some(pane_info(NEW)));
    let (leaves, zoomed, focused) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.tabs[0].zoomed, ws.tabs[0].focused));
    assert_eq!(leaves, vec![A, B, NEW]);
    assert_eq!((zoomed, focused), (Some(A), A), "the zoom and the keyboard are as they were");
}

#[gpui_kit::test]
fn a_split_whose_pane_has_gone_leaves_a_pane_that_stands_as_any_pane_started_from_outside(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    ask(cx, handle, &view, split_of(999, Edge::Right, None), Some(pane_info(NEW)));
    let (tabs, active, behind) = read(cx, &view, |ws| (ws.tabs.len(), ws.active, ws.tabs.last().map(|tab| tab.root.leaves())));
    assert_eq!((tabs, active), (2, 0), "a tab behind the one in front");
    assert_eq!(behind, Some(vec![NEW]));
}

#[gpui_kit::test]
fn a_pane_in_no_tab_of_the_window_is_not_arranged_by_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    for what in [
        split_of(999, Edge::Right, None),
        Arrange::Focus { pane: 999 },
        Arrange::Zoom { pane: 999, to: ZoomTo::On },
        Arrange::Move { pane: 999, goes: Goes::Alone },
        Arrange::Swap { pane: 999, with: A },
        Arrange::Resize { pane: 999, size: Resizing::Step { toward: Edge::Right, steps: 1 } },
        Arrange::RenameTab { pane: 999, name: Some("x".into()) },
    ] {
        assert_eq!(ask(cx, handle, &view, what.clone(), None), Outcome::Absent, "{what:?}");
    }
}

#[gpui_kit::test]
fn focus_goes_to_the_pane_where_agents_may_move_the_focus_and_asks_the_person_where_they_may_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A], &[B]]);
    allow_focus(cx, &view, false);
    let words = said(&ask(cx, handle, &view, Arrange::Focus { pane: B }, None));
    assert!(words.contains("the person was asked") && words.contains("agents_may_focus"), "{words}");
    let (active, behind_focus) = read(cx, &view, |ws| (ws.active, ws.tabs[1].focused));
    assert_eq!((active, behind_focus), (0, B), "the tab stays behind, and the pane is the one it has the keyboard in");
    // A pane of the tab in front, where the keyboard stays.
    let words = said(&ask(cx, handle, &view, Arrange::Focus { pane: A }, None));
    assert!(words.contains("keyboard stays"), "{words}");
    allow_focus(cx, &view, true);
    let words = said(&ask(cx, handle, &view, Arrange::Focus { pane: B }, None));
    assert!(words.contains("has the keyboard"), "{words}");
    assert_eq!(read(cx, &view, |ws| ws.active), 1, "the tab came to the front");
}

#[gpui_kit::test]
fn a_zoom_that_would_hide_the_pane_with_the_keyboard_goes_only_where_agents_may_move_the_focus(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B], &[C, 104]]);
    allow_focus(cx, &view, false);
    let refused = why(&ask(cx, handle, &view, Arrange::Zoom { pane: B, to: ZoomTo::On }, None));
    assert!(refused.starts_with("refused:") && refused.contains("agents_may_focus"), "{refused}");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].zoomed), None, "nothing changed");
    // The pane that has the keyboard is zoomed, and put back, by anyone.
    assert!(said(&ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::On }, None)).contains("is zoomed"));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].zoomed), Some(A));
    assert!(said(&ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::On }, None)).contains("already"));
    assert!(said(&ask(cx, handle, &view, Arrange::Zoom { pane: B, to: ZoomTo::Off }, None)).contains("not zoomed"));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].zoomed), Some(A), "putting back a pane that is not the zoomed one leaves the zoom alone");
    assert!(said(&ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::Toggle }, None)).contains("back among"));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].zoomed), None);
    // A tab behind is the tab's own business: it is zoomed there, and the person stays in the tab in front.
    assert!(said(&ask(cx, handle, &view, Arrange::Zoom { pane: C, to: ZoomTo::On }, None)).contains("is zoomed"));
    assert_eq!(read(cx, &view, |ws| (ws.tabs[1].zoomed, ws.active)), (Some(C), 0));
    // Where agents may move the focus, the zoom of another pane takes the keyboard with it.
    allow_focus(cx, &view, true);
    ask(cx, handle, &view, Arrange::Zoom { pane: B, to: ZoomTo::On }, None);
    assert_eq!(read(cx, &view, |ws| (ws.tabs[0].zoomed, ws.tabs[0].focused)), (Some(B), B));
}

#[gpui_kit::test]
fn the_only_pane_of_a_tab_has_all_of_it_already_and_is_not_zoomed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let words = why(&ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::On }, None));
    assert!(words.contains("only pane"), "{words}");
    assert!(said(&ask(cx, handle, &view, Arrange::Zoom { pane: A, to: ZoomTo::Off }, None)).contains("not zoomed"));
}

#[gpui_kit::test]
fn the_only_pane_of_a_tab_that_goes_beside_a_pane_of_another_ends_its_tab_and_the_person_stays_in_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B], &[C]]);
    let words = said(&ask(cx, handle, &view, Arrange::Move { pane: C, goes: Goes::Beside { pane: B, edge: Edge::Down } }, None));
    assert!(words.contains("below pane"), "{words}");
    let (tabs, leaves, active, focused) = read(cx, &view, |ws| (ws.tabs.len(), ws.tabs[0].root.leaves(), ws.active, ws.tabs[0].focused));
    assert_eq!(tabs, 1, "the tab that had only that pane is gone");
    assert!(leaves.contains(&C) && leaves.len() == 3);
    assert_eq!((active, focused), (0, A), "the keyboard stays where the person had it");
}

#[gpui_kit::test]
fn a_pane_that_has_not_the_keyboard_goes_to_a_tab_of_its_own_and_the_person_stays_with_the_pane_that_has(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    let words = said(&ask(cx, handle, &view, Arrange::Move { pane: B, goes: Goes::Alone }, None));
    assert!(words.contains("tab of its own"), "{words}");
    let (tabs, active, front) = read(cx, &view, |ws| (ws.tabs.len(), ws.active, ws.tabs[ws.active].root.leaves()));
    assert_eq!((tabs, front), (2, vec![A]), "the person is still with A");
    assert_eq!(active, 0);
}

#[gpui_kit::test]
fn a_move_follows_the_pane_that_has_the_keyboard_to_the_tab_it_goes_to(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    ask(cx, handle, &view, Arrange::Move { pane: A, goes: Goes::Alone }, None);
    let (front, focused) = read(cx, &view, |ws| (ws.tabs[ws.active].root.leaves(), ws.tabs[ws.active].focused));
    assert_eq!((front, focused), (vec![A], A), "the view went with the pane");
}

#[gpui_kit::test]
fn a_pane_that_is_alone_in_its_tab_has_a_tab_of_its_own_already(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    assert!(said(&ask(cx, handle, &view, Arrange::Move { pane: A, goes: Goes::Alone }, None)).contains("alone in its tab already"));
    assert_eq!(read(cx, &view, |ws| ws.tabs.len()), 1);
}

#[gpui_kit::test]
fn a_move_that_has_nowhere_to_go_changes_nothing_and_says_why(cx: &mut TestAppContext) {
    // Six panes in a row: the fourth is a few dozen points wide and has no room for a pane beside it.
    let (_guard, handle, view) = open(cx, &[&[A, B, C, 104, 105, 106], &[110]]);
    let words = why(&ask(cx, handle, &view, Arrange::Move { pane: 110, goes: Goes::Beside { pane: 104, edge: Edge::Right } }, None));
    assert!(words.starts_with("no room beside pane 104"), "{words}");
    assert_eq!(read(cx, &view, |ws| ws.tabs.len()), 2, "the pane did not move");
    let words = why(&ask(cx, handle, &view, Arrange::Move { pane: A, goes: Goes::Beside { pane: A, edge: Edge::Right } }, None));
    assert!(words.contains("beside itself"), "{words}");
    let words = why(&ask(cx, handle, &view, Arrange::Move { pane: A, goes: Goes::Beside { pane: 777, edge: Edge::Right } }, None));
    assert!(words.contains("pane 777 is in no tab"), "{words}");
}

#[gpui_kit::test]
fn two_panes_change_places_in_one_tab_and_between_two_and_the_view_follows_the_pane_that_had_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B], &[C]]);
    let words = said(&ask(cx, handle, &view, Arrange::Swap { pane: B, with: A }, None));
    assert!(words.contains("changed places"), "{words}");
    let (leaves, focused, active) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.tabs[0].focused, ws.active));
    assert_eq!(leaves, vec![B, A]);
    assert_eq!((focused, active), (A, 0), "the keyboard is still in the pane that had it");
    // A goes to the other tab, with C in its place: the person had the keyboard in A and is where A is.
    ask(cx, handle, &view, Arrange::Swap { pane: A, with: C }, None);
    let (first, second, active) = read(cx, &view, |ws| (ws.tabs[0].root.leaves(), ws.tabs[1].root.leaves(), ws.active));
    assert_eq!((first, second), (vec![B, C], vec![A]));
    assert_eq!(active, 1, "the view went with the pane that had the keyboard");
    let words = why(&ask(cx, handle, &view, Arrange::Swap { pane: A, with: A }, None));
    assert!(words.contains("itself"), "{words}");
}

#[gpui_kit::test]
fn a_resize_moves_the_divider_by_steps_or_to_a_share_and_says_what_the_pane_has_afterwards(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B], &[C]]);
    let words = said(&ask(cx, handle, &view, Arrange::Resize { pane: A, size: Resizing::Step { toward: Edge::Right, steps: 2 } }, None));
    assert!(words.contains("% of the width of its tab"), "{words}");
    let ratio = read(cx, &view, |ws| ws.tabs[0].root.ratio_at(&[])).expect("a split");
    assert!((ratio - 0.6).abs() < 0.02, "two steps of a twentieth: {ratio}");
    let words = said(&ask(cx, handle, &view, Arrange::Resize { pane: A, size: Resizing::Share { wide: true, percent: 30 } }, None));
    assert!(words.contains("30% of the width"), "{words}");
    let ratio = read(cx, &view, |ws| ws.tabs[0].root.ratio_at(&[])).expect("a split");
    assert!((ratio - 0.3).abs() < 0.02, "{ratio}");
    // A pane that is alone has nothing to move.
    let words = why(&ask(cx, handle, &view, Arrange::Resize { pane: C, size: Resizing::Step { toward: Edge::Right, steps: 1 } }, None));
    assert!(words.contains("no neighbour"), "{words}");
    // A share that its split cannot give is the nearest it can, and the words say so.
    let words = said(&ask(cx, handle, &view, Arrange::Resize { pane: A, size: Resizing::Share { wide: true, percent: 95 } }, None));
    assert!(words.contains("not 95%"), "{words}");
}

#[gpui_kit::test]
fn a_tab_is_named_by_a_pane_in_it_and_given_its_own_name_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    let words = said(&ask(cx, handle, &view, Arrange::RenameTab { pane: B, name: Some("  api review ".into()) }, None));
    assert!(words.contains("is called api review"), "{words}");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()).as_deref(), Some("api review"));
    let refused = why(&ask(cx, handle, &view, Arrange::RenameTab { pane: B, name: Some("   ".into()) }, None));
    assert!(refused.contains("no name for a tab"), "{refused}");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()).as_deref(), Some("api review"), "a name that is nothing changes nothing");
    let words = said(&ask(cx, handle, &view, Arrange::RenameTab { pane: A, name: None }, None));
    assert!(words.contains("its own name again"), "{words}");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()), None);
}

#[gpui_kit::test]
fn a_tab_that_the_person_is_renaming_is_not_renamed_under_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.start_rename(0, window, cx))).expect("the window is open");
    let refused = why(&ask(cx, handle, &view, Arrange::RenameTab { pane: A, name: Some("api".into()) }, None));
    assert!(refused.starts_with("refused:") && refused.contains("renaming"), "{refused}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.finish_rename(false, false, window, cx))).expect("the window is open");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()).as_deref(), Some("tab 0"), "the name is as it was");
}

#[gpui_kit::test]
fn a_rename_that_changed_nothing_leaves_an_automatic_name_automatic(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[A]]);
    said(&ask(cx, handle, &view, Arrange::RenameTab { pane: A, name: None }, None));
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()), None, "the tab goes by its automatic name");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.start_rename(0, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.finish_rename(true, false, window, cx))).expect("the window is open");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()), None, "an Enter on a name that was not touched gives the tab no name of its own");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.start_rename(0, window, cx);
            let field = ws.renaming.as_ref().expect("the name is being typed").field.clone();
            field.update(cx, |field, cx| field.preset("api", window, cx));
            ws.finish_rename(true, false, window, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(read(cx, &view, |ws| ws.tabs[0].name.clone()).as_deref(), Some("api"), "a name that was typed is kept");
}
