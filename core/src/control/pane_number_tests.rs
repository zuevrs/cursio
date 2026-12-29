//! The number of a pane is written in ONE place, `pane_number`, for `cursio ps`, `cursio whoami` and the window's `Copy pane number`
//! (`build105`, t5). What a person pastes into `cursio read` or `cursio send` must be exactly what the table showed, whatever the number is, and
//! nothing that the table draws around it (the nesting of a helper, the star of the pane that asks) may be part of it.

use super::*;
use crate::wire::pane_info_for_test;

/// The numbers the table prints in its first column, row by row: the nesting and the star are taken off.
fn numbers_of(panes: &[PaneInfo], mine: Option<u32>) -> Vec<String> {
    table(panes, mine)
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().next().unwrap_or_default().trim_start_matches('*').to_string())
        .collect()
}

#[test]
fn a_number_is_written_in_decimal_with_nothing_around_it() {
    assert_eq!(pane_number(0), "0");
    assert_eq!(pane_number(7), "7");
    assert_eq!(pane_number(10), "10");
    // The biggest number a pane can have (`PaneId` is a `u32`) is written whole.
    assert_eq!(pane_number(u64::from(u32::MAX)), "4294967295");
}

#[test]
fn the_table_prints_what_the_function_says_for_hostile_numbers() {
    for id in [0u32, 1, 9, 10, 99_999, 4_000_000_000, u32::MAX] {
        let panes = [pane_info_for_test(id)];
        assert_eq!(numbers_of(&panes, None), [pane_number(u64::from(id))], "pane {id}");
    }
}

#[test]
fn the_star_and_the_nesting_of_a_helper_are_not_part_of_the_number() {
    let mut helper = pane_info_for_test(5);
    helper.parent = Some(4);
    let panes = [pane_info_for_test(4), helper];
    let text = table(&panes, Some(5));
    let row = text.lines().nth(2).unwrap_or_default();
    // The helper's row is moved in by two blanks and the pane that asks has the star in front of its number.
    assert!(row.starts_with("  *5"), "{row:?}");
    assert_eq!(numbers_of(&panes, Some(5)), [pane_number(4), pane_number(5)]);
}

#[test]
fn a_table_of_no_panes_has_no_number() {
    assert!(numbers_of(&[], None).is_empty());
    assert_eq!(table(&[], None), "no panes\n");
}

#[test]
fn whoami_writes_its_pane_its_parent_and_its_children_with_the_same_function() {
    let told = json!({ "pane": 12, "name": "lead", "agent": "claude", "state": "working", "task": "t", "parent": 3, "children": [14, 15, 4_000_000_000u64], "depth": 1 });
    let text = whoami_text(&told);
    assert!(text.contains(&format!("pane:     {} (lead)", pane_number(12))), "{text}");
    assert!(text.contains(&format!("parent:   {}\n", pane_number(3))), "{text}");
    assert!(text.contains(&format!("children: {}, {}, {}\n", pane_number(14), pane_number(15), pane_number(4_000_000_000))), "{text}");
}

#[test]
fn whoami_outside_a_pane_says_there_is_no_number_and_not_a_made_up_one() {
    let text = whoami_text(&json!({ "pane": null, "name": null }));
    assert!(text.contains("pane:     none ($CURSIO_PANE is not set)"), "{text}");
    assert!(text.contains("parent:   none\n") && text.contains("children: none\n"), "{text}");
}
