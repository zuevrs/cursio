//! The rows of a computer that is not in front, and the fold of a whole computer (`build131_tab_list_computers_and_eye`, b754). No window is here;
//! the headings, the press and the veil are `workspace/sidebar_computers_tests.rs`.

use super::idle_tests::row as shell;
use super::*;

/// A tab with an agent in it that looks `look`, in the project `project`, on the computer `machine`.
fn agent(tab: u64, look: Look, project: &str, machine: &str) -> Row {
    Row { look, agents: 1, project: Some(PathBuf::from(project)), ..shell(tab, Some(machine), Idle::Nothing) }
}

fn listed(sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).copied().collect()
}

#[test]
fn a_row_of_another_computer_keeps_what_it_says_and_loses_what_would_be_stale_or_is_the_front_window_s() {
    let mut told = agent(4, Look::Working, "/w/api", "studio");
    told.front = true;
    told.held = Some(95);
    told.facts.ports = vec![3000];
    told.each = vec![Each { pane: 9, title: "claude".to_string(), words: "Working".to_string(), status: None, focused: true }];
    told.unread = true;
    told.pinned = true;
    let far = as_far(told.clone());
    assert!(!far.front, "the tab in front of the other computer is not the tab in front of the window");
    assert_eq!(far.held, None, "the age of a look is stale a moment after it is told");
    assert!(far.facts.is_empty() && far.each.is_empty(), "the card's facts and the lines of busy panes are the other window's own");
    // What the row says is kept: its tab, its place, its name, how it stands and where it is grouped.
    assert_eq!((far.tab, far.place, far.title.as_str(), far.look, far.agents), (4, 4, "tab 4", Look::Working, 1));
    assert!(far.unread && far.pinned && far.machine.as_deref() == Some("studio") && far.project.as_deref() == Some(std::path::Path::new("/w/api")));
}

#[test]
fn a_row_that_is_told_again_with_the_same_words_is_equal_to_the_one_before_whatever_the_clock_says() {
    let first = as_far(Row { held: Some(10), ..agent(1, Look::Working, "/w/api", "studio") });
    let later = as_far(Row { held: Some(11), ..agent(1, Look::Working, "/w/api", "studio") });
    assert!(first == later, "an age that moved is no news: the list in front is not drawn again for it");
    let changed = as_far(Row { second: "Reading src/main.rs".to_string(), ..agent(1, Look::Working, "/w/api", "studio") });
    assert!(first != changed, "what the agent says now is news");
    let asks = as_far(agent(1, Look::Waiting, "/w/api", "studio"));
    assert!(first != asks, "so is how it stands");
}

#[test]
fn a_fold_of_a_computer_puts_away_what_is_quiet_and_leaves_what_waits_and_says_how_many_it_put_away() {
    let rows = [
        agent(0, Look::Working, "/w/api", "studio"),
        agent(1, Look::Waiting, "/w/api", "studio"),
        shell(2, Some("studio"), Idle::Nothing),
        agent(3, Look::Error, "/w/web", "studio"),
        agent(4, Look::Idle, "/w/web", "studio"),
        Row { front: true, ..agent(5, Look::Working, "/w/web", "studio") },
    ];
    let sections = sections(&rows, false, &[]);
    assert_eq!(listed(&sections), [0, 1, 3, 4, 5, 2], "the list as it is: the projects in the order of their first tab, the tabs of none last");
    let (left, away) = put_away(&rows, sections);
    // What asks (1), what failed (3) and the tab in front (5) stay; what works (0), an agent that said nothing (4) and a shell (2) go.
    assert_eq!(listed(&left), [1, 3, 5]);
    assert_eq!(away, 3, "the heading says how many are away");
}

#[test]
fn a_group_with_no_row_left_is_dropped_with_its_heading_and_a_computer_with_none_has_no_section() {
    let rows = [agent(0, Look::Working, "/w/api", "studio"), shell(1, Some("studio"), Idle::Nothing), agent(2, Look::Waiting, "/w/web", "studio")];
    let (left, away) = put_away(&rows, sections(&rows, false, &[]));
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].groups.len(), 1, "api and the tabs of no project went, and with them their headings");
    assert_eq!(left[0].groups[0].name, "web");
    assert_eq!(away, 2);
    let quiet = [agent(0, Look::Working, "/w/api", "studio"), shell(1, Some("studio"), Idle::Nothing)];
    let (left, away) = put_away(&quiet, sections(&quiet, false, &[]));
    assert!(left.is_empty(), "a computer whose rows are all quiet has nothing under its heading but the number");
    assert_eq!(away, 2);
}

#[test]
fn nothing_folded_is_the_list_as_it_was_and_what_waits_is_all_there_is_to_leave() {
    let rows = [agent(0, Look::Waiting, "/w/api", "studio"), agent(1, Look::Error, "/w/web", "studio")];
    let before = sections(&rows, false, &[]);
    let (after, away) = put_away(&rows, before.clone());
    assert_eq!(after, before, "every row waits: the fold has nothing to put away");
    assert_eq!(away, 0);
    // With the eye on the rows that are not listed are not counted as put away either: they were never in the list.
    let mixed = [agent(0, Look::Working, "/w/api", "studio"), shell(1, Some("studio"), Idle::Nothing)];
    let (left, away) = put_away(&mixed, sections(&mixed, true, &[]));
    assert!(listed(&left).is_empty());
    assert_eq!(away, 1, "only the agent was in the list to be put away, the shell was left out by the eye already");
}

#[test]
fn the_quiet_line_says_what_the_list_has_nothing_to_show_for() {
    assert_eq!(quiet_line(true, true), "No agent is running here", "the eye is on and nothing goes on there: the words the list in front says for itself");
    assert_eq!(quiet_line(true, false), "No tabs open");
    assert_eq!(quiet_line(false, true), "Not connected");
    assert_eq!(quiet_line(false, false), "Not connected", "a computer that was not reached has no tabs known, whatever the eye says");
}

#[test]
fn the_keys_walk_every_computers_rows_in_the_order_the_headings_stand_and_a_number_says_the_row_it_goes_to() {
    // b900: this Mac (0) has its tabs at places 0 and 1, studio (1) draws two rows and lab (2) draws one.
    let far = vec![Vec::new(), vec![7, 9], vec![3]];
    let order = drawn_order(0, &[0, 1], &far);
    let studio = |tab| Stop::Far { computer: 1, tab };
    let lab = Stop::Far { computer: 2, tab: 3 };
    assert_eq!(order, [Stop::Own(0), Stop::Own(1), studio(7), studio(9), lab], "the rows of each computer stand under its heading, the one in front in its own place");
    // With studio in front its own rows stand in its place and this Mac's rows are the far ones above them.
    let far = vec![vec![4, 5], Vec::new(), vec![3]];
    let order = drawn_order(1, &[0, 1], &far);
    let mac = |tab| Stop::Far { computer: 0, tab };
    assert_eq!(order, [mac(4), mac(5), Stop::Own(0), Stop::Own(1), lab]);
    // Next and Previous go round the whole list, into the first computer's rows from the last.
    assert_eq!(step(&order, Stop::Own(1), 1), Some(lab));
    assert_eq!(step(&order, lab, 1), Some(mac(4)), "round the end");
    assert_eq!(step(&order, mac(4), -1), Some(lab), "and round the start");
    // The numbers are told by the same rule as the tabs': the third key goes to the third row, the ninth to the last.
    assert_eq!(crate::tabs::tab_for_key(&order, 2), Some(Stop::Own(0)));
    assert_eq!(crate::tabs::tab_for_key(&order, 8), Some(lab));
    let numbers = crate::tabs::key_numbers(&order);
    assert_eq!(numbers.iter().map(|(_, number)| *number).collect::<Vec<_>>(), [1, 2, 3, 4, 5], "with five rows each has its place: a number is on every row of every computer");
    assert_eq!(numbers[2], (Stop::Own(0), 3));
    // A computer with nothing to draw has no place in the walk, and a list of one computer's rows is what it was.
    assert_eq!(drawn_order(0, &[0, 1], &[Vec::new(), Vec::new()]), [Stop::Own(0), Stop::Own(1)]);
}
