//! The joints between the controller and the parts that stand on either side of it, as plain translations of JSON.
//!
//! The agent's door, the platform's backend and the strip each speak the boundary of version 1, and each read its keys a little differently: the agent
//! names an element by an `id` and an action by `press` or `set_value`, the Mac presses an element by its number and says its tree as lines of text, the
//! controller names an element by a `ref` or by role and name. Nothing here believes, decides or remembers anything about a window: it only carries
//! a request from one way of saying it to the other, and a refusal where the other way has no word for it. What the person said yes to is the controller's alone.
//!
//! - `Door` is what the agent's adapter asks (`attended_agent::connect`): it puts a request that the host composed into the controller's words, asks the controller
//!   as the Thread's agent or bot, and puts the answer into the agent's (a tree with a frame and ids, a refusal with its code).
//! - `Mac` is the controller's backend over the Mac's adapter: it takes the host's context off the call, puts the selector and the action into what the Mac
//!   reads, and puts its answer into the controller's (the tree, which the Mac says as lines of text, is read into elements).
//!
//! What a way of saying has no word for is refused and never guessed at: an action that the Mac cannot do is `failed`, a picture of a window that has a protected
//! field is not asked for, and what an agent writes to explain itself is not carried to the person's question.

mod agent;
mod mac;
mod outline;
#[cfg(test)]
mod tests;

pub use agent::Door;
pub(in crate::screen) use outline::parse as parse_outline;
pub use mac::{Mac, Picked};

/// A show returns a native handle even when the caller used a name. Only
/// the native highlight can supply a place, never a preview or an action.
fn confirms_mark(selector: &super::Selector, mark: &serde_json::Value) -> bool {
    if !mark.get("for_ms").and_then(serde_json::Value::as_u64).is_some_and(|duration| duration > 0) {
        return false;
    }
    let Some(number) = mark.get("ref").and_then(serde_json::Value::as_u64) else { return false };
    let reference = number.to_string();
    if outline::handle(&reference).is_none() {
        return false;
    }
    if let Some(expected) = &selector.reference {
        return expected == &reference;
    }
    selector.role.as_deref().is_some_and(|role| Some(role) == mark.get("role").and_then(serde_json::Value::as_str))
        && selector.name.as_deref().is_some_and(|name| Some(name) == mark.get("label").and_then(serde_json::Value::as_str))
}
