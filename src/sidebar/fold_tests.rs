//! A project's heading folds on a press (`build130_tab_list_one_list`, group 5): `folded` puts away the tabs of a folded project, but the one in front and
//! the ones that wait for the person, and says how many it put away. No window is here; the heading and its press are `workspace/tab_list_fold_tests.rs`.

use super::idle_tests::row as shell;
use super::*;
use std::path::Path;

/// A tab with an agent in it that looks `look`, in the project `project`.
fn agent(tab: u64, look: Look, project: &str) -> Row {
    Row { look, agents: 1, project: Some(PathBuf::from(project)), ..shell(tab, None, Idle::Nothing) }
}

/// A tab with a shell in it, in the project `project`.
fn terminal(tab: u64, project: &str) -> Row {
    Row { project: Some(PathBuf::from(project)), ..shell(tab, None, Idle::Nothing) }
}

fn in_front(row: Row) -> Row {
    Row { front: true, ..row }
}

/// The sections of `rows` with the projects of `folded` folded.
fn after(rows: &[Row], activity: bool, folded: &[&str]) -> Vec<Section> {
    super::folded(rows, sections(rows, activity, &[]), |root| folded.iter().any(|one| Path::new(one) == root))
}

fn listed(sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).map(|at| *at).collect()
}

#[test]
fn a_fold_puts_away_the_quiet_tabs_of_a_project_and_leaves_the_one_in_front_and_the_ones_that_wait() {
    let rows = [
        in_front(terminal(0, "/w/alpha")),
        agent(1, Look::Working, "/w/alpha"),
        agent(2, Look::Waiting, "/w/alpha"),
        agent(3, Look::Error, "/w/alpha"),
        agent(4, Look::Done, "/w/alpha"),
        agent(5, Look::Idle, "/w/alpha"),
        terminal(6, "/w/alpha"),
        agent(7, Look::Working, "/w/beta"),
        terminal(8, "/w/beta"),
    ];
    assert_eq!(listed(&after(&rows, false, &[])), [0, 1, 2, 3, 4, 5, 6, 7, 8], "nothing folded is the list as it always was");
    let folded = after(&rows, false, &["/w/alpha"]);
    // The front tab (0), what asks (2), what failed (3) and what finished unseen (4) stay; what works (1), an agent that said nothing (5) and a shell (6) go.
    assert_eq!(listed(&folded), [0, 2, 3, 4, 7, 8]);
    let (alpha, beta) = (&folded[0].groups[0], &folded[0].groups[1]);
    assert!(alpha.folded && alpha.hidden == 3, "the heading says it is folded and how many it put away: {alpha:?}");
    assert!(!beta.folded && beta.hidden == 0, "another project is as it was");
    assert!(alpha.headed && beta.headed, "both keep their heading, which is what a press unfolds with");
}

#[test]
fn a_project_whose_tabs_are_all_quiet_and_none_in_front_keeps_its_heading_and_no_row() {
    let rows = [in_front(terminal(0, "/w/beta")), terminal(1, "/w/alpha"), agent(2, Look::Working, "/w/alpha")];
    let folded = after(&rows, false, &["/w/alpha"]);
    assert_eq!(listed(&folded), [0]);
    let alpha = folded[0].groups.iter().find(|group| group.name == "alpha").expect("the heading stays");
    assert!(alpha.rows.is_empty() && alpha.folded && alpha.hidden == 2 && alpha.headed);
}

#[test]
fn what_cannot_be_pressed_is_never_folded_the_pinned_tabs_the_tabs_of_no_project_and_a_lone_project_with_no_heading() {
    let pinned = Row { pinned: true, ..terminal(0, "/w/alpha") };
    let loose = shell(1, None, Idle::Nothing);
    let rows = [pinned, loose, terminal(2, "/w/alpha"), in_front(terminal(3, "/w/beta"))];
    // Folding the project of a pinned tab leaves the pinned tab, and nothing folds the tabs that are in no project.
    let folded = after(&rows, false, &["/w/alpha", "/w/beta", ""]);
    assert_eq!(listed(&folded), [0, 3, 1], "the pinned, the front tab of beta, the loose tab: only the quiet tab of alpha went");
    let named = |name: &str| folded[0].groups.iter().find(|group| group.name == name).expect(name);
    assert!(!named(PINNED).folded && !named(OTHER).folded);
    // A list of one project has no heading to press and is never folded, whatever the strip remembers of it.
    let lone = [terminal(0, "/w/alpha"), agent(1, Look::Working, "/w/alpha")];
    assert_eq!(after(&lone, false, &["/w/alpha"]), sections(&lone, false, &[]), "no heading, no fold");
}

#[test]
fn the_eye_counts_only_what_it_lists_and_a_fold_never_adds_a_row() {
    let rows = [
        agent(0, Look::Working, "/w/alpha"),
        terminal(1, "/w/alpha"),
        in_front(agent(2, Look::Idle, "/w/alpha")),
        agent(3, Look::Working, "/w/beta"),
    ];
    // With the eye on the quiet shell is not listed at all, so it is not "away": the list is what the eye makes of it, then what the fold leaves.
    let folded = after(&rows, true, &["/w/alpha"]);
    assert_eq!(listed(&folded), [2, 3]);
    assert_eq!(folded[0].groups[0].hidden, 1, "one tab went away (the one at work), the shell was never listed");
    let folds: [&[&str]; 3] = [&[], &["/w/alpha"], &["/w/alpha", "/w/beta"]];
    for fold in folds {
        let kept = listed(&after(&rows, true, fold));
        let all = listed(&sections(&rows, true, &[]));
        assert!(kept.iter().all(|at| all.contains(at)), "a fold only takes rows away: {kept:?} of {all:?}");
    }
}
