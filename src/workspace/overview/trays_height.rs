//! How high a card is: the one place that says it. The layout of a lane (which cards are built, the spacers over and under them, where each
//! card lies), the keys that bring a card into sight and the drawing of the card all read this, so that a card is as high as it was said to
//! be. A card that asks and has something to press is open at rest, with its decision in it, as high as it is when it is open; any other
//! card is closed at rest and opens when the pointer or the keys come to it.

use super::says::Asked;
use super::*;

/// What the height of a card is made of.
pub(super) struct Build<'a> {
    /// A card under a head, which is smaller.
    pub(super) kid: bool,
    /// How many steps its open part lists (`Workspace::card_steps`).
    pub(super) steps: usize,
    /// A finished agent's conclusion stands in its open part.
    pub(super) outcome: bool,
    /// What it asks, when it does.
    pub(super) asked: Option<&'a Asked>,
    /// Its open part ends with the buttons of its own state (a card that decides has the offers instead).
    pub(super) buttons: bool,
    /// How wide the card is inside its padding.
    pub(super) inner_w: f32,
}

impl Build<'_> {
    /// How high the card is closed.
    fn closed(&self) -> f32 {
        if self.kid { KID_REST_H } else { REST_H }
    }

    /// The card asks and its agent offers something to press: the decision is in the card whether the pointer is on it or not.
    pub(super) fn open_at_rest(&self) -> bool {
        self.asked.is_some_and(Asked::decides)
    }

    /// How much room the open part takes under the card's foot.
    pub(super) fn room(&self) -> f32 {
        open_room(self.steps, self.outcome, self.asked, self.buttons, self.inner_w)
    }

    /// How high the card is open.
    pub(super) fn open(&self) -> f32 {
        self.closed() + self.room()
    }

    /// How high the card is at rest: open for a card that asks with something to press, closed for any other.
    pub(super) fn rest(&self) -> f32 {
        if self.open_at_rest() { self.open() } else { self.closed() }
    }

    /// How high the card is `grown` of the way from closed to open. A card that is open at rest is as high at every point of it.
    pub(super) fn at(&self, grown: f32) -> f32 {
        if self.open_at_rest() { self.open() } else { motion::height_of(self.closed(), self.room(), grown) }
    }
}

impl Face {
    /// What the height of this card is made of, in a card whose inside is `inner_w` wide.
    pub(super) fn build(&self, inner_w: f32) -> Build<'_> {
        Build {
            kid: self.kin == Kin::Kid,
            steps: self.steps.len(),
            outcome: !self.outcome.is_empty(),
            asked: self.asked.as_ref(),
            buttons: self.glance.offer.acts().next().is_some(),
            inner_w,
        }
    }
}

impl Workspace {
    /// What each card of the lanes asks, for the cards that ask with something to press, by tab: one reading for a frame, from which the
    /// height of each of those cards is counted (`card_rest_h`), the same words that the card is drawn from.
    pub(super) fn board_asks(&self, lanes: &[Vec<usize>; LANES], agents: &[rail::Agent], cx: &gpui_kit::App) -> HashMap<usize, Asked> {
        lanes
            .iter()
            .flatten()
            .filter_map(|&ix| {
                let stand = self.card_stand(ix, agents);
                let pane = stand.pane.or(Some(self.tabs[ix].focused)).filter(|_| stand.asks)?;
                self.card_ask_of(pane, agents, cx).filter(Asked::decides).map(|asked| (ix, asked))
            })
            .collect()
    }

    /// How high the card of the tab at `ix` is at rest, in a lane whose cards are `tray_w` wide: that of a closed card, except for a card
    /// that asks with something to press, which is open (`asks` are what `board_asks` read), and with the block of the helpers that are
    /// over when it is the last card of a family that has one (`closed_height`).
    pub(super) fn card_rest_h(&self, ix: usize, laid: &Laid, asks: &HashMap<usize, Asked>, tray_w: f32, cx: &gpui_kit::App) -> f32 {
        let kid = laid.under[ix].is_some();
        let own = match asks.get(&ix) {
            Some(asked) => {
                Build { kid, steps: self.card_steps(ix, cx).len(), outcome: false, asked: Some(asked), buttons: false, inner_w: card_inner_w(tray_w, kid) }.rest()
            }
            None if kid => KID_REST_H,
            None => REST_H,
        };
        own + self.closed_height(ix, laid)
    }
}
