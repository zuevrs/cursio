//! The version of the file as it is now (`reread.rs`): a version that is kept is kept FOR the file that it was read from, and where the program that is run now is another file, or the same one changed, the
//! version is read again and the offer that was made for the old one goes. The programs are stand-ins that the test stages in a folder of its own, and the read of a version is either the real one of a
//! stand-in or a closure of the test's; no real agent runs and the feed is not asked.
#![cfg(unix)]

use super::agents::AgentLook;
use super::reread::{Reread, Stamp, apply, learn_files, reread, reread_by};
use super::Record;
use crate::testkit::stage;
use crate::vendors::VendorId;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A folder of this test's own.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-reread-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A `claude` in `dir` that says `says` for any word, run once so that the system's first look at it is not paid inside a read.
fn claude(dir: &Path, says: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let program = stage::executable(&dir.join("claude"), format!("#!/bin/sh\necho '{says} (Claude Code)'\n"));
    stage::first_run(&program);
    program
}

/// A record whose look of Claude Code read `installed` out of `from` (none: a record of an older build, which kept no file) and was told that `newest` is out.
fn kept(installed: &str, newest: &str, from: Option<&Path>) -> Record {
    let mut record = Record { agents: vec![AgentLook { key: "claude".into(), installed: installed.into(), newest: newest.into() }], ..Record::default() };
    if let Some(from) = from {
        record.keep_file("claude", Stamp::of(from).expect("the stand-in is a file").word());
    }
    record
}

fn offers(record: &Record) -> usize {
    super::agents::newer(record).len()
}

#[test]
fn a_version_kept_for_a_file_that_is_no_more_the_one_that_runs_is_read_again_and_its_offer_goes() {
    let dir = folder("offer");
    let program = claude(&dir, "2.1.2");
    let record = kept("2.1.2", "2.1.10", Some(&program));
    assert_eq!(offers(&record), 1, "2.1.2 runs and 2.1.10 is out");
    assert!(reread(&record, std::slice::from_ref(&dir), &[]).is_empty(), "the file is the one that the version was read from: nothing is started");
    // The program is changed under the kept version (the person updated it in a Terminal, or Homebrew put a new file in its place).
    let program = claude(&dir, "2.1.10");
    let found = reread(&record, std::slice::from_ref(&dir), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].vendor, found[0].installed.as_str(), &found[0].program), (VendorId::Claude, "2.1.10", &program));
    let after = apply(record.clone(), &found);
    assert_eq!(after.agents[0].installed, "2.1.10");
    assert_eq!(offers(&after), 0, "a program that is on the newest is offered nothing");
    assert_eq!(after.file_of("claude"), Some(found[0].file.as_str()), "and the version is kept for the file that it was read from");
    assert!(reread(&after, std::slice::from_ref(&dir), &[]).is_empty(), "so it is not read again until the file changes");
}

#[test]
fn a_record_that_kept_no_file_is_read_once_and_then_keeps_one_and_what_was_tried_stays() {
    let dir = folder("nothing-kept");
    let program = claude(&dir, "2.1.2");
    let mut record = kept("2.1.2", "2.1.9", None);
    record.agents_by_hand.push("claude 2.1.9".into());
    record.agents_ways.push("claude brew".into());
    let found = reread(&record, std::slice::from_ref(&dir), &[]);
    assert_eq!(found.len(), 1, "no file is kept for the version of an older build: it is read");
    let after = apply(record, &found);
    assert_eq!(after.agents[0].installed, "2.1.2");
    assert_eq!(after.file_of("claude"), Some(Stamp::of(&program).unwrap().word().as_str()));
    assert!(after.is_by_hand("claude", "2.1.9") && after.agents_ways == ["claude brew"], "nothing says that the copy changed, so what was known of it stays until the day's pass");
}

#[test]
fn which_agents_are_read_is_the_files_that_moved_and_not_the_ones_left_alone() {
    let dir = folder("which");
    let program = claude(&dir, "2.1.2");
    let record = kept("2.1.2", "2.1.9", Some(&program));
    let asked = Cell::new(0);
    let says = |_: VendorId, _: &Path| {
        asked.set(asked.get() + 1);
        Ok("2.1.2".to_string())
    };
    assert!(reread_by(&record, std::slice::from_ref(&dir), &[], Duration::ZERO, says).is_empty());
    assert_eq!(asked.get(), 0, "a file that is the kept one is not asked");
    let moved = kept("2.1.2", "2.1.9", None);
    assert_eq!(reread_by(&moved, std::slice::from_ref(&dir), &[], Duration::ZERO, says).len(), 1);
    assert_eq!(asked.get(), 1, "a file that is not the kept one is asked");
    assert!(reread_by(&moved, std::slice::from_ref(&dir), &["claude"], Duration::ZERO, says).is_empty());
    assert_eq!(asked.get(), 1, "an agent whose update goes is left to the end of it");
    assert!(reread_by(&moved, &[], &[], Duration::ZERO, says).is_empty(), "a program that no folder has is not read");
    let fails = |_: VendorId, _: &Path| Err("it printed no version".to_string());
    assert!(reread_by(&moved, std::slice::from_ref(&dir), &[], Duration::ZERO, fails).is_empty(), "a program that says no version is left out, and read again at the next look");
}

#[test]
fn another_copy_in_the_place_of_the_one_a_version_was_read_from_is_a_change_of_key_and_the_day_is_not_touched() {
    let (one, two) = (folder("copies-one"), folder("copies-two"));
    let old = claude(&one, "2.1.2");
    let new = claude(&two, "2.1.2");
    let mut record = kept("2.1.2", "2.1.9", Some(&old));
    record.stick("claude", "2.1.9");
    record.agents_by_hand.push("claude 2.1.9".into());
    record.agents_ways.push("claude npm 2.1.4".into());
    record.answered = 11;
    record.agents_answered = 22;
    record.newest = "0.9.0".into();
    // The copy of the folder that comes first is now another file: the version it says is the same, and what was tried or known of the copy before it is not known of this one.
    let found = reread(&record, &[two.clone(), one.clone()], &[]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].program, new);
    let after = apply(record.clone(), &found);
    assert!(!after.is_stuck("claude", "2.1.9") && !after.is_by_hand("claude", "2.1.9"), "the pair that was tried of the old copy is not a fact of the new one");
    assert!(after.agents_ways.is_empty(), "the way that came with the old copy is made again from the new place: a plain folder says none ({:?})", after.agents_ways);
    assert_eq!(after.file_of("claude"), Some(Stamp::of(&new).unwrap().word().as_str()));
    // The look at the feed is not what this is: nothing it said or when it was made changes.
    assert_eq!((after.answered, after.agents_answered, after.newest.as_str()), (11, 22, "0.9.0"));
    assert_eq!(after.agents[0].newest, "2.1.9", "the newest that the feed named stays");
}

#[test]
fn a_program_that_is_the_same_file_again_leaves_what_was_tried_where_it_is() {
    let dir = folder("same");
    let program = claude(&dir, "2.1.2");
    let mut record = kept("2.1.2", "2.1.9", Some(&program));
    record.agents_by_hand.push("claude 2.1.9".into());
    let again = Reread { vendor: VendorId::Claude, program: program.clone(), file: Stamp::of(&program).unwrap().word(), installed: "2.1.2".into() };
    let after = apply(record.clone(), &[again]);
    assert_eq!(after, record, "nothing moved: nothing is changed");
}

#[test]
fn a_stamp_is_the_place_the_size_and_the_time_of_the_file_and_an_agent_with_no_look_keeps_none() {
    let dir = folder("stamp");
    let program = claude(&dir, "2.1.2");
    let stamp = Stamp::of(&program).expect("a file has a stamp");
    assert!(stamp.word().ends_with(&program.display().to_string()), "{}: the place is last, for it may have a space in it", stamp.word());
    assert!(Stamp::of(&dir.join("nothing")).is_none());
    let other = claude(&dir, "2.1.9 and more");
    assert_ne!(Stamp::of(&other).unwrap(), stamp, "a file that was written again is not the file that it was");
    // The pass keeps a stamp for each agent that it made a look of, and none for one that it did not.
    let record = learn_files(kept("2.1.2", "2.1.9", None), &[(VendorId::Claude, Some(stamp.clone())), (VendorId::Codex, Some(stamp.clone())), (VendorId::Gemini, None)]);
    assert_eq!(record.agents_files.len(), 1, "{:?}", record.agents_files);
    assert_eq!(record.file_of("claude"), Some(stamp.word().as_str()));
    assert_eq!(record.file_of("codex"), None, "an agent with no look has no file kept");
}
