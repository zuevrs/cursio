//! One instance per task. Refreshes can withdraw an offer but never accept it.
#![cfg(feature = "gui")]

use crate::assistant_tasks::merge_proof::{Checklist, MergeProof};
use crate::assistant_tasks::ship::{Authorized, Checkout, PrOfferState, Press, ShipPlan, ShipRefusal};
use gpui_kit::ClickEvent;

#[derive(Default)]
pub(super) struct ShipState {
    pub offer: Option<PrOfferState>,
    pub checklist: Option<Checklist>,
    pub refusal: Option<ShipRefusal>,
    pending: bool,
}

impl ShipState {
    /// Pass only a successful lookup for the current task. Discard out-of-order reads in the caller.
    pub fn refresh(&mut self, now: &Checkout<'_>, proof: Option<&MergeProof>) {
        if self.pending { return; }
        self.checklist = proof.map(MergeProof::checklist);
        match ShipPlan::prepare(now, proof) {
            Ok(plan) => {
                self.offer = Some(plan.offer().clone());
                self.refusal = None;
            }
            Err(why) => {
                self.offer = None;
                self.refusal = Some(why);
            }
        }
    }

    pub fn press(&mut self, shown: &PrOfferState, _event: &ClickEvent) -> Option<Press> {
        if self.pending || self.offer.as_ref() != Some(shown) { return None; }
        self.pending = true;
        self.offer = None;
        Some(shown.press_from_button())
    }

    /// On the worker thread, after re-reading both the task book and repository.
    pub fn recheck(press: Press, now: &Checkout<'_>, proof: Option<&MergeProof>) -> Result<Authorized, ShipRefusal> {
        ShipPlan::prepare(now, proof)?.authorize(Some(press))
    }

    /// Also used after cancellation, a failed read or a timeout. Recovery needs a new lookup.
    pub fn finish(&mut self) { *self = Self::default(); }
}
