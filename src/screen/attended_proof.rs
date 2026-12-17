//! The proof of attended window control against an app that is not Cursio: one fixture app in two builds, a Thread's agent that is a stand-in, and the
//! controller of `screen/attended.rs` in between, unchanged.
//!
//! What is verified is the loop a person is promised: the agent points at what it means (`show`), reproduces a defect by working the window, a code
//! correction makes a fresh build, and the same steps are replayed on it, with no click ever made at the wrong thing, on an old picture, after a manual
//! takeover or after a stop, and with the number of requests the first action took written down. The fixture is `tools/attended/fixture` (Swift, an app of
//! its own with two builds); here it is a model of the same two windows (`fixture.rs`), so that the controller can be proven on any Mac with no window
//! on the screen. What only a window can show is for the scripts of `tools/attended`, run on an isolated test Mac.
//!
//! Nothing in this module is a controller, a policy or a backend of the product: it uses the controller of the boundary as it is, a policy that says
//! what it is told to, and a fixture that is a window of its own. It is built for tests, like the module it proves.

pub mod agent;
pub mod bench;
pub mod fixture;
pub mod measure;
#[cfg(test)]
mod builds_tests;
#[cfg(test)]
mod first_click_tests;
#[cfg(test)]
mod measure_tests;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod never_click_tests;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod stop_tests;
#[cfg(test)]
mod takeover_tests;
