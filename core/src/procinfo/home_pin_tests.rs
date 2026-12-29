//! The pin of `procinfo::home()` that a test takes when it needs a home of its own (b644). It is of one thread (a test is one), it is put back when the guard
//! is dropped, a panic included, and it never touches the `HOME` of the process, which every test that runs at the same time reads. These tests are here and
//! not with the window tests because this file is built in the headless shape too, where the pin's functions would otherwise have no user.

use super::*;

#[test]
fn a_pin_is_what_home_says_until_it_is_dropped_and_then_home_is_the_one_it_was() {
    let before = home();
    let process_home = std::env::var_os("HOME");
    assert!(!home_is_pinned_in_test(), "a test starts with no pin");
    {
        let _pin = pin_home_in_test(PathBuf::from("/nowhere/a-test-made-up"));
        assert_eq!(home(), Some(PathBuf::from("/nowhere/a-test-made-up")), "the pin is the home");
        assert!(home_is_pinned_in_test(), "and it says that it is held (a window test that took its own home keeps it)");
        assert_eq!(std::env::var_os("HOME"), process_home, "and the HOME of the process, which the other tests read, is not touched");
    }
    assert_eq!(home(), before, "after the pin the home is the one it was");
    assert!(!home_is_pinned_in_test(), "and no pin is held");
}

#[test]
fn a_pin_taken_inside_another_gives_back_the_first_when_it_is_dropped_also_by_a_panic() {
    let (first, second) = (PathBuf::from("/nowhere/first"), PathBuf::from("/nowhere/second"));
    let _outer = pin_home_in_test(first.clone());
    {
        let _inner = pin_home_in_test(second.clone());
        assert_eq!(home(), Some(second.clone()));
    }
    assert_eq!(home(), Some(first.clone()), "the outer pin is back");
    let caught = std::panic::catch_unwind(|| {
        let _inner = pin_home_in_test(PathBuf::from("/nowhere/second"));
        panic!("a test that fails while it holds a pin");
    });
    assert!(caught.is_err());
    assert_eq!(home(), Some(first), "a panic drops the pin too: the next test on this thread finds the home it would have found");
}

#[test]
fn a_pin_is_of_the_thread_that_took_it_and_of_no_other() {
    let _pin = pin_home_in_test(PathBuf::from("/nowhere/this-thread"));
    let there = std::thread::spawn(home).join().expect("the thread ends");
    assert_ne!(there, Some(PathBuf::from("/nowhere/this-thread")), "another thread of the process (another test) reads the home of the process");
    assert_eq!(home(), Some(PathBuf::from("/nowhere/this-thread")));
}
