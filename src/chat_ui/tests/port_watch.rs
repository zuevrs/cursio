//! What the chip of a server asks of the port that it names (b2653): when a port is asked, as plain data that is told the time (`PortWatch`), and the question itself on real
//! connections of this computer (`listens_on`). The chip in a window is in `window_tests::server_chip_listens`.

use crate::chat_ui::port_watch::{PortWatch, STALE, listens_on};
use std::net::TcpListener;
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_port_is_not_offered_before_it_answers_and_is_asked_once_while_the_question_is_out() {
    let (mut watch, start) = (PortWatch::default(), Instant::now());
    assert_eq!(watch.ask(3000, start), (false, true), "never asked: not offered, and asked");
    assert_eq!(watch.ask(3000, start + SECOND), (false, false), "the question is out: it is not asked a second time");
    watch.answered(3000, true, start + SECOND);
    assert_eq!(watch.ask(3000, start + 2 * SECOND), (true, false), "it listens: offered, and not asked again yet");
}

#[test]
fn an_answer_holds_for_a_while_and_then_the_port_is_asked_again_with_the_old_answer_standing_meanwhile() {
    let (mut watch, start) = (PortWatch::default(), Instant::now());
    watch.ask(3000, start);
    watch.answered(3000, true, start);
    assert!(!watch.wake(start + STALE - SECOND));
    assert_eq!(watch.ask(3000, start + STALE - SECOND), (true, false));
    assert!(watch.wake(start + STALE), "the answer is old: the view is woken to ask");
    assert_eq!(watch.ask(3000, start + STALE), (true, true), "asked again, and the chip stays while the question is out");
    assert_eq!(watch.ask(3000, start + STALE + SECOND), (true, false), "the question is asked once");
    watch.answered(3000, false, start + STALE + SECOND);
    assert_eq!(watch.ask(3000, start + STALE + 2 * SECOND), (false, false), "it has stopped: not offered");
    assert!(!watch.wake(start + STALE + 2 * SECOND));
}

#[test]
fn a_view_is_woken_once_for_an_old_answer_and_again_only_after_a_frame_has_asked() {
    let (mut watch, start) = (PortWatch::default(), Instant::now());
    assert!(!watch.wake(start), "no server is named: nothing to wake for");
    watch.ask(3000, start);
    watch.answered(3000, true, start);
    assert!(!watch.wake(start + STALE - SECOND), "the answer is not old");
    assert!(watch.wake(start + STALE), "the answer is old: the view is woken to ask");
    // The frame that the wake gives does not ask (the Thread names no server now, or its foot is not drawn): the view is not woken at each beat for it.
    for beat in 1..=10 {
        assert!(!watch.wake(start + STALE + beat * SECOND), "woken once, beat {beat}");
    }
    // A frame asks, the answer comes, and when that one is old the view is woken again.
    assert_eq!(watch.ask(3000, start + 20 * SECOND), (true, true));
    watch.answered(3000, true, start + 20 * SECOND);
    assert!(!watch.wake(start + 20 * SECOND + STALE - SECOND));
    assert!(watch.wake(start + 20 * SECOND + STALE), "woken again for the next old answer");
}

#[test]
fn a_question_that_was_lost_is_asked_again_and_a_late_answer_for_another_port_is_dropped() {
    let (mut watch, start) = (PortWatch::default(), Instant::now());
    assert_eq!(watch.ask(3000, start), (false, true));
    // No answer comes (the window that asked was closed): it is asked again after a long while, and not before.
    assert_eq!(watch.ask(3000, start + STALE), (false, false));
    assert_eq!(watch.ask(3000, start + 60 * SECOND), (false, true));
    // The Thread names another server: the answer of the first, late, is no answer of the second.
    assert_eq!(watch.ask(4000, start + 61 * SECOND), (false, true), "another port: not offered, and asked");
    watch.answered(3000, true, start + 62 * SECOND);
    assert_eq!(watch.ask(4000, start + 62 * SECOND), (false, false), "the answer of 3000 says nothing of 4000");
}

#[test]
fn a_port_that_a_listener_holds_listens_and_one_that_it_let_go_of_does_not() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer");
    let port = listener.local_addr().expect("its address").port();
    assert!(listens_on(port));
    drop(listener);
    assert!(!listens_on(port));
}

#[test]
fn a_server_that_holds_the_address_of_ipv6_alone_listens_too() {
    // `localhost` is `::1` for some systems and some servers; not every computer has that address, and where it has not there is nothing to say.
    let Ok(listener) = TcpListener::bind(("::1", 0)) else { return };
    let port = listener.local_addr().expect("its address").port();
    assert!(listens_on(port));
}

#[test]
fn the_beat_of_a_second_is_wanted_only_between_an_answer_and_the_wake_that_it_gives() {
    let (mut watch, start) = (PortWatch::default(), Instant::now());
    assert!(!watch.counts_time(), "no server is named: nothing for a beat to count");
    watch.ask(3000, start);
    assert!(!watch.counts_time(), "the question is out: its answer draws the view itself");
    watch.answered(3000, true, start + SECOND);
    assert!(watch.counts_time(), "an answer that is yet to be old: the beat is wanted until it wakes the view");
    assert!(watch.wake(start + SECOND + STALE));
    assert!(!watch.counts_time(), "the view was woken once, and nothing asks again until a frame does: no beat");
    watch.ask(3000, start + SECOND + STALE);
    assert!(!watch.counts_time(), "asked again: the answer will draw the view");
    watch.answered(3000, true, start + 2 * SECOND + STALE);
    assert!(watch.counts_time(), "answered again: the beat is wanted for the next old answer");
}
