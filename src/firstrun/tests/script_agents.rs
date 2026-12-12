//! An agent that npm or bun installed is a script that asks `env` for its interpreter, and an app that was opened from the Dock has a PATH with none of the places that Node and Bun are
//! in: what the first run asks of such an agent, and what the Agents page asks of it, is asked with the PATH that agents are found by and, last, the folder of the program itself
//! (`catalogue::path_for_agent_at`). The interpreters here are shell scripts of the test's own: never Node, never Bun, never an agent.
#![cfg(unix)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::{programs_first, stage};

/// A script called `name` that names `interpreter` in its first line, as the program of an agent of npm names `node`, in a folder of its own under `home`.
fn script_of(home: &Path, interpreter: &str, name: &str) -> PathBuf {
    let bin = home.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    stage::executable(&bin.join(name), format!("#!/usr/bin/env {interpreter}\n"))
}

#[test]
fn a_script_agent_is_asked_its_version_with_an_interpreter_that_only_the_places_of_agents_have() {
    // The interpreter stands in a place of agents, which the lookups of this thread find first, and on no PATH of the process; whatever it is run with, it says one line.
    let places = programs_first::with(&[]);
    stage::executable(&places.folder().join("cursio-fake-node"), "#!/bin/sh\necho 'pi 7.7.7'\n");
    let home = Scratch::new("script-agents");
    let pi = script_of(home.path(), "cursio-fake-node", "pi");
    assert_eq!(probe(Agent::Pi, &pi, Some(home.path())), Probe::Answered { version: Some("pi 7.7.7".into()), signed_in: None });
}

#[test]
fn an_interpreter_that_stands_beside_the_program_is_found_when_no_place_of_agents_has_it() {
    // A manager of Node keeps one for each version, beside the programs that were installed under it.
    let home = Scratch::new("script-agents-beside");
    let pi = script_of(home.path(), "cursio-fake-node-beside", "pi");
    stage::executable(&home.path().join("bin/cursio-fake-node-beside"), "#!/bin/sh\necho 'pi 8.8.8'\n");
    assert_eq!(probe(Agent::Pi, &pi, Some(home.path())), Probe::Answered { version: Some("pi 8.8.8".into()), signed_in: None });
}

#[test]
fn the_version_that_the_agents_page_asks_for_is_asked_with_the_same_path() {
    let places = programs_first::with(&[]);
    stage::executable(&places.folder().join("cursio-fake-node-page"), "#!/bin/sh\necho 'pi 6.6.6'\n");
    let home = Scratch::new("script-agents-page");
    let pi = script_of(home.path(), "cursio-fake-node-page", "pi");
    assert_eq!(crate::catalogue::version_of_binary_within(&pi, &["--version"], Duration::from_secs(30)), Some("pi 6.6.6".to_string()));
}
