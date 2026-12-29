//! Cursio's own tools over HTTP, for an agent that takes tool servers that way and no other (`dsh --profile acp`).
//!
//! The protocol's baseline is a tool server that the agent starts itself and speaks to over its input and output: that is `cursio mcp`,
//! named in `session/new` by `acp::tools`. An agent says in `agentCapabilities.mcpCapabilities` what else it takes, and `dsh --profile acp`
//! says `{"http": true}` and refuses the baseline, so a Thread of it had no tools and said so (`No tools`).
//!
//! This is the other way. A Thread that runs such an agent opens ONE door for itself, hosted by the program that runs the Thread
//! (`cursio acp`): a listener on the loopback address of this computer, on a port the system picks, that speaks the MCP "streamable HTTP"
//! transport (one POST with a JSON-RPC message, one JSON answer, `202` for what is only told to the server; and the one stream of events that a
//! GET opens, on which the door says, and says nothing else, that its list of tools changed). The tools are the very ones
//! that `cursio mcp` serves: the message goes to `mcp::Server::answer`, so every refusal of the stdio server holds here (the tools that type
//! into, answer or end the pane that the Thread is in; the session server's cap on a helper's power, which the commands that run a tool
//! meet as ever; the level of tools the person set, which decides whether there is a door at all).
//!
//! A door is a socket, and a socket is a door that asks who knocks (`access.rs`: the name, the origin and the key, in that order). It is
//! shut when the Thread ends, or its agent's process does. The key is made when the door is opened, handed to the agent in the request that
//! begins the session and in no other place.

mod access;
mod door;
mod wire;

#[cfg(any(test, test_support))]
mod tests;
#[cfg(any(test, test_support))]
pub use tests::listing_probe;

pub use door::{Door, Wish, open_lent};
#[cfg(any(test, test_support))]
pub use door::open;
#[cfg(any(test, test_support))]
pub use door::{Limits, Refusal, lowered_for_this_test, open_with, refused_for_this_test};
