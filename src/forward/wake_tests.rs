//! What a forward does when the computer slept or the session of its computer is up again: a pause that was made for a network that is gone is over, a forward that waits for a person is
//! not woken by a sleep, and only the forwards that gave up or wait out a pause are asked to try again, each by itself.

use super::*;

/// A forward that nothing supervises, in the state a test gives it.
fn run_in(state: State) -> Run {
    Run {
        destination: None,
        machine: "wake-box".to_string(),
        local: 4100,
        remote: 4100,
        auto: false,
        state: Mutex::new(state),
        stop: AtomicBool::new(false),
        rung: Mutex::new(false),
        bell: Condvar::new(),
    }
}

/// Whether the forward of `machine` on `local` was asked to try again.
fn rung(machine: &str, local: u16) -> bool {
    let list = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let run = list.iter().find(|run| same(&run.machine, machine) && run.local == local).expect("the forward is open");
    *run.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn a_pause_is_over_when_the_computer_slept_during_it() {
    let run = run_in(State::Lost("connection reset".into()));
    let mut looks = 0;
    // A pause of half a minute, looked at every few milliseconds: the third look finds that the computer slept, and the wait ends there and not at the end of the pause.
    let tried = run.wait_while(Some(Duration::from_secs(30)), Duration::from_millis(5), &mut || {
        looks += 1;
        looks >= 3
    });
    assert!(tried, "it is to try again");
    assert_eq!(looks, 3, "and it did so at the look that found the sleep");
}

#[test]
fn a_pause_that_no_sleep_cut_is_waited_out_to_its_end() {
    let run = run_in(State::Lost("connection reset".into()));
    let began = Instant::now();
    let tried = run.wait_while(Some(Duration::from_millis(150)), Duration::from_millis(5), &mut || false);
    assert!(tried);
    assert!(began.elapsed() >= Duration::from_millis(140), "the pause was kept: {:?}", began.elapsed());
}

#[test]
fn a_forward_that_waits_for_a_person_is_not_woken_by_a_sleep() {
    let run = run_in(State::Failed("Permission denied (publickey).".into()));
    let began = Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(200));
            run.end();
        });
        // A look that always says the computer slept: it is of no matter to what waits for a person.
        let tried = run.wait_while(None, Duration::from_millis(5), &mut || true);
        assert!(!tried, "it was ended, and did not try on its own");
    });
    assert!(began.elapsed() >= Duration::from_millis(180), "it waited for the end: {:?}", began.elapsed());
}

#[test]
fn a_press_still_wakes_a_forward_that_waits_for_a_person() {
    let run = run_in(State::Failed("Permission denied (publickey).".into()));
    run.ring();
    assert!(run.wait_while(None, Duration::from_millis(5), &mut || false));
}

#[test]
fn a_session_that_is_up_again_asks_only_the_forwards_that_gave_up_or_wait_out_a_pause() {
    let machine = "wake-session-box";
    let _listening = StandIn::standing(machine, 4201, 4201, false, State::Listening);
    let _starting = StandIn::standing(machine, 4202, 4202, false, State::Starting);
    let _lost = StandIn::standing(machine, 4203, 4203, false, State::Lost("connection reset".into()));
    let _failed = StandIn::standing(machine, 4204, 4204, false, State::Failed("Permission denied (publickey).".into()));
    let _other = StandIn::standing("wake-other-box", 4205, 4205, false, State::Lost("connection reset".into()));
    retry_machine(machine);
    assert!(!rung(machine, 4201), "a forward that is up is not touched");
    assert!(!rung(machine, 4202), "nor one that is being made: it would be made twice");
    assert!(rung(machine, 4203), "one that waits out a pause tries now");
    assert!(rung(machine, 4204), "one that gave up tries once more");
    assert!(!rung("wake-other-box", 4205), "and another computer's forwards are not asked");
}
