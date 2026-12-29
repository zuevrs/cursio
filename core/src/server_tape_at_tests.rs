//! `Request::TapeAt` as the server answers it: how far back an agent's tape goes, when the program began to print after a quiet stretch, and the screen of a time as
//! a picture that a window draws again (the bar under a pane that goes back). The panes are the server's test panes, the clock and the folder are the test's own
//! (`server_tape_tests.rs`).

use super::light_tests::{feed, window};
use super::tape::keep_tapes_in;
use super::tape_tests::{MINUTE, SECOND, agent_pane, set_clock, shell_pane};
use super::*;
use crate::atomic_file::kit;
use crate::pane_tape::Missing;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Size(usize, usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }

    fn screen_lines(&self) -> usize {
        self.1
    }

    fn columns(&self) -> usize {
        self.0
    }
}

/// What a terminal of its own shows once a picture has been drawn on it: the text of its rows, with no blanks at their ends.
fn drawn(moment: &wire::Moment) -> Vec<String> {
    let mut term = Term::new(crate::osc::emulator(0, Osc52::CopyPaste), &Size(moment.cols.into(), moment.rows.into()), VoidListener);
    Processor::<StdSyncHandler>::new().advance(&mut term, moment.screen.as_bytes());
    crate::snapshot::text(&term, 0).lines().map(|line| line.trim_end().to_string()).collect()
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(|line| line.trim_end().to_string()).collect()
}

/// An agent's pane that printed at these minutes after the tape began (and a second after each, which is no new start), with the clock left at `until`.
fn printed(server: &Server, dir: &std::path::Path, start: u64, at: &[u64], until: u64) -> Arc<Pane> {
    set_clock(start);
    let (agent, _inputs) = agent_pane(server, 2);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(server, dir, true, &config, &mut cleared);
    for (step, minute) in at.iter().enumerate() {
        set_clock(start + minute * MINUTE);
        feed(&agent, format!("step {step}\r\n").as_bytes());
        set_clock(start + minute * MINUTE + SECOND);
        feed(&agent, format!("and its second line {step}\r\n").as_bytes());
    }
    set_clock(start + until * MINUTE);
    agent
}

#[test]
fn a_question_with_no_time_says_how_far_the_tape_goes_and_when_the_program_began_again_newest_first() {
    let start = 70_000 * MINUTE;
    let dir = kit::folder("server-tape-at-reach");
    let server = Server::new_test_server();
    let _agent = printed(&server, &dir, start, &[1, 3, 5], 6);

    let Reply::Tape { pane, reach_ms, bursts, moment, said } = server.tape_at(2, None) else { panic!("the answer to a question about a tape is a tape") };
    assert_eq!(pane, 2);
    assert_eq!(reach_ms, Some(6 * MINUTE), "the tape began six minutes ago");
    assert_eq!(bursts, vec![MINUTE, 3 * MINUTE, 5 * MINUTE], "three starts: the second line a second after each is the same stretch of output");
    assert!(moment.is_none() && said.is_none(), "no time was asked for");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_time_comes_back_as_a_picture_that_draws_what_read_at_says_and_the_ago_that_was_given() {
    let start = 71_000 * MINUTE;
    let dir = kit::folder("server-tape-at-picture");
    let server = Server::new_test_server();
    let _agent = printed(&server, &dir, start, &[1, 2, 4], 6);

    let Reply::Tape { reach_ms, bursts, moment: Some(moment), said: None, .. } = server.tape_at(2, Some(210 * SECOND)) else { panic!("a time on the tape is a picture") };
    assert_eq!(reach_ms, Some(6 * MINUTE), "the reach is told with every picture");
    assert!(bursts.is_empty(), "the starts are told to a question with no time, not to every step of a drag");
    assert_eq!(moment.ago_ms, 210 * SECOND);
    let (cols, rows) = {
        let pane = server.pane(2).expect("the pane");
        let size = lock(&pane.inner).size;
        (size.cols, size.rows)
    };
    assert_eq!((moment.cols, moment.rows), (cols, rows), "the size the screen had");
    let as_text = server.read_at(2, 210 * SECOND).expect("the time is on the tape");
    assert!(as_text.contains("step 1") && !as_text.contains("step 2"), "{as_text}");
    assert_eq!(drawn(&moment), lines(&as_text), "the picture draws the screen that the text of the same time is the words of");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_time_further_back_than_the_tape_goes_is_the_oldest_it_holds_and_the_reasons_come_in_the_reply_and_never_as_an_error() {
    let start = 72_000 * MINUTE;
    let dir = kit::folder("server-tape-at-reasons");
    let server = Server::new_test_server();
    let _agent = printed(&server, &dir, start, &[1, 2], 4);
    let (_shell, _inputs) = shell_pane(&server, 1);

    let Reply::Tape { moment: Some(oldest), said: None, .. } = server.tape_at(2, Some(30 * MINUTE)) else { panic!("a bar dragged past its end gets the oldest screen") };
    assert_eq!(oldest.ago_ms, 4 * MINUTE, "as far back as the tape goes");

    for (pane, ago, why) in [(1, Some(MINUTE), Missing::Nothing.words(1)), (1, None, Missing::Nothing.words(1)), (9, Some(SECOND), "no such pane".to_string())] {
        let reply = server.tape_at(pane, ago);
        assert_eq!(reply, Reply::Tape { pane, reach_ms: None, bursts: Vec::new(), moment: None, said: Some(why.clone()) }, "pane {pane}: {why}");
    }

    // The agent is gone from its pane for a while: a time in the gap is no screen, and the reach is still the whole tape.
    lock(&server.pane(2).expect("the pane").inner).process = "zsh".into();
    set_clock(start + 5 * MINUTE);
    keep_tapes_in(&server, &dir, true, &config::Config::default(), &mut false);
    set_clock(start + 8 * MINUTE);
    let Reply::Tape { reach_ms, moment: None, said: Some(words), .. } = server.tape_at(2, Some(MINUTE)) else { panic!("a time in a gap is told in words") };
    assert_eq!(reach_ms, Some(8 * MINUTE));
    assert!(words.contains("nothing for that time"), "{words}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_server_answers_through_its_door_with_the_tape_and_the_greeting_has_the_word_that_the_request_needs() {
    let start = 73_000 * MINUTE;
    let dir = kit::folder("server-tape-at-door");
    let server = Server::new_test_server();
    let _agent = printed(&server, &dir, start, &[1], 2);

    let (door, frames) = window(1);
    for ago_ms in [None, Some(30 * SECOND)] {
        server.handle(&door, Request::TapeAt { pane: 2, ago_ms });
        let told = frames.try_recv().expect("an answer to the request");
        assert_eq!(*told, wire::control(&server.tape_at(2, ago_ms)));
    }
    assert_eq!(Request::TapeAt { pane: 2, ago_ms: None }.needs_read(), Some(wire::READS_TAPE_AT));
    assert_eq!(wire::READS_TAPE_AT, "tape_at");
    // Mended to the new fact: the word is no longer the last, `events`, `arrange` and `keep` came after it. A new word goes at the end of the list, so this one stays where it was put: after `workflow`, before `events`.
    let reads = wire::reads();
    let place = |word: &str| reads.iter().position(|said| said == word).unwrap_or_else(|| panic!("the greeting has no `{word}`"));
    assert!(place("workflow") < place("tape_at") && place("tape_at") < place("events"), "a new word is put at the end of the list: {reads:?}");
    let _ = std::fs::remove_dir_all(dir);
}
