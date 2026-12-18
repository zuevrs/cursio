//! The helpers of a Manager nested under its row (`design38_helpers_fold`): `sidebar_nest::nested` brings each family together, counts it and folds it. No window is
//! here; the chevron, the counts and the indent that the window draws from it are `workspace/sidebar_nest_tests.rs`.

use super::idle_tests::row as shell;
use super::*;
use crate::sidebar_nest::{Family, Key, Nest, nested, nest_of};

/// A tab with an agent in it that looks `look`.
fn agent(tab: u64, look: Look) -> Row {
    Row { look, agents: 1, ..shell(tab, None, Idle::Nothing) }
}

/// A helper in the tab `tab` that the pane `pane` of the tab `under` began.
fn helper(tab: u64, under: u64, pane: u32, look: Look) -> Row {
    Row { parent: Some(Parent { tab: under, pane }), started_by: Some("lead".to_string()), ..agent(tab, look) }
}

fn in_project(row: Row, project: &str) -> Row {
    Row { project: Some(PathBuf::from(project)), ..row }
}

/// The person chose nothing for any fold.
fn nothing(_: &Key) -> Option<bool> {
    None
}

/// The sections of `rows` as the list makes them, with the helpers nested.
fn after(rows: &[Row], opened: impl Fn(&Key) -> Option<bool>) -> Vec<Section> {
    nested(rows, sections(rows, false, &[]), opened)
}

fn listed(sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).copied().collect()
}

/// How each listed row stands, in the order they are listed.
fn nests(sections: &[Section]) -> Vec<Nest> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| (0..group.rows.len()).map(|place| nest_of(group, place).clone())).collect()
}

/// A Manager's row as the model says it: `foldable` is how many of the helpers that stand in the list a press on the fold would put away (every one but the one in front).
fn family(kids: usize, asking: usize, folded: bool, hidden: usize, foldable: usize, key: Key) -> Nest {
    Nest::Head(Family { kids, asking, folded, hidden, foldable, key })
}

#[test]
fn a_helper_stands_right_under_its_manager_whatever_its_place_among_the_tabs() {
    // The Manager (0), a shell (1) and a helper that the Manager began (2): the helper comes up under the Manager, and the shell goes after both.
    let rows = [agent(0, Look::Working), shell(1, None, Idle::Nothing), helper(2, 0, 7, Look::Working)];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 2, 1]);
    assert_eq!(nests(&list), [family(1, 0, false, 0, 1, (None, 7)), Nest::Kid { last: true }, Nest::Alone]);
    // The keys step down the list as it is drawn, so the helper is the row after its Manager.
    assert_eq!(top_to_bottom(&rows, &list), [0, 2, 1]);
}

#[test]
fn a_group_with_no_family_has_no_nest_and_is_the_list_as_it_always_was() {
    let rows = [agent(0, Look::Working), shell(1, None, Idle::Nothing), agent(2, Look::Waiting)];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 1, 2]);
    assert!(list[0].groups[0].nest.is_empty(), "nothing is said of rows that are in no family");
    assert_eq!(nests(&list), [Nest::Alone, Nest::Alone, Nest::Alone]);
    assert_eq!(*nest_of(&list[0].groups[0], 9), Nest::Alone, "a place past the rows is alone too");
}

#[test]
fn the_row_of_a_manager_counts_every_helper_and_the_ones_that_ask_and_they_keep_the_order_of_the_list() {
    let rows = [
        agent(0, Look::Working),
        helper(1, 0, 9, Look::Waiting),
        helper(2, 0, 9, Look::Working),
        helper(3, 0, 9, Look::Done),
        helper(4, 0, 9, Look::Waiting),
    ];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 1, 2, 3, 4]);
    assert_eq!(
        nests(&list),
        // Mended to the new fact: a press on the fold puts away every helper that is listed but the one in front, so all four count where only the quiet one did.
        [family(4, 2, false, 0, 4, (None, 9)), Nest::Kid { last: false }, Nest::Kid { last: false }, Nest::Kid { last: false }, Nest::Kid { last: true }],
        "four helpers, two ask; they are open while any of them works or asks"
    );
}

#[test]
fn helpers_at_rest_are_folded_until_the_person_opens_them_and_what_needs_a_look_stays_listed() {
    // Every helper is done or has said nothing: folded by default (`family::folded`), and the one that finished unseen is news, so it stays.
    let rows = [agent(0, Look::Working), helper(1, 0, 3, Look::Done), helper(2, 0, 3, Look::Idle), helper(3, 0, 3, Look::Idle)];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 1]);
    // Mended to the new fact: a press on the fold would put away the one that finished unseen too (it is the only one listed), where it counted the quiet ones that were already away.
    assert_eq!(nests(&list), [family(3, 0, true, 2, 1, (None, 3)), Nest::Kid { last: true }]);
    // The person opened them: all three are listed, whatever they do after, and a press on the fold would put all three away.
    let open = after(&rows, |key| (*key == (None, 3)).then_some(true));
    assert_eq!(listed(&open), [0, 1, 2, 3]);
    assert_eq!(nests(&open)[0], family(3, 0, false, 0, 3, (None, 3)));
    // A line of helpers that work is open by default; folded by the person's word, it is put away whole, the one that asks with the rest: the row says that one asks, and a helper's news does not
    // open the line again by itself (it used to keep the one that asks and the ones that finished, so a person could not fold a Manager's line to its row).
    let busy = [agent(0, Look::Working), helper(1, 0, 3, Look::Working), helper(2, 0, 3, Look::Waiting), helper(3, 0, 3, Look::Working)];
    assert_eq!(listed(&after(&busy, nothing)), [0, 1, 2, 3]);
    let shut = after(&busy, |_| Some(false));
    assert_eq!(listed(&shut), [0]);
    assert_eq!(nests(&shut), [family(3, 1, true, 3, 0, (None, 3))]);
}

#[test]
fn a_helper_that_is_in_front_stays_listed_in_a_folded_family() {
    let rows = [agent(0, Look::Working), Row { front: true, ..helper(1, 0, 3, Look::Idle) }, helper(2, 0, 3, Look::Idle)];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 1], "the tab that the person is in is never put away");
    // Mended to the new fact: the one that is listed is the one in front, which a press does not put away, so the line has nothing to fold and only the helper that is away to open.
    assert_eq!(nests(&list)[0], family(2, 0, true, 1, 0, (None, 3)));
}

#[test]
fn a_helper_in_another_project_or_on_another_computer_stays_loose_with_its_branch() {
    let rows = [
        in_project(agent(0, Look::Working), "/w/a"),
        in_project(helper(1, 0, 4, Look::Working), "/w/b"),
        Row { machine: Some("far".to_string()), ..helper(5, 0, 4, Look::Working) },
        in_project(shell(2, None, Idle::Nothing), "/w/a"),
    ];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), listed(&sections(&rows, false, &[])), "no row moved");
    assert_eq!(nests(&list), [Nest::Alone, Nest::Alone, Nest::Alone, Nest::Alone]);
    assert!(list.iter().flat_map(|section| &section.groups).all(|group| group.nest.is_empty()));
}

#[test]
fn the_same_tab_number_on_two_computers_is_two_tabs_and_each_family_stays_on_its_computer() {
    let far = |row: Row| Row { machine: Some("far".to_string()), ..row };
    let rows = [
        agent(0, Look::Working),
        helper(1, 0, 4, Look::Working),
        far(agent(0, Look::Working)),
        far(helper(1, 0, 3, Look::Working)),
    ];
    let list = after(&rows, nothing);
    assert_eq!(list.len(), 2, "two computers");
    assert_eq!(nests(&list), [family(1, 0, false, 0, 1, (None, 4)), Nest::Kid { last: true }, family(1, 0, false, 0, 1, (Some("far".to_string()), 3)), Nest::Kid { last: true }]);
    assert_eq!(listed(&list), [0, 1, 2, 3]);
}

#[test]
fn a_helper_of_a_helper_stands_under_the_manager_at_the_head_of_the_line() {
    let rows = [agent(0, Look::Working), helper(1, 0, 5, Look::Working), helper(2, 1, 6, Look::Working)];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 1, 2]);
    assert_eq!(nests(&list), [family(2, 0, false, 0, 2, (None, 5)), Nest::Kid { last: false }, Nest::Kid { last: true }], "one level, as the Sessions panel has it");
}

#[test]
fn a_line_of_helpers_that_goes_round_has_no_head_and_nothing_stands_under_anything() {
    let rows = [helper(0, 1, 3, Look::Working), helper(1, 0, 4, Look::Working)];
    let list = after(&rows, nothing);
    assert_eq!(listed(&list), [0, 1]);
    assert_eq!(nests(&list), [Nest::Alone, Nest::Alone]);
}

#[test]
fn where_the_list_is_by_need_a_family_stands_where_its_first_listed_row_stood() {
    // The helper asks, so by need it is listed before its quiet Manager: the Manager stands first with the helper under it, and the shell after them.
    let rows = [shell(0, None, Idle::Nothing), agent(1, Look::Working), helper(2, 1, 8, Look::Waiting)];
    let by_need_list = by_need(&rows, sections(&rows, false, &[]));
    assert_eq!(listed(&by_need_list), [2, 1, 0], "what asks is first");
    let list = nested(&rows, by_need_list, nothing);
    assert_eq!(listed(&list), [1, 2, 0]);
    // Mended to the new fact: a press on the fold puts away the helper that asks as well; the row keeps saying that one asks.
    assert_eq!(nests(&list), [family(1, 1, false, 0, 1, (None, 8)), Nest::Kid { last: true }, Nest::Alone]);
}

#[test]
fn a_fold_of_the_project_does_not_make_a_manager_forget_how_many_helpers_it_has() {
    // The Manager is the tab in front of a project that is folded, so it stays; its quiet helpers are put away, and its row still says two.
    let rows = [
        Row { front: true, ..in_project(agent(0, Look::Working), "/w/a") },
        in_project(helper(1, 0, 2, Look::Idle), "/w/a"),
        in_project(helper(2, 0, 2, Look::Idle), "/w/a"),
        in_project(shell(3, None, Idle::Nothing), "/w/b"),
    ];
    let folded = fold(&rows, sections(&rows, false, &[]), |root| root == std::path::Path::new("/w/a"));
    assert_eq!(listed(&folded), [0, 3]);
    let list = nested(&rows, folded, nothing);
    assert_eq!(listed(&list), [0, 3]);
    assert_eq!(nests(&list), [family(2, 0, true, 2, 0, (None, 2)), Nest::Alone]);
}

#[test]
fn a_helper_whose_manager_was_put_away_stays_loose_where_it_waits() {
    // The project is folded; the Manager is quiet and goes, the helper asks and stays: it has no Manager's row to stand under, so it is drawn with its branch.
    let rows = [
        in_project(agent(0, Look::Idle), "/w/a"),
        in_project(helper(1, 0, 2, Look::Waiting), "/w/a"),
        in_project(shell(3, None, Idle::Nothing), "/w/b"),
    ];
    let folded = fold(&rows, sections(&rows, false, &[]), |root| root == std::path::Path::new("/w/a"));
    assert_eq!(listed(&folded), [1, 2]);
    let list = nested(&rows, folded, nothing);
    assert_eq!(listed(&list), [1, 2]);
    assert_eq!(nests(&list), [Nest::Alone, Nest::Alone]);
}

/// `folded` of the model: the projects that `is_folded` says are folded put their quiet tabs away.
fn fold(rows: &[Row], sections: Vec<Section>, is_folded: impl Fn(&std::path::Path) -> bool) -> Vec<Section> {
    super::folded(rows, sections, is_folded)
}
