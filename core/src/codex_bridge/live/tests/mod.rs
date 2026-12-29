//! A voice call of Codex on the Thread of a relay, built against a synthetic server so that its failures are known (see `super`): the shapes of the public protocol, the doors of the relay, the
//! negotiation that asks a server what a call needs, the controller of one call, and the ways a call ends.
//!
//! Everything here is a simulation. It shows that the design holds at the level of the protocol, as the protocol is read in the open source of Codex (`fixtures/native_call.json` of the vendors names
//! the commit), and it shows nothing of a microphone, a speaker, a subscription or a bill. No server of Codex, no account and no agent is started or asked.

mod attach;
mod call;
mod doors;
mod endings;
mod fixture;
mod negotiate;
mod scenarios;
mod stand_in;
mod wire;
mod world;
