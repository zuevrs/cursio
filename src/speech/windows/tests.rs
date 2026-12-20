//! The engine against stand-ins for Windows: a PC that has what a test says it has, and a recognizer that tells what the test tells it. No microphone is opened, no recognizer of the system
//! is made, nothing waits for audio, and nothing reads or changes the settings of the PC that runs them.

mod captures;
mod conversation;
mod decisions;
pub(crate) mod fake;
mod gauge;
mod port;
#[cfg(windows)]
mod real;
mod tags;
mod trial;
