//! The `codex` that the relay of a Thread runs when the adapter's own folder stands first in the PATH. A new person's first Thread fetches the adapter into a fresh folder; the
//! adapter is started with that folder's `node_modules/.bin` first in its PATH, and the relay looked `codex` up by its bare name there: it found the script of the adapter's package,
//! which a lean install leaves without the program it runs (`Missing optional dependency @openai/codex-darwin-arm64`, exit 1, no Thread). The stand-ins here are programs of the test's
//! own folders; no real Codex is started, and no environment variable is set (the places and the person's word are handed in).

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A program called `codex` in `folder` that leaves a file named `who` beside it when it is run.
#[cfg(unix)]
fn stand_in(folder: &Path, who: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    stage::executable(&folder.join("codex"), format!("#!/bin/sh\necho started > '{}'\n", folder.join(who).display()))
}

#[cfg(unix)]
#[test]
fn the_relay_runs_the_persons_codex_and_not_the_script_of_the_adapters_folder_that_stands_first_in_its_path() {
    let scratch = Scratch::new("codex-relay-first-in-path");
    let root = scratch.create();
    let (person, adapter) = (root.join("person-bin"), root.join("adapter-bin"));
    let persons = stand_in(&person, "person-ran");
    let adapters = stand_in(&adapter, "adapter-ran");

    // What `cursio acp` puts on the adapter's environment: found among the person's folders, before the adapter's folder is anywhere.
    let told = program_among(None, std::slice::from_ref(&person));
    assert_eq!(told, persons.to_str().unwrap(), "the whole way of the person's program and not the bare name");

    // The relay looks in the PATH that the adapter was started with, where the adapter's folder is first.
    let path = [adapter.clone(), person.clone()];
    let mut run = local_server_command(&told, &path, &[]).expect("a way from the root is run as it is");
    assert_eq!(run.get_program(), persons.as_os_str());
    assert!(run.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().expect("the stand-in starts").success());
    assert!(person.join("person-ran").exists(), "the person's program ran");
    assert!(!adapter.join("adapter-ran").exists(), "the adapter's own script did not");

    // What it was: the bare name goes to the first folder that has one, which is the adapter's.
    let bare = local_server_command("codex", &path, &[]).expect("a bare name is found in the folders it is given");
    assert_eq!(bare.get_program(), adapters.as_os_str(), "the bare name is the adapter's script");
}

#[cfg(unix)]
#[test]
fn a_program_that_the_person_named_is_kept_as_they_wrote_it_and_the_places_are_not_asked() {
    let scratch = Scratch::new("codex-relay-named");
    let person = scratch.create().join("person-bin");
    stand_in(&person, "person-ran");
    for named in ["/opt/homebrew/bin/codex-beta", "codex-beta", "tools/codex"] {
        assert_eq!(program_among(Some(named.to_string()), std::slice::from_ref(&person)), named);
    }
}

#[cfg(unix)]
#[test]
fn with_no_codex_in_any_place_the_bare_name_stays_for_the_adapters_own_to_be_found() {
    let scratch = Scratch::new("codex-relay-none");
    let empty = scratch.create().join("empty-bin");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(program_among(None, &[empty]), "codex");
    assert_eq!(program_among(None, &[]), "codex");
}

#[test]
fn the_adapter_runs_another_codex_where_the_person_named_one_or_the_relay_has_one_to_run() {
    // (CODEX_PATH is set, this program is Cursio's own file, the relay's program is named, a codex is found) and what it comes to.
    let rows = [
        ((true, false, false, false), true, "CODEX_PATH is the person's own way of saying it, whatever file runs"),
        ((false, true, true, false), true, "the relay runs the program that the person named, found or not"),
        ((false, true, false, true), true, "the relay runs the codex that is found"),
        ((false, true, false, false), false, "none named and none found: the relay would run the adapter's own, so the package must come whole"),
        ((false, false, false, true), false, "a file that is not Cursio's has no relay in the adapter's place"),
        ((false, false, true, true), false, "a program named for a relay that is not there is no program of the adapter's"),
    ];
    for ((path_named, is_cursio, relay_named, found), comes_to, why) in rows {
        assert_eq!(runs_another_codex(path_named, is_cursio, relay_named, found), comes_to, "{why}");
    }
}
