//! What the card of a Computer that could not be reached shows first (`card_words`): the advice of `explain`, then what ssh said. The card has a box that does not grow, and ssh's own
//! lines of a changed host key fill it before the advice is reached.

use super::*;

/// What OpenSSH prints when the key of a computer is not the one on record (the real words of its 9.x, as `explain` is tried against in `computers_tests::ssh_words`).
const CHANGED_KEY: &str = "\
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
IT IS POSSIBLE THAT SOMEONE IS DOING SOMETHING NASTY!
Someone could be eavesdropping on you right now (man-in-the-middle attack)!
It is also possible that a host key has just been changed.
The fingerprint for the ED25519 key sent by the remote host is
SHA256:zABz/0WM629sfOkYF/LCT/8pF/17bD9HW21HNBvWmwg.
Please contact your system administrator.
Add correct host key in /Users/me/.ssh/known_hosts to get rid of this message.
Offending ED25519 key in /Users/me/.ssh/known_hosts:7
Host key for far has changed and you have requested strict checking.
Host key verification failed.";

#[test]
fn the_card_of_a_changed_host_key_has_the_advice_before_the_lines_that_ssh_said() {
    let made = explain(CHANGED_KEY, "far");
    let card = card_words(&made);
    let (advice, ssh) = card.split_once("\n\n").expect("the advice and ssh's lines are two paragraphs");
    assert!(advice.contains("ssh-keygen -R far"), "what to do comes first: {advice:?}");
    assert!(advice.contains("line 7 of /Users/me/.ssh/known_hosts"), "with the line to take out: {advice:?}");
    assert!(ssh.ends_with("Host key verification failed."), "and what ssh said follows: {ssh:?}");
    assert_eq!(card.len(), made.len(), "nothing is added or dropped, only the order changes");
}

#[test]
fn a_failure_that_has_no_advice_is_shown_as_it_is() {
    // Mended to the new fact: a connection that ends with no word has advice now (`closed_advice`), so the failure that has none is one that ssh words as nothing knows.
    let made = explain("a word that ssh has never said", "far");
    assert!(!made.contains("\n\n"), "a failure that nothing is known of has one paragraph: {made:?}");
    assert_eq!(card_words(&made), made);
}
