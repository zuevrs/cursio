//! A glance at the chrome that hides: one key shows what is away for a few seconds, and what it showed goes the way it came. The top bar (the tabs and the top buttons) and the heads of the
//! panes each have a key and a clock of this kind.
//!
//! The tabs that hide (`hide.rs`) and the top buttons that come under the pointer (`reveal.rs`) each have a rule of their own that says what is on show, and each already lets go of what
//! the pointer brought as soon as nothing holds it. A glance is the something that holds it: it asks for the thing as the pointer would, and holds it for `SPAN`, as an open menu holds it,
//! and then the rule's own way out takes over (the pointer's wait, the glide). So a glance is one clock and nothing else (a start and a span); every case of it is a test without a window
//! (`glance_tests.rs`), and the window asks it where it asks what else holds a drawer or a pill.

use std::time::{Duration, Instant};

/// How long a glance holds what it brought: long enough to read the buttons and to take the pointer to one of them, short enough not to stand in the way of what the person was doing
/// when they asked. It is a choice made here; a person who wants it longer presses the key again.
pub const SPAN: Duration = Duration::from_secs(3);

/// What the window keeps of one glance: when it ends. In memory, never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    until: Option<Instant>,
}

impl Glance {
    /// A glance begins at `now`. One that is on already starts its span again, so that a second press of the key gives another `SPAN` and never cuts the first short.
    pub fn begin(&mut self, now: Instant) {
        self.until = Some(now + SPAN);
    }

    /// Whether it holds what it brought at `now`: from its beginning up to the end of its span, which is not held any more.
    pub fn holds(&self, now: Instant) -> bool {
        self.until.is_some_and(|until| now < until)
    }

    /// The glance is over at once: a press in a pane, or Escape. What it held is let go with the next question of the rule that held it.
    pub fn end(&mut self) {
        self.until = None;
    }

    /// How long until it ends, while one waits to end: what the timer is set to. None when there is none. A glance whose time has come reads zero until `settle` forgets it.
    pub fn ends_in(&self, now: Instant) -> Option<Duration> {
        self.until.map(|until| until.saturating_duration_since(now))
    }

    /// Forgets a glance whose span is over, and says whether there was one.
    pub fn settle(&mut self, now: Instant) -> bool {
        let over = self.until.is_some_and(|until| now >= until);
        if over {
            self.until = None;
        }
        over
    }
}
