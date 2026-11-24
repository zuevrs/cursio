//! What a window says of itself to its server, and what it makes of what comes back (`Session::tell_away`, `Request::Away`, `News::Attached`; b3716): the word goes once for each change,
//! only to a server that said that it reads it, again to a server that a mended link brings, and the count that comes back is news with its length of time. The server is the
//! fake of `session.rs`'s tests, which hears what it is sent and can write what it likes to a window.

use super::*;

/// The `Away` requests that the fake heard, with the number of the connection that said each.
fn away_heard(heard: Vec<Heard>) -> Vec<(usize, bool)> {
    heard
        .into_iter()
        .filter_map(|item| match item {
            Heard::Request(number, Request::Away { away }) => Some((number, away)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_window_says_away_once_for_each_change() {
    let server = fake(5);
    let session = server.session(Duration::from_millis(300));
    server.heard_within(Duration::from_millis(100));
    for away in [false, false, true, true, false] {
        session.tell_away(away);
    }
    assert_eq!(away_heard(server.heard_within(Duration::from_millis(300))), vec![(0, false), (0, true), (0, false)], "the same word again is not sent");
}

#[test]
fn a_server_that_does_not_say_it_reads_away_is_never_sent_it() {
    let server = fake(5);
    // A server of an older build says no word of what it reads (the fake does that when it does not say `park`).
    server.park.store(false, Ordering::SeqCst);
    let session = server.session(Duration::from_millis(300));
    server.heard_within(Duration::from_millis(100));
    session.tell_away(true);
    assert!(away_heard(server.heard_within(Duration::from_millis(300))).is_empty(), "it would hang up on a word that it cannot read");
}

#[test]
fn a_server_that_a_mended_link_brings_is_told_again_what_the_window_said() {
    let server = fake(5);
    let session = server.session(Duration::from_millis(300));
    server.heard_within(Duration::from_millis(100));
    session.tell_away(true);
    assert_eq!(away_heard(server.heard_within(Duration::from_millis(300))), vec![(0, true)]);
    server.hang_up();
    // The new connection is the second one that the fake has seen; it has been told nothing, so it is told what stands.
    assert_eq!(away_heard(server.heard_within(Duration::from_secs(2))), vec![(1, true)], "said again on the new connection, once");
}

#[test]
fn a_window_that_said_it_before_the_server_could_read_it_says_it_to_the_server_that_can() {
    let server = fake(5);
    server.park.store(false, Ordering::SeqCst);
    let session = server.session(Duration::from_millis(300));
    server.heard_within(Duration::from_millis(100));
    session.tell_away(true);
    assert!(away_heard(server.heard_within(Duration::from_millis(200))).is_empty());
    // The server that comes back after the old one is of this build: the word that was kept is said to it.
    server.park.store(true, Ordering::SeqCst);
    server.hang_up();
    assert_eq!(away_heard(server.heard_within(Duration::from_secs(2))), vec![(1, true)]);
}

#[test]
fn the_count_that_the_server_tells_is_news_with_its_length_of_time() {
    let server = fake(5);
    let session = server.session(Duration::from_millis(300));
    let mut news = session.news();
    server.heard_within(Duration::from_millis(100));
    let mut end = lock(&server.ends)[0].try_clone().expect("the server's end of the connection");
    end.write_all(&wire::control(&Reply::Attached { others: 2, away: 1, away_for_ms: Some(90_000) })).expect("the count is sent");
    end.write_all(&wire::control(&Reply::Attached { others: 0, away: 0, away_for_ms: None })).expect("the count is sent");
    assert_eq!(
        news_within(&mut news, 2),
        vec![News::Attached { others: 2, away: 1, away_for: Some(Duration::from_secs(90)) }, News::Attached { others: 0, away: 0, away_for: None }],
        "each count is told as it came"
    );
}
