//! The end of the server waits for nothing for ever (`server_hard_end.rs`): the three words to a program, a look at a pane that does not wait for its lock, a second ask that waits for the
//! first, the ceiling, and a server that ends. The programs here are shells of the test's own that turn the words away, started in groups of their own; no agent runs. A stand-in pane has a
//! made-up pid that no test signals: the one test that ends a pane through the server gives its pane the pid of a shell of its own.

use super::hard_end::Ceiling;
#[cfg(unix)]
use super::hard_end::Word;
use super::*;

fn short(first: u64, second: u64, third: u64) -> [Duration; 3] {
    [Duration::from_millis(first), Duration::from_millis(second), Duration::from_millis(third)]
}

#[cfg(unix)]
mod stand_in {
    use super::Word;
    use std::cell::RefCell;
    use std::io::BufRead as _;
    use std::os::unix::process::CommandExt as _;
    use std::process::{Child, Command, Stdio};

    /// A shell in a group of its own, and the words said to it so far.
    pub struct Program {
        pub child: RefCell<Child>,
        pub said: RefCell<Vec<Word>>,
    }

    /// Starts `script` and returns once it has printed its first line, so that what it set up (a trap) is in place before a word is said to it.
    pub fn start(script: &str) -> Program {
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(script)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("a shell");
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().expect("its output")).read_line(&mut line).expect("its first line");
        assert_eq!(line.trim(), "ready");
        Program { child: RefCell::new(child), said: RefCell::new(Vec::new()) }
    }

    pub fn say(program: &Program, word: Word) {
        let group = program.child.borrow().id() as libc::pid_t;
        let signal = match word {
            Word::HangUp => libc::SIGHUP,
            Word::Terminate => libc::SIGTERM,
            Word::Kill => libc::SIGKILL,
        };
        // SAFETY: a signal to the group of a shell that this test started and has not yet reaped.
        unsafe { libc::killpg(group, signal) };
        program.said.borrow_mut().push(word);
    }

    pub fn over(program: &Program) -> bool {
        program.child.borrow_mut().try_wait().map(|status| status.is_some()).unwrap_or(true)
    }
}

#[cfg(unix)]
#[test]
fn a_program_that_turns_the_hang_up_and_the_request_to_end_away_is_killed_after_both_had_their_time() {
    let program = stand_in::start("trap '' HUP TERM; echo ready; while :; do sleep 1; done");
    let began = Instant::now();
    let left = hard_end::end_programs(std::slice::from_ref(&program), stand_in::say, stand_in::over, short(300, 200, 2000));
    let took = began.elapsed();
    assert_eq!(left, 0, "the kill ends what turned the first two words away");
    assert_eq!(*program.said.borrow(), vec![Word::HangUp, Word::Terminate, Word::Kill], "the three words, in this order, each said once");
    assert!(took >= Duration::from_millis(500), "the hang-up and the request to end each had their whole time before the kill: {took:?}");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(5)), "and the end is bounded: {took:?}");
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_at_the_hang_up_is_said_no_other_word_and_is_not_waited_for_beyond_its_end() {
    let program = stand_in::start("echo ready; exec sleep 600");
    let began = Instant::now();
    let left = hard_end::end_programs(std::slice::from_ref(&program), stand_in::say, stand_in::over, short(10_000, 10_000, 10_000));
    assert_eq!(left, 0);
    assert_eq!(*program.said.borrow(), vec![Word::HangUp]);
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(10)), "a program that is over is not waited for to the end of its time: {:?}", began.elapsed());
}

#[cfg(unix)]
#[test]
fn a_program_that_turns_only_the_hang_up_away_ends_at_the_request_and_is_not_killed() {
    let program = stand_in::start("trap '' HUP; echo ready; sleep 600");
    let left = hard_end::end_programs(std::slice::from_ref(&program), stand_in::say, stand_in::over, short(200, 10_000, 10_000));
    assert_eq!(left, 0);
    assert_eq!(*program.said.borrow(), vec![Word::HangUp, Word::Terminate]);
}

#[cfg(unix)]
#[test]
fn programs_that_are_over_when_the_words_begin_are_said_none_and_one_that_stays_is_the_only_one_killed() {
    let gone = stand_in::start("echo ready; exec sleep 600");
    stand_in::say(&gone, Word::Kill);
    while !stand_in::over(&gone) {
        std::thread::sleep(Duration::from_millis(5));
    }
    gone.said.borrow_mut().clear();
    let stays = stand_in::start("trap '' HUP TERM; echo ready; while :; do sleep 1; done");
    let both = [gone, stays];
    let left = hard_end::end_programs(&both, stand_in::say, stand_in::over, short(100, 100, 2000));
    assert_eq!(left, 0);
    assert!(both[0].said.borrow().is_empty(), "a program that had ended is never signalled again");
    assert_eq!(*both[1].said.borrow(), vec![Word::HangUp, Word::Terminate, Word::Kill]);
}

#[test]
fn programs_that_are_never_over_are_given_each_word_and_the_end_returns_with_the_count_that_stayed() {
    use std::cell::Cell;
    let words = Cell::new(0_u32);
    let began = Instant::now();
    let left = hard_end::end_programs(&[1_u8, 2, 3], |_, _| words.set(words.get() + 1), |_| false, short(30, 30, 30));
    assert_eq!(left, 3, "what no word ended is counted, not waited for");
    assert_eq!(words.get(), 9, "each of the three had each of the three words");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)), "{:?}", began.elapsed());
}

#[test]
fn no_program_at_all_is_ended_at_once_with_no_word() {
    let began = Instant::now();
    let left = hard_end::end_programs::<u8>(&[], |_, _| panic!("no word to nobody"), |_| true, hard_end::GRACES);
    assert_eq!(left, 0);
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_millis(500), hard_end::GRACES[0]));
}

#[test]
fn a_pane_whose_lock_is_held_is_looked_at_without_waiting_for_it_and_one_that_ended_is_over() {
    let server = Server::new_test_server();
    server.add_test_pane(7311, None, "stand-in", None);
    let pane = server.pane(7311).expect("the pane");
    assert!(!hard_end::program_is_over(&pane), "its program has not ended");
    {
        let _held = lock(&pane.inner);
        // With the lock held by this very thread a wait for it would never end; the look says no and goes on.
        assert!(!hard_end::program_is_over(&pane));
    }
    lock(&pane.inner).exited = Some(0);
    assert!(hard_end::program_is_over(&pane), "the program ended");
}

#[test]
fn a_look_at_the_end_of_what_is_written_gives_the_result_in_time_and_none_when_it_is_late() {
    assert_eq!(hard_end::within(crate::testkit::slack_for(Duration::from_secs(5)), || 7), Some(7));
    let began = Instant::now();
    // The work sleeps much longer than the time it is given and than the bound that tells a call that let it go from one that waited it out:
    // the slack stretches both, and never up to the sleep.
    let sleeps = Duration::from_secs(3);
    let late = hard_end::within(crate::testkit::slack_below(Duration::from_millis(50), sleeps), move || {
        std::thread::sleep(sleeps);
        7
    });
    assert_eq!(late, None, "a write that is not done in its time is let go on behind");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_millis(500), sleeps), "and is not waited for: {:?}", began.elapsed());
}

#[test]
fn the_first_ask_to_end_takes_the_end_and_a_second_waits_for_it_to_be_done_and_takes_nothing() {
    let state = Arc::new(AtomicU8::new(hard_end::NOT_ENDING));
    assert!(hard_end::take_the_end(&state), "the first ask has it");
    let finisher = state.clone();
    let finished = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        finisher.store(hard_end::ENDED, Ordering::Release);
        Instant::now()
    });
    let taken = hard_end::take_the_end(&state);
    let returned = Instant::now();
    let finished_at = finished.join().unwrap();
    assert!(!taken, "a second ask never takes an end that is on its way");
    assert!(returned >= finished_at, "and it returns only when the first is done, so that it can never end the process under it");
    assert!(!hard_end::take_the_end(&state), "after the end every ask returns at once and takes nothing");
}

#[test]
fn a_ceiling_that_is_not_lifted_calls_its_end_and_one_that_is_lifted_does_not() {
    let called = Arc::new(AtomicBool::new(false));
    let seen = called.clone();
    let _kept = Ceiling::start(Duration::from_millis(50), move || seen.store(true, Ordering::Release));
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while !called.load(Ordering::Acquire) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(called.load(Ordering::Acquire), "the clock ran out with the server still at its end");

    let lifted_called = Arc::new(AtomicBool::new(false));
    let seen = lifted_called.clone();
    drop(Ceiling::start(Duration::from_millis(50), move || seen.store(true, Ordering::Release)));
    std::thread::sleep(Duration::from_millis(400));
    assert!(!lifted_called.load(Ordering::Acquire), "a server that ended in time is not ended again");
}

#[test]
fn a_server_with_no_pane_ends_whole_and_a_second_ask_after_it_returns_at_once() {
    let server = Server::new_test_server();
    let began = Instant::now();
    server.shutdown();
    assert_eq!(server.ending.load(Ordering::Acquire), hard_end::ENDED);
    server.shutdown();
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)), "{:?}", began.elapsed());
}

#[cfg(unix)]
#[test]
fn a_server_that_ends_ends_a_pane_whose_program_turns_the_hang_up_and_the_request_to_end_away_and_returns_in_time() {
    let program = stand_in::start("trap '' HUP TERM; echo ready; while :; do sleep 1; done");
    let pid = program.child.borrow().id();
    let server = Server::new_test_server();
    server.add_test_pane_running(7312, pid);
    let pane = server.pane(7312).expect("the pane");
    // What the pane's own waiter does when its program is gone: it marks the program as ended.
    let child = program.child.into_inner();
    let waiting = pane.clone();
    let waiter = std::thread::spawn(move || {
        let mut child = child;
        let _ = child.wait();
        lock(&waiting.inner).exited = Some(0);
    });
    let began = Instant::now();
    server.shutdown();
    let took = began.elapsed();
    waiter.join().expect("the waiter");
    assert!(hard_end::program_is_over(&pane), "the program that turned both words away was killed");
    assert!(took >= Duration::from_millis(2500), "the hang-up and the request to end each had their time before the kill: {took:?}");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(8)), "and the end of the server is bounded: {took:?}");
    assert!(lock(&server.panes).is_empty(), "the server let go of the pane");
}
