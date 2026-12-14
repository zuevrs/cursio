//! One notice for the ends of a Manager's helpers: ten helpers that finish together say one line, not ten.
//!
//! A helper is a pane that another pane (its Manager) began. Its end asks nothing of the person, so it is told with the ends of the Manager's other helpers: the ends that come
//! within `BURST` of one another are one burst, and a burst of two helpers or more is ONE notice, in the Manager's name. A helper that is alone in its burst keeps the line it
//! always had, under its own name. A helper that NEEDS the person (it asks, or it failed) is never put into a burst: each of those is a notice of its own, whoever ends beside it,
//! and it does not break the burst of the ends round it either. A pane that has no Manager here (a Thread the person began, or a Manager that is gone) keeps today's notice for each end.
//!
//! This is the rule alone: plain data in and plain data out. It reads no clock (the caller says what time it is, on the window's clock) and touches no window, so every case is a row
//! of a table in the tests. What the window does with the answer (the words, the banner, the sound) is `workspace::helper_notice`, and the banner is `Notifier::group`.

use std::time::Duration;

/// How long a burst of ends goes on: an end that comes within this of the one before it, of the same Manager, is told in the notice of that one. The bound slides, so ten helpers that
/// end five seconds apart are one burst for the whole of their forty-five seconds. A notice stands for this long after its last end; an older one was told long ago.
pub const BURST: Duration = Duration::from_secs(30);

/// What happened to a pane of a family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happened {
    /// It finished, and wants nothing of the person.
    Ended,
    /// It asks the person something: a question or a permission.
    Asked,
    /// It failed.
    Failed,
}

/// One thing that happened to one pane of a family, at a time on the window's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub pane: u32,
    pub what: Happened,
    pub at: Duration,
}

/// Whose name a notice is told in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    /// The Manager's: what its helpers did, together.
    Manager(u32),
    /// The pane's own, as it always was.
    Pane(u32),
}

/// A notice that the events make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub voice: Voice,
    pub what: Happened,
    /// The panes that it speaks for, in the order that they came, each once: one for a notice of a pane's own, two or more for the Manager's.
    pub panes: Vec<u32>,
    /// When the first of them came.
    pub since: Duration,
    /// When the last of them came.
    pub last: Duration,
}

/// The notices that the events of one family make, as they stand at `now`, the first begun first: the ones whose last event is within `BURST` of `now`; an older one was told
/// already. Events after `now` have not happened and are not read. The events may be in any order.
///
/// `manager` is the pane that began the helpers, or none where the family has no Manager here: then every event is a notice of its own. An event of the Manager itself is its own
/// notice as well, since it is no helper's.
pub fn notices(manager: Option<u32>, events: &[Event], now: Duration) -> Vec<Notice> {
    let mut known: Vec<Event> = events.iter().copied().filter(|event| event.at <= now).collect();
    // A stable sort: events of one moment stay in the order that they were given.
    known.sort_by_key(|event| event.at);
    let mut told: Vec<Notice> = Vec::new();
    // Where in `told` the burst of ends that is going on stands.
    let mut burst: Option<usize> = None;
    for event in known {
        let in_burst = manager.is_some_and(|head| event.what == Happened::Ended && event.pane != head);
        let joined = in_burst.then_some(burst).flatten().filter(|at| event.at.saturating_sub(told[*at].last) <= BURST);
        match (joined, manager) {
            (Some(at), Some(head)) => {
                let notice = &mut told[at];
                if !notice.panes.contains(&event.pane) {
                    notice.panes.push(event.pane);
                }
                notice.last = event.at;
                if notice.panes.len() > 1 {
                    notice.voice = Voice::Manager(head);
                }
            }
            _ => {
                if in_burst {
                    burst = Some(told.len());
                }
                told.push(Notice { voice: Voice::Pane(event.pane), what: event.what, panes: vec![event.pane], since: event.at, last: event.at });
            }
        }
    }
    told.retain(|notice| now.saturating_sub(notice.last) <= BURST);
    told
}

/// The newest of the notices that speak for `what` of `pane`: the one that an event just made or grew.
pub fn of(notices: &[Notice], pane: u32, what: Happened) -> Option<&Notice> {
    notices.iter().rev().find(|notice| notice.what == what && notice.panes.contains(&pane))
}
