//! What a Thread says of the link to the session server, and when. A break that is picked up again says `Reconnecting` from `WORD_AT` after it began and, if the link is back after the word came,
//! for the rest of `WORD_HOLD` after that (`wait_ladder::word_stands`): a link that is back before anyone could read the word never says it, and a word that was read does not blink away. The facts
//! that other code acts on (`reconnecting`, `lost`: a press of Send waits, the pane's own line is held) stay as they are, as the server told them; this is only for what the window SAYS: the pill
//! over the field, the chip under it, the line of the work and the marks of the tab.

use super::*;
use crate::wait_ladder::{word_stands, word_stays_for, WORD_AT};

/// What the Thread says of the link now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkWord {
    /// The link broke and is being picked up again, or was a moment ago and its word is held: `Reconnecting`.
    Mending,
    /// The server is gone and no try is made: `Connection lost`. It is news the moment it is true, and no hold is kept for it.
    Lost,
}

impl Terminal {
    /// The link broke (the first try of a break: a try that fails and is made again is one break): the pane is drawn again when the word of the break is due, for nothing else says that
    /// `WORD_AT` has passed.
    pub(super) fn break_began(&mut self, cx: &mut Context<Self>) {
        self.draw_again_in(WORD_AT, cx);
    }

    /// The link is back: the break that is over is remembered with its two moments (`link_says`), and the pane is drawn again when the hold of its word is over. Called before the beginning of
    /// the break is let go of; a link that was never broken (no clock of a break was begun) leaves nothing.
    pub(super) fn break_mended(&mut self, cx: &mut Context<Self>) {
        let Some(began) = self.reconnect_began else { return };
        let now = crate::widgets::now();
        self.reconnect_mended = Some((began, now));
        let left = word_stays_for(now.saturating_duration_since(began));
        if left.is_zero() {
            // The word of this break is not held (it never came, or the break was as long as the word needed): nothing is left to draw again for.
            self._link_timer = None;
        } else {
            self.draw_again_in(left, cx);
        }
    }

    /// The pane is drawn again after `delay`: one timer for the word of a link, the latest one asked for.
    fn draw_again_in(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self._link_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// What the Thread says of the link now, if anything: the word of a break that is being picked up from `WORD_AT` on and for the rest of `WORD_HOLD` after the link is back
    /// (`wait_ladder::word_stands`), and a server that is gone at once. The word of the break that was mended last is still up while a new break begins, so a link that comes and goes
    /// does not blink the word. A break whose beginning nobody wrote down (a pane that is told by hand) says its word at once: nothing says how young it is.
    pub fn link_says(&self) -> Option<LinkWord> {
        let now = crate::widgets::now();
        let held = self.reconnect_mended.is_some_and(|(began, over)| word_stands(now.saturating_duration_since(began), Some(over.saturating_duration_since(began))));
        if self.reconnecting {
            let stands = held || self.lost || self.reconnect_began.is_none_or(|began| word_stands(now.saturating_duration_since(began), None));
            return stands.then_some(LinkWord::Mending);
        }
        if self.lost {
            return Some(LinkWord::Lost);
        }
        held.then_some(LinkWord::Mending)
    }

    /// Whether the Thread says anything of the link now (`link_says`): what the line of the work and the marks of the tab give way to.
    pub fn link_is_said(&self) -> bool {
        self.link_says().is_some()
    }

    /// Whether the link was mended within the last `within`: the program was asked then to tell the Thread again from its first row (`Incoming::Reconnected`), and what it tells may still be on its way.
    pub fn mended_within(&self, within: Duration) -> bool {
        self.reconnect_mended.is_some_and(|(_, mended)| crate::widgets::now().saturating_duration_since(mended) < within)
    }

    /// The server tells that the link broke (`up` is false) or is back (`up`), as it does while a window is open, for the tests of the window.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn link_is(&mut self, up: bool, cx: &mut Context<Self>) {
        self.handle_events(vec![if up { Incoming::Reconnected } else { Incoming::Reconnecting }], cx);
    }
}
