//! What a tab with no agent in it has going on, as the model of the list tells it (`build117`, t1): the row says nothing by default, so the
//! list is what it was; with a program that runs, or one that ended unseen, the eye keeps the row, in any project and on any computer.

use super::*;

pub(super) fn row(tab: u64, machine: Option<&str>, idle: Idle) -> Row {
    Row {
        tab,
        place: tab as usize,
        title: format!("tab {tab}"),
        second: "~/work".to_string(),
        folder: Some("~/work".to_string()),
        face: Face::Initials("X".to_string()),
        tint: 0x888888.into(),
        look: Look::Idle,
        limit: false,
        agents: 0,
        held: None,
        unread: false,
        machine: machine.map(str::to_string),
        project: None,
        front: false,
        facts: Default::default(),
        pinned: false,
        started_by: None,
        parent: None,
        panes: 0,
        marks: Vec::new(),
        others: 0,
        idle,
        each: Vec::new(),
        colour: true,
        wash: None,
        model: None,
        kept: Default::default(),
        sleep: None,
        called: false,
    }
}

fn places(rows: &[Row], activity: bool) -> Vec<usize> {
    top_to_bottom(rows, &sections(rows, activity, &[]))
}

#[test]
fn a_row_says_nothing_of_a_program_unless_the_window_told_it() {
    assert_eq!(Idle::default(), Idle::Nothing);
    let quiet = row(1, None, Idle::default());
    assert!(!is_active(&quiet) && !is_listed(&quiet, true), "a shell with nothing going on is left out, as it always was");
    assert!(is_listed(&quiet, false));
}

#[test]
fn the_eye_keeps_a_tab_where_a_program_runs_and_one_where_a_program_ended_unseen() {
    let rows = [
        row(0, None, Idle::Nothing),
        row(1, None, Idle::Running("cargo".to_string())),
        row(2, None, Idle::Ended("make".to_string())),
        row(3, None, Idle::Nothing),
    ];
    assert_eq!(places(&rows, true), [1, 2]);
    assert_eq!(places(&rows, false), [0, 1, 2, 3], "with the eye off every tab is listed, whatever it says");
    assert!(rows.iter().map(is_active).eq([false, true, true, false]));
}

#[test]
fn the_words_under_the_title_and_the_dot_of_a_program_are_what_the_row_asks_for() {
    assert_eq!(Idle::Nothing.words(), None);
    assert_eq!(Idle::Running("cargo".to_string()).words().as_deref(), Some("Running cargo"));
    assert_eq!(Idle::Ended("dash.py".to_string()).words().as_deref(), Some("Ended dash.py"));
    assert_eq!(Idle::Nothing.status(), None);
    assert_eq!(Idle::Running("cargo".to_string()).status(), None, "nobody has told what a program that runs is at");
    assert_eq!(Idle::Ended("cargo".to_string()).status(), Some(crate::mark::Status::Unseen), "what ended unseen is the quiet dot");
}

#[test]
fn a_tab_of_another_computer_is_kept_the_same_way_under_its_own_heading() {
    let rows = [
        row(0, None, Idle::Nothing),
        row(1, Some("devbox"), Idle::Running("npm".to_string())),
        row(2, Some("devbox"), Idle::Nothing),
        row(3, None, Idle::Ended("cargo".to_string())),
    ];
    let list = sections(&rows, true, &[]);
    let names: Vec<(&str, Vec<usize>)> = list
        .iter()
        .map(|section| (section.name.as_str(), section.groups.iter().flat_map(|group| group.rows.iter().map(|at| rows[*at].place)).collect()))
        .collect();
    assert_eq!(names, [(this_mac(), vec![3]), ("devbox", vec![1])]);
}

#[test]
fn the_front_tab_where_a_program_runs_is_listed_and_one_where_nothing_goes_on_is_not() {
    let mut front = row(0, None, Idle::Running("cargo".to_string()));
    front.front = true;
    assert!(is_listed(&front, true), "the list has the tab in front, so the bar need not name it (`top`)");
    front.idle = Idle::Nothing;
    assert!(!is_listed(&front, true));
}

#[test]
fn an_agent_in_the_tab_is_listed_for_the_agent_and_a_program_that_ended_adds_nothing_to_its_words() {
    let mut busy = row(0, None, Idle::Nothing);
    busy.agents = 1;
    assert!(is_active(&busy));
    busy.idle = Idle::Ended("cargo".to_string());
    assert!(is_active(&busy), "still listed");
}
