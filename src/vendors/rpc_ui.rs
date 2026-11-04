//! What an agent says of a second mode of its own protocol that carries the questions of its tools over the same pipe (the card's slice
//! `VendorSpec::rpc_ui`, fix187, backlog b772). Only omp has one: in `omp --mode rpc` there is no `ask` tool, and in `omp --mode rpc-ui` the
//! question is sent as an `extension_ui_request` of the method `ask` (`.par/ref/omp/src/modes/rpc/rpc-mode.ts`, `setToolUIContext(rpcUiContext, true)`).
//!
//! The card says WHAT the mode is and how it is named; whether the omp that is installed HAS it is read from that program's own `--help`
//! (`acp/omp_mode.rs`), because an older omp does not list it and the card cannot know the version: an omp that does not list the mode is started
//! as it was, in the plain one.

/// The second mode of an agent's protocol, and how its own `--help` lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RpcUi {
    /// The flag of the start line that picks the mode (`--mode`).
    pub flag: &'static str,
    /// The mode that the line has by default and that this one is raised from (`rpc`).
    pub plain: &'static str,
    /// The mode with the questions of the agent's tools on the pipe (`rpc-ui`): the value of the flag, and the word that the program's `--help`
    /// has to list in the description of that flag.
    pub word: &'static str,
    /// Where the words were read: the agent's own help.
    pub source: &'static str,
}

/// An agent that has no such mode: its start line is never changed.
pub const NO_RPC_UI: Option<RpcUi> = None;
