//! Separate from boundary v1. Only a host with a fresh observation and a person's approval may deliver.
#![cfg_attr(not(test), allow(dead_code))]

pub(crate) mod session;
pub(crate) mod mcp_route;
#[cfg(target_os = "macos")]
pub(crate) mod mac_driver;
pub(crate) mod win_driver;

pub(crate) mod canvas;
pub(crate) mod delivery;
pub(crate) mod plan;
pub(crate) mod review;

#[cfg(test)]
mod tests;
