//! A read that comes back late, an answer that is older than the one the feed has, and the file of Claude Code that is read whole each time: which reading the feed holds says which window presses, so
//! a reading that is not the latest must never move it, and the windows of two readings are never put together. Every test has a feed and a folder of its own (`FEED` and the person's own folder are
//! never touched), and the readings are made up, with times that the test sets.

use super::*;

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-race-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn window(used: f32, resets_in: i64) -> Option<Window> {
    Some(Window { used, resets_at: NOW + resets_in })
}

/// What an agent told `ago` seconds before `NOW`: the 5 hours reset in three, the week in three days.
fn told(five: f32, week: f32, ago: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(five, 3 * 3600), week: window(week, 3 * 86_400), month: None, seen_at: NOW - ago, plan: None }
}

fn empty_feed() -> Mutex<Feed> {
    Mutex::new(Feed::empty())
}

/// The period and the whole figure that press in what the feed says of Codex at `NOW`.
fn pressing(shown: &Shown) -> Option<(Period, u32)> {
    said(shown.codex.as_ref()?, NOW, 0)?.pressing().map(|share| (share.period, share.part.percent))
}

#[test]
fn a_read_that_comes_back_late_with_an_older_answer_does_not_move_the_window_that_presses() {
    let feed = empty_feed();
    // The feed has what Codex said twenty seconds ago: the 5 hours press.
    lock(&feed).shown.codex = Some(told(78.0, 41.0, 20));
    // A read that began before it comes back with what the files said five minutes ago, in which the week would press.
    let found = poll_in(&feed, true, || Shown { codex: Some(told(10.0, 55.0, 300)), ..Shown::default() }).expect("it was due");
    assert_eq!(pressing(&found), Some((Period::Five, 78)));
    assert_eq!(pressing(&lock(&feed).shown), Some((Period::Five, 78)), "and it is what the feed holds");
    // An answer that was told after the feed's takes its place, whole, and the other window presses.
    lock(&feed).last = None;
    let found = poll_in(&feed, true, || Shown { codex: Some(told(10.0, 55.0, 5)), ..Shown::default() }).expect("due again");
    assert_eq!(pressing(&found), Some((Period::Week, 55)));
    // Two told in the same second: the one that was asked for, as it is for `newer`.
    lock(&feed).last = None;
    let found = poll_in(&feed, true, || Shown { codex: Some(told(90.0, 55.0, 5)), ..Shown::default() }).expect("due again");
    assert_eq!(pressing(&found), Some((Period::Five, 90)));
}

#[test]
fn a_newer_answer_takes_the_feed_whole_and_no_window_of_the_older_one_is_put_beside_it() {
    let feed = empty_feed();
    lock(&feed).shown.codex = Some(told(78.0, 41.0, 60));
    // Codex answers later with its week alone: the 5 hours of the answer before are not put beside it, and no 0% stands in their place.
    let week_only = Limits { five_hour: None, ..told(0.0, 44.0, 5) };
    let found = poll_in(&feed, true, || Shown { codex: Some(week_only), ..Shown::default() }).expect("it was due");
    assert_eq!(pressing(&found), Some((Period::Week, 44)));
    assert_eq!(found.codex.map(|codex| (codex.five_hour, codex.month)), Some((None, None)));
}

#[test]
fn a_reading_that_is_older_is_never_the_one_that_is_kept_by_the_feed_of_another_agent_either() {
    let feed = empty_feed();
    lock(&feed).shown.omp = Some(told(75.0, 5.0, 30));
    lock(&feed).shown.codex = Some(told(10.0, 20.0, 30));
    let found = poll_in(&feed, true, || Shown { omp: Some(told(1.0, 80.0, 900)), codex: Some(told(11.0, 21.0, 10)), ..Shown::default() }).expect("it was due");
    let at = |limits: &Option<Limits>| limits.as_ref().and_then(|limits| said(limits, NOW, 0)).and_then(|card| card.pressing().map(|share| (share.period, share.part.percent)));
    assert_eq!(at(&found.omp), Some((Period::Five, 75)), "omp's older answer did not take its place");
    assert_eq!(at(&found.codex), Some((Period::Week, 21)), "and codex's newer one did, each by its own time");
}

#[test]
fn the_file_of_claude_code_is_read_whole_each_time_so_the_feed_has_the_account_that_told_last_and_no_window_of_the_other() {
    let usage = folder("whole");
    let feed = empty_feed();
    let windows = |shown: &Shown| shown.claude.as_ref().map(|claude| (claude.five_hour.map(|window| window.used), claude.week.map(|window| window.used)));
    let read = || Shown { claude: read_claude(&usage, NOW + 60), ..Shown::default() };
    let five = Limits { pools: Vec::new(), five_hour: window(30.0, 2 * 3600), week: None, month: None, seen_at: NOW, plan: None };
    save_claude_as(&usage, &five, Some("work"), NOW).unwrap();
    assert_eq!(windows(&poll_in(&feed, true, read).expect("it was due")), Some((Some(30.0), None)));
    // The other account tells its week, and the next read has that alone.
    let week = Limits { pools: Vec::new(), five_hour: None, week: window(10.0, 86_400), month: None, seen_at: NOW + 30, plan: None };
    save_claude_as(&usage, &week, Some("team"), NOW + 30).unwrap();
    lock(&feed).last = None;
    assert_eq!(windows(&poll_in(&feed, true, read).expect("due again")), Some((None, Some(10.0))));
    // A day later that week is over: the feed holds nothing of Claude Code, and no window of the first account's reading comes back for a file that no longer says it.
    lock(&feed).last = None;
    let later = || Shown { claude: read_claude(&usage, NOW + 2 * 86_400), ..Shown::default() };
    assert_eq!(windows(&poll_in(&feed, true, later).expect("due again")), None, "every window is over: nothing, and no zero in its place");
    let _ = fs::remove_dir_all(&usage);
}
