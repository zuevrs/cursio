//! How high a card is: the one place that says it. The layout of a lane (which cards are built, the spacers over and under them, where each
//! card lies), the keys that bring a card into sight and the drawing of the card all read this, so that a card is as high as it was said to
//! be. A card has ONE height: it is the same at rest, under the pointer and with the keys on it, because what it offers stands in its foot,
//! in a row that is as high as a button, and a button that comes into it moves nothing. The one card that is higher is a card that asks
//! and has something to press: its decision is under its foot, and the card is as high as the decision needs.

use super::says::Asked;
use super::*;

/// What the height of a card is made of.
pub(super) struct Build<'a> {
    /// A card under a head, which is smaller.
    pub(super) kid: bool,
    /// What it asks, when it does.
    pub(super) asked: Option<&'a Asked>,
    /// How wide the card is inside its padding.
    pub(super) inner_w: f32,
}

impl Build<'_> {
    /// How high the card is without a decision in it.
    fn closed(&self) -> f32 {
        if self.kid { KID_REST_H } else { REST_H }
    }

    /// The card asks and its agent offers something to press: the decision is in the card whether the pointer is on it or not.
    pub(super) fn decides(&self) -> bool {
        self.asked.is_some_and(Asked::decides)
    }

    /// How high the card is: the card, and the room of its decision under the foot where it has one.
    pub(super) fn rest(&self) -> f32 {
        match self.asked.filter(|asked| asked.decides()) {
            Some(asked) => self.closed() + open_room(asked, self.inner_w),
            None => self.closed(),
        }
    }
}

impl Face {
    /// What the height of this card is made of, in a card whose inside is `inner_w` wide.
    pub(super) fn build(&self, inner_w: f32, inbox: &Inbox) -> Build<'_> {
        Build { kid: self.kin == Kin::Kid, asked: self.asked.as_ref().filter(|ask| inbox.expanded(self.pane, ask)), inner_w }
    }
}

impl Workspace {
    /// What each card of the lanes asks, for the cards that ask with something to press, by tab: one reading for a frame, from which the
    /// height of each of those cards is counted (`card_rest_h`), the same words that the card is drawn from.
    pub(super) fn board_asks(&self, lanes: &[Vec<usize>; LANES], agents: &[rail::Agent], cx: &gpui_kit::App) -> HashMap<usize, Asked> {
        let Some(inbox) = self.overview.as_ref().map(|view| &view.inbox).filter(|inbox| !inbox.expanded.is_empty()) else {
            return HashMap::new();
        };
        lanes
            .iter()
            .flatten()
            .filter_map(|&ix| {
                let stand = self.card_stand(ix, agents);
                let pane = stand.asks.then(|| self.card_pane(ix, &stand))?;
                let shown = inbox.expanded.get(&pane)?;
                self.card_ask_of(pane, agents, cx).filter(|ask| ask == shown && ask.decides()).map(|ask| (ix, ask))
            })
            .collect()
    }

    /// How high the card of the tab at `ix` is, in a lane whose cards are `tray_w` wide: that of a card, except for a card that asks with
    /// something to press, which has its decision in it (`asks` are what `board_asks` read), and with the block of the helpers that are
    /// over when it is the last card of a family that has one (`closed_height`).
    pub(super) fn card_rest_h(&self, ix: usize, laid: &Laid, asks: &HashMap<usize, Asked>, tray_w: f32) -> f32 {
        let kid = laid.under[ix].is_some();
        let own = match asks.get(&ix) {
            Some(asked) => Build { kid, asked: Some(asked), inner_w: card_inner_w(tray_w, kid) }.rest(),
            None if kid => KID_REST_H,
            None => REST_H,
        };
        own + self.closed_height(ix, laid)
    }
}
