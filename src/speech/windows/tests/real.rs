//! The real Windows, as far as a test that touches nothing of the PC that runs it can say. Its settings are not read here, its recognizers are not listed and no microphone is opened: those are
//! what this file leaves to the stand-ins of the other tests, and what is not yet seen on a PC with a microphone (the report of this work says so).

use super::super::system::System;
use super::super::{Provider, WindowsMic};

fn is_a_provider<P: Provider>() {}

#[test]
fn the_port_over_this_pc_is_built_on_the_provider_that_the_engine_reads_and_opens_through() {
    let _port: fn() -> WindowsMic = WindowsMic::system;
    is_a_provider::<System>();
}
