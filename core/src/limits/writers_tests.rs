//! Two windows keep the same files in the `usage` folder: what the agents that are asked told (`limits-last.json`, `last::keep`) and what Claude Code told (`claude-limits.json`, `save_claude_as`). A window that
//! was in the back, an answer that was in flight when the account was switched, a clock that stepped, a write that stopped and a file that was taken away in the middle must leave the newest reading of each agent
//! of the login in use, and nothing of another login. Every test has a folder of its own and a clock that it says; nothing asks a program or an account, and the readings and the files are made up. The moment
//! in the middle of a keeping is made by a hook of the test's own thread (`in_the_gap`), which stands for another program of the computer writing then.

use super::*;
use crate::atomic_file::kit::{self, DISK_FULL, WRITE_CUT, WriteCut};
use std::cell::Cell;
use std::rc::Rc;

const NOW: i64 = 1_790_000_000;
const THREE_DAYS: i64 = 3 * 86_400;
const LAST: &str = "limits-last.json";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-writers-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn window(used: f32, resets_in: i64) -> Option<Window> {
    Some(Window { used, resets_at: NOW + resets_in })
}

/// What an agent told `ago` seconds before `NOW`: the 5 hours reset in three, the week in three days.
fn told(five: f32, week: f32, ago: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(five, 3 * 3600), week: window(week, THREE_DAYS), month: None, seen_at: NOW - ago, plan: None }
}

/// The logins of every agent, all of one name: what a test says of who is in use.
fn on(login: &str) -> Logins {
    at_hand::TELLERS.iter().fold(Logins::none(), |logins, teller| logins.with(teller.product.name(), login))
}

/// The 5 hours that `shown` says the agent of this name has used.
fn five(shown: &Shown, name: &str) -> Option<f32> {
    shown.of(name)?.five_hour.map(|window| window.used)
}

/// The names of what a folder holds, in order: a piece of a write that was left shows here.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// Leaves `step` for the moment between the reading and the writing of the next keeping on this thread.
fn in_the_gap_do(step: impl FnOnce() + 'static) {
    IN_THE_GAP.with(|gap| *gap.borrow_mut() = Some(Box::new(step)));
}

/// What the adapter tells of the 5 hours at `at`: it tells one window at a time.
fn claude_five(used: f32, at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(used, 2 * 3600), week: None, month: None, seen_at: at, plan: None }
}

/// What the adapter tells of the week at `at`.
fn claude_week(used: f32, at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: None, week: window(used, THREE_DAYS), month: None, seen_at: at, plan: None }
}

/// The 5 hours and the week of what the shared folder holds, as the chip reads them at `at`.
fn chip(usage: &Path, at: i64) -> Option<(Option<Window>, Option<Window>)> {
    read_claude(usage, at).map(|kept| (kept.five_hour, kept.week))
}

#[test]
fn a_window_that_was_in_the_back_does_not_take_back_what_another_kept_and_leaves_what_only_that_one_has() {
    let none = Logins::none();
    // The window in front asked Codex a minute ago and omp ten minutes ago. The person turns to the window that was in the back, which asked Codex an hour ago and Antigravity just now.
    let front = Shown { codex: Some(told(60.0, 15.0, 60)), omp: Some(told(75.0, 5.0, 600)), ..Shown::default() };
    let back = Shown { codex: Some(told(40.0, 12.0, 3600)), antigravity: Some(told(10.0, 1.0, 30)), ..Shown::default() };
    let usage = folder("behind");
    last::keep_at(&usage, &front, &none, NOW).unwrap();
    last::keep_at(&usage, &back, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!(five(&kept, "Codex"), Some(60.0), "what was told a minute ago stays over what was told an hour ago");
    assert_eq!(five(&kept, "omp"), Some(75.0), "what the window in the back did not tell stays");
    assert_eq!(five(&kept, "Antigravity"), Some(10.0), "and what only it told is added");
    // The other way round it is the same file: the order of the writes does not matter, the newest of each agent does.
    let other = folder("behind-swapped");
    last::keep_at(&other, &back, &none, NOW).unwrap();
    last::keep_at(&other, &front, &none, NOW).unwrap();
    assert_eq!(last::kept(&other, NOW, &none), kept);
    let _ = fs::remove_dir_all(&usage);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn an_older_reading_that_comes_late_changes_nothing_and_a_later_one_takes_the_place() {
    let usage = folder("later");
    let none = Logins::none();
    let codex = |used: f32, ago: i64| Shown { codex: Some(told(used, 12.0, ago)), ..Shown::default() };
    let kept = || five(&last::kept(&usage, NOW, &none), "Codex");
    last::keep_at(&usage, &codex(40.0, 600), &none, NOW).unwrap();
    last::keep_at(&usage, &codex(45.0, 60), &none, NOW).unwrap();
    assert_eq!(kept(), Some(45.0), "a later reading takes the place");
    last::keep_at(&usage, &codex(41.0, 300), &none, NOW).unwrap();
    assert_eq!(kept(), Some(45.0), "a delayed refresh of numbers that are older than what is kept changes nothing");
    last::keep_at(&usage, &codex(46.0, 60), &none, NOW).unwrap();
    assert_eq!(kept(), Some(46.0), "what was told in the same second is taken from the one that writes last");
    last::keep_at(&usage, &codex(50.0, 5), &none, NOW).unwrap();
    assert_eq!(kept(), Some(50.0), "and a valid refresh that comes after the delayed one moves on");
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_reading_with_no_window_left_is_not_put_in_the_place_of_one_that_has_one_and_is_not_kept_over_it_either() {
    let none = Logins::none();
    // What an agent told `ago` seconds before `NOW`, with a 5 hours that reset `resets_in` seconds from `NOW` (before it, where that is below nought).
    let at = |ago: i64, resets_in: i64, used: f32| {
        Shown { codex: Some(Limits { pools: Vec::new(), five_hour: window(used, resets_in), week: None, month: None, seen_at: NOW - ago, plan: None }), ..Shown::default() }
    };
    // Later, but its only window was over: it says nothing that can be shown, and what stays is what can.
    let usage = folder("over");
    last::keep_at(&usage, &at(600, 3600, 40.0), &none, NOW).unwrap();
    last::keep_at(&usage, &at(60, -30, 99.0), &none, NOW).unwrap();
    assert_eq!(five(&last::kept(&usage, NOW, &none), "Codex"), Some(40.0));
    // And what a file holds that is over does not turn away a reading that is older and is not.
    let kept_over = folder("over-kept");
    last::keep_at(&kept_over, &at(60, -30, 99.0), &none, NOW).unwrap();
    last::keep_at(&kept_over, &at(600, 3600, 40.0), &none, NOW).unwrap();
    assert_eq!(five(&last::kept(&kept_over, NOW, &none), "Codex"), Some(40.0));
    let _ = fs::remove_dir_all(&usage);
    let _ = fs::remove_dir_all(&kept_over);
}

#[test]
fn what_a_newer_build_wrote_into_the_file_stays_word_for_word() {
    let usage = folder("words");
    let codex = Product::Codex.key();
    let mut file = serde_json::Map::new();
    file.insert("note".to_string(), json!("from a newer build"));
    file.insert("future".to_string(), json!({ "seen_at": NOW - 5, "rate_limits": {}, "extra": [1, 2] }));
    file.insert(
        codex.to_string(),
        json!({ "seen_at": NOW - 10, "extra": true, "rate_limits": { "five_hour": { "used_percentage": 61.5, "resets_at": NOW + 3600 } } }),
    );
    let newer = Value::Object(file).to_string();
    fs::write(usage.join(LAST), &newer).unwrap();
    // This window told Codex earlier than the file says, and omp, which the file lacks.
    let shown = Shown { codex: Some(told(40.0, 12.0, 100)), omp: Some(told(75.0, 5.0, 100)), ..Shown::default() };
    last::keep_at(&usage, &shown, &Logins::none(), NOW).unwrap();
    let read = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let (before, after) = (read(&newer), read(&fs::read_to_string(usage.join(LAST)).unwrap()));
    assert_eq!(after["note"], before["note"], "a word of the newer build");
    assert_eq!(after["future"], before["future"], "an agent that this build does not know");
    assert_eq!(after[codex], before[codex], "an entry that is later is not written again, and what this build does not know in it stays");
    assert_eq!(five(&last::kept(&usage, NOW, &Logins::none()), "omp"), Some(75.0), "and what the file lacked is added");
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_feed_that_was_seeded_before_another_window_kept_newer_numbers_does_not_put_its_own_back() {
    let usage = folder("seeded");
    let none = Logins::none();
    last::keep_at(&usage, &Shown { codex: Some(told(40.0, 12.0, 600)), omp: Some(told(70.0, 4.0, 600)), ..Shown::default() }, &none, NOW).unwrap();
    // This window starts from what was kept; then another window asks Codex and keeps the answer.
    let feed = Mutex::new(Feed::empty());
    seed(&feed, &usage, NOW, &none);
    last::keep_at(&usage, &Shown { codex: Some(told(55.0, 14.0, 20)), ..Shown::default() }, &none, NOW).unwrap();
    // The next look of this window keeps what its feed holds, which is what it began with: older than what the other kept.
    let held = lock(&feed).shown.clone();
    assert_eq!(five(&held, "Codex"), Some(40.0));
    last::keep_at(&usage, &held, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!((five(&kept, "Codex"), five(&kept, "omp")), (Some(55.0), Some(70.0)), "the numbers that are newer stay, and the others are as they were");
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn an_answer_that_was_in_flight_when_the_account_was_switched_is_not_kept_beside_what_the_new_account_told() {
    let usage = folder("in-flight");
    let (work, team) = (on("work"), on("team"));
    // This window read on `work` and has not written yet. In another window the person switched to `team`, which told its own numbers, with a reset of its own, and kept them.
    let in_flight = Shown { codex: Some(told(80.0, 40.0, 5)), omp: Some(told(70.0, 30.0, 5)), ..Shown::default() };
    let team_told = Limits { five_hour: window(10.0, 3600), ..told(10.0, 5.0, 20) };
    last::keep_at(&usage, &Shown { codex: Some(team_told), ..Shown::default() }, &team, NOW).unwrap();
    // The write of this window finds the store on `team`: none of what it read on `work` is kept.
    let to_keep = last::unmoved(&in_flight, &work, &team);
    assert_eq!(to_keep, Shown::default(), "every agent has moved");
    last::keep_at(&usage, &to_keep, &work, NOW).unwrap();
    let on_team = last::kept(&usage, NOW, &team);
    assert_eq!(on_team.codex.as_ref().map(|codex| codex.five_hour), Some(window(10.0, 3600)), "team's numbers stand, with team's reset and not the 5 hours of work's");
    assert_eq!(on_team.omp, None, "and no omp of work's is kept under team's name");
    assert_eq!(last::kept(&usage, NOW, &work), Shown::default(), "nothing of team's is work's");
    // A login that did not move keeps its numbers, and where only one agent moved the others are kept.
    assert_eq!(last::unmoved(&in_flight, &work, &work), in_flight);
    let codex_moved = work.clone().with(Product::Codex.name(), "team");
    assert_eq!(last::unmoved(&in_flight, &work, &codex_moved), Shown { omp: in_flight.omp.clone(), ..Shown::default() });
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn the_login_in_use_takes_the_place_of_what_another_login_kept_though_that_was_told_later() {
    let usage = folder("other-login");
    let codex = |used: f32, ago: i64| Shown { codex: Some(told(used, 5.0, ago)), ..Shown::default() };
    let at = |logins: &Logins| last::kept(&usage, NOW, logins).codex.map(|codex| codex.five_hour.map(|window| window.used));
    last::keep_at(&usage, &codex(80.0, 10), &on("work"), NOW).unwrap();
    last::keep_at(&usage, &codex(10.0, 300), &on("team"), NOW).unwrap();
    assert_eq!((at(&on("team")), at(&on("work"))), (Some(Some(10.0)), None), "the account in use is not turned away by the one that was left, and work's numbers are not team's");
    // The account that was in use was taken away from the store and the person is on their own login again, which tells: no account has the numbers that the removed one told.
    last::keep_at(&usage, &codex(30.0, 600), &on(OWN_LOGIN), NOW).unwrap();
    assert_eq!((at(&on(OWN_LOGIN)), at(&on("team")), at(&on("work"))), (Some(Some(30.0)), None, None));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_writer_that_knows_no_login_is_taken_for_the_login_of_the_file_and_names_none_in_what_it_puts_there() {
    let usage = folder("unknown");
    let codex = |used: f32, ago: i64| Shown { codex: Some(told(used, 5.0, ago)), ..Shown::default() };
    last::keep_at(&usage, &codex(80.0, 10), &on("work"), NOW).unwrap();
    // Older than what is kept: the file stays work's.
    last::keep_at(&usage, &codex(10.0, 100), &Logins::none(), NOW).unwrap();
    assert_eq!(five(&last::kept(&usage, NOW, &on("work")), "Codex"), Some(80.0));
    // Later: it takes the place, and says no login, so that only the person's own login takes it, as before logins were named, and work does not.
    last::keep_at(&usage, &codex(20.0, 1), &Logins::none(), NOW).unwrap();
    assert_eq!(last::kept(&usage, NOW, &on("work")), Shown::default());
    assert_eq!(five(&last::kept(&usage, NOW, &on(OWN_LOGIN)), "Codex"), Some(20.0));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_clock_that_stepped_leaves_no_numbers_standing_over_what_the_clock_tells_next() {
    let none = Logins::none();
    let two_hours = 2 * 3600;
    let codex = |used: f32, seen_at: i64| Shown { codex: Some(Limits { seen_at, ..told(used, 12.0, 0) }), ..Shown::default() };
    // Back by two hours: what was told before the step is in the future, and what the clock tells now takes its place.
    let usage = folder("clock-back");
    last::keep_at(&usage, &codex(40.0, NOW), &none, NOW).unwrap();
    last::keep_at(&usage, &codex(45.0, NOW - two_hours - 10), &none, NOW - two_hours).unwrap();
    assert_eq!(five(&last::kept(&usage, NOW - two_hours, &none), "Codex"), Some(45.0));
    // A clock that is a minute behind another window's: that window's reading is later and it stays.
    let near = folder("clock-near");
    last::keep_at(&near, &codex(40.0, NOW), &none, NOW).unwrap();
    last::keep_at(&near, &codex(45.0, NOW - 65), &none, NOW - 60).unwrap();
    assert_eq!(five(&last::kept(&near, NOW, &none), "Codex"), Some(40.0));
    // Two readings that were both told before the step keep the order that the clock gave them.
    let both = folder("clock-both");
    last::keep_at(&both, &codex(40.0, NOW + 30), &none, NOW - two_hours).unwrap();
    last::keep_at(&both, &codex(45.0, NOW), &none, NOW - two_hours).unwrap();
    assert_eq!(five(&last::kept(&both, NOW - two_hours, &none), "Codex"), Some(40.0));
    // Forward by eight days: every reset of what was kept is over, and what is told then is read with its own reset and none of the old windows.
    let forward = folder("clock-forward");
    last::keep_at(&forward, &codex(40.0, NOW), &none, NOW).unwrap();
    let later = NOW + 8 * 86_400;
    let fresh = Limits { pools: Vec::new(), five_hour: Some(Window { used: 3.0, resets_at: later + 3 * 3600 }), week: Some(Window { used: 1.0, resets_at: later + THREE_DAYS }), month: None, seen_at: later - 5, plan: None };
    assert_eq!(last::kept(&forward, later, &none), Shown::default(), "nothing of what was kept is left to show");
    last::keep_at(&forward, &Shown { codex: Some(fresh.clone()), ..Shown::default() }, &none, later).unwrap();
    assert_eq!(last::kept(&forward, later, &none).codex, Some(fresh));
    for dir in [usage, near, both, forward] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn a_write_that_stops_before_the_file_takes_its_place_leaves_the_file_as_it_was_and_the_next_reading_is_kept() {
    let none = Logins::none();
    for stop in ["the system refuses the last step", "the disk is full"] {
        let usage = folder("stopped");
        let file = usage.join(LAST);
        last::keep_at(&usage, &Shown { codex: Some(told(40.0, 12.0, 600)), ..Shown::default() }, &none, NOW).unwrap();
        let before = fs::read(&file).unwrap();
        let later = Shown { codex: Some(told(50.0, 13.0, 60)), omp: Some(told(75.0, 5.0, 60)), ..Shown::default() };
        if stop == "the disk is full" {
            WRITE_CUT.with(|cut| cut.set(Some(WriteCut { skip: 0, kept: 9, code: DISK_FULL })));
        } else {
            kit::fail_next_rename(libc::EXDEV);
        }
        assert!(last::keep_at(&usage, &later, &none, NOW).is_err(), "{stop}: the writer says so");
        assert_eq!(fs::read(&file).unwrap(), before, "{stop}: the file is as it was, whole");
        assert_eq!(names(&usage), [LAST], "{stop}: no piece of the write is left");
        assert_eq!(five(&last::kept(&usage, NOW, &none), "Codex"), Some(40.0), "{stop}: and it reads as it did");
        last::keep_at(&usage, &later, &none, NOW).unwrap();
        let kept = last::kept(&usage, NOW, &none);
        assert_eq!((five(&kept, "Codex"), five(&kept, "omp")), (Some(50.0), Some(75.0)), "{stop}: a valid reading that comes after is kept");
        let _ = fs::remove_dir_all(&usage);
    }
}

#[cfg(unix)]
#[test]
fn both_files_stay_for_the_person_alone_when_they_are_kept_again_by_a_merge_and_when_they_were_wider_before() {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = |file: &Path| fs::metadata(file).unwrap().permissions().mode() & 0o777;
    let usage = folder("mode");
    let none = Logins::none();
    let (last_file, claude_file) = (usage.join(LAST), usage.join(CLAUDE_FILE));
    for file in [&last_file, &claude_file] {
        fs::write(file, "{}").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o644)).unwrap();
    }
    last::keep_at(&usage, &Shown { codex: Some(told(40.0, 12.0, 600)), ..Shown::default() }, &none, NOW).unwrap();
    save_claude_as(&usage, &claude_five(30.0, NOW), Some("work"), NOW).unwrap();
    assert_eq!((mode(&last_file), mode(&claude_file)), (0o600, 0o600), "a file that was wider is for the person alone once it is kept");
    last::keep_at(&usage, &Shown { codex: Some(told(50.0, 12.0, 60)), omp: Some(told(75.0, 5.0, 60)), ..Shown::default() }, &none, NOW).unwrap();
    save_claude_as(&usage, &claude_week(10.0, NOW + 5), Some("work"), NOW + 5).unwrap();
    assert_eq!((mode(&last_file), mode(&claude_file)), (0o600, 0o600), "and a keeping that merges what was there does not widen it");
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn threads_of_this_program_that_keep_at_once_lose_none_of_what_they_keep() {
    let none = Logins::none();
    let who = ["Codex", "Antigravity", "Cursor Agent", "Grok", "omp"];
    for round in 0..40 {
        let usage = folder("threads-last");
        let start = std::sync::Barrier::new(who.len());
        std::thread::scope(|scope| {
            for (n, name) in who.into_iter().enumerate() {
                let (usage, start, none) = (&usage, &start, &none);
                scope.spawn(move || {
                    let mut shown = Shown::default();
                    shown.put(name, told(10.0 + n as f32, 1.0, 5));
                    start.wait();
                    last::keep_at(usage, &shown, none, NOW).unwrap();
                });
            }
        });
        let kept = last::kept(&usage, NOW, &none);
        for (n, name) in who.into_iter().enumerate() {
            assert_eq!(five(&kept, name), Some(10.0 + n as f32), "round {round}: what {name} kept");
        }
        let _ = fs::remove_dir_all(&usage);
    }
}

#[test]
fn threads_of_this_program_that_keep_the_file_of_claude_code_at_once_lose_neither_window() {
    for round in 0..40 {
        let usage = folder("threads-claude");
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                save_claude_as(&usage, &claude_five(30.0, NOW), Some("work"), NOW).unwrap();
            });
            scope.spawn(|| {
                start.wait();
                save_claude_as(&usage, &claude_week(10.0, NOW), Some("work"), NOW).unwrap();
            });
        });
        assert_eq!(chip(&usage, NOW + 1), Some((window(30.0, 2 * 3600), window(10.0, THREE_DAYS))), "round {round}");
        let _ = fs::remove_dir_all(&usage);
    }
}

#[test]
fn the_piece_of_a_write_that_was_killed_is_no_file_to_a_reader_and_the_next_keeping_takes_it_away() {
    let usage = folder("killed");
    let none = Logins::none();
    // What a process leaves when it is killed in the middle of its write: a piece beside the file, with the number of a process that is gone.
    fs::write(usage.join(format!("{LAST}.2000000000-1.part")), r#"{"codex": {"seen_at": 17"#).unwrap();
    assert_eq!(last::kept(&usage, NOW, &none), Shown::default(), "a piece is not the file");
    last::keep_at(&usage, &Shown { codex: Some(told(40.0, 12.0, 60)), ..Shown::default() }, &none, NOW).unwrap();
    assert_eq!(names(&usage), [LAST], "the piece of the process that is gone was taken away, and the file is whole");
    assert_eq!(five(&last::kept(&usage, NOW, &none), "Codex"), Some(40.0));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_file_or_a_folder_that_is_taken_away_in_the_middle_of_a_keeping_is_made_again_whole() {
    let usage = folder("taken-away");
    let none = Logins::none();
    last::keep_at(&usage, &Shown { codex: Some(told(40.0, 12.0, 600)), ..Shown::default() }, &none, NOW).unwrap();
    let file = usage.join(LAST);
    // The file is deleted between the reading and the writing: what was read is written, whole.
    in_the_gap_do(move || fs::remove_file(&file).unwrap());
    last::keep_at(&usage, &Shown { codex: Some(told(50.0, 13.0, 60)), omp: Some(told(75.0, 5.0, 60)), ..Shown::default() }, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!((five(&kept, "Codex"), five(&kept, "omp"), names(&usage)), (Some(50.0), Some(75.0), vec![LAST.to_string()]));
    // The folder is taken away as well: it is made again.
    let folder = usage.clone();
    in_the_gap_do(move || fs::remove_dir_all(&folder).unwrap());
    last::keep_at(&usage, &Shown { codex: Some(told(60.0, 14.0, 5)), ..Shown::default() }, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!((five(&kept, "Codex"), five(&kept, "omp"), names(&usage)), (Some(60.0), Some(75.0), vec![LAST.to_string()]));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_file_that_is_not_what_was_written_is_put_right_and_what_in_it_can_still_be_read_stays() {
    let usage = folder("garbage");
    let none = Logins::none();
    let file = usage.join(LAST);
    let codex = Shown { codex: Some(told(50.0, 13.0, 60)), ..Shown::default() };
    for text in ["", "{ not json", "[1, 2]", "null", "5"] {
        fs::write(&file, text).unwrap();
        last::keep_at(&usage, &codex, &none, NOW).unwrap();
        assert_eq!(five(&last::kept(&usage, NOW, &none), "Codex"), Some(50.0), "{text:?}");
    }
    // An entry that cannot be read does not turn a reading away, and the entry of another agent beside it stays.
    let mut odd = serde_json::Map::new();
    odd.insert(Product::Codex.key().to_string(), json!({ "seen_at": "today", "rate_limits": 5 }));
    odd.insert(
        Product::Omp.key().to_string(),
        json!({ "seen_at": NOW - 30, "rate_limits": { "five_hour": { "used_percentage": 75, "resets_at": NOW + 3600 } } }),
    );
    let odd = Value::Object(odd).to_string();
    fs::write(&file, odd).unwrap();
    last::keep_at(&usage, &codex, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!((five(&kept, "Codex"), five(&kept, "omp")), (Some(50.0), Some(75.0)));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn the_keeping_of_this_program_is_one_step_and_a_second_program_that_writes_in_the_middle_loses_one_reading_that_the_next_keeping_restores() {
    let usage = folder("gap");
    let none = Logins::none();
    // The turn is held from the reading to the writing, so no other thread of this program comes in between.
    let held = Rc::new(Cell::new(None));
    let seen = held.clone();
    in_the_gap_do(move || seen.set(Some(writing_is_held())));
    last::keep_at(&usage, &Shown { codex: Some(told(40.0, 12.0, 600)), ..Shown::default() }, &none, NOW).unwrap();
    assert_eq!(held.get(), Some(true), "the turn is held in the middle of the keeping");
    // Another program of the computer (a window of another process) keeps omp in the middle of the next keeping of this one. No turn of this program is seen by it, the file was read before and is replaced
    // after, so what it kept is lost this once. This is the limit of what is done: it is a reading, and the next look of the window that has it keeps it again.
    let other = Shown { omp: Some(told(75.0, 5.0, 30)), ..Shown::default() };
    let there = usage.clone();
    in_the_gap_do(move || last::keep_unlocked(&there, &other, &Logins::none(), NOW).unwrap());
    last::keep_at(&usage, &Shown { codex: Some(told(50.0, 13.0, 60)), ..Shown::default() }, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!((five(&kept, "Codex"), five(&kept, "omp")), (Some(50.0), None), "the file is whole and holds this program's keeping; the other's omp was put back");
    last::keep_at(&usage, &Shown { omp: Some(told(75.0, 5.0, 30)), ..Shown::default() }, &none, NOW).unwrap();
    let kept = last::kept(&usage, NOW, &none);
    assert_eq!((five(&kept, "Codex"), five(&kept, "omp")), (Some(50.0), Some(75.0)), "the next keeping of it restores both");
    let _ = fs::remove_dir_all(&usage);
}

/// Whether the turn is held by a writer: asked from the middle of a keeping, it is the keeping itself that holds it. A turn that a thread that panicked left (poisoned, and free) is not held.
fn writing_is_held() -> bool {
    matches!(WRITING.try_lock(), Err(std::sync::TryLockError::WouldBlock))
}

#[test]
fn the_reading_and_the_writing_of_the_file_of_claude_code_are_one_step_among_the_threads_of_this_program() {
    let usage = folder("claude-turn");
    let held = Rc::new(Cell::new(None));
    let seen = held.clone();
    in_the_gap_do(move || seen.set(Some(writing_is_held())));
    save_claude_as(&usage, &claude_five(30.0, NOW), Some("work"), NOW).unwrap();
    assert_eq!(held.get(), Some(true), "the turn is held in the middle of the keeping");
    // A thread that panicked with the turn leaves no half of a file (a file is replaced whole or not at all), so the keeping goes on for the others.
    let _ = std::thread::spawn(|| {
        let _turn = writing();
        panic!("a writer that panics with the turn");
    })
    .join();
    save_claude_as(&usage, &claude_week(10.0, NOW + 5), Some("work"), NOW + 5).unwrap();
    assert_eq!(chip(&usage, NOW + 5), Some((window(30.0, 2 * 3600), window(10.0, THREE_DAYS))));
    // The turn is the program's alone: the tests that run beside this one are not to find it marked.
    WRITING.clear_poison();
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_report_that_another_program_keeps_in_the_middle_of_a_keeping_of_claude_codes_file_is_lost_and_the_next_report_restores_it() {
    let usage = folder("claude-gap");
    // The status line command of one run tells the 5 hours. In the middle of it another program of the computer (the engine of a Thread in another window) keeps the week of the same account: no turn of
    // this program is seen by it, the file was read before and is replaced after. This is the limit of what is done, and the next report of the week keeps it again.
    let there = usage.clone();
    in_the_gap_do(move || save_claude_unlocked(&there, &claude_week(10.0, NOW + 1), Some("work"), NOW + 1).unwrap());
    save_claude_as(&usage, &claude_five(30.0, NOW), Some("work"), NOW).unwrap();
    assert_eq!(chip(&usage, NOW + 2), Some((window(30.0, 2 * 3600), None)), "the file is whole and says the account that told last; the week of the other program was put back");
    save_claude_as(&usage, &claude_week(10.0, NOW + 3), Some("work"), NOW + 3).unwrap();
    assert_eq!(chip(&usage, NOW + 3), Some((window(30.0, 2 * 3600), window(10.0, THREE_DAYS))), "the next report of the week restores it");
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_write_of_the_file_of_claude_code_that_stops_leaves_the_file_as_it_was_and_the_next_report_is_kept() {
    let usage = folder("claude-stopped");
    save_claude_as(&usage, &claude_five(30.0, NOW), Some("work"), NOW).unwrap();
    let before = fs::read(usage.join(CLAUDE_FILE)).unwrap();
    kit::fail_next_rename(libc::EXDEV);
    assert!(save_claude_as(&usage, &claude_week(10.0, NOW + 5), Some("work"), NOW + 5).is_err(), "the writer says so");
    assert_eq!(fs::read(usage.join(CLAUDE_FILE)).unwrap(), before, "the file is as it was, whole");
    assert_eq!(names(&usage), [CLAUDE_FILE], "no piece of the write is left");
    save_claude_as(&usage, &claude_week(10.0, NOW + 9), Some("work"), NOW + 9).unwrap();
    assert_eq!(chip(&usage, NOW + 9), Some((window(30.0, 2 * 3600), window(10.0, THREE_DAYS))), "a valid report that comes after is kept with what was there");
    let _ = fs::remove_dir_all(&usage);
}
