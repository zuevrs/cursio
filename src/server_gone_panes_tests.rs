//! A pane that is closed frees what it held a piece at a time (the rows of its history are thousands of small blocks), and the pages stay with the process of a standing server until the
//! allocator is asked for them. Its housekeeping asks once the closing has stopped (`Keeping::give_back_once_panes_went`), as the window does for what its own tabs held
//! (`memory::GiveBackSoon`), and does nothing at all while no pane goes. The rounds are given their clock here, so no test waits.

use super::light_tests::pane_of;
use super::*;
use crate::memory::{GiveBackSoon, given_back};

fn after(from: Instant, seconds: u64) -> Instant {
    from + Duration::from_secs(seconds)
}

/// Closes pane `id` as a window's close does. The pane's program is marked as ended first: a test pane has no program, and closing a pane that runs signals the process group of its
/// number, which for a test pane is made up.
fn close(server: &Server, id: u32) {
    lock(&server.pane(id).expect("the pane is open").inner).exited = Some(0);
    assert!(server.close_pane(id, false));
}

#[test]
fn a_server_whose_panes_all_stay_never_asks_the_allocator() {
    let server = Server::new_test_server();
    let _first = pane_of(&server, 1, 1_000, 80, 24);
    let _second = pane_of(&server, 2, 1_000, 80, 24);
    let mut keeping = Keeping::new(server.clone());
    let (start, asked) = (Instant::now(), given_back());
    for second in 0..200 {
        assert!(!keeping.give_back_once_panes_went(after(start, second)), "second {second}");
    }
    let _third = pane_of(&server, 3, 1_000, 80, 24);
    for second in 200..400 {
        assert!(!keeping.give_back_once_panes_went(after(start, second)), "a pane that came is not one that went (second {second})");
    }
    assert_eq!(given_back(), asked);
}

#[test]
fn a_pane_that_was_closed_is_followed_by_one_ask_once_nothing_more_goes() {
    let server = Server::new_test_server();
    let _panes: Vec<_> = (1..=3).map(|id| pane_of(&server, id, 1_000, 80, 24)).collect();
    let mut keeping = Keeping::new(server.clone());
    let (start, asked) = (Instant::now(), given_back());
    assert!(!keeping.give_back_once_panes_went(start));

    close(&server, 2);
    let closed_at = after(start, 1);
    assert!(!keeping.give_back_once_panes_went(closed_at), "not at the moment it went: more may follow");
    let quiet = GiveBackSoon::QUIET.as_secs();
    assert!(!keeping.give_back_once_panes_went(after(closed_at, quiet - 1)));
    assert!(keeping.give_back_once_panes_went(after(closed_at, quiet)), "asked once the quiet time has passed");
    assert_eq!(given_back(), asked + 1);

    for later in 1..300 {
        assert!(!keeping.give_back_once_panes_went(after(closed_at, quiet + later)), "and not again for the same going");
    }
    assert_eq!(given_back(), asked + 1);

    close(&server, 3);
    let again = after(closed_at, quiet + 400);
    assert!(!keeping.give_back_once_panes_went(again));
    assert!(keeping.give_back_once_panes_went(after(again, quiet)), "a pane that goes later is asked for again");
    assert_eq!(given_back(), asked + 2);
}

#[test]
fn panes_that_keep_going_are_asked_for_once_in_the_longest_wait_and_no_oftener() {
    let server = Server::new_test_server();
    let _panes: Vec<_> = (1..=130u32).map(|id| pane_of(&server, id, 1_000, 80, 24)).collect();
    let mut keeping = Keeping::new(server.clone());
    let (start, asked) = (Instant::now(), given_back());
    let mut asks = Vec::new();
    // One pane goes every five seconds for ten minutes and a round is made every second, so the quiet time is never there.
    for second in 0..600u64 {
        if second > 0 && second % 5 == 0 {
            close(&server, (second / 5) as u32);
        }
        if keeping.give_back_once_panes_went(after(start, second)) {
            asks.push(second);
        }
    }
    let longest = GiveBackSoon::AT_MOST.as_secs();
    assert_eq!(given_back() - asked, asks.len());
    assert!(asks.first().is_some_and(|&first| first <= 5 + longest), "asked by the longest wait: {asks:?}");
    assert!(asks.windows(2).all(|pair| pair[1] - pair[0] >= longest && pair[1] - pair[0] <= longest + 10), "no oftener than the longest wait, and not much later: {asks:?}");
    assert!(asks.len() >= 8, "{asks:?}");
}

#[test]
fn a_pane_that_opens_soon_after_one_closed_does_not_move_the_ask() {
    let server = Server::new_test_server();
    let _stays = pane_of(&server, 1, 1_000, 80, 24);
    let _going = pane_of(&server, 2, 1_000, 80, 24);
    let mut keeping = Keeping::new(server.clone());
    let (start, asked) = (Instant::now(), given_back());
    assert!(!keeping.give_back_once_panes_went(start));

    close(&server, 2);
    assert!(!keeping.give_back_once_panes_went(after(start, 1)));
    // The person opens another Thread a moment later: the quiet time runs from the going, and a coming neither asks sooner nor puts the ask off.
    let _again = pane_of(&server, 3, 1_000, 80, 24);
    let quiet = GiveBackSoon::QUIET.as_secs();
    for second in 2..=quiet {
        assert!(!keeping.give_back_once_panes_went(after(start, second)), "second {second}");
    }
    assert!(keeping.give_back_once_panes_went(after(start, 1 + quiet)));
    assert_eq!(given_back(), asked + 1);
}

#[test]
fn a_pane_that_goes_in_the_round_that_another_comes_in_is_still_seen_to_go() {
    let server = Server::new_test_server();
    let _stays = pane_of(&server, 1, 1_000, 80, 24);
    let _going = pane_of(&server, 2, 1_000, 80, 24);
    let mut keeping = Keeping::new(server.clone());
    let (start, asked) = (Instant::now(), given_back());
    assert!(!keeping.give_back_once_panes_went(start));

    // The same number of panes before and after: one went and one came between two rounds.
    close(&server, 2);
    let _came = pane_of(&server, 5, 1_000, 80, 24);
    assert!(!keeping.give_back_once_panes_went(after(start, 1)));
    assert!(keeping.give_back_once_panes_went(after(start, 1 + GiveBackSoon::QUIET.as_secs())));
    assert_eq!(given_back(), asked + 1);
}

#[test]
fn a_server_whose_last_panes_closed_is_asked_once_too() {
    let server = Server::new_test_server();
    let _panes: Vec<_> = (1..=2).map(|id| pane_of(&server, id, 1_000, 80, 24)).collect();
    let mut keeping = Keeping::new(server.clone());
    let (start, asked) = (Instant::now(), given_back());
    assert!(!keeping.give_back_once_panes_went(start));

    close(&server, 1);
    close(&server, 2);
    assert!(!keeping.give_back_once_panes_went(after(start, 1)));
    assert!(keeping.give_back_once_panes_went(after(start, 1 + GiveBackSoon::QUIET.as_secs())));
    for later in 20..120 {
        assert!(!keeping.give_back_once_panes_went(after(start, later)), "second {later}");
    }
    assert_eq!(given_back(), asked + 1);
}
