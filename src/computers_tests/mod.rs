//! Tests only (`fix129_computers_that_speak`): what a person is told when a command is run on another Computer and something goes
//! wrong there. The owner's real checks of 2026-10-29 ran the command line against a real ssh and found faults
//! that every test with a stand-in for ssh had missed, because each stand-in said what its author thought a far end says. Here the
//! stand-ins say what the real ones were seen to say, shape by shape, and the tests read what the person reads.
//!
//! No ssh and no Cursio is started: a stand-in is a small `sh` program in a folder of the test (`Stand`), staged whole before it is run
//! (`testkit::stage`), and it goes away with the test. Nothing here opens a pseudo-terminal or a window.

mod far_words_plain;
mod login;
mod not_there;
mod ssh_words;
mod stderr;
mod sweep;
mod update;
mod words;
mod set_up;
mod ssh_agent;

use crate::config::MachineConfig;
#[cfg(unix)]
use crate::config::Config;

#[cfg(unix)]
pub(crate) use crate::testkit::computers::Stand;
pub(crate) use crate::testkit::computers::computer;

/// The config that `on_machine_with` reads: the one Computer, and no problem with the file.
#[cfg(unix)]
pub(crate) fn config_of(machine: MachineConfig) -> impl Fn() -> (Config, Option<String>) {
    move || (Config { machines: vec![machine.clone()], ..Config::default() }, None)
}

/// `cursio COMMAND ARGS --machine devbox` as the program runs it, with `ssh` as the program that stands for ssh: how it ended, and
/// what it wrote on its standard error (its standard output is the test process's own, as a person's terminal is).
#[cfg(unix)]
pub(crate) fn run_on(ssh: &str, machine: MachineConfig, command: &str, args: &[&str]) -> (Option<i32>, String) {
    let mut rest: Vec<&str> = args.to_vec();
    rest.extend(["--machine", machine.name.as_str()]);
    run_words(ssh, machine.clone(), command, &rest)
}

/// `run_on` with the words exactly as they are typed, `--machine` where the person put it: for a shape in which its place matters (after
/// a `--` every word is text, `--machine` too, and no Computer is named).
#[cfg(unix)]
pub(crate) fn run_words(ssh: &str, machine: MachineConfig, command: &str, words: &[&str]) -> (Option<i32>, String) {
    let rest: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let mut err = Vec::new();
    let code = crate::on_machine_with(ssh, &config_of(machine), command, &rest, &mut err);
    (code, String::from_utf8_lossy(&err).into_owned())
}
