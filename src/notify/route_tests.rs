//! Where a press on a banner comes to when more than one pane holds the Thread that it was about (`address::arrive`). A Thread of one name can stand in two projects that are called alike
//! (a copy of it, or the same session resumed in two folders), and a banner must come back to the project that it began with, not to the lowest number. Plain words over paths: nothing here
//! touches the system or a window.

use super::address::{Anchor, Arrival, Seat, arrive};
use std::path::PathBuf;

const THREAD: &str = "t-1";
const WORK: &str = "/w/work/api";
const OSS: &str = "/w/oss/api";

fn anchor(project: Option<&str>, thread: Option<&str>) -> Anchor {
    Anchor { project: project.map(PathBuf::from), thread: thread.map(str::to_string) }
}

fn seat(pane: u32, project: Option<&str>, thread: Option<&str>) -> Seat {
    Seat { pane, project: project.map(PathBuf::from), thread: thread.map(str::to_string) }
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

#[cfg(windows)]
#[test]
fn on_windows_the_drive_and_the_folder_of_the_project_tell_the_twins_apart() {
    let (work, oss) = (r"C:\work\api", r"D:\oss\api");
    let seats = [seat(3, Some(work), Some(THREAD)), seat(9, Some(oss), Some(THREAD))];
    assert_eq!(arrive(30, Some(&anchor(Some(oss), Some(THREAD))), &seats), Arrival::Pane(9));
    assert_eq!(arrive(30, Some(&anchor(Some(work), Some(THREAD))), &seats), Arrival::Pane(3));
}
