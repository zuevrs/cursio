//! The key to the next pane that wants a look (`Workspace::next_attention`), pressed again and again.
//!
//! The key takes the most pressing pane that is not the one in front, and of panes that are as pressing the one that has waited longest (`needs_order`). Pressed again from the pane it went to,
//! that rule alone goes back: the pane it has just left is the oldest of what is left. Five questions of different ages were gone to as 1, 2, 1, 2, 1, and the other three were never reached
//! while the key was held to the same two. A walk remembers where its presses went, for a short while, and among what is as pressing it takes a pane it has not been to, so that each is
//! reached before one is reached twice; when all have been gone to it begins round again. Nothing else changes: the first press goes where it always went, what is more pressing is always
//! first, and the memory is the key's own, so no pane is marked, answered or moved by it.
//!
//! The memory is let go of when the person does something of their own (the pane in front is not the one that the key went to) or lets a few seconds go by, and of each pane that is no
//! longer the question it was: answered, closed, standing as something else, or asking afresh.

use super::needs_order::Want;
use crate::activity::Stand;
use crate::layout::PaneId;
use std::time::{Duration, Instant};

/// How long between two presses a walk goes on. A press later than this is the first of another: a person who read a pane for a while was not going through them, and the key goes where
/// it always went.
pub(super) const BURST: Duration = Duration::from_secs(10);

/// Where the last run of presses has been.
#[derive(Debug, Default)]
pub(super) struct Walk {
    /// The panes the run has gone to, each as it stood then.
    been: Vec<Been>,
    /// The pane that the last press went to, and when.
    last: Option<(PaneId, Instant)>,
}

/// A pane that the run went to: what it wanted of the person then. The same pane wanting the same of the person, for as long, is the same question.
#[derive(Clone, Copy, Debug)]
struct Been {
    pane: PaneId,
    stand: Stand,
    waited: Duration,
}

impl Walk {
    /// The pane for a press at `now`, with the pane `front` in front: of `wants`, which says what every pane that wants a look wants (the pane in front among them, which is never the answer), the
    /// most pressing, and of what is as pressing the first that the run has not been to, in the order of `needs_order`. None where nothing but the pane in front wants a look.
    pub(super) fn goes_to(&mut self, front: Option<PaneId>, wants: &[(PaneId, Want)], now: Instant) -> Option<PaneId> {
        let goes_on = self.last.is_some_and(|(at, when)| front == Some(at) && now.saturating_duration_since(when) <= BURST);
        if !goes_on {
            self.been.clear();
        }
        self.been.retain(|gone| wants.iter().any(|(pane, want)| *pane == gone.pane && want.stand == gone.stand && want.waited >= gone.waited));
        let others: Vec<&(PaneId, Want)> = wants.iter().filter(|(pane, _)| Some(*pane) != front).collect();
        let rank = others.iter().map(|(_, want)| want.stand.rank()).min()?;
        let alike: Vec<&(PaneId, Want)> = others.into_iter().filter(|(_, want)| want.stand.rank() == rank).collect();
        let (pane, want) = match first_new(&alike, &self.been) {
            Some(found) => found,
            None => {
                // Every one that is as pressing has been gone to: the walk begins round again, from the first of them.
                self.been.retain(|gone| gone.stand.rank() != rank);
                first_new(&alike, &self.been)?
            }
        };
        self.been.push(Been { pane, stand: want.stand, waited: want.waited });
        self.last = Some((pane, now));
        Some(pane)
    }
}

/// Of `alike`, the one that the order puts first among those that `been` does not have.
fn first_new(alike: &[&(PaneId, Want)], been: &[Been]) -> Option<(PaneId, Want)> {
    alike.iter().filter(|(pane, _)| !been.iter().any(|gone| gone.pane == *pane)).min_by_key(|(_, want)| want.order()).map(|&&(pane, want)| (pane, want))
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
