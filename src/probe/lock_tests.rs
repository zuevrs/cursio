//! The window lock does not leave a test waiting for itself, or for a holder that is stuck, with nothing said: a test that asks for it while it holds it fails at once with its own
//! name, and a test that waits behind a holder that has had it too long fails and names the holder (`take_window_lock`). A run once lost 55 minutes to a test that opened a second window
//! under the first: every window test of it waited behind that test, and it waited for itself.

use super::*;
use std::time::Duration;

/// The words of a panic that was caught.
fn said(payload: Box<dyn std::any::Any + Send>) -> String {
    payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string())).unwrap_or_default()
}

#[test]
#[should_panic(expected = "asked for the window lock while it holds it")]
fn a_test_that_asks_for_the_window_lock_while_it_holds_it_fails_at_once() {
    let _first = lock_window();
    let _second = lock_window();
}

#[test]
fn the_failure_of_a_test_that_would_wait_for_itself_names_the_test_and_the_way_out() {
    let _first = lock_window();
    let caught = std::panic::catch_unwind(lock_window).err().map(said).expect("a second ask from the thread that holds the lock fails");
    let me = std::thread::current().name().unwrap_or("a window test").to_owned();
    assert!(caught.contains(&me), "it says whose ask it was: {caught}");
    assert!(caught.contains("Let go of the first guard"), "and what to do: {caught}");
}

#[test]
fn a_test_that_waits_behind_a_holder_that_is_stuck_fails_and_names_the_holder() {
    let held = lock_window();
    let holder = std::thread::current().name().unwrap_or("a window test").to_owned();
    let waiter = std::thread::Builder::new()
        .name("probe::lock_tests::the_one_that_waits".into())
        .spawn(|| std::panic::catch_unwind(|| take_window_lock(Duration::from_millis(60), Duration::from_millis(5))).err().map(said))
        .expect("a thread starts");
    let failed = waiter.join().expect("the waiter ends").expect("a test that waits behind a stuck holder fails and does not wait for ever");
    drop(held);
    assert!(failed.contains(&holder), "it names the holder: {failed}");
    assert!(failed.contains("probe::lock_tests::the_one_that_waits"), "and itself: {failed}");
}

#[test]
fn a_test_that_waits_behind_a_holder_that_lets_go_in_time_gets_the_lock() {
    let held = lock_window();
    let waiter = std::thread::Builder::new()
        .name("probe::lock_tests::the_patient_one".into())
        .spawn(|| drop(take_window_lock(Duration::from_secs(60), Duration::from_millis(5))))
        .expect("a thread starts");
    std::thread::sleep(Duration::from_millis(40));
    assert!(!waiter.is_finished(), "it waits while the lock is held");
    drop(held);
    waiter.join().expect("and it has the lock once it is given back");
}
