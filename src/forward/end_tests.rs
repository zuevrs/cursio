//! The end of a forward that is waiting (`Run::end`): the supervisor that sleeps between two tries is woken by it at once, and not at the next time that it wakes by itself.

use super::*;

fn run() -> Run {
    Run {
        destination: None,
        machine: "devbox".into(),
        local: 3000,
        remote: 3000,
        auto: false,
        state: Mutex::new(State::Starting),
        stop: AtomicBool::new(false),
        rung: Mutex::new(false),
        bell: Condvar::new(),
    }
}

/// The supervisor looks at whether it is ended and, when it is not, goes to sleep on the bell with the lock of `rung` in its hand (`Run::wait`): the lock is given up by
/// the sleep itself and by nothing else. An end that is made in between those two (the look and the sleep) rings a bell that nobody is at yet, and is not heard, unless it
/// is made under that same lock: the supervisor then wakes by itself, up to a second later (`Run::wait` sleeps in slices of a second). The test is the supervisor at that
/// moment: it holds the lock, with the look behind it, while the end is made by another thread.
#[test]
fn an_end_that_comes_when_the_wait_is_about_to_sleep_wakes_it_and_does_not_leave_it_a_second_asleep() {
    let run = Arc::new(run());
    let rung = run.rung.lock().unwrap();
    assert!(!run.stopped(), "the look: not ended yet");

    let ender = {
        let run = Arc::clone(&run);
        std::thread::spawn(move || run.end())
    };
    // Time to make the end, if it can be made while the lock is held: where it takes the lock it waits here for the sleep to give it up.
    std::thread::sleep(Duration::from_millis(300));

    let slept = Instant::now();
    let (_rung, timeout) = run.bell.wait_timeout(rung, crate::testkit::slack_for(Duration::from_secs(1))).unwrap();
    let woken_after = slept.elapsed();
    ender.join().unwrap();

    assert!(run.stopped());
    assert!(!timeout.timed_out(), "nobody rang the bell for the sleep: it woke by itself after {woken_after:?}");
}

/// What `wait` gives back for an end in the common case, with nothing about to sleep: it is woken at once, and says that the run is over.
#[test]
fn a_wait_that_is_asleep_is_ended_at_once_and_says_the_run_is_over() {
    let run = Arc::new(run());
    let waiter = {
        let run = Arc::clone(&run);
        std::thread::spawn(move || {
            let began = Instant::now();
            (run.wait(None), began.elapsed())
        })
    };
    std::thread::sleep(Duration::from_millis(200));
    let ended = Instant::now();
    run.end();
    let (kept_going, waited) = waiter.join().unwrap();
    assert!(!kept_going, "an ended run does not try again");
    assert!(ended.elapsed() < crate::testkit::slack_for(Duration::from_millis(800)), "woken {:?} after the end, and waited {waited:?} in all", ended.elapsed());
}

/// A ring is heard by a wait that is asleep, which then tries again (and does not say the run is over).
#[test]
fn a_wait_that_is_asleep_is_rung_at_once_and_goes_on_to_try_again() {
    let run = Arc::new(run());
    let waiter = {
        let run = Arc::clone(&run);
        std::thread::spawn(move || run.wait(None))
    };
    std::thread::sleep(Duration::from_millis(200));
    run.ring();
    assert!(waiter.join().unwrap(), "rung: try again");
}
