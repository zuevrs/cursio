//! The window's own half of the plugins that are Luau code (b2711).
//!
//! A plugin of kind `luau` is code that runs in a WINDOW (`plugin_host`, "Luau plugins"), and this module decides which code a window runs: the code of THIS computer's plugin folder, for
//! the plugins that this computer's settings file turns on and that its person approved, read where the window is. Nothing is delivered by a server. A window that shows another Computer
//! runs none of that Computer's plugins and none of its code; the other way, a bundle that the server hashes and delivers and the window approves, is not built (the owner chose this
//! one, `plugin_remote = this_computer`), so a window never runs code that was not approved on the computer that it runs on.
//!
//! It is three parts, each of which can be read and tested on its own:
//!
//! - `plan` says which plugins run, and reads the code of each ONCE (`Bundle`): the approval is judged against the digest of the bytes that were read, and the VM is given those bytes and
//!   no folder, so a file that is written after the approval, or between the look at the folder and the start, is never what runs. A plugin that is on and is left out says why.
//! - `host` keeps what runs: one VM for each plugin under the circuit breaker (`luau_host::runner`) and an engine of its own behind its calls (`plugin_host::luau_door`), which answers
//!   `cursio.place` and `cursio.panel` as it answers a program, with the same permission, the same ten a second and the same limits on a panel. What the code drew comes out as the engine's
//!   own effects, in order (`EngineEffect`: a chip, a document, a message, a line of the log). It is a plain value that is given the time; nothing in it waits for a clock.
//! - `half` is the thread that owns a host. Starting a VM waits for the load (`Vm::start`), so it is never done on the window's thread: the window tells the thread what this computer wants
//!   (`Order::Sync`), the thread plans and starts and stops, and tells the window what the code drew (`Said`) in the words of the server's own news, so that the window draws a chip, a
//!   document and a message of code as it draws those of a program (`workspace::luau_half`).
//!
//! The server is not asked anything: it lists a plugin of this kind as running when it is on and approved (`Engine::start_slot`), the window lays what it knows over that (a plugin whose code
//! failed stands `Failed`, with the words), and a command of the plugin (a button, a chip, a row of the one search) calls the function of the same name with `-` as `_` (`Host::command`).

mod blocks;
mod half;
mod host;
mod plan;
mod viewing;

pub use blocks::Answer;
#[cfg(test)]
pub(crate) use blocks::of_call;
pub use half::{Half, Order, Said};
pub use plan::Wanted;

// The folders of one computer for the tests of the half, which the window's tests use too.
#[cfg(test)]
pub(crate) mod world_tests;
#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod half_tests;
#[cfg(test)]
mod viewing_tests;
#[cfg(test)]
mod messaging_tests;
// The two example plugins of the list at the side and of the Board's sections, run in a real VM against their fixtures (`plugins/waiting-first`, `plugins/waiting-board`).
#[cfg(test)]
mod plugin_list_example_tests;
#[cfg(test)]
mod blocks_host_tests;
#[cfg(test)]
mod acting_tests;
