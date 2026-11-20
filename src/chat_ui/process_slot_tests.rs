//! The slot that holds what the window sets for every thread (`Slot`): the lock that the program has and no test compiled before (b3012).

use super::*;
use std::sync::Arc;

#[test]
fn what_one_thread_puts_in_the_slot_every_thread_reads_and_the_last_put_is_all_of_it() {
    static SLOT: Slot<Vec<u32>> = Slot::new(Vec::new());
    assert!(SLOT.get().is_empty(), "a slot that nothing was put in holds the default");
    SLOT.set(vec![1, 2, 3]);
    let seen = std::thread::spawn(|| SLOT.get()).join().expect("a thread that reads the slot");
    assert_eq!(seen, [1, 2, 3], "another thread reads what was put");
    SLOT.set(vec![9]);
    assert_eq!(SLOT.get(), [9], "a put replaces what was there and never adds to it");
    std::thread::spawn(|| SLOT.set(vec![4, 5])).join().expect("a thread that puts into the slot");
    assert_eq!(SLOT.get(), [4, 5], "what another thread put is what this one reads");
}

#[test]
fn the_slot_of_an_optional_value_is_none_until_one_is_put() {
    let slot: Slot<Option<String>> = Slot::new(None);
    assert_eq!(slot.get(), None);
    slot.set(Some("aurora".to_string()));
    assert_eq!(slot.get().as_deref(), Some("aurora"));
}

#[test]
fn a_slot_that_a_thread_died_holding_is_read_as_the_default_and_a_put_to_it_is_left_alone() {
    let slot = Arc::new(Slot::new(vec![7u32]));
    let dying = slot.clone();
    let died = std::thread::spawn(move || {
        let _held = dying.0.write().expect("the lock is ours");
        panic!("a thread that dies while it holds the lock");
    })
    .join();
    assert!(died.is_err(), "the thread died holding the lock");
    assert_eq!(slot.get(), Vec::<u32>::new(), "a lock that was poisoned reads as nothing");
    slot.set(vec![8]);
    assert_eq!(slot.get(), Vec::<u32>::new(), "and a put to it does not panic and puts nothing");
}
