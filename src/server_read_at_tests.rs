//! `Request::ReadAt` as the server answers it: the screen of an agent's pane at the time asked for, through the door that `cursio read --at` and the
//! tool `pane_read` use, and the reason when there is none to give (a pane with no tape, no such pane, a time before the tape began, a time past what
//! a tape keeps). The panes are the server's test panes, the clock and the folder are the test's own (`server_tape_tests.rs`).

use super::light_tests::{feed, window};
use super::tape::keep_tapes_in;
use super::tape_tests::{MINUTE, SECOND, agent_pane, set_clock, shell_pane};
use super::*;
use crate::atomic_file::kit;
use crate::pane_tape::Missing;

#[test]
fn the_server_answers_a_read_at_with_the_screen_as_it_stood_and_the_reason_when_it_has_none() {
    let start = 60_000 * MINUTE;
    set_clock(start);
    let dir = kit::folder("server-read-at");
    let server = Server::new_test_server();
    let (_shell, _shell_inputs) = shell_pane(&server, 1);
    let (agent, _agent_inputs) = agent_pane(&server, 2);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    for step in 0..6_u64 {
        set_clock(start + (step + 1) * MINUTE);
        feed(&agent, format!("step {step}\r\n").as_bytes());
    }

    let (door, frames) = window(1);
    let answer = |pane: u32, ago_ms: u64| {
        server.handle(&door, Request::ReadAt { pane, ago_ms });
        frames.try_recv().expect("an answer to the request")
    };
    let said = |reply: Reply| wire::control(&reply);

    // Two and a half minutes into the tape the agent had printed its first two lines and not the third.
    let then = server.read_at(2, 210 * SECOND).expect("a time that is on the tape");
    assert!(then.contains("step 1") && !then.contains("step 2"), "{then}");
    assert_eq!(*answer(2, 210 * SECOND), said(Reply::Text { pane: 2, text: then }));
    let now = server.read_at(2, 0).expect("now");
    assert!(now.contains("step 5"), "{now}");
    assert_eq!(*answer(2, 0), said(Reply::Text { pane: 2, text: now }));

    for (pane, ago_ms, why) in [
        (1, 30 * SECOND, Missing::Nothing.words(1)),
        (2, 8 * MINUTE, Missing::Before { goes_back_ms: 6 * MINUTE }.words(2)),
        (2, 61 * MINUTE, Missing::Beyond.words(2)),
        (9, SECOND, "no such pane".to_string()),
    ] {
        assert_eq!(*answer(pane, ago_ms), said(Reply::Error { pane: Some(pane), message: why.clone() }), "pane {pane}, {ago_ms} ms ago: {why}");
        assert_eq!(server.read_at(pane, ago_ms), Err(why));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_read_at_changes_nothing_in_the_pane_or_its_tape() {
    let start = 61_000 * MINUTE;
    set_clock(start);
    let dir = kit::folder("server-read-at-quiet");
    let server = Server::new_test_server();
    let (agent, _inputs) = agent_pane(&server, 3);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    for step in 0..3_u64 {
        set_clock(start + (step + 1) * MINUTE);
        feed(&agent, format!("line {step}\r\n").as_bytes());
    }
    let (held, screen) = {
        let inner = lock(&agent.inner);
        (inner.tape.held(), crate::snapshot::text(&inner.term, 0))
    };
    for ago in [0, 30 * SECOND, 90 * SECOND, 150 * SECOND] {
        let _ = server.read_at(3, ago);
    }
    assert_eq!(lock(&agent.inner).tape.held(), held, "reading a time puts nothing on the tape");
    assert_eq!(crate::snapshot::text(&lock(&agent.inner).term, 0), screen, "and does not touch the pane's screen");
    assert!(lock(&agent.inner).tape.is_on());
    let _ = std::fs::remove_dir_all(dir);
}
