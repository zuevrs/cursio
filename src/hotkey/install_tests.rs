//! The handler of the system's hot-key events is put in place until a call of it works, and not asked for again after that (b4601). The call of the system is a stand-in that says what the test
//! tells it to, so nothing here asks a system for a key.

use super::*;
use std::cell::Cell;
use std::sync::Mutex;

#[test]
fn a_handler_that_the_system_would_not_take_is_asked_for_again_by_the_next_key_and_one_that_it_took_is_not() {
    let installed = Mutex::new(false);
    let asked = Cell::new(0);
    let says = |code: i32| {
        asked.set(asked.get() + 1);
        code
    };
    assert_eq!(install_until_it_works(&installed, || says(-9878)), -9878, "the first key is told that the system would not listen");
    assert_eq!(install_until_it_works(&installed, || says(0)), 0, "the next key asks again, and the system listens now");
    assert_eq!(install_until_it_works(&installed, || says(-1)), 0, "once it listens it is not asked again, whatever the stand-in would say");
    assert_eq!(asked.get(), 2, "the call that failed and the call that worked are the two that were made");
}

#[test]
fn a_handler_that_fails_each_time_is_asked_for_by_each_key() {
    let installed = Mutex::new(false);
    let asked = Cell::new(0);
    for _ in 0..3 {
        assert_eq!(
            install_until_it_works(&installed, || {
                asked.set(asked.get() + 1);
                -50
            }),
            -50
        );
    }
    assert_eq!(asked.get(), 3, "a key is never registered with the system while nothing listens for it");
}
