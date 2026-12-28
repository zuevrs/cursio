//! A queued keyboard request belongs to one press on one grant. Pictures can
//! change while it waits. A later switch, return or replacement supersedes it.
use super::{Bridge, Ordering, ui};

pub(super) struct Press {
    pub owner: String,
    lease: String,
    stop: u64,
    share: u64,
    switch: u64,
    resume: Option<u64>,
}

impl Press {
    pub fn capture(bridge: &Bridge, resume: bool) -> Option<Self> {
        let stop = bridge.stops.load(Ordering::SeqCst);
        let mut selection = None;
        bridge.face.with(&mut |strip| {
            let Some(live) = strip.live() else { return };
            if (resume && !strip.direct_resume_pending()) || (!resume && (!strip.fronting() || live.scope.is_display())) {
                return;
            }
            if let Some(owner) = strip.owner() {
                selection = Some((owner.to_owned(), strip.control_stamp(), strip.fronts()));
            }
        });
        let (owner, (share, access), switch) = selection?;
        let lease = bridge.live.controller().lease_of(&owner)?;
        Some(Self { owner, lease, stop, share, switch, resume: resume.then_some(access) })
    }

    fn matches(&self, strip: &ui::Ui) -> bool {
        strip.is_of(&self.owner) && strip.control_stamp().0 == self.share && strip.fronts() == self.switch
            && match self.resume {
                Some(access) => strip.access_stamp() == access && strip.direct_resume_pending(),
                None => strip.fronting(),
            }
    }

    pub fn current(&self, bridge: &Bridge) -> bool {
        if bridge.stops.load(Ordering::SeqCst) != self.stop
            || bridge.live.controller().lease_of(&self.owner).as_ref() != Some(&self.lease)
        {
            return false;
        }
        let mut same = false;
        bridge.face.with(&mut |strip| same = self.matches(strip));
        same && bridge.stops.load(Ordering::SeqCst) == self.stop
    }

    pub fn deliver(&self, bridge: &Bridge, event: ui::Event) {
        let mut event = Some(event);
        bridge.face.with(&mut |strip| {
            if self.matches(strip) && let Some(answer) = event.take() {
                strip.apply(answer);
            }
        });
    }
}

/// Only transient menu controls need an active menu owner. A normal AX
/// press goes directly to its receiver, without raising the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Delivery {
    Direct,
    Borrow,
}

pub(crate) fn delivery(role: &str, already_focused: bool) -> Delivery {
    if !already_focused && matches!(role, "AXMenuItem" | "AXMenuBarItem") {
        Delivery::Borrow
    } else {
        Delivery::Direct
    }
}

/// A third app or any physical input wins even if the target briefly
/// took focus during a direct press.
pub(crate) fn restore(prior: i32, target: i32, front: Option<i32>, quiet: bool) -> bool {
    quiet && prior > 0 && prior != target && front == Some(target)
}

#[cfg(test)]
mod tests;
