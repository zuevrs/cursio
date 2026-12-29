//! What the program does with its forwards when it quits. An `ssh -N -L` that is left running holds its port for nobody, and nothing but this program ends it (it is no
//! pane's program, and no job of the system ends it with the program): every way to quit lets each forward end its ssh first, and the program does not go on before it has.

use super::*;

/// A forward made by hand, with nobody to supervise it: it says that it has ended when the test says so.
fn standing(local: u16) -> Arc<Run> {
    Arc::new(Run {
        destination: None,
        machine: "stop-all-test".to_string(),
        local,
        remote: local,
        auto: true,
        state: Mutex::new(State::Listening),
        stop: AtomicBool::new(false),
        rung: Mutex::new(false),
        bell: Condvar::new(),
    })
}

/// Waits for something to be so; the deadline only ends a hang.
fn until(what: &str, mut so: impl FnMut() -> bool) {
    let hang = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while !so() {
        assert!(Instant::now() < hang, "waited for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_quit_goes_on_only_when_the_forwards_have_ended_their_ssh() {
    let run = standing(41_001);
    let list = vec![run.clone()];
    let waiting = std::thread::spawn(move || end_and_wait(&list, Duration::from_secs(60)));
    // The forward is asked to end at once ...
    until("the forward to be asked to end", || run.stopped());
    // ... and the quit does not go on while its ssh may still be there: the supervisor says `Ended` after it has ended and waited for the child.
    std::thread::sleep(Duration::from_millis(250));
    assert!(!waiting.is_finished(), "the quit went on with an ssh that was not ended");
    run.set(State::Ended);
    until("the quit to go on once the forward said that it has ended", || waiting.is_finished());
    waiting.join().expect("the wait ends well");
}

#[test]
fn a_forward_that_never_ends_does_not_hold_the_quit_for_ever() {
    let run = standing(41_002);
    let began = Instant::now();
    end_and_wait(std::slice::from_ref(&run), Duration::from_millis(200));
    let took = began.elapsed();
    assert!(run.stopped(), "it was asked to end");
    assert!(took >= Duration::from_millis(200), "the quit did not wait for it: {took:?}");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(30)), "the quit waited for ever: {took:?}");
}

#[test]
fn a_forward_that_has_ended_is_not_waited_for() {
    let run = standing(41_003);
    run.set(State::Ended);
    let began = Instant::now();
    end_and_wait(std::slice::from_ref(&run), Duration::from_secs(60));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "an ended forward was waited for");
}

/// The close button of the window and the system's own `Quit` end the app without the shell's `quit` (`on_window_closed`, `Quit`), so the forwards are let go
/// where the app ends, whatever ends it.
#[test]
fn whatever_ends_the_app_lets_the_forwards_go_first() {
    let app = crate::testkit::tree::read("src/app.rs");
    let wired = app.match_indices("on_app_quit(").any(|(at, _)| app[at..].chars().take(200).collect::<String>().contains("forward::stop_all()"));
    assert!(wired, "no `on_app_quit` of src/app.rs calls `forward::stop_all()`: an ssh that forwards a port outlives the window that is closed");
}
