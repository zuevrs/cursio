//! The security audit of what Cursio starts, installs, keeps, copies and pushes (`fix103_security_outbound`): one file for each item
//! of the pack, so that a later change adds to a file of its own topic and no two of them meet on the same `mod` line.
//!
//! Every test here is headless (no window type is named), starts no real agent, no real `gh`, no real `ssh` and reaches no network: a
//! program that a test starts is `git` in a temporary folder (with no config of the person's, `testkit::git::hermetic`) or a
//! stand-in that the test wrote itself.

mod hosts;
mod luau_words;
mod plugins;
mod places;
mod programs;
mod release;
mod release_weight;
mod shipping;
mod plugin_words;
mod what_it_keeps;
mod release_hardening;
mod release_strip;
mod vendor_accounts;
