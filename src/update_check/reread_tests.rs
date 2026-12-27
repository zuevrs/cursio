//! The version of the file as it is now (`reread.rs`): a version that is kept is kept FOR the file that it was read from, and where the program that is run now is another file, or the same one changed, the
//! version is read again and the offer that was made for the old one goes. The programs are stand-ins that the test stages in a folder of its own, and the read of a version is either the real one of a
//! stand-in or a closure of the test's; no real agent runs and the feed is not asked.
#![cfg(unix)]

use super::agents::AgentLook;
use super::reread::{Reread, Stamp, apply, learn_files, reread, reread_by, reread_in};
use super::way::Came;
use super::Record;
use crate::testkit::stage;
use crate::vendors::{VendorId, VendorSpec};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A new empty folder of this test's own, taken away when the thread of the test ends, a pass or a failure alike.
fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("reread-{name}"))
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
    let again = Reread { vendor: VendorId::Claude, program: program.clone(), file: Stamp::of(&program).unwrap().word(), installed: "2.1.2".into(), channel_left: false };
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

#[test]
fn a_version_is_kept_for_the_file_it_was_read_from_as_it_is_now_and_the_pass_reads_again_by_that_same_rule() {
    use crate::testkit::file_changes::Change;
    for change in Change::ALL {
        let (dir, elsewhere) = (folder("kept-file"), folder("kept-file-elsewhere"));
        let program = claude(&dir, "2.1.2");
        let record = kept("2.1.2", "2.1.9", Some(&program));
        let now = change.make(&program, &elsewhere);
        let stamp = Stamp::of(&now).expect("the stand-in is a file");
        assert_eq!(record.keeps("claude", &stamp), change.is_the_same_file(), "{change:?}: the version is kept for the file as it was");
        // The pass asks the program again exactly where the version is not kept for the file that it finds: the same answer, and not a rule of its own.
        let asked = Cell::new(0);
        let says = |_: VendorId, _: &Path| {
            asked.set(asked.get() + 1);
            Ok("2.1.2".to_string())
        };
        let there = now.parent().expect("a file has a folder").to_path_buf();
        let found = reread_by(&record, std::slice::from_ref(&there), &[], Duration::ZERO, says);
        assert_eq!((found.len(), asked.get()), (usize::from(!change.is_the_same_file()), usize::from(!change.is_the_same_file())), "{change:?}");
    }
    // A record that kept nothing for the agent keeps nothing for any file.
    let program = claude(&folder("kept-nothing"), "2.1.2");
    assert!(!kept("2.1.2", "2.1.9", None).keeps("claude", &Stamp::of(&program).expect("the stand-in is a file")));
}

/// The settings of Claude Code in `home`, naming `word` as the channel it follows (none: the key is not there), in the file and under the key that the card says.
fn follow(home: &Path, word: Option<&str>) {
    let channel = VendorId::Claude.spec().update_channel().expect("Claude Code has a channel that trails its feed");
    std::fs::create_dir_all(home).unwrap();
    let text = word.map_or_else(|| "{}".to_string(), |word| format!("{{\"{}\": \"{word}\"}}", channel.key));
    std::fs::write(home.join(channel.file), text).unwrap();
}

#[test]
fn an_offer_that_a_channel_held_back_is_whole_again_when_the_settings_leave_that_channel_and_no_program_is_started() {
    let (dir, home) = (folder("channel-program"), folder("channel-home"));
    let program = claude(&dir, "2.1.2");
    let trailing = VendorId::Claude.spec().update_channel().expect("Claude Code has a channel that trails its feed").word;
    // The pass was made while the settings named the channel that trails: it has what runs, and the feed names a newer version that no press would bring.
    follow(&home, Some(trailing));
    let mut record = kept("2.1.2", "2.1.9", Some(&program));
    record.agents_ways.push("claude own 2.1.2".into());
    assert_eq!((offers(&record), super::agents::held(&record).len()), (0, 1), "the channel has 2.1.2, which runs: nothing is offered, and the page says what the channel has");
    let never = |_: VendorId, _: &Path| -> Result<String, String> { panic!("no program is started for a change of the settings") };
    let at_home = |_: &VendorSpec| home.clone();
    let dirs = std::slice::from_ref(&dir);
    assert!(reread_in(&record, dirs, &[], Duration::ZERO, never, at_home).is_empty(), "the settings still name the channel: nothing moved");
    // The person leaves it while the window is open: the key says the other channel, or is taken away.
    for left in [Some("latest"), None] {
        follow(&home, left);
        let found = reread_in(&record, dirs, &[], Duration::ZERO, never, at_home);
        assert_eq!(found.len(), 1, "{left:?}: {found:?}");
        assert!(found[0].channel_left && found[0].installed == "2.1.2", "{left:?}: {found:?}");
        let after = apply(record.clone(), &found);
        assert_eq!(after.way_of("claude"), (Came::Own, None), "{left:?}: the limit of the channel that it has left is gone");
        assert_eq!((offers(&after), super::agents::held(&after).len()), (1, 0), "{left:?}: 2.1.9 is out and nothing holds it back now");
        assert_eq!((after.agents[0].installed.as_str(), after.file_of("claude")), ("2.1.2", record.file_of("claude")), "the version and the file are the ones that were kept");
        assert!(reread_in(&after, dirs, &[], Duration::ZERO, never, at_home).is_empty(), "with the record mended there is nothing more to find");
    }
}

#[test]
fn a_settings_file_that_cannot_be_read_once_leaves_the_limit_where_it_is_and_only_a_whole_read_of_another_channel_lets_it_go() {
    let (dir, home) = (folder("channel-torn-program"), folder("channel-torn-home"));
    let program = claude(&dir, "2.1.2");
    let channel = VendorId::Claude.spec().update_channel().expect("Claude Code has a channel that trails its feed");
    follow(&home, Some(channel.word));
    let mut record = kept("2.1.2", "2.1.9", Some(&program));
    record.agents_ways.push("claude own 2.1.2".into());
    let never = |_: VendorId, _: &Path| -> Result<String, String> { panic!("no program is started for a change of the settings") };
    let at_home = |_: &VendorSpec| home.clone();
    let dirs = std::slice::from_ref(&dir);
    // The agent is writing its settings at the moment of the look: the file is empty, or cut short. That is no word of the channel, and the limit that its newest put on the offer stays.
    for torn in [String::new(), format!("{{\"{}\": \"sta", channel.key)] {
        std::fs::write(home.join(channel.file), &torn).unwrap();
        assert!(reread_in(&record, dirs, &[], Duration::ZERO, never, at_home).is_empty(), "{torn:?}: a file that cannot be read says nothing, and the limit stays");
    }
    assert_eq!(super::agents::held(&record).len(), 1, "the page still says what the channel has");
    // The next look reads the file whole, and it names the channel still.
    follow(&home, Some(channel.word));
    assert!(reread_in(&record, dirs, &[], Duration::ZERO, never, at_home).is_empty(), "a whole read that names the channel moves nothing");
    // A whole read that names another channel is the one that lets the limit go.
    follow(&home, Some("latest"));
    let found = reread_in(&record, dirs, &[], Duration::ZERO, never, at_home);
    assert!(found.len() == 1 && found[0].channel_left, "{found:?}");
    assert_eq!(apply(record, &found).way_of("claude"), (Came::Own, None), "the limit of the channel that it has left is gone");
}

#[test]
fn a_limit_that_is_not_a_channels_and_a_channel_that_is_joined_are_left_to_the_pass_of_the_day() {
    let (dir, home) = (folder("channel-bounds-program"), folder("channel-bounds-home"));
    let program = claude(&dir, "2.1.2");
    let trailing = VendorId::Claude.spec().update_channel().expect("Claude Code has a channel that trails its feed").word;
    let never = |_: VendorId, _: &Path| -> Result<String, String> { panic!("no program is started for a change of the settings") };
    let at_home = |_: &VendorSpec| home.clone();
    let dirs = std::slice::from_ref(&dir);
    // A copy that npm brought is held to what npm has, whatever the settings say.
    follow(&home, Some("latest"));
    let mut by_npm = kept("2.1.2", "2.1.9", Some(&program));
    by_npm.agents_ways.push("claude npm 2.1.4".into());
    assert!(reread_in(&by_npm, dirs, &[], Duration::ZERO, never, at_home).is_empty(), "the limit is npm's, and no channel put it there");
    // A person who joins the channel that trails has no limit kept: what that channel has is the page's to say, which the pass of the day asks and this does not.
    follow(&home, Some(trailing));
    let plain = kept("2.1.2", "2.1.9", Some(&program));
    assert!(reread_in(&plain, dirs, &[], Duration::ZERO, never, at_home).is_empty(), "no feed is asked here, so nothing is found for a channel that was joined");
    assert_eq!(offers(&plain), 1);
}

#[test]
fn dropping_a_limit_keeps_the_way_and_the_place_of_its_entry_and_leaves_the_other_agents_alone() {
    let mut record = Record { agents_ways: vec!["codex brew".into(), "claude own 2.1.4".into(), "gemini npm 1.0.0".into()], ..Record::default() };
    record.drop_limit("claude");
    assert_eq!(record.agents_ways, ["codex brew", "gemini npm 1.0.0"], "a copy of the agent's own installer that nothing holds back has no entry");
    record.drop_limit("gemini");
    assert_eq!(record.agents_ways, ["codex brew", "gemini npm"], "the way of a copy that npm brought stays");
    for key in ["gemini", "codex", "nobody"] {
        record.drop_limit(key);
    }
    assert_eq!(record.agents_ways, ["codex brew", "gemini npm"], "where no limit is kept nothing changes");
}

#[test]
fn a_daily_pass_retries_a_different_copy_but_respects_the_same_copy() {
    let dir = folder("daily-copy");
    let old = claude(&dir.join("old"), "2.1.2");
    let new = claude(&dir.join("new"), "2.1.2");
    let mut record = kept("2.1.2", "2.1.9", Some(&old));
    record.stick("claude", "2.1.9");
    record.by_hand("claude", "2.1.9");
    let same = learn_files(record, &[(VendorId::Claude, Stamp::of(&old))]);
    assert!(same.is_stuck("claude", "2.1.9") && same.is_by_hand("claude", "2.1.9"));
    let moved = learn_files(same, &[(VendorId::Claude, Stamp::of(&new))]);
    assert!(!moved.is_stuck("claude", "2.1.9") && !moved.is_by_hand("claude", "2.1.9"));
}

#[test]
fn a_replaced_launcher_discards_the_pending_read_and_can_be_read_again() {
    let dir = folder("pending");
    let program = claude(&dir, "2.1.2");
    let record = kept("2.1.0", "2.1.9", None);
    let dirs = [dir.clone()];
    let pending = reread_by(&record, &dirs, &[], Duration::ZERO, |_, _| Ok("2.1.2".into()));
    assert_eq!(pending.len(), 1);
    std::fs::write(&program, "#!/bin/sh\necho 2.1.100\n").unwrap();
    assert_eq!(apply(record.clone(), &pending), record);
    let retry = reread_by(&record, &dirs, &[], Duration::ZERO, |_, path| {
        assert_eq!(path, program);
        Ok("2.1.100".into())
    });
    assert_eq!(apply(record, &retry).agents[0].installed, "2.1.100");
}

#[test]
fn an_unchanged_launcher_can_recover_an_offer_without_losing_a_failed_read() {
    let dir = folder("stable-launcher");
    let program = dir.join("claude");
    stage::executable(&program, "#!/bin/sh\nexit 1\n");
    let mut record = kept("2.7.3", "2.8.0", Some(&program));
    record.stick("claude", "2.8.0");
    let scan = |saved: &Record, result: Result<String, String>| {
        let mut snapshot = saved.clone();
        snapshot.recheck_offers();
        let found = reread_by(&snapshot, std::slice::from_ref(&dir), &[], Duration::ZERO, |_, path| {
            assert_eq!(path, program);
            result.clone()
        });
        apply(saved.clone(), &found)
    };
    assert_eq!(scan(&record, Err("denied".into())), record);
    let partial = scan(&record, Ok("2.7.5".into()));
    assert_eq!(offers(&partial), 1);
    let current = scan(&partial, Ok("2.8.0".into()));
    assert_eq!(offers(&current), 0);
    assert_eq!(scan(&current, Ok("2.7.3".into())), current);
}
