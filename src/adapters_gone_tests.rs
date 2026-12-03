//! What an adapter that ended before it answered costs (b4836). One end before `initialize` is what a busy computer, a cut network or a sleep in the middle of a start does, and
//! giving the folder up at once took away the only adapter that had been proven: a pinned adapter that is skipped is not put in place again, so the person had the `npx` line for good.
//! Now the first end of the folder that works is written down (`gone`) and the folder stays; the second end of the same folder takes it away; a start that answers clears the note;
//! and a newer folder on trial that ended is taken away at once, as it always was. The folders here are written by hand, so no `npm` runs.

use super::*;
use crate::testkit::scratch::Scratch;

/// A folder that looks like an install that is whole (its package, and the program that its `package.json` names), written by hand.
fn install(home: &Path, adapter: &Adapter, version: &str) -> String {
    let folder = format!("{}-{version}", adapter.name);
    let root = adapter.package.split('/').fold(home.join(&folder).join("node_modules"), |path, part| path.join(part));
    fs::create_dir_all(root.join("dist")).unwrap();
    fs::write(root.join("package.json"), format!(r#"{{"name":"{}","version":"{version}","bin":"dist/index.js"}}"#, adapter.package)).unwrap();
    fs::write(root.join("dist/index.js"), "//").unwrap();
    folder
}

fn codex() -> Adapter {
    known().into_iter().find(|adapter| adapter.name == "codex").unwrap()
}

/// A computer whose Codex adapter was proven at `version`: it is the folder that `current` names.
fn proven(scratch: &Scratch, version: &str) -> (Where, Adapter, String) {
    let home = scratch.create().to_path_buf();
    let adapter = codex();
    let folder = install(&home, &adapter, version);
    write_pointer(&home, adapter.name, "current", &folder).unwrap();
    (Where { home, path: OsString::new() }, adapter, folder)
}

#[test]
fn the_only_adapter_that_was_proven_is_kept_through_one_end_before_it_answered() {
    let scratch = Scratch::new("adapters_gone_once");
    let (w, adapter, folder) = proven(&scratch, "0.9.1");
    distrust(&w, &adapter, &folder);
    assert!(w.home.join(&folder).is_dir(), "one end does not take away the one adapter that was proven");
    assert!(matches!(on_disk(&w.home, &adapter), OnDisk::Installed { trial: false, .. }), "it is still the folder that starts");
    assert_eq!(read_folder(&w.home, adapter.name, "current").as_deref(), Some(folder.as_str()));
    assert_eq!(read_folder(&w.home, adapter.name, "skip"), None, "and it is not skipped");
    assert_eq!(read_folder(&w.home, adapter.name, "gone").as_deref(), Some(folder.as_str()), "the end is written down");
}

#[test]
fn a_second_end_of_the_same_folder_takes_it_away_and_the_start_has_the_npx_line() {
    let scratch = Scratch::new("adapters_gone_twice");
    let (w, adapter, folder) = proven(&scratch, "0.9.1");
    distrust(&w, &adapter, &folder);
    distrust(&w, &adapter, &folder);
    assert!(!w.home.join(&folder).exists(), "the folder that ended twice is taken away");
    assert_eq!(read_folder(&w.home, adapter.name, "current"), None);
    assert_eq!(read_folder(&w.home, adapter.name, "gone"), None, "the note went with it");
    assert_eq!(read_folder(&w.home, adapter.name, "skip").as_deref(), Some(folder.as_str()), "it is not installed again behind the person's back");
    assert_eq!(on_disk(&w.home, &adapter), OnDisk::DidNotStart);
}

#[test]
fn a_start_that_answered_between_two_ends_clears_the_first_one() {
    let scratch = Scratch::new("adapters_gone_answered");
    let (w, adapter, folder) = proven(&scratch, "0.9.1");
    distrust(&w, &adapter, &folder);
    proved(&w, &adapter, &folder);
    assert_eq!(read_folder(&w.home, adapter.name, "gone"), None, "an answer is the end of the account");
    // The next end is a first end again.
    distrust(&w, &adapter, &folder);
    assert!(w.home.join(&folder).is_dir());
    assert_eq!(read_folder(&w.home, adapter.name, "current").as_deref(), Some(folder.as_str()));
}

#[test]
fn a_newer_folder_on_trial_that_ended_is_taken_away_at_once_and_the_old_one_keeps_starting() {
    let scratch = Scratch::new("adapters_gone_trial");
    let (w, adapter, old) = proven(&scratch, "0.9.1");
    let newer = install(&w.home, &adapter, "1.0.0");
    write_pointer(&w.home, adapter.name, "next", &newer).unwrap();
    assert!(matches!(on_disk(&w.home, &adapter), OnDisk::Installed { trial: true, .. }));
    distrust(&w, &adapter, &newer);
    assert!(!w.home.join(&newer).exists(), "a trial that did not start has no second try");
    assert_eq!(read_folder(&w.home, adapter.name, "next"), None);
    assert_eq!(read_folder(&w.home, adapter.name, "skip").as_deref(), Some(newer.as_str()));
    assert_eq!(read_folder(&w.home, adapter.name, "gone"), None, "the old folder did nothing wrong");
    assert!(w.home.join(&old).is_dir());
    assert!(matches!(on_disk(&w.home, &adapter), OnDisk::Installed { trial: false, .. }));
}

#[test]
fn a_replacement_that_was_proven_ends_the_account_of_the_folder_it_replaced() {
    let scratch = Scratch::new("adapters_gone_replaced");
    let (w, adapter, first) = proven(&scratch, "0.9.1");
    distrust(&w, &adapter, &first);
    let second = install(&w.home, &adapter, "1.0.0");
    write_pointer(&w.home, adapter.name, "next", &second).unwrap();
    proved(&w, &adapter, &second);
    assert_eq!(read_folder(&w.home, adapter.name, "current").as_deref(), Some(second.as_str()));
    assert_eq!(read_folder(&w.home, adapter.name, "gone"), None);
    // The folder that was replaced is no pointer's any more: an end that it is named for takes nothing away.
    distrust(&w, &adapter, &first);
    assert!(w.home.join(&second).is_dir());
    assert_eq!(read_folder(&w.home, adapter.name, "current").as_deref(), Some(second.as_str()));
    assert_eq!(read_folder(&w.home, adapter.name, "skip"), None);
}
