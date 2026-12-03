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
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A folder of stand-in programs that goes away with the test (a pass or a panic alike).
#[cfg(unix)]
pub(crate) struct Stand {
    dir: Scratch,
}

#[cfg(unix)]
impl Stand {
    pub(crate) fn new(name: &str) -> Stand {
        let dir = Scratch::new(name);
        dir.create();
        Stand { dir }
    }

    /// A program called `name` that runs `script` (the lines of an `sh` script), and the way to it. A name is used once in a folder: a
    /// second program of the same name replaces the first whole.
    #[cfg(unix)]
    pub(crate) fn program(&self, name: &str, script: &str) -> String {
        stage::executable(&self.dir.join(name), format!("#!/bin/sh\n{script}\n")).to_string_lossy().into_owned()
    }

    /// An ssh that connects nowhere and does what `script` says: the words of its own, and the exit it ends with.
    #[cfg(unix)]
    pub(crate) fn ssh(&self, name: &str, script: &str) -> String {
        self.program(name, script)
    }

    /// `ssh`, run once with no word at all before the test uses it, for a test whose clock starts when the connection does. The system holds back the
    /// first run of a program that it has not seen, one at a time over the whole Mac, and a gate that runs its shards together has that line seconds deep:
    /// a stand-in written a moment ago was not yet running when the six seconds that such a test waits for its first line were out, and was told as a
    /// computer that said nothing. The look is paid here, in the time of the test. A real ssh is always given the host and a stand-in that is run with no
    /// word is no call of it, so the script is not run then: it ends at once and says nothing.
    #[cfg(unix)]
    pub(crate) fn ssh_looked_at(&self, name: &str, script: &str) -> String {
        let way = self.program(name, &format!("[ \"$#\" -gt 0 ] || exit 0\n{script}"));
        stage::first_run(std::path::Path::new(&way));
        way
    }

    /// A file called `name` with `text` in it, as it is (a stand-in that must say a text with quotes in it reads it with `cat`), and the
    /// way to it.
    pub(crate) fn file(&self, name: &str, text: &str) -> String {
        let path = self.dir.join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }
}

/// A Computer called `devbox`. `command` is the Cursio there: none is the place that an update keeps, or `cursio` on its PATH.
pub(crate) fn computer(command: Option<&str>) -> MachineConfig {
    MachineConfig {
        name: "devbox".to_string(),
        host: "me@devbox.example.com".to_string(),
        command: command.map(str::to_string),
        ssh_args: Vec::new(),
        watch: false,
    }
}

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
