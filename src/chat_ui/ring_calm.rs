//! What the ring of the context shows while a turn runs: the reading that the log holds (`chat::readout` keeps it against the reports that are none), taken in no oftener than once a second
//! and not at all for a change of less than one in a hundred of the window, so that the ring and its numbers do not stir with every request of the agent. A Thread at rest shows what the
//! log has, as it is; so does a Thread that has shown nothing yet and a ring that has had no count and is given one, for nothing waits for those.

use crate::chat;
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// How soon the ring takes in a new reading while a turn runs, at the soonest.
const AT_MOST: Duration = Duration::from_secs(1);

/// What the ring shows and since when.
#[derive(Default)]
pub(super) struct Held(RefCell<Option<(chat::Usage, Instant)>>);

/// Whether the ring takes in `said` in the place of `shown`, which it has had for `age`, while a turn runs.
pub(super) fn takes(shown: &chat::Usage, said: &chat::Usage, age: Duration) -> bool {
    if shown == said {
        return false;
    }
    // The first count after none is what the ring is drawn from (`Usage::ring_words`): nothing waits for it.
    if !shown.counted() && said.counted() {
        return true;
    }
    if age < AT_MOST {
        return false;
    }
    let moved = shown.used.abs_diff(said.used).saturating_mul(100) >= said.size.max(1);
    moved || shown.size != said.size || shown.cost != said.cost
}

impl Held {
    /// What the ring shows now. `said` is what the log has, `working` whether a turn runs, `now` the time of the look. The look is asked for more than once in a frame, and the answer is the
    /// same each time.
    pub(super) fn shown(&self, said: Option<&chat::Usage>, working: bool, now: Instant) -> Option<chat::Usage> {
        let mut held = self.0.borrow_mut();
        let Some(said) = said else {
            *held = None;
            return None;
        };
        if working
            && let Some((shown, since)) = held.as_ref()
            && !takes(shown, said, now.saturating_duration_since(*since))
        {
            return Some(shown.clone());
        }
        *held = Some((said.clone(), now));
        Some(said.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(used: u64, size: u64) -> chat::Usage {
        chat::Usage { used, size, cost: None }
    }

    fn secs(count: f32) -> Duration {
        Duration::from_secs_f32(count)
    }

    #[test]
    fn a_reading_is_taken_in_after_a_second_and_only_when_it_is_a_change_worth_a_look() {
        let spent = |amount: f64| Some(chat::Cost { amount, currency: "USD".into() });
        let table: Vec<(&str, chat::Usage, chat::Usage, Duration, bool)> = vec![
            ("the same is nothing to take", usage(50_000, 200_000), usage(50_000, 200_000), secs(5.0), false),
            ("a small step waits", usage(50_000, 200_000), usage(50_900, 200_000), secs(5.0), false),
            ("a step of one in a hundred is a change", usage(50_000, 200_000), usage(52_000, 200_000), secs(5.0), true),
            ("a big step waits for its second", usage(50_000, 200_000), usage(90_000, 200_000), secs(0.4), false),
            ("and is taken after it", usage(50_000, 200_000), usage(90_000, 200_000), secs(1.0), true),
            ("a drop is a change like a rise", usage(90_000, 200_000), usage(40_000, 200_000), secs(2.0), true),
            ("a window that changed is a change at any size of step", usage(50_000, 200_000), usage(50_000, 1_000_000), secs(2.0), true),
            ("what it cost is a change", chat::Usage { cost: spent(0.30), ..usage(50_000, 200_000) }, chat::Usage { cost: spent(0.31), ..usage(50_000, 200_000) }, secs(2.0), true),
            ("and waits for its second too", chat::Usage { cost: spent(0.30), ..usage(50_000, 200_000) }, chat::Usage { cost: spent(0.31), ..usage(50_000, 200_000) }, secs(0.2), false),
            ("the first count is not waited on", usage(0, 200_000), usage(3_000, 200_000), secs(0.0), true),
        ];
        for (name, shown, said, age, takes_it) in table {
            assert_eq!(takes(&shown, &said, age), takes_it, "{name}");
        }
    }

    #[test]
    fn a_ring_is_exact_at_rest_and_calm_while_a_turn_runs() {
        let held = Held::default();
        let start = Instant::now();
        let at = |count: f32| start + secs(count);
        assert_eq!(held.shown(None, true, at(0.0)), None, "nothing said, nothing shown");
        // The first reading is shown at once, and so is every one at rest.
        assert_eq!(held.shown(Some(&usage(50_000, 200_000)), true, at(0.0)), Some(usage(50_000, 200_000)));
        assert_eq!(held.shown(Some(&usage(50_100, 200_000)), false, at(0.1)), Some(usage(50_100, 200_000)), "at rest it is as the log has it");
        // While a turn runs a step waits for its second, and a small one for ever.
        assert_eq!(held.shown(Some(&usage(80_000, 200_000)), true, at(0.5)), Some(usage(50_100, 200_000)));
        assert_eq!(held.shown(Some(&usage(80_000, 200_000)), true, at(0.5)), Some(usage(50_100, 200_000)), "asked again in the frame, the answer is the same");
        assert_eq!(held.shown(Some(&usage(80_000, 200_000)), true, at(1.2)), Some(usage(80_000, 200_000)));
        assert_eq!(held.shown(Some(&usage(80_500, 200_000)), true, at(9.0)), Some(usage(80_000, 200_000)));
        // The turn ends: what the log has is what is shown, however small the step.
        assert_eq!(held.shown(Some(&usage(80_500, 200_000)), false, at(9.1)), Some(usage(80_500, 200_000)));
        // A Thread that begins again has nothing, and what it is first told is shown at once.
        assert_eq!(held.shown(None, true, at(10.0)), None);
        assert_eq!(held.shown(Some(&usage(0, 200_000)), true, at(10.0)), Some(usage(0, 200_000)));
        assert_eq!(held.shown(Some(&usage(4_000, 200_000)), true, at(10.1)), Some(usage(4_000, 200_000)), "the first count after none is not waited on");
    }
}
