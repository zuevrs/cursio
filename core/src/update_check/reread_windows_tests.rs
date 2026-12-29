//! The version of a copy of Codex in the update list on a Windows PC that has two copies of it (`reread.rs`): the script that npm put on the PATH, and the program of the agent's own installer, in the folders of
//! an account whose name is in another alphabet and has a space in it. A version is kept for a FILE: the same file named another way by the next walk of the PATH (in capitals, between `/`, in the long form
//! that the system gives a place) is the same file, and the other copy is another one. The copies are stand-ins in folders of the test's own: nothing is started, no account is used and the feed is not asked.

use super::agents::AgentLook;
use super::reread::{Reread, Stamp, apply, reread_by};
use super::Record;
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The two copies of Codex, each in a folder of its own.
struct Copies {
    npm: PathBuf,
    installer: PathBuf,
    script: PathBuf,
    program: PathBuf,
}

fn copies(name: &str) -> Copies {
    let account = crate::testkit::scratch::fresh(name).join("Анна Иванова").join("AppData");
    let (npm, installer) = (account.join("Roaming").join("npm"), account.join("Local").join("Programs").join("Codex"));
    for folder in [&npm, &installer] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let (script, program) = (npm.join("codex.cmd"), installer.join("codex.exe"));
    std::fs::write(&script, "@exit /b 0\r\n").unwrap();
    std::fs::write(&program, "not a program, and never run").unwrap();
    Copies { npm, installer, script, program }
}

/// A record whose look of Codex read `installed` out of the file `from` and was told that `newest` is out, with what was tried of that copy and the way that came with it.
fn kept(installed: &str, newest: &str, from: &Path) -> Record {
    let mut record = Record { agents: vec![AgentLook { key: "codex".into(), installed: installed.into(), newest: newest.into() }], ..Record::default() };
    record.keep_file("codex", Stamp::of(from).expect("the stand-in is a file").word());
    record.agents_by_hand.push(format!("codex {newest}"));
    record.agents_ways.push(format!("codex npm {installed}"));
    record
}

/// A place as the next walk of the PATH may name it: in capitals, between `/`, and in the long form of the system.
fn spellings(place: &Path) -> [PathBuf; 3] {
    let words = place.to_string_lossy().into_owned();
    [PathBuf::from(words.to_uppercase()), PathBuf::from(words.replace('\\', "/")), PathBuf::from(format!(r"\\?\{words}"))]
}

fn never(_: VendorId, _: &Path) -> Result<String, String> {
    panic!("no program is started for a version that is kept for the file that runs");
}

#[test]
fn a_version_kept_for_a_copy_is_kept_when_the_next_walk_of_the_path_names_its_folder_another_way_and_nothing_is_started() {
    let copies = copies("reread-windows-alias");
    let record = kept("0.45.0", "0.46.0", &copies.script);
    for folder in spellings(&copies.npm) {
        let found = reread_by(&record, std::slice::from_ref(&folder), &[], Duration::ZERO, never);
        assert!(found.is_empty(), "{folder:?}: the file is the one that the version was read from: {found:?}");
    }
}

#[test]
fn the_same_copy_under_another_spelling_of_its_place_keeps_what_was_tried_of_it_and_the_way_that_came_with_it() {
    let copies = copies("reread-windows-same");
    let record = kept("0.45.0", "0.46.0", &copies.script);
    for again in spellings(&copies.script) {
        let stamp = Stamp::of(&again).expect("the same file is looked at by another spelling of its place");
        let read = Reread { vendor: VendorId::Codex, program: again.clone(), file: stamp.word(), installed: "0.45.0".into(), channel_left: false };
        let after = apply(record.clone(), &[read]);
        assert_eq!(after.agents_by_hand, record.agents_by_hand, "{again:?}: the file did not move, so what was tried of it stays");
        assert_eq!(after.agents_ways, record.agents_ways, "{again:?}: and so does the way that came with it");
        assert_eq!(after.agents, record.agents);
    }
}

#[test]
fn the_other_copy_is_read_for_itself_and_what_was_tried_of_the_old_copy_is_not_its() {
    let copies = copies("reread-windows-other");
    let record = kept("0.45.0", "0.46.0", &copies.script);
    // The folder of the installer comes first now: the program that is run is another file than the one that the version was read from, and it says another version.
    let found = reread_by(&record, &[copies.installer.clone(), copies.npm.clone()], &[], Duration::ZERO, |_, _| Ok("0.46.0".to_string()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].vendor, found[0].installed.as_str(), &found[0].program), (VendorId::Codex, "0.46.0", &copies.program));
    let after = apply(record.clone(), &found);
    assert_eq!(after.agents[0].installed, "0.46.0", "the version is the one that the selected copy says");
    assert!(!after.is_by_hand("codex", "0.46.0"), "what was tried of the old copy is not known of this one");
    assert!(!after.agents_ways.contains(&"codex npm 0.45.0".to_string()), "and the way that came with the old copy is made again from the new place: {:?}", after.agents_ways);
    assert_eq!(after.file_of("codex"), Some(Stamp::of(&copies.program).unwrap().word().as_str()), "the version is kept for the file that said it");
    // Nothing is read again for it, under that spelling of the folder or another.
    for folder in spellings(&copies.installer) {
        assert!(reread_by(&after, &[folder.clone(), copies.npm.clone()], &[], Duration::ZERO, never).is_empty(), "{folder:?}");
    }
}

#[test]
fn a_read_that_fails_on_the_selected_copy_leaves_the_kept_version_and_the_next_read_mends_it_under_any_spelling_of_the_folder() {
    let copies = copies("reread-windows-recovery");
    let record = kept("0.45.0", "0.46.0", &copies.script);
    let dirs = [copies.installer.clone(), copies.npm.clone()];
    // The program of the installer is the selected copy and says no version: it is left out, and the record is as it was.
    let fails = |_: VendorId, _: &Path| Err("it printed no version".to_string());
    let found = reread_by(&record, &dirs, &[], Duration::ZERO, fails);
    assert!(found.is_empty(), "a program that says no version is left out: {found:?}");
    assert_eq!(apply(record.clone(), &found), record, "and what is kept stands");
    // The next walk names its folder in capitals, and the program says its version: the record is mended, for the file that said it.
    let shouting = PathBuf::from(copies.installer.to_string_lossy().to_uppercase());
    let found = reread_by(&record, &[shouting.clone(), copies.npm.clone()], &[], Duration::ZERO, |_, _| Ok("0.46.0".to_string()));
    assert_eq!(found.len(), 1, "{found:?}");
    let after = apply(record, &found);
    assert_eq!(after.agents[0].installed, "0.46.0");
    for folder in [shouting, copies.installer.clone()] {
        assert!(reread_by(&after, &[folder.clone(), copies.npm.clone()], &[], Duration::ZERO, never).is_empty(), "{folder:?}: kept for the file, and the file is that one under either spelling");
    }
}
