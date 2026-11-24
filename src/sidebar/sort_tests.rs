//! The vertical list put in order by the person's choice (`list_sort`: `tabs`, `updated`, `created` or `title`). The model has no window in it: these are the orders it hands the window, read as
//! the places of the rows from the top of the list to the foot.

use super::idle_tests::row as shell;
use super::*;
use crate::config::ListSort;

/// A tab with the marks that the list sorts by: its title, its project, how long ago it changed and when it was opened.
fn tab(tab: u64, title: &str, project: Option<&str>, updated: Option<u64>, opened: Option<u64>) -> Row {
    Row { title: title.to_string(), project: project.map(PathBuf::from), kept: Kept { updated, opened, ..Kept::default() }, ..shell(tab, None, Idle::Nothing) }
}

/// The list as the window makes it: the sort, and the places of the rows as they are drawn.
fn drawn(rows: &[Row], sort: ListSort) -> Vec<usize> {
    let places = places_by(rows, sort);
    top_to_bottom(rows, &sorted(sections(rows, false, &[]), sort, |at| places[at]))
}

/// The same with the headings: `(name, rows)` for each group, from the top.
fn groups_of(rows: &[Row], sort: ListSort) -> Vec<(String, Vec<usize>)> {
    let places = places_by(rows, sort);
    sorted(sections(rows, false, &[]), sort, |at| places[at])[0].groups.iter().map(|group| (group.name.clone(), group.rows.clone())).collect()
}

#[test]
fn the_order_of_the_tabs_is_the_list_as_it_always_was() {
    let rows = [tab(0, "Zed", Some("/work/b"), Some(900), Some(10)), tab(1, "Amy", Some("/work/a"), Some(5), Some(30)), tab(2, "Bob", Some("/work/b"), None, None)];
    assert_eq!(ListSort::default(), ListSort::Tabs);
    assert_eq!(drawn(&rows, ListSort::Tabs), top_to_bottom(&rows, &sections(&rows, false, &[])), "no sort, no change");
    assert_eq!(drawn(&rows, ListSort::Tabs), [0, 2, 1], "the projects in the order of their first tab, the tabs of one in the order of the tabs");
    assert_eq!(places_by(&rows, ListSort::Tabs), [0, 1, 2]);
}

#[test]
fn updated_puts_the_tab_that_changed_last_first_and_a_minute_is_one_step() {
    let rows = [
        tab(0, "a", None, Some(3600), Some(1)),
        tab(1, "b", None, Some(0), Some(2)),
        tab(2, "c", None, None, Some(3)),
        tab(3, "d", None, Some(61), Some(4)),
        tab(4, "e", None, Some(119), Some(5)),
        tab(5, "f", None, Some(59), Some(6)),
    ];
    // 0 s (b) and 59 s (f) are in minute 0, 61 s (d) and 119 s (e) in minute 1, an hour (a) in minute 60, and a tab that says nothing (c) is last.
    assert_eq!(drawn(&rows, ListSort::Updated), [1, 5, 3, 4, 0, 2], "a tab that is in the same minute keeps its place among the tabs");
    assert_eq!(drawn(&rows, ListSort::Updated), drawn(&rows, ListSort::Updated), "the same rows give the same list");
}

#[test]
fn created_puts_the_newest_tab_first_and_a_tab_of_unknown_age_last() {
    let rows = [tab(0, "a", None, None, Some(100)), tab(1, "b", None, None, Some(300)), tab(2, "c", None, None, Some(200)), tab(3, "d", None, None, None), tab(4, "e", None, None, Some(300))];
    // 300 is b and e: the higher tab number was opened later. A tab with no time comes after all that have one.
    assert_eq!(drawn(&rows, ListSort::Created), [4, 1, 2, 0, 3]);
}

#[test]
fn title_is_alphabetical_whatever_the_case_and_the_projects_stand_by_their_names() {
    let rows = [
        tab(0, "zebra", Some("/work/beta"), None, None),
        tab(1, "Apple", Some("/work/beta"), None, None),
        tab(2, "mango", Some("/work/alpha"), None, None),
        tab(3, "Banana", None, None, None),
    ];
    assert_eq!(drawn(&rows, ListSort::Title), [2, 1, 0, 3], "alpha before beta, Apple before zebra, and what is in no project last");
    let groups = groups_of(&rows, ListSort::Title);
    let heads: Vec<&str> = groups.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(heads, ["alpha", "beta", tr!(OTHER)]);
}

#[test]
fn a_project_stands_where_its_best_row_stands_under_the_sort() {
    let rows = [
        tab(0, "old", Some("/work/a"), Some(7200), Some(1)),
        tab(1, "older", Some("/work/a"), Some(9000), Some(2)),
        tab(2, "fresh", Some("/work/b"), Some(30), Some(3)),
        tab(3, "loose", None, Some(0), Some(4)),
    ];
    let groups = groups_of(&rows, ListSort::Updated);
    assert_eq!(groups[0].1, [2], "the project with the tab that changed last is the first");
    assert_eq!(groups[1].1, [0, 1]);
    assert_eq!(groups[2].1, [3], "what is in no project is the last group, as it always is, though its tab changed last of all");
}

#[test]
fn the_pinned_group_stands_first_whatever_the_sort_says() {
    let mut pinned = tab(0, "pinned", Some("/work/a"), Some(99_999), Some(1));
    pinned.pinned = true;
    let rows = [pinned, tab(1, "stale", Some("/work/a"), Some(99_000), Some(2)), tab(2, "fresh", Some("/work/c"), Some(0), Some(3))];
    let groups = groups_of(&rows, ListSort::Updated);
    assert_eq!(groups.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), [tr!(PINNED), "c", "a"], "the pinned tabs, then the projects by their best row");
    assert_eq!(drawn(&rows, ListSort::Updated), [0, 2, 1]);
}

#[test]
fn the_rank_that_a_held_list_gives_is_the_order_not_what_the_rows_say_now() {
    let rows = [tab(0, "a", None, Some(0), Some(1)), tab(1, "b", None, Some(600), Some(2)), tab(2, "c", None, Some(1200), Some(3))];
    let list = sections(&rows, false, &[]);
    // The pointer came when the order was c, a, b: it stays so while the pointer is on the list, whatever the rows say now.
    let held = [1_u32, 2, 0];
    assert_eq!(top_to_bottom(&rows, &sorted(list.clone(), ListSort::Updated, |at| held[at])), [2, 0, 1]);
    let now = places_by(&rows, ListSort::Updated);
    assert_eq!(top_to_bottom(&rows, &sorted(list, ListSort::Updated, |at| now[at])), [0, 1, 2]);
}

// Mended to the new fact (b3800, his A1072e): the rows of another computer were told as they stood there and the test said they are not sorted; the sort of the list is theirs too now, each
// computer by the places of its own rows, and the test is the one that was red for two rows of another computer in the wrong order.
#[test]
fn the_rows_of_another_computer_are_put_in_order_by_the_same_sort_as_this_macs() {
    let far = |number: u64, title: &str, opened: u64| Row { machine: Some("build-box".to_string()), ..tab(number, title, None, None, Some(opened)) };
    let rows = [tab(0, "zed", None, Some(900), Some(1)), far(1, "zed far", 7), tab(2, "amy", None, Some(5), Some(2)), far(3, "amy far", 9)];
    let places = places_by(&rows, ListSort::Title);
    let list = sorted(sections(&rows, false, &["build-box".to_string()]), ListSort::Title, |at| places[at]);
    assert_eq!(list[0].machine, None);
    assert_eq!(list[0].groups[0].rows, [2, 0], "this Mac's tabs are in the order of their titles");
    assert_eq!(list[1].machine.as_deref(), Some("build-box"));
    assert_eq!(list[1].groups[0].rows, [3, 1], "and so are the tabs of another computer, by the same sort");
    // Created: the tab opened last first, by the time that the row was told with (`as_far` keeps it).
    let places = places_by(&rows, ListSort::Created);
    let list = sorted(sections(&rows, false, &["build-box".to_string()]), ListSort::Created, |at| places[at]);
    assert_eq!(list[1].groups[0].rows, [3, 1], "the tab of another computer that was opened last is the first");
}

#[test]
fn a_place_past_what_a_held_rank_can_say_is_the_last_rank() {
    assert_eq!((place_rank(0), place_rank(254), place_rank(255), place_rank(256), place_rank(70_000)), (0, 254, 255, 255, 255));
}

// Mended to the new fact (b3800, his A1072e): the row of another computer said nothing of when it was opened or of its section either, and the list neither sorted nor sectioned it; only how long it
// was quiet would be stale a moment after it was told, so that alone is left out, and the row keeps what does not go stale.
#[test]
fn a_row_of_another_computer_says_nothing_of_how_long_it_was_quiet_but_keeps_when_it_was_opened_and_its_section() {
    let mut row = tab(4, "far", None, Some(12), Some(34));
    row.kept.section = Some("Review".to_string());
    assert_eq!(row.kept, Kept { updated: Some(12), opened: Some(34), section: Some("Review".to_string()) });
    row = as_far(row);
    assert_eq!(row.kept, Kept { updated: None, opened: Some(34), section: Some("Review".to_string()) }, "what would be stale a moment after it was told is left out, so that a row told again is equal");
}
