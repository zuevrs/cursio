//! When an Automation runs next, told without arming, starting or writing anything: up to `MOST` instants on the clock that its time is read on, or,
//! where there are none, why (`Preview`).
//!
//! It asks what the scheduler asks and has no calendar of its own. The first time is `schedule_cmd::next_due`, which the list and `cursio schedule list`
//! say (it knows the last run, and when the Automation was armed or switched on again), and the ones after it are `schedule::upcoming`, the same rules of
//! days, zones and nights on which the clocks change that `Engine` arms a schedule by. So a row that says "in 3h" and the run that then begins agree to the
//! second, and what is told for the days after it is what the engine will arm one after another (`preview_parity_tests`).
//!
//! The words of a time that are typed and not saved yet have no entry to ask: `Spec::parse_as_of` and then `schedule::upcoming(&spec, now, &zone, MOST)` are
//! the pair that the form and `cursio schedule check` already use for them, and `preview_tests` has them tell the same times as the entry that they become.

use crate::config::ScheduleConfig;
use crate::runs::Run;
use crate::schedule::{self, SpecError};
use crate::zone::{Unix, Zone};

/// How many upcoming runs are told at the most.
pub(crate) const MOST: usize = 3;

/// What is wrong with an Automation that has no times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Wrong {
    /// The words of its time cannot be read: the column of the mistake and what it is.
    When(SpecError),
    /// The zone that it names is not one that this computer knows: what the zone files say.
    Zone(String),
}

/// When an Automation runs next, or why it does not. Every time is an instant, and `zone` is the clock to say it on: the zone that the entry names, else this computer's. A run that starts
/// on another computer (`machine`) is still timed by the scheduler of this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Preview {
    /// It runs at `times`: one to `MOST` instants, ascending, each after `now`. The first is the one that is armed. An `every` goes on from it by its own
    /// length, as the scheduler does, and a moment (`at 2026-11-06 09:00`) has no time after it.
    Runs { zone: Zone, times: Vec<Unix> },
    /// Its time came and nothing has run it since: the background server was not running, or the computer slept. `due` is the first time that was
    /// missed, and it is also what is told for the second or two between a time and the next look of the scheduler. The server makes up the latest time
    /// that it missed when that was not long ago, and tells it skipped when it was (`CATCH_UP`, and `LATE_WINDOW` for an `every`). `times` are what comes
    /// after now.
    Missed { zone: Zone, due: Unix, times: Vec<Unix> },
    /// It is switched off: nothing starts it, and nothing is armed. It is armed from the moment that it is switched on.
    Paused,
    /// It starts when something happens (files change, an agent is done or fails, GitHub says so), and not at a time.
    Event,
    /// Nothing is left to come: a moment that has been used (it ran, or it was found too late to make up and the history says so), or one that went by,
    /// past what is made up, while nothing could run it.
    Spent,
    /// It cannot be told.
    Wrong(Wrong),
}

impl Preview {
    /// The next runs of `schedule` as the scheduler holds it at `now`, with the runs that the history has. What the switch says comes first, as it does
    /// in every list: an Automation that is off has no next run, whatever its time is. An event has no clock, so a zone that is wrong does not matter to it.
    pub(crate) fn of_entry(schedule: &ScheduleConfig, history: &[Run], now: Unix) -> Preview {
        if !schedule.enabled {
            return Preview::Paused;
        }
        let spec = match schedule.spec() {
            Ok(spec) => spec,
            Err(error) => return Preview::Wrong(Wrong::When(error)),
        };
        if spec.is_event() {
            return Preview::Event;
        }
        let zone = match schedule.zone() {
            Ok(zone) => zone,
            Err(error) => return Preview::Wrong(Wrong::Zone(error)),
        };
        match crate::schedule_cmd::next_due(schedule, history, now) {
            None => Preview::Spent,
            Some(first) if first > now => {
                let mut times = vec![first];
                times.extend(schedule::upcoming(&spec, first, &zone, MOST - 1));
                Preview::Runs { zone, times }
            }
            // After a missed time the scheduler arms the next one from now (a night asleep is one run), so the times after it are found from now.
            Some(due) => Preview::Missed { due, times: schedule::upcoming(&spec, now, &zone, MOST), zone },
        }
    }
}
