//! The Board's filter `from this Automation` (`from_automation`): which Automations are offered as chips, and what the filter takes out of the first lane and leaves in the others. The tabs
//! are made up as the Board's layout is given them, so no window is opened.

use super::from_automation::{effective, keep_from, made_by, names_of};
use super::*;
use crate::activity::Stand;

fn tab(column: Column, stand: Stand) -> Placed {
    Placed { column, plain: column, stand, head: None, shell: false }
}

fn made(by: &[Option<&str>]) -> Vec<Option<String>> {
    by.iter().map(|name| name.map(str::to_string)).collect()
}

#[test]
fn the_chips_are_the_automations_that_made_cards_of_the_first_lane_each_once_in_the_order_of_the_tabs() {
    let placed = [
        tab(Column::NeedsInput, Stand::NeedsYou),
        tab(Column::NeedsInput, Stand::Unread),
        tab(Column::Working, Stand::Running),
        tab(Column::NeedsInput, Stand::Failed),
        tab(Column::NeedsInput, Stand::NeedsYou),
    ];
    let by = made(&[Some("weekly"), Some("nightly"), Some("hourly"), Some("weekly"), None]);
    assert_eq!(names_of(&placed, &by), ["weekly", "nightly"], "a card of another lane is no reason for a chip, and a name is told once");
}

#[test]
fn a_tab_of_plain_shells_has_no_card_and_gives_no_chip() {
    let shell = Placed { shell: true, ..tab(Column::NeedsInput, Stand::NeedsYou) };
    assert!(names_of(&[shell], &made(&[Some("nightly")])).is_empty());
    assert!(names_of(&[tab(Column::NeedsInput, Stand::NeedsYou)], &made(&[None])).is_empty(), "a Thread that a person began is no Automation's");
}

#[test]
fn the_filter_keeps_the_first_lane_to_what_one_automation_made_and_leaves_the_other_lanes_alone() {
    let mut placed = vec![
        tab(Column::NeedsInput, Stand::NeedsYou),
        tab(Column::NeedsInput, Stand::NeedsYou),
        tab(Column::NeedsInput, Stand::Failed),
        tab(Column::Working, Stand::Running),
        tab(Column::IdleDone, Stand::Done),
    ];
    let by = made(&[Some("nightly"), Some("weekly"), None, Some("weekly"), Some("nightly")]);
    let whole = lay_out(&placed);
    assert_eq!(whole.by_col[0].len(), 3);
    keep_from(&mut placed, &by, "nightly");
    let kept = lay_out(&placed);
    assert_eq!(kept.by_col[0], [0], "only what nightly made stays in the first lane");
    assert_eq!(kept.by_col[1], [3], "a card that is working stays whoever made it");
    assert_eq!(kept.by_col[3], [4]);
    assert_eq!(kept.needs(), 1, "the head counts the cards that are in the lane");
}

#[test]
fn a_helper_that_an_automations_agent_began_is_the_automations_card_too() {
    // 0 was made by nightly and began 1, which asks, and 2; 2 began 3, which asks too; 4 was made by no one.
    let placed = [
        tab(Column::Working, Stand::Running),
        Placed { head: Some(0), ..tab(Column::NeedsInput, Stand::NeedsYou) },
        Placed { head: Some(0), ..tab(Column::Working, Stand::Running) },
        Placed { head: Some(2), ..tab(Column::NeedsInput, Stand::NeedsYou) },
        tab(Column::NeedsInput, Stand::NeedsYou),
    ];
    let direct = made(&[Some("nightly"), None, None, None, None]);
    let by: Vec<Option<String>> = (0..placed.len()).map(|ix| made_by(&placed, &direct, ix)).collect();
    assert_eq!(by, made(&[Some("nightly"), Some("nightly"), Some("nightly"), Some("nightly"), None]));
    assert_eq!(names_of(&placed, &by), ["nightly"], "what the helpers ask counts for their Manager's Automation, once");
    // A head that stands under itself, as no list gives, ends the walk instead of going round.
    let circle = [Placed { head: Some(1), ..tab(Column::NeedsInput, Stand::NeedsYou) }, Placed { head: Some(0), ..tab(Column::NeedsInput, Stand::NeedsYou) }];
    assert_eq!(made_by(&circle, &made(&[None, None]), 0), None);
}

#[test]
fn a_filter_for_an_automation_that_has_no_card_in_the_lane_any_more_is_no_filter() {
    let names = vec!["nightly".to_string()];
    assert_eq!(effective(&names, Some("nightly")).as_deref(), Some("nightly"));
    assert_eq!(effective(&names, Some("weekly")), None, "the lane would show nothing while cards wait, with no chip to let it go");
    assert_eq!(effective(&names, None), None);
    assert_eq!(effective(&[], Some("nightly")), None);
}
