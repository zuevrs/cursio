//! A scene of a copy that is not on, picked in the card of backgrounds, waits while the person is asked whether to turn the copy on. What was picked is written only after a yes that the person gave to
//! that very copy, and only once the list of the window gives the scene: a copy is never turned on by a pick, a review that was left or refused writes nothing, and a pick that no yes follows is let go
//! of. The caller keeps with the pick what stood when it was made (`held`) and compares it before it writes, so that a choice the person made in the meantime is theirs and is not written over.

use std::time::{Duration, Instant};

/// How long a pick waits for the review to be answered: a person looking at what an agent changed takes their time, but a pick that is older than this is no longer the one they meant.
const WAIT: Duration = Duration::from_secs(10 * 60);
/// How long after a yes the pick waits for the list to give the scene: the host answers within seconds. A yes that it did not follow (the folder was written again since the card, so the person is asked
/// again) is not kept for a look that comes much later: the pick waits for the next yes and takes it at once.
const AFTER_YES: Duration = Duration::from_secs(20);

/// A pick that waits: the copy it is of, the key of the scene, what the caller keeps with it, when it was made and when the person said yes.
pub(crate) struct Pending<T> {
    plugin: String,
    key: String,
    held: T,
    since: Instant,
    yes: Option<Instant>,
}

/// What a pick that waits is to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Due {
    /// Nothing yet: the review is not answered, or the list has not given the scene yet.
    Wait,
    /// The person said yes and the list gives the scene: the pick is written.
    Write,
    /// The pick is let go of: no yes came for it in all this time.
    Drop,
}

impl<T> Pending<T> {
    /// A pick of the scene `key` of the copy `plugin`, made at `now`; `held` is what the caller keeps with it.
    pub(crate) fn new(plugin: &str, key: &str, held: T, now: Instant) -> Pending<T> {
        Pending { plugin: plugin.to_string(), key: key.to_string(), held, since: now, yes: None }
    }

    /// The person said yes to turning `plugin` on, at `now`. A yes to any other plugin is not for this pick.
    pub(crate) fn said_yes(&mut self, plugin: &str, now: Instant) {
        if plugin == self.plugin {
            self.yes = Some(now);
        }
    }

    /// What the pick is to do at `now`, when the list of the window gives the scenes whose keys are `served`. Without a yes it only waits, whatever the list gives. A yes that the list did not follow with
    /// the scene in time is taken as not given, and the pick waits for the next one.
    pub(crate) fn due(&mut self, served: &[String], now: Instant) -> Due {
        if now.saturating_duration_since(self.since) > WAIT {
            return Due::Drop;
        }
        let Some(yes) = self.yes else { return Due::Wait };
        if served.contains(&self.key) {
            return Due::Write;
        }
        if now.saturating_duration_since(yes) > AFTER_YES {
            self.yes = None;
        }
        Due::Wait
    }

    /// What the caller kept with the pick, for the caller to write.
    pub(crate) fn into_held(self) -> T {
        self.held
    }
}
