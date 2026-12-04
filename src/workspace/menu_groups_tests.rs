//! The groups of the menu of a tab, which `controls::grouped` draws with one line between two of them: every group has one to four lines (the sections of the list are a list of choices and
//! are one group however many there are), and the lines that close stand last, in a group of their own. What a line says and does is not held here: only where it stands.

use super::sidebar::{TabDo, tab_menu_group, tab_menu_items, tab_menu_lines, with_done_line, with_hook_line, with_merge_line, with_move_to_project_line, with_mute_line, with_scratch_line, with_window_line};
use super::unread_marks::with_unread_line;

/// The lines of the fullest menu a tab has: a helper's tab in a project of the list at the side, with every offer that can be made to it.
fn the_fullest() -> Vec<TabDo> {
    let items = with_mute_line(with_scratch_line(with_hook_line(tab_menu_items(false, true, true, false), true), true), false);
    let lines = tab_menu_lines(items, true, true, true);
    let lines = with_merge_line(with_unread_line(lines, Some(("Mark as unread", "mark-unread", TabDo::MarkUnread))), true);
    let lines = with_window_line(lines, true);
    let lines = with_move_to_project_line(lines, true);
    with_done_line(lines, 2).into_iter().map(|(_, _, what, _)| what).collect()
}

#[test]
fn the_fullest_menu_of_a_tab_has_one_to_four_lines_in_a_group() {
    let lines = the_fullest();
    let mut groups: std::collections::BTreeMap<u8, Vec<TabDo>> = std::collections::BTreeMap::new();
    for what in &lines {
        groups.entry(tab_menu_group(*what)).or_default().push(*what);
    }
    // The row of colours follows the line of the agent's mark, in its group.
    let mark_group = tab_menu_group(TabDo::Mark);
    for (number, members) in &groups {
        let count = members.len() + usize::from(*number == mark_group);
        assert!((1..=crate::controls::MOST_IN_A_GROUP).contains(&count), "group {number} has {count} lines: {members:?}");
    }
    assert!(groups.len() >= 4, "the lines are in more than a few groups: {groups:?}");
}

#[test]
fn the_lines_that_close_a_tab_stand_last_and_apart_from_every_other() {
    let lines = the_fullest();
    let closing = |what: TabDo| matches!(what, TabDo::Close | TabDo::CloseOthers | TabDo::CloseAfter | TabDo::CloseDone);
    let last = lines.iter().map(|what| tab_menu_group(*what)).max().expect("a menu has lines");
    for what in &lines {
        assert_eq!(tab_menu_group(*what) == last, closing(*what), "{what:?}");
    }
    // The sections of the list stand between the other groups and the lines that close.
    let sections = lines.iter().map(|what| tab_menu_group(*what)).filter(|number| *number != last).max().expect("more than one group");
    assert!(sections < last);
}
