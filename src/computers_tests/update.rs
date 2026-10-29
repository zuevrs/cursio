//! c3: a Computer whose entry says a `command` runs that program, and `cursio machine update NAME` used to put a build in
//! `~/.cursio/bin/cursio-BUILD`, where nothing there looks, and say `up_to_date: true`. Now such a Computer is not asked anything and is told
//! that the update did not change it (the way that the window already refused: `remote_update` says why it is the smaller of two ways), the
//! document says `sent` and `up_to_date` are false, and it ends with 1. A Computer with no `command` is updated as before.

use super::*;
use crate::control::{machine_update_json, machine_update_said};
use crate::remote::{Executed, Ssh};
use crate::remote_update::{HOME_DIR, Platform, Updated, own_program_words, update_machine_with};
use std::cell::Cell;
use std::io::{Read, Write};
use std::path::Path;

/// A connection that is to be asked nothing: it counts what it is asked, and says that it cannot be reached.
#[derive(Default)]
struct Asked(Cell<usize>);

impl Asked {
    fn refuse<T>(&self) -> Result<T, String> {
        self.0.set(self.0.get() + 1);
        Err("me@devbox.example.com cannot be reached (a stand-in)".to_string())
    }
}

impl Ssh for Asked {
    fn run(&self, _: &str) -> Result<Executed, String> {
        self.refuse()
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        self.refuse()
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        self.refuse()
    }
}

const OWN: &str = "/opt/cursio/bin/cursio";

/// What an update of `machine` through `ssh` came to, for a build `b1` that nothing is sent of.
fn updated(machine: &MachineConfig, ssh: &Asked) -> Result<Updated, String> {
    update_machine_with(machine, ssh, &Platform::own(), Path::new("/nonexistent/cursio"), &[], "b1", HOME_DIR, &mut |_| {})
}

#[test]
fn a_computer_that_runs_a_program_of_its_own_is_not_asked_and_is_told_the_update_did_not_change_it() {
    let ssh = Asked::default();
    let done = updated(&computer(Some(OWN)), &ssh).unwrap();
    assert_eq!(ssh.0.get(), 0, "nothing is asked of it: it does not even connect");
    let Updated::Own(words) = done else { panic!("{done:?}") };
    assert!(words.starts_with(&format!("devbox runs {OWN}: the update did not change it.")), "{words}");
    assert!(words.contains("Take `command` out of the entry"), "what to do comes with it: {words}");
    assert_eq!(words, own_program_words("devbox", OWN));
}

#[test]
fn a_computer_with_no_command_or_only_spaces_for_it_is_asked_as_before() {
    for command in [None, Some(""), Some("   ")] {
        let ssh = Asked::default();
        let error = updated(&computer(command), &ssh).unwrap_err();
        assert_eq!(ssh.0.get(), 1, "{command:?}: the managed place is looked at, over the connection");
        assert!(error.contains("cannot be reached (a stand-in)"), "{command:?}: {error}");
    }
}

#[test]
fn the_words_and_the_document_of_an_update_that_changed_nothing_say_the_same_and_the_exit_is_1() {
    let machine = computer(Some(OWN));
    let words = own_program_words("devbox", OWN);
    let own = Updated::Own(words.clone());
    // As text: on the error output, as a complaint is.
    let (out, err, code) = machine_update_said(&machine, &own, false);
    assert_eq!((out.as_str(), err.as_str(), code), ("", format!("cursio: {words}").as_str(), 1));
    // As a document: on the output as ever, the same words in `message`, and neither sent nor up to date.
    let (out, err, code) = machine_update_said(&machine, &own, true);
    assert_eq!((err.as_str(), code), ("", 1));
    let document: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(document["message"], words.as_str());
    assert_eq!((&document["sent"], &document["up_to_date"], &document["pruned"]), (&false.into(), &false.into(), &0.into()));
    assert_eq!((document["machine"].as_str(), document["host"].as_str()), (Some("devbox"), Some("me@devbox.example.com")));
    assert!(document["previous"].is_null());
    assert_eq!(document, machine_update_json(&machine, &own));
}

#[test]
fn a_build_that_was_put_there_or_was_there_already_ends_with_0_and_has_no_message() {
    use crate::remote_update::Outcome;
    let machine = computer(None);
    let put = Updated::Put(Outcome { build: "b1".into(), previous: None, sent: true, nothing: false, rolled_back: false, pruned: 0 });
    let (out, err, code) = machine_update_said(&machine, &put, false);
    assert!(out.starts_with("Put build b1 on devbox."), "{out}");
    assert_eq!((err.as_str(), code), ("", 0));
    let (out, _, code) = machine_update_said(&machine, &put, true);
    let document: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &document["sent"], &document["up_to_date"]), (0, &true.into(), &false.into()));
    assert!(document["message"].is_null(), "{document}");
    let there = Updated::Put(Outcome { build: "b1".into(), previous: None, sent: false, nothing: true, rolled_back: false, pruned: 0 });
    let (out, _, code) = machine_update_said(&machine, &there, false);
    assert_eq!((out.as_str(), code), ("devbox runs this build (b1) already: nothing was changed.", 0));
}
