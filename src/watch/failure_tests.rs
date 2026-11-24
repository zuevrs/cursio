//! What the listening does when the system's own side of it fails: the backend of `notify` says an error (a limit of watches that is reached, a folder that went away, a stream that
//! ended) in place of an event. The callback of `start` used to drop it, and the panels that follow the folder (Files, Changes) stopped hearing it without a word until the project was
//! opened again. Now a failure is news (the panel looks again, once for a burst of them) and the listening is started again after a pause that grows to a bound, so that a limit that stays
//! is asked about a few times a minute and not hammered. What decides is the callback's own step (`pass_on`), the sorting with a way back (`sort_by`) and the pauses (`Backoff`), tried with
//! the times given; the system itself cannot be made to fail from here.

use super::*;
use std::sync::{Arc, Mutex};

fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

/// What `sort_by` does with these messages, which were all heard before it began (so that a burst is a burst whatever the machine's load is): the sorting runs for `wait` and is ended,
/// and the wakes that came are counted.
fn wakes_after(messages: Vec<Heard>, revive: Option<Revive>, wait: Duration) -> usize {
    let (heard, sorted) = mpsc::channel();
    for message in messages {
        heard.send(message).unwrap();
    }
    let (wake, mut woken) = unbounded();
    let sorting = std::thread::spawn(move || sort_by(sorted, wake, |_| false, Debounce::new(ms(10), ms(100)), revive));
    std::thread::sleep(wait);
    heard.send(Heard::Stop).unwrap();
    sorting.join().expect("the sorting ends when it is told to");
    let mut wakes = 0;
    while woken.try_recv().is_ok() {
        wakes += 1;
    }
    wakes
}

#[test]
fn an_error_of_the_backend_is_passed_on_as_a_failure_and_not_dropped() {
    let (sender, heard) = mpsc::channel();
    pass_on(&sender, Err(::notify::Error::generic("the limit of watches is reached")));
    pass_on(&sender, Ok(Event::new(EventKind::Any)));
    let told: Vec<Heard> = heard.try_iter().collect();
    assert_eq!(told.len(), 2, "the failure and the event are both heard");
    assert!(matches!(told[0], Heard::Failed), "the failure is heard as a failure");
    assert!(matches!(told[1], Heard::Event(_)));
}

#[test]
fn a_failure_wakes_the_panel_once_for_a_burst_of_them() {
    // Three failures in a burst: one wake, as three events would be (the sorting says nothing of what the error was: what changed meanwhile is not known, so the panel looks again).
    let wakes = wakes_after(vec![Heard::Failed, Heard::Failed, Heard::Failed], None, ms(400));
    assert_eq!(wakes, 1);
}

#[test]
fn the_pause_before_the_listening_is_started_again_grows_to_a_bound_and_starts_over_after_a_calm_stretch() {
    let mut backoff = Backoff::new(Duration::from_secs(2), Duration::from_secs(60), Duration::from_secs(300));
    let began = Instant::now();
    let pauses: Vec<u64> = (0..8).map(|at| backoff.failed(began + Duration::from_secs(at)).as_secs()).collect();
    assert_eq!(pauses, [2, 4, 8, 16, 32, 60, 60, 60], "twice as long each time, and never longer than the bound");
    // Well over the calm stretch since the last failure: the next one is a first again.
    assert_eq!(backoff.failed(began + Duration::from_secs(7 + 301)).as_secs(), 2);
}

#[test]
fn the_listening_is_started_again_after_the_pause_and_not_before_and_the_panel_looks_once_more() {
    let tries: Arc<Mutex<Vec<Instant>>> = Arc::default();
    let revive = Revive {
        backoff: Backoff::new(ms(30), ms(80), Duration::from_secs(60)),
        start: Box::new({
            let tries = Arc::clone(&tries);
            move || {
                let mut tries = tries.lock().unwrap();
                tries.push(Instant::now());
                // The system refuses twice, and is listened to again the third time.
                tries.len() >= 3
            }
        }),
    };
    let began = Instant::now();
    // Long enough for three tries, with what the machine's load adds to the pauses.
    let wakes = wakes_after(vec![Heard::Failed], Some(revive), Duration::from_millis(600) * crate::testkit::slack() as u32);
    let tries = tries.lock().unwrap().clone();
    assert_eq!(tries.len(), 3, "it is tried again until the system listens, and not after: {tries:?}");
    assert!(tries[0] - began >= ms(30), "the first try waits for the first pause");
    assert!(tries[1] - tries[0] >= ms(60), "the second waits twice as long");
    assert!(tries[2] - tries[1] >= ms(80), "the third waits the bound, which is less than twice the second");
    assert!(wakes >= 2, "the failure woke the panel, and the listening that is back wakes it again, for what was missed meanwhile is not known: {wakes}");
}
