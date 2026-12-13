//! The CPU time of the window's thread (`thread_cpu`), the number that `main=` of a line of the frame log is made of. On Windows it is what the system counts for the calling thread in the kernel and in the program, which is the
//! same number that a Mac gives; where it was nothing every line of the log said `main=?`.

use super::*;
use crate::testkit::slack_for;

/// Keeps this thread at work for `wall` of the clock, and says what its own CPU time grew by meanwhile, with how long the work took on the clock.
fn busy_for(wall: Duration) -> (Duration, Duration) {
    let before = thread_cpu().expect("the system tells the CPU time of a thread");
    let began = Instant::now();
    let mut sum = 0_u64;
    while began.elapsed() < wall {
        for number in 0..5_000_u64 {
            sum = std::hint::black_box(sum.wrapping_add(number.wrapping_mul(number)));
        }
    }
    let took = began.elapsed();
    (thread_cpu().expect("and tells it again").saturating_sub(before), took)
}

#[cfg(windows)]
#[test]
fn the_cpu_time_of_a_thread_that_works_grows_by_about_what_it_worked_and_never_goes_down() {
    // The thread works until its own reading has grown by `AIM`, however long a busy machine takes to give it that much of a processor, and the reading is held to what a thread can use: never more than the time that
    // passed, and never less than it was.
    const AIM: Duration = Duration::from_millis(60);
    let first = thread_cpu().expect("the system tells the CPU time of a thread");
    let began = Instant::now();
    let deadline = began + slack_for(Duration::from_secs(20));
    let (mut last, mut sum) = (first, 0_u64);
    while last.saturating_sub(first) < AIM {
        assert!(Instant::now() < deadline, "a thread at work for {:?} was told to have used only {:?} of the processor", began.elapsed(), last.saturating_sub(first));
        for number in 0..5_000_u64 {
            sum = std::hint::black_box(sum.wrapping_add(number.wrapping_mul(number)));
        }
        let now = thread_cpu().expect("and tells it again");
        assert!(now >= last, "the CPU time of a thread never goes down: {last:?} then {now:?}");
        last = now;
    }
    let (used, took) = (last - first, began.elapsed());
    assert!(used <= took + took / 10 + slack_for(Duration::from_millis(40)), "a thread used {used:?} of the processor in {took:?}");
}

#[cfg(windows)]
#[test]
fn a_thread_that_waits_has_used_none_and_what_another_thread_works_is_not_its_own() {
    let before = thread_cpu().expect("the system tells the CPU time of a thread");
    std::thread::sleep(Duration::from_millis(600));
    let waited = thread_cpu().expect("and tells it again").saturating_sub(before);
    assert!(waited < slack_for(Duration::from_millis(300)), "a thread that slept for 600 ms used {waited:?} of the processor");
    // Another thread works meanwhile: this one only waits for it, and the time that is told is of this thread alone, not of the program.
    let before = thread_cpu().expect("told");
    let worker = std::thread::spawn(|| busy_for(Duration::from_millis(600)));
    let (worked, _) = worker.join().expect("the other thread ends");
    let meanwhile = thread_cpu().expect("told").saturating_sub(before);
    assert!(meanwhile < slack_for(Duration::from_millis(300)), "the other thread used {worked:?} and this one that waited for it {meanwhile:?}");
}
