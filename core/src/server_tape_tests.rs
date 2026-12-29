//! The tape of an agent's pane as the server lives it: which panes are taped, that a closed pane and a setting that is switched off take the
//! tape away, and that the screen of an earlier time comes back from memory and from the files. The clock is the test's own (`tape::CLOCK`)
//! and the folder is the test's own, as the saving thread would have read them. The panes are the server's test panes (no program, no
//! terminal).

use super::light_tests::feed;
use super::tape::{keep_tapes_in, CLOCK};
use super::*;
use crate::atomic_file::kit;
use crate::pane_tape::{self, Missing};

pub(super) const SECOND: u64 = 1_000;
pub(super) const MINUTE: u64 = 60 * SECOND;

pub(super) fn set_clock(ms: u64) {
    CLOCK.with(|clock| clock.set(Some(ms)));
}

/// A pane where a person typed a plain shell and no agent was started: it is not an agent's until a program in it says so.
pub(super) fn shell_pane(server: &Server, id: u32) -> (Arc<Pane>, mpsc::Receiver<Vec<u8>>) {
    let inputs = server.add_test_shell(id);
    (server.pane(id).expect("the pane was added"), inputs)
}

/// A pane that has an agent in it, as far as the server can tell: a shell in which the foreground program is one.
pub(super) fn agent_pane(server: &Server, id: u32) -> (Arc<Pane>, mpsc::Receiver<Vec<u8>>) {
    let (pane, inputs) = shell_pane(server, id);
    lock(&pane.inner).process = "claude".into();
    (pane, inputs)
}

fn tape_files(dir: &std::path::Path, pane: u32) -> usize {
    std::fs::read_dir(pane_tape::folder(dir, pane)).map(|entries| entries.flatten().count()).unwrap_or(0)
}

/// The screen of a pane as it stood `ago_secs` before the test's clock, from its tape.
fn screen_ago(pane: &Pane, ago_secs: u64) -> Result<String, Missing> {
    let now = CLOCK.with(std::cell::Cell::get).expect("the test set a clock");
    let hit = lock(&pane.inner).tape.find(now, ago_secs * SECOND)?;
    Ok(hit.screen().expect("a segment of the tape can be read"))
}

#[test]
fn a_pane_with_an_agent_in_it_is_taped_and_a_shell_is_not_and_the_tape_ends_with_the_agent() {
    set_clock(10_000 * MINUTE);
    let dir = kit::folder("server-tape-agents");
    let server = Server::new_test_server();
    let (shell, _shell_inputs) = shell_pane(&server, 1);
    let (agent, _agent_inputs) = agent_pane(&server, 2);
    let config = config::Config::default();
    let mut cleared = false;

    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(!lock(&shell.inner).tape.is_on(), "a shell is not taped");
    assert!(lock(&agent.inner).tape.is_on(), "an agent's pane is");

    set_clock(10_000 * MINUTE + MINUTE);
    feed(&shell, b"typed in a shell\r\n");
    feed(&agent, b"said by an agent\r\n");
    assert_eq!(lock(&shell.inner).tape.held(), 0, "nothing of the shell is put on a tape");
    assert!(lock(&agent.inner).tape.held() > 0);

    set_clock(10_000 * MINUTE + 2 * MINUTE);
    lock(&agent.inner).process = "zsh".into();
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(!lock(&agent.inner).tape.is_on(), "the agent is gone from the pane: the tape ends");
    set_clock(10_000 * MINUTE + 3 * MINUTE);
    let held = lock(&agent.inner).tape.held();
    feed(&agent, b"a shell again, which is not taped\r\n");
    assert_eq!(lock(&agent.inner).tape.held(), held);

    let before_the_end = screen_ago(&agent, 90).expect("the time when the agent was there");
    assert!(before_the_end.contains("said by an agent"), "{before_the_end}");
    assert!(matches!(screen_ago(&agent, 30), Err(Missing::Gap { .. })), "the time after the agent left");
    assert!(matches!(screen_ago(&shell, 30), Err(Missing::Nothing)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pane_whose_program_has_ended_is_not_taped() {
    set_clock(11_000 * MINUTE);
    let dir = kit::folder("server-tape-ended");
    let server = Server::new_test_server();
    let (ended, _inputs) = agent_pane(&server, 3);
    lock(&ended.inner).exited = Some(0);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(!lock(&ended.inner).tape.is_on(), "a program that has ended prints nothing more");
    assert_eq!(tape_files(&dir, 3), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_screen_of_a_pane_comes_back_as_it_stood_from_memory_and_from_the_files() {
    let start = 20_000 * MINUTE;
    set_clock(start);
    let dir = kit::folder("server-tape-read");
    let server = Server::new_test_server();
    let (agent, _inputs) = agent_pane(&server, 4);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    for step in 0..5_u64 {
        set_clock(start + (step + 1) * MINUTE);
        feed(&agent, format!("step {step}\r\n").as_bytes());
    }
    let now = start + 5 * MINUTE;
    assert_eq!(tape_files(&dir, 4), 0, "nothing is on the disk yet: this is read from memory");

    let at = |ago: u64| screen_ago(&agent, ago).expect("a time that is on the tape");
    let then = at(100);
    assert!(then.contains("step 2") && !then.contains("step 3"), "100 seconds ago: {then}");
    assert!(at(0).contains("step 4"));
    assert_eq!(at(250).trim_end(), "", "before anything was printed the screen is the one that the tape began with");

    // Six minutes later the segment is long enough in time to be closed, and the next second puts it on the disk.
    set_clock(now + 6 * MINUTE);
    feed(&agent, b"step 5\r\n");
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(tape_files(&dir, 4) >= 1, "a segment is a file now");
    let from_file = screen_ago(&agent, 6 * 60 + 100).expect("from the file");
    assert!(from_file.contains("step 2") && !from_file.contains("step 3"), "{from_file}");
    assert!(screen_ago(&agent, 0).unwrap().contains("step 5"), "and the newest is still from memory");
    assert!(matches!(screen_ago(&agent, 3_601), Err(Missing::Beyond)));
    assert!(matches!(screen_ago(&agent, 3_000), Err(Missing::Before { .. })));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_setting_that_is_switched_off_takes_every_tape_away_once_and_nothing_is_taped_while_it_is_off() {
    let start = 30_000 * MINUTE;
    set_clock(start);
    let dir = kit::folder("server-tape-setting");
    let server = Server::new_test_server();
    let (agent, _inputs) = agent_pane(&server, 6);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    set_clock(start + MINUTE);
    feed(&agent, b"before\r\n");
    set_clock(start + 7 * MINUTE);
    feed(&agent, b"later\r\n");
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(tape_files(&dir, 6) >= 1 && lock(&agent.inner).tape.held() > 0);

    keep_tapes_in(&server, &dir, false, &config, &mut cleared);
    assert!(cleared && !pane_tape::root(&dir).exists(), "the files are taken away");
    assert!(!lock(&agent.inner).tape.is_on() && lock(&agent.inner).tape.held() == 0, "and the tape with them");
    assert!(matches!(screen_ago(&agent, 10), Err(Missing::Nothing)));

    set_clock(start + 8 * MINUTE);
    feed(&agent, b"while it is off\r\n");
    keep_tapes_in(&server, &dir, false, &config, &mut cleared);
    assert_eq!(lock(&agent.inner).tape.held(), 0, "nothing is taped while the setting is off");
    assert!(!pane_tape::root(&dir).exists());

    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(!cleared && lock(&agent.inner).tape.is_on(), "switched on again, the pane is taped from there on");
    set_clock(start + 9 * MINUTE);
    feed(&agent, b"and on again\r\n");
    assert!(screen_ago(&agent, 0).unwrap().contains("and on again"));
    assert!(screen_ago(&agent, 30).unwrap().contains("while it is off"), "the tape began with the screen as it was when the setting went on");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pane_that_closes_takes_its_tape_away_with_it_and_the_others_keep_theirs() {
    let start = 40_000 * MINUTE;
    set_clock(start);
    let dir = kit::folder("server-tape-close");
    let server = Server::new_test_server();
    let (first, _first_inputs) = agent_pane(&server, 7);
    let (second, _second_inputs) = agent_pane(&server, 8);
    let config = config::Config::default();
    let mut cleared = false;
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    for pane in [&first, &second] {
        set_clock(start + MINUTE);
        feed(pane, b"output\r\n");
    }
    set_clock(start + 7 * MINUTE);
    for pane in [&first, &second] {
        feed(pane, b"more output\r\n");
    }
    keep_tapes_in(&server, &dir, true, &config, &mut cleared);
    assert!(tape_files(&dir, 7) >= 1 && tape_files(&dir, 8) >= 1);

    assert!(server.close_pane(7, false));
    assert!(!pane_tape::folder(&dir, 7).exists(), "the tape of the pane that closed is gone from the disk");
    assert_eq!(lock(&first.inner).tape.held(), 0, "and from memory");
    assert!(tape_files(&dir, 8) >= 1, "the other pane keeps its tape");
    assert!(screen_ago(&second, 60).is_ok());
    let _ = std::fs::remove_dir_all(dir);
}
