//! The list of what goes on with what needs the person first (`eye_group = "needs_you"`, `build129` t4, b677): `by_need` puts the rows of each
//! project in the one order of agents (`activity::rank`, which `Look::urgency` says for a look) and leaves everything else of the list where
//! `sections` put it. No second table of states is here: the expected orders are read from `activity::Stand`, the table the rail uses.

use super::idle_tests::row as shell;
use super::*;

/// A tab with an agent in it that looks `look`, in the project `project` (none for a tab that is in no project).
fn agent(tab: u64, look: Look, project: Option<&str>) -> Row {
    Row { look, agents: 1, project: project.map(PathBuf::from), ..shell(tab, None, Idle::Nothing) }
}

/// The places of the rows in the order the list draws them.
fn drawn(rows: &[Row], activity: bool) -> Vec<usize> {
    top_to_bottom(rows, &by_need(rows, sections(rows, activity, &[])))
}

fn plain(rows: &[Row], activity: bool) -> Vec<usize> {
    top_to_bottom(rows, &sections(rows, activity, &[]))
}

#[test]
fn the_rows_of_a_project_stand_in_the_order_of_what_needs_the_person_and_a_state_keeps_the_order_of_the_tabs() {
    let rows = [
        agent(0, Look::Working, None),
        agent(1, Look::Idle, None),
        agent(2, Look::Waiting, None),
        agent(3, Look::Done, None),
        agent(4, Look::Error, None),
        agent(5, Look::Working, None),
        agent(6, Look::Waiting, None),
        agent(7, Look::Done, None),
    ];
    assert_eq!(plain(&rows, true), [0, 1, 2, 3, 4, 5, 6, 7], "the list as it always was");
    // What asks (2, 6), what failed (4), what finished and was not looked at (3, 7), what works (0, 5), and an agent that has said nothing (1).
    assert_eq!(drawn(&rows, true), [2, 6, 4, 3, 7, 0, 5, 1]);
    assert_eq!(drawn(&rows, true), drawn(&rows, true), "the same rows give the same list");
}

#[test]
fn the_order_is_the_one_of_the_rail_for_every_look_and_not_a_table_of_its_own() {
    let looks = [Look::Idle, Look::Working, Look::Done, Look::Error, Look::Waiting];
    let rows: Vec<Row> = looks.iter().enumerate().map(|(tab, look)| agent(tab as u64, *look, None)).collect();
    let mut by_rank: Vec<(u8, usize)> = looks.iter().enumerate().map(|(tab, look)| (crate::activity::rank(look.state(), *look == Look::Done), tab)).collect();
    by_rank.sort();
    let wanted: Vec<usize> = by_rank.into_iter().map(|(_, tab)| tab).collect();
    assert_eq!(drawn(&rows, true), wanted, "what `activity::rank` says of each look is the order of the list");
    let stands: Vec<crate::activity::Stand> = drawn(&rows, true).iter().map(|tab| crate::activity::Stand::of(looks[*tab].state(), looks[*tab] == Look::Done)).collect();
    assert!(stands.windows(2).all(|pair| pair[0] <= pair[1]), "the states are in the order of `Stand`: {stands:?}");
    assert_eq!(wanted, [4, 3, 2, 1, 0], "and that is: asks, failed, finished unseen, works, said nothing");
}

#[test]
fn a_program_that_ended_unseen_counts_as_a_finish_that_nobody_looked_at() {
    let rows = [
        agent(0, Look::Working, None),
        shell(1, None, Idle::Ended("make".to_string())),
        agent(2, Look::Waiting, None),
        shell(3, None, Idle::Running("cargo".to_string())),
    ];
    assert_eq!(plain(&rows, true), [0, 1, 2, 3]);
    assert_eq!(drawn(&rows, true), [2, 1, 0, 3], "the ended program is before what works, as an unseen finish is, and a program that runs says nothing of itself");
}

#[test]
fn projects_keep_their_rows_and_the_one_with_the_most_pressing_row_comes_first() {
    let rows = [
        agent(0, Look::Working, Some("/work/alpha")),
        agent(1, Look::Done, Some("/work/alpha")),
        agent(2, Look::Idle, Some("/work/beta")),
        agent(3, Look::Waiting, Some("/work/beta")),
        agent(4, Look::Error, None),
        agent(5, Look::Working, Some("/work/gamma")),
    ];
    // Plain: the projects in the order of their first tab, what is in none last.
    assert_eq!(plain(&rows, true), [0, 1, 2, 3, 5, 4]);
    let sections = by_need(&rows, sections(&rows, true, &[]));
    let groups: Vec<(Option<String>, Vec<usize>)> =
        sections[0].groups.iter().map(|group| (group.project.as_ref().map(|path| path.display().to_string()), group.rows.iter().map(|at| rows[*at].place).collect())).collect();
    assert_eq!(
        groups,
        [
            (Some("/work/beta".to_string()), vec![3, 2]),
            (None, vec![4]),
            (Some("/work/alpha".to_string()), vec![1, 0]),
            (Some("/work/gamma".to_string()), vec![5]),
        ],
        "beta has a tab that asks, what is in no project has one that failed, alpha one that finished unseen; gamma only works, so it is the last"
    );
}

#[test]
fn the_pinned_group_stays_first_and_a_machine_keeps_its_place_and_its_name() {
    let rows = vec![
        agent(0, Look::Working, Some("/work/alpha")),
        Row { pinned: true, ..agent(1, Look::Idle, Some("/work/alpha")) },
        Row { pinned: true, ..agent(2, Look::Error, Some("/work/beta")) },
        agent(3, Look::Waiting, Some("/work/beta")),
        Row { machine: Some("far".to_string()), ..agent(4, Look::Working, Some("/work/alpha")) },
        Row { machine: Some("far".to_string()), ..agent(5, Look::Waiting, Some("/work/alpha")) },
    ];
    let before = sections(&rows, true, &[]);
    let after = by_need(&rows, before.clone());
    assert_eq!(after.len(), before.len(), "the same machines");
    assert_eq!(after.iter().map(|section| (&section.machine, &section.name)).collect::<Vec<_>>(), before.iter().map(|section| (&section.machine, &section.name)).collect::<Vec<_>>());
    assert!(after[0].groups[0].pinned, "the pinned tabs are still the first group of this Mac, though the other project asks");
    let places = |section: &Section| -> Vec<Vec<usize>> { section.groups.iter().map(|group| group.rows.iter().map(|at| rows[*at].place).collect()).collect() };
    assert_eq!(places(&after[0]), [vec![2, 1], vec![3], vec![0]], "the pinned rows are in the order too: what failed, then what said nothing");
    assert_eq!(places(&after[1]), [vec![5, 4]], "and the other computer's own rows");
    assert!(after[0].groups.iter().all(|group| group.headed), "this Mac has three groups and each says its name, as it did");
    assert!(!after[1].groups[0].headed, "the one project of the other computer is not told by its name, as it was not");
}

#[test]
fn nothing_is_added_dropped_or_moved_to_another_project() {
    let rows: Vec<Row> = (0..12)
        .map(|tab| {
            let look = [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle][tab % 5];
            agent(tab as u64, look, Some(["/work/a", "/work/b", "/work/c"][tab % 3]))
        })
        .collect();
    let before = sections(&rows, true, &[]);
    let after = by_need(&rows, before.clone());
    let sorted = |sections: &[Section]| -> Vec<(Option<PathBuf>, Vec<usize>)> {
        let mut found: Vec<(Option<PathBuf>, Vec<usize>)> = sections
            .iter()
            .flat_map(|section| &section.groups)
            .map(|group| {
                let mut ats = group.rows.clone();
                ats.sort();
                (group.project.clone(), ats)
            })
            .collect();
        found.sort();
        found
    };
    assert_eq!(sorted(&after), sorted(&before), "each project has the rows it had");
    assert_eq!(by_need(&rows, after.clone()), after, "a list that is in order is not moved again");
}

#[test]
fn rows_that_stand_alike_stay_in_the_order_of_the_tabs_whatever_their_number() {
    let rows: Vec<Row> = (0..40).map(|tab| agent(tab, if tab % 2 == 0 { Look::Working } else { Look::Waiting }, None)).collect();
    let wanted: Vec<usize> = (0..40).filter(|tab| tab % 2 == 1).chain((0..40).filter(|tab| tab % 2 == 0)).collect();
    assert_eq!(drawn(&rows, true), wanted);
}

#[test]
fn a_list_with_nothing_in_it_and_a_list_with_one_row_are_what_they_were() {
    assert!(by_need(&[], sections(&[], true, &[])).is_empty());
    let one = [agent(0, Look::Waiting, Some("/work/alpha"))];
    assert_eq!(drawn(&one, true), [0]);
    let after = by_need(&one, sections(&one, true, &[]));
    assert!(!after[0].groups[0].headed, "one project is not told by its name: the sort leaves that as it was");
}
