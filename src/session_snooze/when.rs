//! The times that the menu of a snooze offers, and how a moment is said to the person: on THEIR clock, the one the computer has now, so that a snooze
//! that was made in one zone says its time in the zone the person has moved to (the instant is kept, only the words change). Every time that is
//! chosen on a clock goes through the zone (`Zone::resolve`), so that the night in which a clock is set forward or back neither loses an hour nor
//! makes a time twice.

use crate::zone::{self, Wall, Zone};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
/// When "This evening" is, and "Tomorrow morning" and the morning of "Next week": seconds into the day on the clock of the person.
const EVENING: i64 = 18 * 3600;
const MORNING: i64 = 9 * 3600;
/// How far ahead the evening has to be to be offered: nearer than that, the hour that is offered anyway is what a person who asks for it means.
const EVENING_AFTER_MS: i64 = 15 * MINUTE_MS;

/// One line of the menu of times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// An hour from now.
    Hour,
    /// Three hours from now.
    ThreeHours,
    /// Six in the evening, today.
    Evening,
    /// Nine in the morning, tomorrow.
    Tomorrow,
    /// Nine in the morning of the next Monday.
    NextWeek,
    /// No time: until the agent asks, needs a permission or fails.
    Event,
}

impl Choice {
    /// What the line says.
    pub fn words(self) -> &'static str {
        match self {
            Choice::Hour => tr!("In 1 hour"),
            Choice::ThreeHours => tr!("In 3 hours"),
            Choice::Evening => tr!("This evening"),
            Choice::Tomorrow => tr!("Tomorrow morning"),
            Choice::NextWeek => tr!("Next week"),
            Choice::Event => tr!("Until it needs you"),
        }
    }

    /// What a script calls the line.
    pub fn probe(self) -> &'static str {
        match self {
            Choice::Hour => "session-snooze-hour",
            Choice::ThreeHours => "session-snooze-hours3",
            Choice::Evening => "session-snooze-evening",
            Choice::Tomorrow => "session-snooze-tomorrow",
            Choice::NextWeek => "session-snooze-week",
            Choice::Event => "session-snooze-event",
        }
    }
}

/// A line of the menu and the moment it stands for (none for the line that has no time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub choice: Choice,
    pub until: Option<i64>,
}

/// The first moment after `now` (seconds) at which the clock of `zone` says `seconds` into the day `day` (a day number as the clock counts them). A time that the
/// clock says twice in a night (the hour it repeats) is the first of the two that is still ahead; one that it never says (the hour it skips) is the
/// instant that it jumps over it.
pub(super) fn moment_of(zone: &Zone, day: i64, seconds: i64, now: i64) -> Option<i64> {
    match zone.resolve(day.checked_mul(zone::DAY)?.checked_add(seconds)?) {
        Wall::One(at) | Wall::Skipped(at) => (at > now).then_some(at),
        Wall::Twice(first, second) => [first, second].into_iter().find(|at| *at > now),
    }
}

/// A moment, rounded up to the whole minute: what is said of it (`17:42`) is then what it is.
fn minute_up(ms: i64) -> i64 {
    ms.div_euclid(MINUTE_MS) * MINUTE_MS + if ms.rem_euclid(MINUTE_MS) == 0 { 0 } else { MINUTE_MS }
}

/// The lines of the menu at `now` (milliseconds since 1970) on the clock of `zone`: the times that are ahead, soonest first, one for each minute (two
/// lines that come to the same minute are one, the first of the menu's order), and last the line that has no time. An evening that is past is not
/// there, and a Monday that is tomorrow is the morning of tomorrow.
pub fn presets(now: i64, zone: &Zone) -> Vec<Preset> {
    let now_s = now.div_euclid(1000);
    let today = zone.local_of(now_s).div_euclid(zone::DAY);
    let at = |day: i64, seconds: i64| moment_of(zone, day, seconds, now_s).and_then(|moment| moment.checked_mul(1000));
    // The next Monday after today: a Monday is a week on.
    let monday = today + (1 - zone::weekday(today)).rem_euclid(7);
    let monday = if monday == today { today + 7 } else { monday };
    let mut timed: Vec<Preset> = [
        (Choice::Hour, Some(minute_up(now.saturating_add(HOUR_MS)))),
        (Choice::ThreeHours, Some(minute_up(now.saturating_add(3 * HOUR_MS)))),
        (Choice::Evening, at(today, EVENING).filter(|moment| *moment - now >= EVENING_AFTER_MS)),
        (Choice::Tomorrow, at(today + 1, MORNING)),
        (Choice::NextWeek, at(monday, MORNING)),
    ]
    .into_iter()
    .filter_map(|(choice, until)| until.map(|until| Preset { choice, until: Some(until) }))
    .collect();
    // Stable, so that two lines of one minute keep the menu's order, and then the first of them stays.
    timed.sort_by_key(|preset| preset.until);
    timed.dedup_by_key(|preset| preset.until.map(|until| until.div_euclid(MINUTE_MS)));
    timed.push(Preset { choice: Choice::Event, until: None });
    timed
}

/// A moment as the person reads it: the clock alone for a time of today (`17:00`), `Tomorrow 09:00`, the name of the day within the week (`Fri 09:00`), and a date
/// beyond it (`6 Nov 09:00`, with the year when it is not this one), by the 24-hour clock that every time of the window is. The words are in the language of the window.
pub fn when_words(until: i64, now: i64, zone: &Zone) -> String {
    let (at_s, now_s) = (until.div_euclid(1000), now.div_euclid(1000));
    let (local, here) = (zone.local_of(at_s), zone.local_of(now_s));
    let (day, today) = (local.div_euclid(zone::DAY), here.div_euclid(zone::DAY));
    let into_day = local.rem_euclid(zone::DAY);
    let clock = format!("{:02}:{:02}", into_day / 3600, into_day % 3600 / 60);
    match day - today {
        0 => clock,
        1 => format!("{} {clock}", tr!("Tomorrow")),
        2..=6 => {
            let days = [tr!("Sun"), tr!("Mon"), tr!("Tue"), tr!("Wed"), tr!("Thu"), tr!("Fri"), tr!("Sat")];
            format!("{} {clock}", days[zone::weekday(day) as usize])
        }
        _ => crate::schedule_words::moment_words(local, zone::civil_from_days(today).0),
    }
}
