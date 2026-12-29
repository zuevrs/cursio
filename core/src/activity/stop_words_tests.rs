//! The words of an agent that ended because it was stopped, told from the words of one that finished: one place says which they are (`is_stop_words`), so that no list of agents says
//! that a stopped one is done and none quotes what it ended with as its answer.

use super::*;

#[test]
fn the_words_of_a_stop_are_told_from_an_answer() {
    for said in ["Cancelled", "cancelled", " Canceled\n", "Stopped", "Stopped: out of tokens", "Stopped to send your message"] {
        assert!(is_stop_words(said), "{said:?}");
    }
    for said in ["", "Done", "Finished the work", "Stoppage", "Not stopped", "Cancelled by the proxy"] {
        assert!(!is_stop_words(said), "{said:?}");
    }
}

#[test]
fn the_reason_of_a_stop_is_what_follows_the_word_and_the_plain_stop_has_none() {
    assert_eq!(stop_reason("Stopped: out of tokens").as_deref(), Some("out of tokens"));
    assert_eq!(stop_reason("Stopped to send your message").as_deref(), Some("to send your message"));
    for plain in ["Cancelled", "Stopped", "Stopped:"] {
        assert_eq!(stop_reason(plain), None, "{plain:?}");
    }
    assert_eq!(stop_reason("All tests pass."), None, "words that are no stop have no reason of one");
}
