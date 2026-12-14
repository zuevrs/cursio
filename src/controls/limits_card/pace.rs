//! The pace line of a window's block (`At this pace it is full in 2 days`): when a window that is used faster than its time passes will be full, if it goes on as it has gone. `full_in` is the
//! sum, a plain function of what is used, how much of the window's time has passed and how long the window is, so that it can be tried on its own; `words` says what it answers. The card
//! (`limits_card`) asks it for each window it draws, so the menus of the Thread and the plan part of an agent's page in Settings say the same line, from this one place.

/// After how long a window is full, as a whole number of the one unit that suits the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FullIn {
    Minutes(u64),
    Hours(u64),
    Days(u64),
}

/// How much of a window's time has to have passed before its pace says anything: a few busy minutes at the start are a guess about the whole window, not a pace.
const SETTLED: f64 = 0.1;

/// When a window is full at the pace it has had, or none where that pace has nothing to say.
///
/// `used` is the share of the window that is used (0 to 1), `elapsed` the share of its time that has passed (0 to 1) and `span` how long the window is, in seconds. The pace is the used share over
/// the time passed. The answer is none where nothing is used yet (there is no pace) or all of it is (there is nothing ahead), before a tenth of the window has passed, at its end or beyond it
/// (a reset that is missing or past), where `span` has no length, and where the window is not used further ahead of its time than the plan itself calls on pace (`limits::SLACK`, the margin of the dot
/// beside the figure). It is none too where the pace would last more than three quarters of the time that is left: that is no clear overrun, and a line that often turns out wrong is worse than none.
/// Else the time is cut, never rounded up, into whole minutes under an hour, whole hours under a day and whole days beyond: a line never promises more time than the pace leaves, and it can say
/// `in 1 day`. The seconds are rounded first, so that the last digits of a share that a float holds inexactly (`0.8`) do not take a whole unit off a sum that comes out even.
pub(super) fn full_in(used: f32, elapsed: f32, span: i64) -> Option<FullIn> {
    if span <= 0 {
        return None;
    }
    let (used, elapsed, span) = (f64::from(used), f64::from(elapsed), span as f64);
    // Written so that a number that is no number (NaN) is none, too.
    if !(used > 0.0 && used < 1.0) || !(SETTLED..1.0).contains(&elapsed) {
        return None;
    }
    if used <= elapsed + f64::from(crate::limits::SLACK) / 100.0 {
        return None;
    }
    let left = (1.0 - elapsed) * span;
    let secs = elapsed * span * (1.0 - used) / used;
    if secs * 4.0 > left * 3.0 {
        return None;
    }
    let minutes = secs.round() as u64 / 60;
    Some(match minutes {
        0..=59 => FullIn::Minutes(minutes.max(1)),
        60..=1439 => FullIn::Hours(minutes / 60),
        _ => FullIn::Days(minutes / 1440),
    })
}

/// The line that says it: `At this pace it is full in 2 days`, `in 1 day`, `in 5 hours`, `in 40 minutes`. The count is a counted noun (`tr_n!`) so that Russian has its three forms of it.
pub(super) fn words(full: FullIn) -> String {
    let when = match full {
        FullIn::Minutes(n) => tr_n!(n, "in {n} minute", "in {n} minutes"),
        FullIn::Hours(n) => tr_n!(n, "in {n} hour", "in {n} hours"),
        FullIn::Days(n) => tr_n!(n, "in {n} day", "in {n} days"),
    };
    tr_f!("At this pace it is full {when}", when = when)
}
