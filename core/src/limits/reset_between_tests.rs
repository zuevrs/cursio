//! `Shown::reset_between`: whether a window that is held ran out in a stretch of time, which is what lets a window draw again at the moment that a plan's window resets. It is the moment at which `said_by` leaves the
//! window out (`Limits::live`), so what is drawn and when it is drawn again agree, for each agent that has a slot and each of the three windows.

use super::*;

const NOW: i64 = 1_800_000_000;

fn window(resets_at: i64) -> Option<Window> {
    Some(Window { used: 40.0, resets_at })
}

fn told(five_hour: Option<Window>, week: Option<Window>, month: Option<Window>) -> Limits {
    Limits { pools: Vec::new(), five_hour, week, month, seen_at: NOW - 60, plan: None }
}

#[test]
fn a_window_that_runs_out_in_the_stretch_is_found_at_the_second_it_is_left_out_and_not_before_or_after() {
    let shown = Shown { claude: Some(told(window(NOW + 100), None, None)), ..Shown::default() };
    // Not yet: the window runs, and is said.
    assert!(!shown.reset_between(NOW + 98, NOW + 99));
    assert!(said_by(shown.claude.as_ref().unwrap(), NOW + 99, |_| 0).is_some());
    // At the second of its reset it is left out, and the stretch that ends there has it.
    assert!(said_by(shown.claude.as_ref().unwrap(), NOW + 100, |_| 0).is_none(), "said_by leaves it out at the second of its reset");
    assert!(shown.reset_between(NOW + 99, NOW + 100), "the stretch that ends at the second finds it");
    // The next stretch begins after it: a window is found once, and a later look does not draw again for it.
    assert!(!shown.reset_between(NOW + 100, NOW + 101));
}

#[test]
fn every_agent_and_every_window_is_looked_at_and_a_reading_with_nothing_held_is_not() {
    let reset = NOW + 10;
    let slots: [fn(Limits) -> Shown; 6] = [
        |told| Shown { claude: Some(told), ..Shown::default() },
        |told| Shown { codex: Some(told), ..Shown::default() },
        |told| Shown { antigravity: Some(told), ..Shown::default() },
        |told| Shown { cursor: Some(told), ..Shown::default() },
        |told| Shown { grok: Some(told), ..Shown::default() },
        |told| Shown { omp: Some(told), ..Shown::default() },
    ];
    for (at, held) in slots.into_iter().enumerate() {
        for windows in [told(window(reset), None, None), told(None, window(reset), None), told(None, None, window(reset))] {
            assert!(held(windows).reset_between(NOW, NOW + 10), "slot {at}: a window that resets in the stretch is found");
        }
    }
    assert!(!Shown::default().reset_between(NOW, NOW + 10), "nothing held: nothing to draw again");
}

#[test]
fn a_window_that_ran_out_before_the_stretch_or_will_run_out_after_it_is_not_found() {
    let shown = Shown { codex: Some(told(window(NOW - 5), window(NOW + 3600), None)), ..Shown::default() };
    assert!(!shown.reset_between(NOW - 1, NOW + 1), "the 5 hours ran out before: they are left out already");
    assert!(!shown.reset_between(NOW - 4, NOW + 3599), "the week has not run out yet, and the 5 hours ran out before the stretch began");
    assert!(shown.reset_between(NOW - 10, NOW - 5), "the stretch that ends at the second of the 5 hours' reset has them");
}
