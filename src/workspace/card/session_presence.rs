//! Who else is attached to the server that holds this window's panes, said as one quiet line at the foot of the Sessions list (b3716, his A1065a-b; Rex Beta's
//! `SessionPresence`: a count of clients, a count of those away, and since when).
//!
//! The server tells it (`News::Attached`): how many OTHER windows are attached to it, how many of those said that they are away (another program has the keyboard,
//! or the window is hidden) and for how long the one that went away first has been. The length comes as a length and not as a time of day, so that two computers whose
//! clocks differ agree on it, and it grows here by this window's own clock from the moment it was heard. Nothing is said where no other window is attached, which is
//! the usual case: the line is for a server that two windows share.

use super::*;

/// What the server last told, and when this window heard it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Told {
    others: u32,
    away: u32,
    away_for: Option<Duration>,
    at: Instant,
}

impl Told {
    pub(super) fn new(others: u32, away: u32, away_for: Option<Duration>) -> Told {
        Told { others, away, away_for, at: Instant::now() }
    }

    /// The line as of `now`: the length that the server told, and the time that this window has had it since.
    pub(super) fn line(&self, now: Instant) -> Option<String> {
        words(self.others, self.away, self.away_for.map(|told| told + now.saturating_duration_since(self.at)))
    }

    /// The line as it was heard, for the dump that the scripts read: it names no time that has passed since.
    pub(super) fn describe(&self) -> String {
        match self.away_for.map(|length| crate::elapsed::span(length.as_secs())) {
            Some(length) => format!("sessions attached: others {} | away {} | for {length}\n", self.others, self.away),
            None => format!("sessions attached: others {} | away {}\n", self.others, self.away),
        }
    }
}

/// The words of the line, or none where no other window is attached: `2 other windows attached`, and where some are away, `2 other windows attached, 1 away for 5m`; one window
/// that is away says `away for 5m`, and a length that is not known is left out.
pub(super) fn words(others: u32, away: u32, away_for: Option<Duration>) -> Option<String> {
    if others == 0 {
        return None;
    }
    let windows = tr_n!(others, "{n} other window attached", "{n} other windows attached");
    if away == 0 {
        return Some(windows);
    }
    let length = away_for.map(|length| crate::elapsed::span(length.as_secs()));
    let gone = match (length, others == 1) {
        (Some(length), true) => tr_f!("away for {length}", length = length),
        (Some(length), false) => tr_f!("{away} away for {length}", away = away, length = length),
        (None, true) => tr!("away").to_string(),
        (None, false) => tr_f!("{away} away", away = away),
    };
    Some(tr_f!("{windows}, {gone}", windows = windows, gone = gone))
}

impl Workspace {
    /// The server said who else is attached to it (`News::Attached`): the line at the foot of the Sessions list says it, or no longer does.
    pub(in crate::workspace) fn attached_told(&mut self, others: u32, away: u32, away_for: Option<Duration>, cx: &mut Context<Self>) {
        self.files.card.attached = (others > 0).then(|| Told::new(others, away, away_for));
        cx.notify();
    }

    /// Says to the server of this window that the window is away or back (`Request::Away`).
    pub fn tell_away(&self, away: bool) {
        self.session.tell_away(away);
    }
}
