//! Strict mode (fix135): what Cursio says to an agent is held against the schema of the Agent Client Protocol, as a real adapter holds it (the
//! validators of `@agentclientprotocol/sdk` answer `-32602 Invalid params` to a request that does not fit).
//!
//! WHY. A stand-in answers whatever it is sent, so until r124 no test and no script could say that the Thread's switch for Codex's fast mode
//! and Claude's ultracode sent `{"sessionId", "configId", "value": true}` with no `"type": "boolean"`, which both real adapters refuse. The
//! checker here is the part of a stand-in that refuses what a real agent refuses.
//!
//! WHAT IT IS NOT. It is code for tests and for the offscreen app (`acp.rs` names the builds), never for the app that is shipped or for the
//! headless server: the copies of the schema are in `src/acp/schema/` and are read with `include_str!` only here.
//!
//! THE PARTS. `walk` reads a schema (a small JSON Schema checker over `serde_json::Value`), `table` holds the two copies of the schema and says
//! which definition a method is checked against, and what it says (`Verdict`).

pub(crate) mod table;
pub(crate) mod walk;
