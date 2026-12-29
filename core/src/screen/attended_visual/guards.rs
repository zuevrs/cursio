//! Count deliveries, never proposals, denied reviews or repeated reads of a frame.
use super::plan::{NormPoint, VisualAction};
use super::review::now_ms;
use std::cell::Cell;

thread_local! {
    static END: Cell<u64> = const { Cell::new(u64::MAX) };
}

/// Driver callbacks can re-enter host code. A nested request cannot extend
/// its parent's time, even while obtaining the successor image.
pub(super) struct Deadline(u64);

impl Deadline {
    pub fn enter(end: u64) -> Self {
        Self(END.replace(end.min(END.get())))
    }

    pub fn remaining() -> u64 { END.get().saturating_sub(now_ms()) }
}

impl Drop for Deadline {
    fn drop(&mut self) { END.set(self.0); }
}
use std::hash::{BuildHasher, RandomState};

#[derive(Default)]
pub(super) struct ProgressGuard {
    previous: Option<String>,
    awaiting: bool,
    unchanged: u8,
}

impl ProgressGuard {
    pub fn sent(&mut self, digest: &str) {
        self.previous = Some(digest.to_owned());
        self.awaiting = true;
    }

    pub fn observe(&mut self, digest: &str) -> bool {
        if self.previous.as_deref() != Some(digest) {
            self.unchanged = 0;
        } else if self.awaiting {
            self.unchanged = self.unchanged.saturating_add(1);
        }
        self.awaiting = false;
        self.unchanged >= 3
    }
}

#[derive(Default)]
pub(super) struct RepeatGuard {
    last: Option<VisualAction>,
    // The host returns a redacted action after delivery. Keep only a session-local
    // fingerprint while the single outstanding proposal awaits that result.
    hasher: RandomState,
    proposed_text: Option<u64>,
    last_text: Option<u64>,
    count: u8,
}

fn close(a: NormPoint, b: NormPoint) -> bool {
    (a.u - b.u).abs().max((a.v - b.v).abs()) <= 0.008 + f64::EPSILON
}

impl RepeatGuard {
    fn same(&self, action: &VisualAction) -> bool {
        use VisualAction::*;
        match (self.last.as_ref(), action) {
            (Some(Click { at }), Click { at: b }) | (Some(DoubleClick { at }), DoubleClick { at: b })
            | (Some(Hover { at }), Hover { at: b }) => close(*at, *b),
            (Some(Drag { from, to }), Drag { from: a, to: b }) => close(*from, *a) && close(*to, *b),
            (Some(Scroll { at, delta_y }), Scroll { at: b, delta_y: d }) => delta_y == d && close(*at, *b),
            (Some(TypeText { .. }), TypeText { .. }) => self.last_text == self.proposed_text,
            _ => self.last.as_ref() == Some(action),
        }
    }

    pub fn blocks(&mut self, action: &VisualAction) -> bool {
        self.proposed_text = match action {
            VisualAction::TypeText { text } => Some(self.hasher.hash_one(text)),
            _ => None,
        };
        self.count >= 3 && self.same(action)
    }

    pub fn sent(&mut self, action: VisualAction) {
        self.count = if self.same(&action) { self.count.saturating_add(1) } else { 1 };
        self.last_text = self.proposed_text.take();
        self.last = Some(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_driver_callbacks_cannot_extend_a_deadline() {
        let _attempt = Deadline::enter(now_ms() + 5000);
        {
            let _expired = Deadline::enter(0);
            let _nested = Deadline::enter(u64::MAX);
            assert_eq!(Deadline::remaining(), 0);
        }
        assert!((1..=5000).contains(&Deadline::remaining()));
    }

    #[test]
    fn only_a_fresh_observation_after_delivery_counts() {
        let mut guard = ProgressGuard::default();
        for digest in ["a", "a", "b", "b"] {
            guard.sent(digest);
            assert!(!guard.observe(digest));
            assert!(!guard.observe(digest));
            if digest == "a" && guard.unchanged == 2 { assert!(!guard.observe("b")); }
        }
        guard.sent("b");
        assert!(guard.observe("b"));
    }

    #[test]
    fn repeat_detection_distinguishes_text_after_redaction() {
        let mut guard = RepeatGuard::default();
        let text = |s: &str| VisualAction::TypeText { text: s.into() };
        for _ in 0..3 {
            assert!(!guard.blocks(&text("first")));
            guard.sent(text(""));
        }
        assert!(guard.blocks(&text("first")));
        assert!(!guard.blocks(&text("second")));
    }

    #[test]
    fn repeat_hover_does_not_count_as_a_click() {
        let mut guard = RepeatGuard::default();
        let at = NormPoint { u: 0.5, v: 0.5 };
        for _ in 0..3 { guard.sent(VisualAction::Hover { at }); }
        assert!(guard.blocks(&VisualAction::Hover { at: NormPoint { u: 0.507, ..at } }));
        assert!(!guard.blocks(&VisualAction::Click { at }));
        assert!(!guard.blocks(&VisualAction::Hover { at: NormPoint { u: 0.52, ..at } }));
    }

    #[test]
    fn fourth_near_click_is_blocked_but_a_new_action_breaks_the_run() {
        let mut guard = RepeatGuard::default();
        let click = |u| VisualAction::Click { at: NormPoint { u, v: 0.2 } };
        for u in [0.5, 0.508, 0.5] {
            assert!(!guard.blocks(&click(u)));
            guard.sent(click(u));
        }
        assert!(guard.blocks(&click(0.508)));
        assert!(!guard.blocks(&click(0.509)));
        guard.sent(VisualAction::DoubleClick { at: NormPoint { u: 0.5, v: 0.2 } });
        assert!(!guard.blocks(&click(0.5)));
    }
}
