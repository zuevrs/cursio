use super::{Authority, LeaseFacts, Scope};

pub(super) struct Lent {
    pub thread: String,
    pub lease: String,
    pub app: String,
    window: String,
    generation: String,
    scope: Scope,
    authority: Authority,
}

impl Lent {
    pub fn new(facts: &LeaseFacts, app: &str) -> Self {
        Self {
            thread: facts.thread.clone(),
            lease: facts.id.clone(),
            app: app.to_owned(),
            window: facts.window.clone(),
            generation: facts.generation.clone(),
            scope: facts.scope,
            authority: facts.authority,
        }
    }

    // A move or a new observation can replace the frame. A different window
    // generation requires a new grant even when the OS recycled the handle.
    pub fn covers(&self, thread: &str, facts: &LeaseFacts) -> bool {
        self.thread == thread && self.thread == facts.thread && self.lease == facts.id
            && self.window == facts.window && self.generation == facts.generation
            && self.scope == facts.scope && self.authority == facts.authority
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_original_owner_and_window_can_reacquire_after_a_move() {
        let mut live = LeaseFacts {
            id: "lease".into(), thread: "owner".into(), window: "surface".into(), generation: "initial".into(),
            frame: None, scope: Scope::Window, authority: Authority::Do, left_ms: 5000, paused: false,
        };
        let lent = Lent::new(&live, "Editor");
        for frame in ["before", "moved", "returned"] {
            live.frame = Some(frame.into());
            assert!(lent.covers("owner", &live));
            assert!(!lent.covers("other", &live));
            for changed in [
                LeaseFacts { thread: "other".into(), ..live.clone() },
                LeaseFacts { window: "popup".into(), ..live.clone() },
                LeaseFacts { generation: "replacement".into(), ..live.clone() },
                LeaseFacts { id: "renewal".into(), ..live.clone() },
                LeaseFacts { scope: Scope::Display, ..live.clone() },
                LeaseFacts { authority: Authority::View, ..live.clone() },
            ] {
                assert!(!lent.covers(&changed.thread, &changed));
            }
        }
    }
}
