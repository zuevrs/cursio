//! The grey rest of a command at a prompt: which line is offered, and why.
//!
//! Until this module the window offered the LATEST line of the shell's history that began with what was typed, and
//! nothing else was asked: after one letter it was the last command that began with that letter, whatever folder it
//! was run in, however long ago, however often, whether it worked, and however one-off its tail was (an id, a url).
//! Warp, which is what a person expects of a terminal that suggests, prefers the commands that were run in the folder
//! the prompt is in (its changelog: "Autosuggestions now prioritize commands from history that were executed in the
//! current directory"), keeps the folder and the exit code of every command, and does not suggest what has an
//! argument that is no longer there. This module does the same within the constraint of `suggest`: nothing is put in
//! the shell and nothing has to be set up, so it works with any shell, any prompt and over ssh.
//!
//! What it can learn that the shell's file cannot say is the folder and the outcome of the commands that are run in
//! Cursio's own panes: `log` keeps them in a small file of Cursio's own, in its data folder, beside (never in place of)
//! the shell's file. `rank` chooses from both, with the rules at its top; `secret` and `tail` are the two questions it
//! asks of a line; `words` is what the hint says of itself.

pub mod cap;
mod log;
mod rank;
mod secret;
mod tail;
pub mod words;

// `Sent`, `pick` and `Evidence` are what the terminal view of the window asks of this module; the server that a window on
// another computer talks to (`--no-default-features`) has no view, and the tests of both shapes still name them here.
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use log::{Log, Run, Sent, FILE};
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use rank::{pick, Evidence, Hint, Why};
// The one rule of what looks like a secret: the history window of a Thread leaves out what the shell's hints do (`sessions::omp_prompts`).
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use secret::looks_secret;

#[cfg(test)]
mod tests;
