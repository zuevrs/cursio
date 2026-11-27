//! How often `cursio wait` looks at its panes (b4278). It asked every quarter of a second for as long as it waited, and a wait that runs for an hour is a thousand and more
//! looks that find nothing new. A look costs the session server a lock of each pane it names, two copies of that pane's screen and a walk of its processes, so a Manager that waits on
//! three helpers at once, while a few such waits run, asks for it many times a second.
//!
//! The pace is `POLL` while what the panes say is changing, and `POLL_SLOW` once it has stood still for `QUIET_FOR`; a change puts it back at once. What counts as a change is what
//! the wait reads of a pane (that it is there, whether it has ended, its state and its words, an ask it holds, a prompt on its screen), not the figures that only move while it says
//! nothing (how long it has been silent, how old its last hook is, the programs it runs). Each look renews the server's note that the call is alive (`server::WAITING_TTL`, five
//! seconds), and the slow pace is far inside it.

use super::POLL;
use crate::wire::{AgentState, PaneExplain};
use std::time::{Duration, Instant};

/// How long what the panes say has to stand still before the looks are spaced out.
pub(super) const QUIET_FOR: Duration = Duration::from_secs(10);

/// The pace of a wait that has had nothing to see for `QUIET_FOR`.
pub(super) const POLL_SLOW: Duration = Duration::from_secs(1);

/// What a wait reads of one pane: what `evaluate_wait_panes` decides by and what the answer of the wait says of it.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    pane: u32,
    exited: Option<i32>,
    state: Option<AgentState>,
    message: Option<String>,
    ask: Option<String>,
    prompt: Option<String>,
}

impl Said {
    fn of(row: &PaneExplain) -> Said {
        Said {
            pane: row.pane,
            exited: row.exited,
            state: row.state,
            message: row.message.clone(),
            ask: row.active_ask.clone(),
            prompt: row.screen_prompt_match.clone(),
        }
    }
}

/// What a wait has seen, and since when.
pub(super) struct Pace {
    /// What the panes said at the last look, as far as the wait reads it.
    seen: Option<Vec<Said>>,
    /// When what they say last changed.
    changed_at: Instant,
}

impl Pace {
    pub(super) fn new(now: Instant) -> Pace {
        Pace { seen: None, changed_at: now }
    }

    /// Takes what the `targets` said at `now` and answers how long to wait before the next look.
    pub(super) fn after(&mut self, now: Instant, targets: &[u32], explained: &[PaneExplain]) -> Duration {
        let said: Vec<Said> = targets.iter().filter_map(|id| explained.iter().find(|row| row.pane == *id)).map(Said::of).collect();
        if self.seen.as_ref() != Some(&said) {
            self.seen = Some(said);
            self.changed_at = now;
        }
        if now.saturating_duration_since(self.changed_at) >= QUIET_FOR { POLL_SLOW } else { POLL }
    }
}
