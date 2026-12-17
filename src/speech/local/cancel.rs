//! A person's `stop`, handed to whatever works in the background.
//!
//! It is asked often (once for each piece that is read, written or waited for) and is never undone, so a new piece of work is given a new one: a `stop` that was meant for the work before cannot
//! reach the work after it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One `stop`, shared by the thread that asks and the thread that works.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }

    /// Asks the work to stop. It stops at its next look, and what it was making is left as it can be taken up again or thrown away, never half used.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_is_seen_by_every_holder_and_is_never_undone() {
        let stop = Cancel::new();
        let held = stop.clone();
        assert!(!held.is_cancelled());
        stop.cancel();
        assert!(held.is_cancelled());
        assert!(stop.is_cancelled());
        stop.cancel();
        assert!(held.is_cancelled());
    }

    #[test]
    fn a_new_stop_is_not_the_one_before_it() {
        let before = Cancel::new();
        before.cancel();
        assert!(!Cancel::new().is_cancelled());
    }
}
