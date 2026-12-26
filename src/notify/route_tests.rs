//! Where a press on a banner comes to when more than one pane holds the Thread that it was about (`address::arrive`). A Thread of one name can stand in two projects that are called alike
//! (a copy of it, or the same session resumed in two folders), and a banner must come back to the project that it began with, not to the lowest number. Plain words over paths: nothing here
//! touches the system or a window.

use super::address::{Anchor, Arrival, Seat, arrive};
use std::path::PathBuf;

const THREAD: &str = "t-1";
const WORK: &str = "/w/work/api";
const OSS: &str = "/w/oss/api";

fn anchor(project: Option<&str>, thread: Option<&str>) -> Anchor {
    Anchor { project: project.map(PathBuf::from), thread: thread.map(str::to_string), recipient: None }
}

fn seat(pane: u32, project: Option<&str>, thread: Option<&str>) -> Seat {
    Seat { pane, project: project.map(PathBuf::from), thread: thread.map(str::to_string), carried: Vec::new() }
}

/// A pane whose Thread went on from the sessions `carried` (its agent was switched, and what the agents before it held is carried by the pane that took their place).
fn heir(pane: u32, project: Option<&str>, thread: Option<&str>, carried: &[&str]) -> Seat {
    Seat { carried: carried.iter().map(|id| id.to_string()).collect(), ..seat(pane, project, thread) }
}

#[test]
fn the_pane_that_was_told_is_the_one_while_it_holds_the_thread_whatever_the_numbers_are() {
    let seats = [seat(3, Some(WORK), Some(THREAD)), seat(9, Some(OSS), Some(THREAD))];
    assert_eq!(arrive(9, Some(&anchor(Some(OSS), Some(THREAD))), &seats), Arrival::Pane(9), "the pane of the project that has the higher number");
    assert_eq!(arrive(3, Some(&anchor(Some(WORK), Some(THREAD))), &seats), Arrival::Pane(3));
}

#[test]
fn a_pane_of_the_banners_own_project_comes_before_a_lower_number_of_a_project_that_is_called_alike() {
    // The pane that the banner was told for is closed. Both projects are called `api` and both hold the Thread of that name; the one of `work` has the lower number.
    let seats = [seat(3, Some(WORK), Some(THREAD)), seat(9, Some(OSS), Some(THREAD))];
    assert_eq!(arrive(30, Some(&anchor(Some(OSS), Some(THREAD))), &seats), Arrival::Pane(9));
    assert_eq!(arrive(30, Some(&anchor(Some(WORK), Some(THREAD))), &seats), Arrival::Pane(3));
}

#[test]
fn of_several_panes_of_the_banners_project_that_hold_the_thread_the_lowest_number_is_the_one() {
    let seats = [seat(3, Some(WORK), Some(THREAD)), seat(12, Some(OSS), Some(THREAD)), seat(9, Some(OSS), Some(THREAD))];
    assert_eq!(arrive(30, Some(&anchor(Some(OSS), Some(THREAD))), &seats), Arrival::Pane(9));
}

#[test]
fn a_thread_that_went_to_another_project_is_still_found_where_it_is() {
    assert_eq!(arrive(30, Some(&anchor(Some(OSS), Some(THREAD))), &[seat(3, Some(WORK), Some(THREAD))]), Arrival::Pane(3));
}

#[test]
fn panes_that_are_in_no_project_of_the_banner_fall_to_the_lowest_number_as_they_did() {
    let seats = [seat(9, Some(OSS), Some(THREAD)), seat(5, None, Some(THREAD)), seat(7, Some(WORK), Some(THREAD))];
    assert_eq!(arrive(30, Some(&anchor(None, Some(THREAD))), &seats), Arrival::Pane(5), "a banner that kept no project");
    assert_eq!(arrive(30, Some(&anchor(Some("/w/docs"), Some(THREAD))), &seats), Arrival::Pane(5), "a project in which no pane holds it");
}

#[test]
fn a_pane_that_holds_another_thread_does_not_count_as_holding_this_one() {
    let seats = [seat(3, Some(OSS), Some("t-2")), seat(9, Some(WORK), Some(THREAD))];
    assert_eq!(arrive(30, Some(&anchor(Some(OSS), Some(THREAD))), &seats), Arrival::Pane(9), "the pane of the project has another Thread");
}

#[test]
fn a_thread_whose_agent_was_switched_is_found_in_the_pane_that_took_its_place() {
    // The pane that the banner was told for is gone: the Thread went on with another agent in pane 2, which holds that agent's session and carries the one the banner names.
    // Pane 5 is another tab of the same project, with a Thread of its own.
    let seats = [seat(5, Some(WORK), Some("t-9")), heir(2, Some(WORK), Some("t-2"), &[THREAD])];
    assert_eq!(arrive(1, Some(&anchor(Some(WORK), Some(THREAD))), &seats), Arrival::Pane(2), "not the project's first tab");
    assert_eq!(arrive(1, Some(&anchor(None, Some(THREAD))), &[heir(2, None, Some("t-2"), &[THREAD])]), Arrival::Pane(2), "a Thread that is in no project");
}

#[test]
fn a_thread_that_went_on_twice_is_found_by_the_banner_of_each_agent_that_had_it() {
    let seats = [heir(4, Some(WORK), Some("t-3"), &[THREAD, "t-2"])];
    for before in [THREAD, "t-2"] {
        assert_eq!(arrive(1, Some(&anchor(Some(WORK), Some(before))), &seats), Arrival::Pane(4), "the banner of {before}");
    }
}

#[test]
fn of_two_projects_called_alike_the_thread_that_went_on_is_the_one_of_the_banners_project() {
    let seats = [heir(2, Some(WORK), Some("t-2"), &[THREAD]), heir(9, Some(OSS), Some("t-7"), &[THREAD])];
    assert_eq!(arrive(1, Some(&anchor(Some(OSS), Some(THREAD))), &seats), Arrival::Pane(9));
    assert_eq!(arrive(1, Some(&anchor(Some(WORK), Some(THREAD))), &seats), Arrival::Pane(2));
}

#[test]
fn the_pane_that_holds_the_thread_comes_before_one_that_went_on_from_it() {
    // A way back to the agent began pane 3 in the old session again, and pane 2 carries it: the one that holds the session is the Thread, though its number is higher.
    let seats = [heir(2, Some(WORK), Some("t-2"), &[THREAD]), seat(3, Some(WORK), Some(THREAD))];
    assert_eq!(arrive(1, Some(&anchor(Some(WORK), Some(THREAD))), &seats), Arrival::Pane(3));
}

#[test]
fn a_thread_that_went_on_from_another_session_is_not_this_one() {
    let seats = [heir(2, Some(WORK), Some("t-2"), &["t-0"]), seat(5, Some(WORK), Some("t-9"))];
    assert_eq!(arrive(1, Some(&anchor(Some(WORK), Some(THREAD))), &seats), Arrival::Project(PathBuf::from(WORK)), "its Thread is gone: the project's tab, as ever");
    assert_eq!(arrive(1, Some(&anchor(None, Some(THREAD))), &seats), Arrival::Gone);
}

#[cfg(windows)]
#[test]
fn a_local_banner_recognises_the_same_windows_folder_and_returns_its_current_spelling() {
    use super::address::arrive_local;
    let now = r"C:\Work\Папка";
    let before = anchor(Some("c:/work/папка"), Some(THREAD));
    let seats = [seat(2, Some(r"D:\Work\Папка"), Some(THREAD)), seat(5, Some(now), Some(THREAD))];
    assert_eq!(arrive_local(17, Some(&before), &seats), Arrival::Pane(5));
    let project_only = anchor(Some("c:/work/папка"), None);
    assert_eq!(arrive_local(17, Some(&project_only), &seats), Arrival::Project(now.into()));
    let remote = [seat(2, Some("/repo/API"), Some(THREAD)), seat(5, Some("/repo/api"), Some(THREAD))];
    assert_eq!(arrive(17, Some(&anchor(Some("/repo/api"), Some(THREAD))), &remote), Arrival::Pane(5));
}

#[cfg(windows)]
#[test]
fn on_windows_the_drive_and_the_folder_of_the_project_tell_the_twins_apart() {
    let (work, oss) = (r"C:\work\api", r"D:\oss\api");
    let seats = [seat(3, Some(work), Some(THREAD)), seat(9, Some(oss), Some(THREAD))];
    assert_eq!(arrive(30, Some(&anchor(Some(oss), Some(THREAD))), &seats), Arrival::Pane(9));
    assert_eq!(arrive(30, Some(&anchor(Some(work), Some(THREAD))), &seats), Arrival::Pane(3));
}
