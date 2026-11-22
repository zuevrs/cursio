//! The doors to the id of a request (b3381). `Copy request ID` on the card of a failed turn put the id alone on the clipboard, and what a person sends with an id (which agent, when, what the
//! service said) they had to find and write out. Now the press copies the id with those, with the secrets taken out of what the service said (`report::redact`). The menu of a message
//! of a failed turn has a line for it too: `Copy request ID` where the service gave an id, and where it gave none the line says so in words and copies nothing.

use super::*;
use crate::chat::{How, Item};
use crate::chat_states::plain_error_with;

const AT: i64 = 1_760_000_000;
const WITH_ID: &str = "it failed: 503 Service Unavailable (request_id: req_019abcdef01)";
const NO_ID: &str = "it failed: 503 Service Unavailable";
const WITH_KEY: &str = "it failed: 401 invalid credentials (request_id: req_019abcdef01) sent with Authorization: Bearer abcdef0123456789abcdef and API_KEY=hunter2xyz";

/// A turn that ended in `words`: what the person asked, what the agent said, and the line that ends it.
fn failed_turn(words: &str) -> Vec<Item> {
    vec![
        Item::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Item::Said("I changed the file.".into()),
        Item::Footer { how: How::Failed, words: words.into(), secs: 1 },
    ]
}

#[test]
fn the_card_copies_the_id_with_what_goes_with_it_the_menu_says_where_there_is_none_and_no_key_is_copied() {
    // With an id: the id first (a paste of the first line is the id), then who and when, what the card said of it, and what the service said, whole.
    let copied = failure_copy(WITH_ID, "Claude Code", AT);
    assert!(copied.lines().next().is_some_and(|first| first.contains("req_019abcdef01")), "the id is the first line: {copied}");
    assert!(copied.contains("Claude Code"), "which agent: {copied}");
    assert!(copied.contains(&crate::window_log::stamp(AT)), "when: {copied}");
    assert!(copied.contains(&plain_error_with(WITH_ID, None, AT).line), "what the card said: {copied}");
    assert!(copied.contains("503 Service Unavailable (request_id: req_019abcdef01)"), "what the service said: {copied}");
    // With none: the same, and no line for an id that there is not (and no line that names a thing and has nothing after it).
    let none = failure_copy(NO_ID, "Claude Code", AT);
    assert!(none.contains("Claude Code") && none.contains(&crate::window_log::stamp(AT)) && none.contains("503 Service Unavailable"), "{none}");
    assert!(!none.to_lowercase().contains("request id"), "{none}");
    assert!(none.lines().all(|line| !line.trim().is_empty() && !line.trim_end().ends_with(':')), "{none:?}");
    // A key in what the service said is not copied, and the id still is.
    let secret = failure_copy(WITH_KEY, "Claude Code", AT);
    for key in ["abcdef0123456789abcdef", "hunter2xyz"] {
        assert!(!secret.contains(key), "{key} was copied: {secret}");
    }
    assert!(secret.lines().next().is_some_and(|first| first.contains("req_019abcdef01")), "{secret}");

    // The menu of a message of a turn that failed: the line copies what the card copies, for each message of the turn.
    for at in 0..3 {
        assert_eq!(request_line(&failed_turn(WITH_ID), at, |_| "Claude Code", AT), Some(RequestLine::Copy { text: copied.clone() }), "message {at}");
    }
    // Where the service gave none the line says so, and has nothing to copy.
    let said = request_line(&failed_turn(NO_ID), 1, |_| "Claude Code", AT).expect("a turn that failed has the line");
    assert_eq!(said, RequestLine::NoId);
    assert_eq!(said.copies(), None);
    let copy_line = RequestLine::Copy { text: copied.clone() };
    assert!(!said.words().trim().is_empty() && said.words() != copy_line.words(), "the line says in words that there is none, and not the words of the one that copies: {}", said.words());
    // A turn that did not fail has no id to speak of, and no line.
    let mut fine = failed_turn(WITH_ID);
    fine[2] = Item::Footer { how: How::Fine, words: "done".into(), secs: 1 };
    assert_eq!(request_line(&fine, 1, |_| "Claude Code", AT), None);
    // The id of an earlier turn is not the id of this one: the turn that is asked about is the one the message is in.
    let mut two = failed_turn(WITH_ID);
    two.push(Item::User { text: "Try again".into(), queued: false, files: Vec::new() });
    two.push(Item::Footer { how: How::Failed, words: NO_ID.into(), secs: 1 });
    assert_eq!(request_line(&two, 4, |_| "Claude Code", AT), Some(RequestLine::NoId));
    assert!(matches!(request_line(&two, 1, |_| "Claude Code", AT), Some(RequestLine::Copy { .. })));
}
