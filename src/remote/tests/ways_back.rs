//! What a person is told when Connect does not end in a ready Computer: each way that ssh can fail says what is wrong and one way back, in two paragraphs (`explain`), and the card of the
//! Computer shows the way back first (`card_words`). Every ssh here is a script of the test's own, so nothing reaches a real computer. No word is pinned: the table holds that a way back is
//! there, and that it is not a line of ssh's.

use super::*;

/// (the way it fails, what the stand-in ssh does, how long Connect is given): refused, no route, no key, a host key that changed, a computer that stays silent and an ssh that ends with no word.
#[cfg(unix)]
const FAILS: [(&str, &str, u64); 6] = [
    ("refused", "echo 'ssh: connect to host devbox.example.com port 22: Connection refused' >&2; exit 255", 10),
    ("no route", "echo 'ssh: connect to host devbox.example.com port 22: No route to host' >&2; exit 255", 10),
    ("no key", "echo 'me@devbox.example.com: Permission denied (publickey).' >&2; exit 255", 10),
    (
        "host key changed",
        "echo '@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @' >&2; echo 'Offending ED25519 key in /Users/me/.ssh/known_hosts:7' >&2; \
         echo 'Host key verification failed.' >&2; exit 255",
        10,
    ),
    ("silent", "exec sleep 30", 1),
    ("closed with no word", "exit 255", 10),
];

#[cfg(unix)]
#[test]
fn every_way_that_a_connection_fails_says_what_is_wrong_and_what_to_do_about_it() {
    for (way, script, seconds) in FAILS {
        let fake = Fake::new(&format!("ssh-fails-{}", way.replace(' ', "-")), script);
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(seconds)).unwrap_err();
        let said = told(&error);
        let Some((cause, advice)) = said.split_once("\n\n") else { panic!("{way}: the cause has no way back after it: {said:?}") };
        assert!(!cause.trim().is_empty() && !advice.trim().is_empty(), "{way}: {said:?}");
        // The way back is the first thing the card shows, and it is not a line that ssh printed.
        assert!(card_words(&said).starts_with(advice), "{way}: {said:?}");
        assert!(!advice.lines().any(|line| line.starts_with("ssh: ")), "{way}: {advice:?}");
    }
}
