//! The right to work a window, given and taken back by the person's own press on the screen's permission control: the same window is lent again under a new lease, and a pause that the person set is
//! kept through the replacement. Over stand-ins for the platform and the agent: nothing real runs.

use super::tests::{Scene, scene, window};
use super::*;
use crate::screen::attended;
use crate::screen::attended_host::tests::THREAD;

/// Whether each lease that the platform was armed for may work, in the order that they were armed.
fn armed_to_work(scene: &Scene) -> Vec<bool> {
    scene.machine.said().iter().filter(|line| line.starts_with("arm ")).map(|line| line.contains("acts=true")).collect()
}

/// How far the strip says the agent reaches, and why the share stands still, where it does.
fn strip_says(scene: &Scene) -> (Option<ui::Reach>, Option<ui::PauseWhy>) {
    match scene.step() {
        ui::Step::Live(live) => (Some(live.reach), live.paused),
        _ => (None, None),
    }
}

/// Whether the controller holds the Thread's lease back: none where it holds no lease.
fn controller_holds(thread: &str) -> Option<bool> {
    attended::live().and_then(|open| open.controller().state(thread).lent.map(|lent| lent.held.is_some()))
}

#[test]
fn the_right_to_work_is_given_and_taken_back_by_lending_the_same_window_again() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert_eq!((strip_says(&scene).0, armed_to_work(&scene)), (Some(ui::Reach::Look), vec![false]), "a window is first lent for a look alone");

    scene.press(ui::Intent::Access(ui::Reach::Work));
    assert_eq!((strip_says(&scene).0, armed_to_work(&scene)), (Some(ui::Reach::Work), vec![false, true]), "the person's press lends it again, to work");

    scene.press(ui::Intent::Access(ui::Reach::Look));
    assert_eq!((strip_says(&scene).0, armed_to_work(&scene)), (Some(ui::Reach::Look), vec![false, true, false]), "taken back to a look: a lease that cannot work takes the place of the one that could");
}

#[test]
fn a_pause_that_the_person_set_is_kept_when_the_right_to_work_is_given_or_taken_back() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    // A paused share no longer offers a new grant. A press made just before the pause
    // can still arrive late, and granting it must keep both sides of the share paused.
    let grant = scene.take_press(ui::Intent::Access(ui::Reach::Work)).expect("the unpaused window offers control");
    scene.press(ui::Intent::Pause);
    assert_eq!((strip_says(&scene).1, controller_holds(THREAD)), (Some(ui::PauseWhy::Person), Some(true)), "the person paused it");

    assert!(scene.take_press(ui::Intent::Access(ui::Reach::Work)).is_none());
    assert_eq!(armed_to_work(&scene), vec![false]);
    scene.station.request(grant);
    scene.settle();
    for access in [ui::Reach::Work, ui::Reach::Look] {
        if access == ui::Reach::Look { scene.press(ui::Intent::Access(access)); }
        assert_eq!(strip_says(&scene), (Some(access), Some(ui::PauseWhy::Person)), "the right changed and the pause did not");
        assert_eq!(controller_holds(THREAD), Some(true), "the new lease is held back as the one before was: only the person lets it go on");
    }
    assert_eq!(armed_to_work(&scene), vec![false, true, false]);
    assert!(scene.take_press(ui::Intent::Access(ui::Reach::Work)).is_none());
}

#[test]
fn the_right_to_work_asked_for_where_nothing_is_open_is_not_a_yes_to_anything() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.station.request(ui::Request::Look { scope: window() });
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open(), "only a Go opens");
    assert_eq!(scene.asked_of_the_platform(), 0, "no window was touched");
}
