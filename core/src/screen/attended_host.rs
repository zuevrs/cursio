//! The host's joins of attended window control to what stands around it: the agent's adapter, which every system has; the platform's adapter, which is one for each system (the Mac's is
//! here); and the Thread's own strip (`bridge`), the screen button and the card that the person sees and presses. Each is put behind the small trait that `attended::Live` or the strip is
//! driven through, so that the core knows no more of any of them than that and a test stands in for each without a window or an agent.
//!
//! Nothing here opens anything but the `station`, and it only on the person's Go for one Thread (`attended::Live::open` is called with a policy that was checked, the consent of that one
//! press and nothing that is kept): until then no controller stands in the process and no Thread is offered the tool.
//!
//! The calls of the tool come from the panes: a program that an agent started in the pane of a Thread speaks to the window's process on a private socket (`relay_system`), and who it is
//! taken to be is what the system says of that connection and of the programs above it (`relay`), never a word of the call. A call from a program that no pane of a Thread started is refused.

use super::attended::{AgentPort, Door};
use super::attended_agent::{self, Attended, Origin, mcp};
use serde_json::Value;
use std::sync::Arc;

pub mod bridge;
#[cfg(target_os = "macos")]
mod mac;
pub mod policy;
pub mod relay;
pub mod relay_system;
pub mod risk;
pub mod station;
#[cfg(target_os = "macos")]
pub use mac::MacPlatform;

/// The agent's adapter, as the agent's side of an assembly: the one of the program, or another that a test stands in.
pub struct AgentAdapter {
    own: Option<Arc<Attended>>,
}

impl AgentAdapter {
    /// The adapter that the program has, which every Thread's agent is bound to.
    pub fn of_the_program() -> AgentAdapter {
        AgentAdapter { own: None }
    }

    /// An adapter of a test's own, so that no other test sees what it binds.
    #[cfg(any(test, test_support))]
    pub fn standing_in(adapter: Arc<Attended>) -> AgentAdapter {
        AgentAdapter { own: Some(adapter) }
    }
}

impl AgentPort for AgentAdapter {
    fn connect(&self, door: Arc<Door>) {
        // The relay is told which pictures the core offers for a call (`relay::Noting`), so that an answer that is never written back gives its pictures back to the yes.
        let core = relay::Noting(attended_agent::Through(door));
        match &self.own {
            Some(own) => own.connect(core),
            None => attended_agent::connect(core),
        }
    }

    fn bind(&self, thread: &str, agent: &str, initialize: &Value, a_person_is_at_it: bool) -> Result<(), String> {
        let origin = if a_person_is_at_it { Origin::Person } else { Origin::Bot };
        match &self.own {
            Some(own) => own.bind(thread, agent, initialize, origin),
            None => attended_agent::bind(thread, agent, initialize, origin),
        }
        .map(|_| ())
    }

    fn unbind(&self, thread: &str) {
        match &self.own {
            Some(own) => own.unbind(thread),
            None => attended_agent::unbind(thread),
        }
    }

    fn tool(&self) -> Value {
        mcp::tool()
    }

    fn call(&self, thread: &str, lease: &str, window: Option<&str>, generation: &str, arguments: &Value) -> Value {
        let host = mcp::Host { thread: thread.to_string(), lease: lease.to_string(), window: window.map(str::to_string), generation: generation.to_string() };
        let mut answer = match &self.own {
            Some(own) => mcp::call_with(own, &host, arguments),
            None => mcp::call(&host, arguments),
        };
        // The question that a server asks to learn whether a window is lent is answered with the name of the yes that it is lent under, so that a server that holds an answer for a while can tell, as it
        // hands it over, whether the Thread still holds that yes: a stop, a new Go or a switched agent makes another, even for the same window. No other answer is named, and no id of a lease is given out.
        mcp::name_the_yes(&mut answer, lease);
        answer
    }

    fn press_named(&self, thread: &str, lease: &str, window: Option<&str>, generation: &str, title: &str, go_on: &dyn Fn() -> bool) -> Value {
        let host = mcp::Host { thread: thread.to_string(), lease: lease.to_string(), window: window.map(str::to_string), generation: generation.to_string() };
        match &self.own {
            Some(own) => mcp::press_named_with(own, &host, title, go_on),
            None => mcp::press_named(&host, title, go_on),
        }
    }
}

#[cfg(any(test, test_support))]
mod tests;

/// The one question that a server of tools asks to learn whether a window is lent to its Thread.
#[cfg(test)]
mod probe_tests;

#[cfg(all(test, target_os = "macos"))]
mod pending_tests;
#[cfg(test)]
mod refused_press_tests;
#[cfg(test)]
mod result_tests;
#[cfg(test)]
mod spoken_lease_tests;
