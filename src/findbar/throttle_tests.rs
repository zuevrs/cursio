//! How often a find bar searches while a program keeps printing (b313, fix95 p5): the matches are looked for again after a pause of the output, so a
//! long history is not walked for every chunk. Only a scripted run that asked for no motion looks at once, so that a picture taken a moment after a
//! step shows the new matches. A person whose system is set to Reduce Motion has the pause as well: the bar asked `widgets::moves()`, which is false
//! for them too, and walked the whole history after every chunk.

use super::*;

/// The runs the bar can tell apart. What the system says of motion is not among the facts it is given in a person's window: it must not matter.
#[derive(Clone, Copy, Debug)]
enum Run {
    /// A script that did not ask for motion (`CURSIO_SCRIPT` alone): its pictures are taken a moment after each step.
    ScriptedStill,
    /// A script that asked for motion (`CURSIO_MOTION=1` or `step`).
    ScriptedMoving,
    /// A person's window, with the system's motion as it is.
    Person,
    /// A person's window with macOS set to Reduce Motion.
    PersonWithLess,
}

fn at_once_in(run: Run) -> bool {
    match run {
        Run::ScriptedStill => at_once(true, false),
        Run::ScriptedMoving => at_once(true, true),
        // What the system says of motion is not among the facts: a person's window is the same to the bar with or without Reduce Motion.
        Run::Person | Run::PersonWithLess => at_once(false, false),
    }
}

/// How many searches a burst makes: `chunks` chunks of output, `gap` apart, to a bar whose searches take `cost`. It follows what `output_changed`
/// does with `then`: a search that waits takes no other, and when its pause is over it runs and the next chunk may ask for another.
fn searches(chunks: u32, gap: Duration, run: Run, cost: Duration) -> u32 {
    let mut made = 0;
    let mut due: Option<Duration> = None;
    for chunk in 0..chunks {
        let now = gap * chunk;
        if due.is_some_and(|due| due <= now) {
            made += 1;
            due = None;
        }
        match then(false, due.is_some(), at_once_in(run), cost) {
            Then::Nothing => {}
            Then::Now => made += 1,
            Then::After(wait) => due = Some(now + wait),
        }
    }
    // The last pause ends after the burst.
    made + u32::from(due.is_some())
}

const GAP: Duration = Duration::from_millis(10);

#[test]
fn a_script_that_asked_for_no_motion_looks_for_the_matches_after_every_chunk() {
    for cost in [Duration::from_millis(1), Duration::from_millis(20), Duration::from_millis(500)] {
        assert_eq!(searches(100, GAP, Run::ScriptedStill, cost), 100, "a search of {cost:?}");
    }
}

#[test]
fn a_person_has_the_pause_whether_the_system_asks_for_less_motion_or_not() {
    for run in [Run::Person, Run::PersonWithLess] {
        // A history that takes 20 ms to look through, a burst of a second: one search for each pause of 150 ms, not one for each chunk.
        let made = searches(100, GAP, run, Duration::from_millis(20));
        assert!((1..=8).contains(&made), "{run:?}: {made} searches for 100 chunks");
        // A history that takes half a second: the pause is three seconds, so the whole burst has one search at its end.
        assert_eq!(searches(100, GAP, run, Duration::from_millis(500)), 1, "{run:?}: a long history");
    }
}

#[test]
fn a_script_that_asked_for_motion_waits_for_a_pause_as_a_person_does() {
    assert_eq!(searches(100, GAP, Run::ScriptedMoving, Duration::from_millis(20)), searches(100, GAP, Run::Person, Duration::from_millis(20)));
}

#[test]
fn a_search_that_was_quick_is_repeated_at_once_for_everyone() {
    for run in [Run::ScriptedStill, Run::ScriptedMoving, Run::Person, Run::PersonWithLess] {
        assert_eq!(searches(100, GAP, run, Duration::from_millis(1)), 100, "{run:?}");
    }
}

#[test]
fn nothing_is_done_with_no_query_or_while_a_search_is_waiting_and_the_pause_is_what_it_was() {
    let slow = Duration::from_millis(20);
    assert_eq!(then(true, false, true, slow), Then::Nothing, "no query");
    assert_eq!(then(false, true, true, slow), Then::Nothing, "a search is waiting");
    assert_eq!(then(false, false, false, slow), Then::After(SETTLE), "the pause is at least 150 ms");
    assert_eq!(then(false, false, false, Duration::from_millis(40)), Then::After(Duration::from_millis(240)), "and six times a search that took longer");
    assert_eq!(then(false, false, true, slow), Then::Now);
}
