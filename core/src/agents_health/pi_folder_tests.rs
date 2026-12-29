//! Where the sign-in of pi is looked for when the person moved pi's folder with `PI_CODING_AGENT_DIR`. The first run, the list of the agents, the catalogue and `cursio agent list` all ask the one
//! function (`firstrun::sign_in_file_in`), and this table puts the same folders to every one of them, so that they cannot say different things of one pi: a pi that was moved is looked for in the new
//! folder, and what the default folder still holds (a file that a pi left before the move) says nothing of it. Every folder here is the test's own and every file in it is a dummy of a few bytes: only
//! that a file is there, and how big it is, is ever looked at; nothing is opened, no agent is run and no account of anybody's is read. The default folder is a folder below a home that the test made.
#![cfg(unix)]

use super::*;
use crate::moved_homes::pin_in_test;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;
use crate::welcome::Agent;
use std::path::Path;
use std::time::Duration;

/// What a dummy sign-in holds: more than the two bytes of the `{}` that an agent writes before anyone has signed in, and nothing of any account.
const DUMMY: &str = "dummy sign-in";

/// A test that was started with one of the variables that move an agent's folder has it in the process, which comes before what a test pins: it has nothing to say there.
fn moved_for_real() -> bool {
    crate::moved_homes::HOMES.iter().any(|name| std::env::var_os(name).is_some())
}

/// A file with `bytes` in it, in a folder that is made for it.
fn put(file: &Path, bytes: &str) {
    std::fs::create_dir_all(file.parent().expect("a file has a folder")).unwrap();
    std::fs::write(file, bytes).unwrap();
}

#[test]
fn the_first_run_the_list_and_the_catalogue_say_the_same_of_pi_wherever_its_folder_is() {
    if moved_for_real() {
        return;
    }
    // (what the case is, the file in the default folder, the folder that pi was moved to and what its file holds: None where pi was not moved, what pi says of its sign-in)
    #[allow(clippy::type_complexity)]
    let table: [(&str, Option<&str>, Option<Option<&str>>, Option<bool>); 8] = [
        ("nothing anywhere", None, None, None),
        ("the default folder, unchanged", Some(DUMMY), None, Some(true)),
        ("the default folder holds only what pi writes before anyone has signed in", Some("{}"), None, None),
        ("moved, and the sign-in is in the new folder only", None, Some(Some(DUMMY)), Some(true)),
        ("moved to a folder that holds none, and a stale file in the default one", Some(DUMMY), Some(None), None),
        ("moved, the new folder holds only `{}`, and a stale file in the default one", Some(DUMMY), Some(Some("{}")), None),
        ("moved, and both hold one", Some(DUMMY), Some(Some(DUMMY)), Some(true)),
        ("moved, and the default folder holds only `{}`", Some("{}"), Some(Some(DUMMY)), Some(true)),
    ];
    let card = VendorId::Pi.spec();
    let entries = crate::catalogue::builtin();
    let entry = entries.iter().find(|entry| entry.name == Agent::Pi.title()).expect("pi is in the catalogue");
    for (case, default, moved, says) in table {
        let scratch = Scratch::new("pi-folder");
        let home = scratch.create().to_path_buf();
        std::fs::create_dir_all(home.join("bin")).unwrap();
        let program = stage::executable(&home.join("bin/pi"), "#!/bin/sh\nexit 1\n");
        if let Some(bytes) = default {
            put(&home.join(".pi/agent/auth.json"), bytes);
        }
        // The folder that pi was moved to is told to the readers as a person's login shell would export it (`moved_homes`).
        let way = home.join("moved/pi-work");
        let _shell = moved.map(|file| {
            std::fs::create_dir_all(&way).unwrap();
            if let Some(bytes) = file {
                put(&way.join("auth.json"), bytes);
            }
            pin_in_test(&[("PI_CODING_AGENT_DIR", way.to_str().expect("a path of text"))])
        });
        // The first run asks as a person's own terminal does; pi's card has no status command, so the program is never run, and only files are looked at.
        let first_run = crate::firstrun::ask_signed_in_of(Agent::Pi, &program, Some(&home));
        // The list reads the folder that pi's hooks and sessions are read in: the default one below the home of the test, and the pinned one for a pi that was moved.
        let place = if moved.is_some() { Where { agents_under: None, ..Where::under(&home) } } else { Where::under(&home) };
        let in_the_list = found::read(card, &place).signed_in;
        let in_the_catalogue = crate::catalogue::signed_in_evidence(entry, Some(&home));
        let on_the_roster = crate::catalogue::signed_in_for_roster(VendorId::Pi, Some(&program), true, Some(&home), Duration::from_secs(1));
        assert_eq!(first_run, says, "{case}: the first run");
        assert_eq!(in_the_list, says, "{case}: the list of the agents");
        assert_eq!(in_the_catalogue, says == Some(true), "{case}: the catalogue");
        assert_eq!(on_the_roster, if says == Some(true) { "yes" } else { "unknown" }, "{case}: `cursio agent list`");
    }
}

#[test]
fn a_folder_that_pi_was_moved_to_is_looked_in_and_no_other_agent_is_looked_for_in_one() {
    if moved_for_real() {
        return;
    }
    let scratch = Scratch::new("pi-folder-only");
    let home = scratch.create().to_path_buf();
    // Codex has a sign-in in its default folder and its folder was moved, as far as the shell says: nothing says that this is looked for anywhere but below the home folder, where it always was.
    put(&home.join(".codex/auth.json"), DUMMY);
    let way = home.join("moved/codex-work");
    std::fs::create_dir_all(&way).unwrap();
    let _shell = pin_in_test(&[("CODEX_HOME", way.to_str().expect("a path of text"))]);
    assert_eq!(crate::firstrun::ask_signed_in_of(Agent::Codex, &home.join("no-program"), Some(&home)), Some(true));
    let moves: Vec<&str> = crate::vendors::all().iter().map(|id| id.spec()).filter(|card| card.sign_in_is_in_its_folder()).map(|card| card.key).collect();
    assert_eq!(moves, ["pi"], "only the card of pi says that its sign-in stands in a folder that can be moved");
}
