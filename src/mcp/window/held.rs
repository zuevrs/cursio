//! The time that an endpoint of a Thread's tools may ask for the window that the person lent (`window.rs`).
//!
//! The window's process knows a Thread by the pane that a program is in, and not by the session that the program serves, so it answers an endpoint that outlived its session as it answers the
//! Thread's next one: a connection that the door took before it was shut and spoke afterwards, or a server that a replaced session left in the hands of a call that was on its way, would be given
//! what the person lent to the session after theirs. So the window of an endpoint is a `Held` one. It is asked of only while the endpoint lasts; once that is over it is refused first, without a
//! question, in the words of a Thread that has no window lent, so that the refusal tells nothing of what is lent now; and it is asked of again after a call answers, for the call may have taken as
//! long as the person takes to decide.
//!
//! This is the lifetime that an endpoint has already (a door is shut, the list of a session's servers is replaced, a program's input ends): it adds no credential and nothing for the window's
//! process to check. What it cannot tell apart is a program of its own that is still alive after its session is over, an agent that is ending and the server that it started: the window's process
//! sees the same pane and the same chain of parents for it as for the session that came after, and there is nothing of ours in the connection that says which one it is. Where the Thread's engine
//! has started a later agent beside it, the window's process refuses the earlier one for that reason (`relay::identity`); an agent with none beside it is the only one there is.

use super::{Lent, Lost, Under};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What a call is told when its endpoint was over before the call was said to the window: nothing was asked.
const OVER_BEFORE: &str = "the session that this was lent to has ended";

/// What a call is told when its endpoint ended while the call was on its way: what it did is not known, and none of what it came to is given.
const OVER_AFTER: &str = "the session that this was lent to ended while the call was on its way";

/// How long an endpoint lasts: until it is dropped. The next endpoint of the same Thread has a tenure of its own, and one that is over is never begun again.
#[derive(Debug)]
pub struct Tenure {
    over: Arc<AtomicBool>,
}

impl Tenure {
    pub fn begin() -> Tenure {
        Tenure { over: Arc::new(AtomicBool::new(false)) }
    }

    /// `window` as an endpoint of this tenure may ask for it.
    pub fn holds(&self, window: Arc<dyn Lent>) -> Arc<dyn Lent> {
        held_until(Arc::clone(&self.over), window)
    }
}

impl Drop for Tenure {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
    }
}

/// `window` as an endpoint may ask for it that keeps its own sign that it is over (a door that was shut): it is asked of until `over` is set.
pub fn held_until(over: Arc<AtomicBool>, window: Arc<dyn Lent>) -> Arc<dyn Lent> {
    Arc::new(Held { over, window })
}

#[derive(Debug)]
struct Held {
    over: Arc<AtomicBool>,
    window: Arc<dyn Lent>,
}

impl Held {
    fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }
}

impl Lent for Held {
    fn is_lent(&self) -> bool {
        // Before the window is asked, so that an endpoint that is over asks nothing; and after, for the asking may have taken long enough for the endpoint to end.
        !self.is_over() && self.window.is_lent() && !self.is_over()
    }

    fn visible_grant(&self) -> Option<Under> {
        if self.is_over() {
            return None;
        }
        let grant = self.window.visible_grant();
        if self.is_over() { None } else { grant }
    }

    fn lent_under(&self) -> Under {
        // As above, an endpoint that is over asks nothing and is told nothing: it is no one that a yes is named to.
        if self.is_over() {
            return Under::Unknown;
        }
        let under = self.window.lent_under();
        if self.is_over() { Under::Unknown } else { under }
    }

    fn client_listed(&self, under: &str) {
        // As above: an endpoint that is over has no client that a list could have been given to, and tells the window nothing.
        if !self.is_over() {
            self.window.client_listed(under);
        }
    }

    fn call(&self, arguments: &Value, give_up: &AtomicBool) -> Result<Value, Lost> {
        if self.is_over() {
            return Err(Lost::NotSent(OVER_BEFORE.to_string()));
        }
        let answer = self.window.call(arguments, give_up);
        // An answer that comes after the endpoint ended is not handed to it: by now the window may be lent to the Thread's next session, and the answer is of that one's.
        if self.is_over() && answer.is_ok() {
            return Err(Lost::Unanswered(OVER_AFTER.to_string()));
        }
        answer
    }
}
