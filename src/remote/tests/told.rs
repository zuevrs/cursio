//! What a person is told of a failure to reach a computer (`told`): the sentence that Cursio made of it is kept to its last full stop, and what the system said is put in words.

use super::*;

#[test]
fn a_sentence_that_cursio_made_of_a_failure_keeps_its_full_stop_and_what_the_system_said_is_put_in_words() {
    // Settings reads this text: `is_missing` looks for `NOT_THERE`, which ends in a full stop that `why` would take off.
    let made = io::Error::other(NOT_THERE);
    assert_eq!(told(&made), NOT_THERE);
    assert!(is_missing(&told(&made)));
    assert!(!is_missing(&crate::io_words::why(&made)), "the full stop that `why` takes off is what `is_missing` looks for");
    // What the system said is not left as it said it (`No such file or directory (os error 2)`).
    assert_eq!(told(&io::Error::from_raw_os_error(2)), "it is not there");
}
