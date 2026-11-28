//! A Manager and its helpers wherever the list shows them (his A1146e/f): the faults he saw, said as what is true of the boxes of a frame and never as a size, a colour
//! or a gap. The time of a row ends where the time of every other row ends, with the count of helpers on the Manager's row and with the pointer on it; the name of a
//! Manager keeps its room when the pointer comes; the connector is one piece of drawing that a lit row never has. A window of GPUI's test platform with stand-in panes;
//! the window is told who began whom by hand.

use super::popover_kit::spots;
use super::tab_list_rows_tests::{agent, middle_of, open, point_at, set};
use super::*;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const MANAGER: PaneId = 44101;
const SCOUT: PaneId = 44102;
const BUILDER: PaneId = 44103;
const ALONE: PaneId = 44104;

/// The right edge of the time of each row that has one, by the name of its box.
fn time_edges(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(String, f32)> {
    spots(cx, handle, "side-age-").into_iter().map(|(name, at)| (name, at[0] + at[2])).collect()
}

/// The eye's list with a Manager that has two helpers (one of them asks) and a row of an agent that is alone; every row has its time.
fn a_family_in_the_eye(cx: &mut TestAppContext) -> super::tab_list_rows_tests::Opened {
    let (guard, handle, view, clock) = open(cx, &[(MANAGER, "claude"), (SCOUT, "scout"), (BUILDER, "builder"), (ALONE, "alone")], true);
    cx.update(|cx| {
        for helper in [SCOUT, BUILDER] {
            view.read(cx).session.set_parent_pane(helper, MANAGER);
        }
        view.update(cx, |_, cx| cx.notify());
    });
    set(cx, &view, MANAGER, agent(AgentState::Working, Some("Leading the release")));
    set(cx, &view, SCOUT, agent(AgentState::Waiting, Some("Run the tests?")));
    set(cx, &view, BUILDER, agent(AgentState::Working, Some("Writing")));
    set(cx, &view, ALONE, agent(AgentState::Done, None));
    (guard, handle, view, clock)
}

#[gpui_kit::test]
fn the_time_of_every_row_ends_at_one_edge_for_a_manager_a_helper_and_a_row_alone_also_under_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = a_family_in_the_eye(cx);
    let at_rest = time_edges(cx, handle);
    assert_eq!(at_rest.len(), 4, "every row has its time: {at_rest:?}");
    let edge = at_rest[0].1;
    for (name, right) in &at_rest {
        assert!((right - edge).abs() < 0.5, "at rest the time {name} ends at {right} and the others at {edge}: {at_rest:?}");
    }
    // The pointer comes to each row in turn: the chevron, the close and the count of the Manager are laid out on the first line, and the time of no row moves.
    for ix in 0..4 {
        let (x, y) = middle_of(cx, handle, &format!("side-tab-{ix}"));
        point_at(cx, handle, x, y);
        for (name, right) in time_edges(cx, handle) {
            assert!((right - edge).abs() < 0.5, "with the pointer on row {ix} the time {name} ends at {right}, not at {edge}");
        }
    }
}

#[gpui_kit::test]
fn the_name_of_a_manager_keeps_its_room_when_the_pointer_comes_to_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = a_family_in_the_eye(cx);
    let before = spots(cx, handle, "side-title-")["side-title-name-0"];
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    let under = spots(cx, handle, "side-title-")["side-title-name-0"];
    assert!((under[2] - before[2]).abs() < 0.5, "the Manager's name was {} wide at rest and is {} wide under the pointer", before[2], under[2]);
    // What the pointer brings is on the row: its chevron, to fold the helpers, and its close.
    let seen = spots(cx, handle, "side-");
    assert!(seen.contains_key("side-nest-chevron-0") && seen.contains_key("side-close-0"), "the chevron and the close of the Manager are drawn: {:?}", seen.keys().collect::<Vec<_>>());
}

#[test]
fn a_row_that_is_lit_has_no_piece_of_the_connector_and_the_others_have_the_pieces_they_need() {
    use super::nest_rows::{Lane, Part, connector};
    use crate::design::Tone;
    let theme = Theme::new(crate::theme::Appearance::Dark);
    for part in [Part::Under, Part::Through, Part::Last] {
        assert!(connector(Some(part), Lane::list(), Tone::Ground, true, theme).is_empty(), "{part:?} is not drawn across a band");
        assert!(!connector(Some(part), Lane::list(), Tone::Ground, false, theme).is_empty(), "{part:?} is drawn on a row that is not lit");
    }
    assert!(connector(None, Lane::list(), Tone::Ground, false, theme).is_empty(), "a row with no helper and no Manager draws no piece");
}

#[gpui_kit::test]
fn the_card_of_a_manager_has_the_manager_once_in_its_head_and_only_its_helpers_in_the_list_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = a_family_in_the_eye(cx);
    spots(cx, handle, "side-");
    let (card, _view) = super::proc_head_window_tests::the_card_of_the_tab(cx, &view);
    let seen = spots(cx, card, "tab-card-");
    let names: Vec<&String> = seen.keys().collect();
    assert!(seen.contains_key("tab-card-head-0"), "a card with helpers has its head, loud or not: {names:?}");
    assert!(seen.contains_key("tab-card-head-0-mark"), "and the head wears the Manager's mark: {names:?}");
    let rows: Vec<&&String> = names.iter().filter(|name| name.starts_with("tab-card-program-0-")).collect();
    assert_eq!(rows.len(), 2, "the Manager is the head and has no row of its own under it, its two helpers have one each: {rows:?}");
}

#[test]
fn a_manager_that_waits_for_a_helper_names_the_helper_on_its_line_and_no_other_line_is_touched() {
    use super::nest_rows::manager_second;
    use crate::rail::Look;
    // The line of a row is cut to 40 characters before it gets here, which leaves the Subagent grammar's name in half (`Needs you: Subagent pane 1048577 (revie…`): the note is read whole.
    let cut = "Needs you: Subagent pane 1048577 (revie\u{2026}".to_string();
    let told = "Needs you: reviewer".to_string();
    assert_eq!(manager_second(cut.clone(), Look::Waiting, Some("Subagent pane 1048577 (reviewer): Run the tests before I merge?")), told);
    assert_eq!(manager_second("Needs you: reviewer needs you: Run the\u{2026}".into(), Look::Waiting, Some("reviewer needs you: Run the tests before I merge?")), told);
    // A Manager's own question is its own, and so is the line of every Manager that does not wait.
    let own = "Needs you: Allow Bash(git push)?".to_string();
    assert_eq!(manager_second(own.clone(), Look::Waiting, Some("Allow Bash(git push)?")), own);
    assert_eq!(manager_second(cut.clone(), Look::Waiting, None), cut);
    assert_eq!(manager_second("Working".into(), Look::Working, Some("reviewer needs you: Run the tests?")), "Working");
}