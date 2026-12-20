//! The pictures that the window offered while it served one call of the tool, noted for the answer that carries them.
//!
//! The controller counts a picture for a yes as soon as it offers one, and gives it an id (`evidence.receipt`) that only the host answers with: the agent's adapter says so (`Core::receipt`) of a
//! picture that it did not hand over, and a picture that it did hand over is said nothing of and stays counted. Whether the answer that carries a picture was then written to the program that
//! asked is the relay's to know (`Relay::undelivered`), and by then the id is gone from the answer: the adapter keeps it to itself. So the core that the adapter asks through is `Noting`, which
//! sees each answer as the controller made it, and the relay serves its call inside `watching` and is given the ids of the pictures that were offered for it. A picture whose answer was never
//! written was never given: the relay says so to the controller (`refuse`), and the controller gives it back to the yes that it was offered under, so that its screen may be pictured again. Nothing
//! here asks the window for anything, runs a step again or keeps a picture: only the ids, for as long as the call lasts.

use crate::screen::attended::{Cause, Controller, Receipt};
use crate::screen::attended_agent::Core;
use serde_json::Value;
use std::cell::RefCell;

thread_local! {
    /// The ids of the pictures that the core offered since `watching` began on this thread. None where nothing is watched, so that a call that nobody watches leaves nothing behind.
    static OFFERED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Serves one call (`serve`) on this thread, and says which pictures the core offered while it did, by their ids. The relay serves a call from start to end on the thread of its connection,
/// and the core is asked on that same thread, so what is noted is of this call and of no other that is served at the same time. Calls are not served inside one another.
pub(super) fn watching<R>(serve: impl FnOnce() -> R) -> (R, Vec<String>) {
    OFFERED.with_borrow_mut(|offered| *offered = Some(Vec::new()));
    let served = serve();
    (served, OFFERED.with_borrow_mut(Option::take).unwrap_or_default())
}

/// The core that the agent's adapter asks through: it is the core that it wraps, and it notes the id of each picture that the answer of the controller offers, for the call that is being watched
/// on this thread.
pub(crate) struct Noting<C>(pub(crate) C);

impl<C: Core> Core for Noting<C> {
    fn ask(&self, request: &Value) -> Value {
        let said = self.0.ask(request);
        if let Some(id) = said.pointer("/evidence/receipt").and_then(Value::as_str) {
            OFFERED.with_borrow_mut(|offered| {
                if let Some(ids) = offered {
                    ids.push(id.to_string());
                }
            });
        }
        said
    }

    fn receipt(&self, thread: &str, id: &str, said: Receipt) {
        self.0.receipt(thread, id, said);
    }
}

/// Says to the controller that the pictures offered under `ids` for `thread` were not taken: the answer that carried them was never written, so they were never given. The controller gives each
/// back to the yes that it was offered under and to the Thread's count, so that the screen may be pictured again, as often as its own limit allows. It hears a word only for an offer of the lease
/// that the Thread holds now, and the first word on a picture is the only one (`Controller::receipt`): one that the adapter did not hand over was said so already, and one of a lease that is over,
/// or of another Thread, is nothing. No step is made again by it, and nothing is asked of the window.
pub(super) fn refuse(controller: &Controller, thread: &str, ids: &[String]) {
    for id in ids {
        controller.receipt(thread, id, Receipt::Refused(Cause::Other));
    }
}
