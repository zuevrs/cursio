//! The Mac's adapter as the platform of an assembly: its door, and the host's side of it that no request can reach.

use crate::screen::attended::{PausedBy, Picked, Platform, Standing};
use crate::screen::attended_mac::{self, Grant, State, Target, Why};
use serde_json::Value;
#[cfg(test)]
use std::sync::Arc;

/// The adapter of this Mac. Its calls that wait for a request being served are the ones that `attended::Live` says a host makes off its interface thread.
pub struct MacPlatform;

impl Platform for MacPlatform {
    fn call(&self, request: &Value) -> Value {
        attended_mac::handle(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let bound = attended_mac::bind(window)?;
        Ok(Picked { window: bound.window, generation: bound.generation, app: bound.app, title: bound.title })
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        attended_mac::arm(grant_of(thread, lease, picked, acts, seconds))
    }

    fn disarm(&self) {
        attended_mac::disarm();
    }

    fn revoke(&self) {
        attended_mac::revoke();
    }

    fn allow_resume(&self) {
        attended_mac::allow_resume();
    }

    fn standing(&self) -> Standing {
        let (state, escaped) = attended_mac::state_and_cause();
        standing_of(state, escaped)
    }
}

/// What the person said yes to, as the adapter is given it: the lease the controller made, and the window and generation that were picked.
fn grant_of(thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Grant {
    Grant {
        thread: thread.to_string(),
        lease: lease.to_string(),
        target: Target::Window { window: picked.window.clone(), generation: picked.generation.clone() },
        acts,
        seconds,
    }
}

/// Where the lease stands, as the host is told it. `escaped` says that it was Esc twice that took it back (`attended_mac::state_and_cause`): a lease that is not taken back has no
/// such cause, and the stop button is the cause of every other revoked one.
fn standing_of(state: State, escaped: bool) -> Standing {
    match state {
        State::Idle => Standing::Idle,
        State::Running => Standing::Running,
        State::Paused(Why::Asked) => Standing::Paused(PausedBy::Asked),
        State::Paused(Why::Manual) => Standing::Paused(PausedBy::Manual),
        State::Paused(Why::Focus) => Standing::Paused(PausedBy::Focus),
        State::Revoked if escaped => Standing::Escaped,
        State::Revoked => Standing::Revoked,
    }
}

/// The Mac's adapter over a made-up window, as the platform of an assembly in a test: it is asked, armed, taken back and read the way `MacPlatform` is, through the same `standing_of`,
/// and what is below it is the adapter with its interlock and its takeover, so that nothing of the real screen, the keys or the accessibility of this Mac is in it.
#[cfg(test)]
pub(super) struct Staged(pub(super) Arc<attended_mac::tests::Stage>);

#[cfg(test)]
impl Platform for Staged {
    fn call(&self, request: &Value) -> Value {
        self.0.call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let bound = self.0.pick(window)?;
        Ok(Picked { window: bound.window, generation: bound.generation, app: bound.app, title: bound.title })
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.0.arm(grant_of(thread, lease, picked, acts, seconds))
    }

    fn disarm(&self) {
        self.0.disarm();
    }

    fn revoke(&self) {
        self.0.revoke();
    }

    fn allow_resume(&self) {
        self.0.allow_resume();
    }

    fn standing(&self) -> Standing {
        let (state, escaped) = self.0.state_and_cause();
        standing_of(state, escaped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_adapter_says_of_the_lease_is_what_the_platform_says() {
        assert_eq!(standing_of(State::Idle, false), Standing::Idle);
        assert_eq!(standing_of(State::Running, false), Standing::Running);
        assert_eq!(standing_of(State::Paused(Why::Asked), false), Standing::Paused(PausedBy::Asked));
        assert_eq!(standing_of(State::Paused(Why::Manual), false), Standing::Paused(PausedBy::Manual));
        assert_eq!(standing_of(State::Paused(Why::Focus), false), Standing::Paused(PausedBy::Focus));
        assert_eq!(standing_of(State::Revoked, false), Standing::Revoked);
    }

    #[test]
    fn a_lease_that_escape_twice_took_back_is_told_apart_from_one_the_stop_button_took_back_and_nothing_else_has_that_cause() {
        assert_eq!(standing_of(State::Revoked, true), Standing::Escaped);
        assert_ne!(standing_of(State::Revoked, true), standing_of(State::Revoked, false));
        for state in [State::Idle, State::Running, State::Paused(Why::Asked), State::Paused(Why::Manual), State::Paused(Why::Focus)] {
            assert_eq!(standing_of(state, true), standing_of(state, false), "{state:?}: only a revoked lease says how it was taken back");
        }
    }

    #[test]
    fn the_grant_is_of_the_window_that_was_picked_and_the_lease_that_was_made() {
        let picked = Picked { window: "w1.7.1.2".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
        let grant = grant_of("thread-1", "lease-1", &picked, false, 90);
        assert_eq!((grant.thread.as_str(), grant.lease.as_str(), grant.acts, grant.seconds), ("thread-1", "lease-1", false, 90));
        assert!(matches!(&grant.target, Target::Window { window, generation } if window == "w1.7.1.2" && generation == "g1"));
    }
}
