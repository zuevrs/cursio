//! The host's joins of attended window control to what stands around it: the agent's adapter, which every system has; the platform's adapter, which is one for each system (the Mac's is
//! here); and the Thread's own strip (`bridge`), the screen button and the card that the person sees and presses. Each is put behind the small trait that `attended::Live` or the strip is
//! driven through, so that the core knows no more of any of them than that and a test stands in for each without a window or an agent.
//!
//! Nothing here opens anything but the `station`, and it only on the person's Go for one Thread (`attended::Live::open` is called with a policy that was checked, the consent of that one
//! press and nothing that is kept): until then no controller stands in the process and no Thread is offered the tool.

use super::attended::{AgentPort, Door};
use super::attended_agent::{self, Attended, Origin, mcp};
use serde_json::Value;
use std::sync::Arc;

pub mod bridge;
#[cfg(target_os = "macos")]
mod mac;
pub mod policy;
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
    #[cfg(test)]
    pub fn standing_in(adapter: Arc<Attended>) -> AgentAdapter {
        AgentAdapter { own: Some(adapter) }
    }
}

impl AgentPort for AgentAdapter {
    fn connect(&self, door: Arc<Door>) {
        let core = move |request: &Value| door.ask(request);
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
        match &self.own {
            Some(own) => mcp::call_with(own, &host, arguments),
            None => mcp::call(&host, arguments),
        }
    }
}

#[cfg(test)]
mod tests;
