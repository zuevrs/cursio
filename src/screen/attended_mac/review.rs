//! While a suggested press waits for the person, the adapter must not act.
//! Moving to the question and pressing inside the review strip can only
//! answer it. A click is never an approval. The controller must consume the
//! matching ticket for the same observation before it releases the hold.
use super::{Interlock, State, Why, INTERLOCK, SESSION};

/// Only references actually published by this traversal can be reviewed.
/// An outline may contain thousands of labels and still offer no action.
pub(super) fn guidance(look: &super::Look) -> Option<serde_json::Value> {
    let actionable = look.snapshot.refs.iter().any(|entry| {
        let Some(node) = super::node_at(&look.roots, &entry.path) else { return false };
        if node.is_secure() || node.enabled == Some(false) || !super::settle::placed(node) { return false }
        node.can_press || super::scroll::eligible(&look.roots, &entry.path, node)
            || ((node.focused || node.value.is_some()) && super::field::eligible(&look.roots, &entry.path))
    });
    if actionable { return None }
    let code = if look.roots.is_empty() { "empty_ax_tree" } else { "no_ax_controls" };
    Some(serde_json::json!({
        "mode": "observation_only", "code": code, "next": "manual",
        "guidance": "No accessible control is available. Ask the person to complete this step, then look again."
    }))
}

pub(super) struct Held {
    epoch: u64,
    strip: Option<(f64, f64, f64, f64)>,
    moved: bool,
    pressed: bool,
}

pub(crate) struct Review<'a> {
    lock: &'a Interlock,
    epoch: u64,
    answered: bool,
    surface: Option<super::target::Surface>,
}

impl Interlock {
    fn review(&self) -> Option<Review<'_>> {
        let mut cell = self.cell();
        if cell.state != State::Running || cell.review.is_some() { return None }
        let epoch = cell.epoch;
        cell.review = Some(Held { epoch, strip: None, moved: false, pressed: false });
        Some(Review { lock: self, epoch, answered: false, surface: None })
    }

    pub(super) fn in_review(&self) -> bool {
        self.cell().review.is_some()
    }

    fn place(&self, rect: Option<(f64, f64, f64, f64)>) {
        let mut cell = self.cell();
        if let Some(review) = cell.review.as_mut() {
            review.strip = rect;
        }
    }

    /// Only unbuttoned movement and one primary press on the strip may
    /// belong to this review. A drag, scroll, key or second press is manual.
    pub(super) fn reviewing_pointer(&self, press: Option<(f64, f64)>) -> bool {
        let mut cell = self.cell();
        let epoch = cell.epoch;
        if cell.state != State::Running { return false }
        let Some(review) = cell.review.as_mut() else { return false };
        if review.epoch != epoch || review.pressed { return false }
        let Some((left, top, width, height)) = review.strip else { return false };
        if let Some((x, y)) = press {
            if !(x >= left && x < left + width && y >= top && y < top + height) { return false }
            review.pressed = true;
        } else {
            review.moved = true;
        }
        true
    }
}

impl Review<'_> {
    pub(crate) fn answered(mut self) -> bool {
        // Window enumeration must never block the input tap's interlock.
        if self.surface.as_ref().is_some_and(|surface| !surface.current()) { return false }
        let cell = self.lock.cell();
        self.answered = cell.state == State::Running && cell.epoch == self.epoch
            && cell.review.as_ref().is_some_and(|review| review.epoch == self.epoch && review.pressed);
        self.answered
    }
}

impl Drop for Review<'_> {
    fn drop(&mut self) {
        let mut cell = self.lock.cell();
        let Some(review) = cell.review.take_if(|review| review.epoch == self.epoch) else { return };
        // An unclaimed gesture still belongs to the person. Never resume
        // or transfer the hold to another generation of this window.
        if !self.answered && (review.moved || review.pressed) && cell.epoch == self.epoch && cell.state == State::Running {
            cell.state = State::Paused(Why::Manual);
            cell.epoch += 1;
            cell.may_resume = false;
        }
    }
}

pub(crate) fn begin(thread: &str, lease: &str, window: &str, generation: &str) -> Option<Review<'static>> {
    // This runs on the handoff worker, outside the controller lock. The
    // foreground observer can own the session briefly between two steps.
    // Wait for its observation, then verify the exact grant before publishing
    // any question. Drop the session lock before waiting for input.
    let session = SESSION.lock().ok()?;
    let armed = session.armed.as_ref()?;
    if !armed.acts || armed.display.is_some() || armed.grant.thread != thread || armed.grant.lease != lease
        || armed.window != window || armed.generation != generation { return None }
    let surface = super::target::Surface::read(armed.identity.window)?;
    if surface.identity != armed.identity { return None }
    let mut review = INTERLOCK.review()?;
    review.surface = Some(surface);
    Some(review)
}

/// The floating panel alone can receive an answer without taking focus
/// away from the shared window. Never offer a second approval in the Thread.
pub(crate) fn awaiting_panel_answer() -> bool {
    INTERLOCK.in_review()
}

pub(crate) fn position(rect: Option<(f64, f64, f64, f64)>) {
    INTERLOCK.place(rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Interlock {
        let lock = Interlock::new();
        lock.arm(1).unwrap();
        lock.place(None);
        lock
    }

    #[test]
    fn a_single_press_needs_the_matching_answer_before_actions_can_run() {
        let lock = running();
        let wait = lock.review().unwrap();
        assert!(lock.in_review());
        assert!(!lock.reviewing_pointer(Some((30., 40.))));
        lock.place(Some((15., 32., 40., 20.)));
        assert!(lock.reviewing_pointer(None));
        assert!(lock.reviewing_pointer(Some((30., 40.))));
        assert!(!lock.reviewing_pointer(Some((30., 40.))));
        assert!(lock.in_review());
        assert!(wait.answered());
        assert!(!lock.in_review());
        assert_eq!(lock.read().0, State::Running);
    }

    #[test]
    fn each_review_needs_a_fresh_panel_and_one_answer_even_when_the_pointer_stays_put() {
        let lock = running();
        for _ in 0..4 {
            let wait = lock.review().unwrap();
            assert!(lock.review().is_none());
            assert!(!lock.reviewing_pointer(Some((30., 40.))));
            lock.place(Some((15., 32., 40., 20.)));
            assert!(lock.reviewing_pointer(Some((30., 40.))));
            assert!(wait.answered());
            assert!(!lock.in_review());
        }
        let wait = lock.review().unwrap();
        lock.stop();
        assert!(!wait.answered());
        assert_eq!(lock.read().0, State::Idle);
    }

    #[test]
    fn a_miss_a_late_answer_or_a_new_pause_cannot_release_an_action() {
        for point in [(14.,40.),(55.,40.),(20.,52.),(20.,31.)] {
            let lock = running();
            let wait = lock.review().unwrap();
            lock.place(Some((15.,32.,40.,20.)));
            assert!(!lock.reviewing_pointer(Some(point)));
            assert!(!wait.answered());
        }
        let lock = running();
        let wait = lock.review().unwrap();
        lock.place(Some((15.,32.,40.,20.)));
        assert!(lock.reviewing_pointer(Some((27.,34.))));
        lock.pause(Why::Focus);
        assert!(!wait.answered());
        assert_eq!(lock.read().0, State::Paused(Why::Focus));
        let lock = running();
        let wait = lock.review().unwrap();
        lock.place(Some((15.,32.,40.,20.)));
        assert!(lock.reviewing_pointer(None));
        drop(wait);
        assert_eq!(lock.read().0, State::Paused(Why::Manual));
    }
}
