//! A clock that steps back leaves what it stamped in the future, and the feed must not keep such a reading in the place of what the clock tells next: the first reading that the clock can have told stands, at a
//! poll, in an answer, in what a read that came back late brings, at the first look of a run and across a switch of the account, in what the files of Codex and of Claude Code say; and what was asked of the times
//! before stays as it was (the later of two readings stands, within ten minutes of the clock a time is taken as it is, and an older sample never takes the place of a newer one). Every test has a feed, a folder
//! and a store of its own (`FEED` and the person's own folders are never touched), the clock is a time that the test says to the function it calls (the clock of the machine is neither read nor set), and the
//! readings, the rollouts and the accounts are made up: nothing is asked of an agent and no account is read.

use super::fresh::AHEAD;
use super::*;
use crate::accounts;

/// 2026-10-12T10:00:00Z: what the clock says when it is right, in the story of these tests (the minutes after it are the time of the reads).
const NOW: i64 = 1_791_799_200;
const MINUTE: i64 = 60;
const HOUR: i64 = 3600;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-rollback-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// What an agent told at `seen_at`: `used` of its 5 hours, which reset a week after `NOW`, so that no time of these tests is past the reset. The figure says which reading it is.
fn told(used: f32, seen_at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: NOW + WEEK }), week: None, month: None, seen_at, plan: None }
}

/// How much of its 5 hours a reading says is used.
fn used(told: Option<&Limits>) -> Option<f32> {
    told?.five_hour.map(|window| window.used)
}

fn empty_feed() -> Mutex<Feed> {
    Mutex::new(Feed::empty())
}

fn codex(told: Limits) -> Shown {
    Shown { codex: Some(told), ..Shown::default() }
}

/// The same reading for each of the agents: what a read that found them all has.
fn every(told: &Limits) -> Shown {
    Shown {
        claude: Some(told.clone()),
        codex: Some(told.clone()),
        antigravity: Some(told.clone()),
        cursor: Some(told.clone()),
        grok: Some(told.clone()),
        omp: Some(told.clone()),
    }
}

/// What the feed holds of Codex.
fn holds(feed: &Mutex<Feed>) -> Option<f32> {
    used(lock(feed).shown.codex.as_ref())
}

/// One look at `feed` by the clock `now`, where the read finds `found`: the feed is due again, and what it holds afterwards is what the look says.
fn look(feed: &Mutex<Feed>, now: i64, found: Shown) -> Shown {
    look_on(feed, &Logins::none(), now, found)
}

/// The same for the logins `logins`.
fn look_on(feed: &Mutex<Feed>, logins: &Logins, now: i64, found: Shown) -> Shown {
    lock(feed).last = None;
    poll_at(feed, true, logins, now, || found).expect("it was due")
}

/// What the five agents that are asked say of their 5 hours, in the order of `Shown`: the sixth, Claude Code, has its file, which is read whole each time.
fn asked_of(shown: &Shown) -> [Option<f32>; 5] {
    [&shown.codex, &shown.antigravity, &shown.cursor, &shown.grok, &shown.omp].map(|told| used(told.as_ref()))
}

/// The logins of Codex and of omp, and no other.
fn both(codex: &str, omp: &str) -> Logins {
    Logins::none().with(Product::Codex.name(), codex).with(Product::Omp.name(), omp)
}

#[test]
fn the_times_are_put_in_order_as_they_were_and_a_time_that_no_clock_could_have_told_comes_after_every_one_that_it_could() {
    assert_eq!(AHEAD, 600, "ten minutes: the reach of the clock is the same for the feed as for the file of the last run");
    let at = |seen_at: i64| told_when(seen_at, NOW);
    assert!(at(NOW - HOUR) < at(NOW) && at(NOW) < at(NOW + MINUTE), "within the reach the later is the later");
    assert!(at(NOW + AHEAD - 1) < at(NOW + AHEAD), "to the second");
    assert!(at(NOW + AHEAD + 1) < at(NOW - 3 * HOUR) && at(NOW + AHEAD + 1) < at(1), "a time that is out of reach is before every one that is in reach, however old");
    assert!(at(NOW + AHEAD + 1) < at(NOW + 3 * HOUR), "and among those that are out of reach the later is the later, as one clock told them before it stepped");
    assert!(at(0) < at(NOW + AHEAD + 1) && at(0) < at(1) && at(-5) < at(0), "a reading with no time is older than any that has one, out of reach or not");
    // The end of the numbers is no end for the sum.
    assert_eq!(told_when(i64::MAX, i64::MAX), (true, i64::MAX));
    assert_eq!(told_when(i64::MAX, i64::MIN), (false, i64::MAX));
}

#[test]
fn a_reading_that_the_clock_stepped_back_from_gives_way_to_the_first_read_that_the_clock_can_have_told() {
    let feed = empty_feed();
    // The clock stood three hours ahead when Codex was read: the reading says a time that the right clock reaches only three hours on.
    let wrong = NOW + 3 * HOUR;
    look(&feed, wrong, codex(told(40.0, wrong)));
    assert_eq!(holds(&feed), Some(40.0));
    // Put right, the clock says twenty minutes after NOW, and the next read finds what Codex told then: it stands, though its time is the smaller.
    let right = NOW + 20 * MINUTE;
    let found = look(&feed, right, codex(told(55.0, right)));
    assert_eq!(used(found.codex.as_ref()), Some(55.0), "what the look says");
    assert_eq!(holds(&feed), Some(55.0), "and what the feed holds");
    // What the card says of it is its own, with the age that it has.
    let card = said(lock(&feed).shown.codex.as_ref().unwrap(), right + 2 * MINUTE, 0).expect("the window has not reset");
    assert_eq!((card.five.map(|part| part.percent), card.old), (Some(55), None));
    // The reads that follow are put in order as ever: a later one stands over it, an older one does not.
    let later = right + MINUTE;
    look(&feed, later, codex(told(58.0, later)));
    assert_eq!(holds(&feed), Some(58.0));
    look(&feed, later + MINUTE, codex(told(50.0, right)));
    assert_eq!(holds(&feed), Some(58.0), "an older sample does not take the place of a newer one");
}

#[test]
fn a_reading_that_the_clock_stepped_back_from_is_held_while_nothing_that_the_clock_can_have_told_has_come() {
    let feed = empty_feed();
    let wrong = NOW + 3 * HOUR;
    look(&feed, wrong, codex(told(40.0, wrong)));
    // The clock is put right and the next read finds nothing of Codex: what was held is all there is of it, and it stays as it was told (the card says nothing of its age, as it never did for such a time).
    let right = NOW + 20 * MINUTE;
    let found = look(&feed, right, Shown::default());
    assert_eq!(used(found.codex.as_ref()), Some(40.0));
    assert_eq!(holds(&feed), Some(40.0));
    // The first read that has something takes the place, at once, and not an hour later.
    look(&feed, right + 5 * MINUTE, codex(told(55.0, right + 5 * MINUTE)));
    assert_eq!(holds(&feed), Some(55.0));
}

#[test]
fn a_clock_that_stepped_back_a_little_keeps_the_later_stamp_until_the_clock_has_passed_it_and_then_the_next_read_stands() {
    let feed = empty_feed();
    let before = NOW + 30 * MINUTE;
    look(&feed, before, codex(told(40.0, before)));
    // Five minutes back is within the reach of the clock, as it is where two windows have clocks that differ by that much: the time that is the later stands, as it always did.
    let after = before - 5 * MINUTE;
    look(&feed, after, codex(told(55.0, after)));
    assert_eq!(holds(&feed), Some(40.0));
    // Once the clock has passed it, the next read is the later one.
    let past = before + MINUTE;
    look(&feed, past, codex(told(62.0, past)));
    assert_eq!(holds(&feed), Some(62.0));
}

#[test]
fn the_reach_of_the_clock_is_ten_minutes_ahead_and_not_a_second_more() {
    for (ahead, gives_way) in [(AHEAD - 1, false), (AHEAD, false), (AHEAD + 1, true), (3 * HOUR, true)] {
        let feed = empty_feed();
        lock(&feed).shown.codex = Some(told(40.0, NOW + ahead));
        look(&feed, NOW, codex(told(55.0, NOW - MINUTE)));
        assert_eq!(holds(&feed), Some(if gives_way { 55.0 } else { 40.0 }), "a reading told {ahead} seconds ahead of the clock");
    }
}

#[test]
fn a_clock_that_steps_forward_leaves_the_reading_old_by_its_time_and_the_next_read_stands_over_it() {
    let feed = empty_feed();
    look(&feed, NOW, codex(told(40.0, NOW)));
    // A person sets the clock two hours on, or a time server does: nothing new is read, the reading is held and the card says by its own time how old it is.
    let jumped = NOW + 2 * HOUR;
    let found = look(&feed, jumped, Shown::default());
    assert_eq!(used(found.codex.as_ref()), Some(40.0));
    assert!(said(found.codex.as_ref().unwrap(), jumped, 0).unwrap().old.is_some(), "old, as it was");
    // The first read by the new clock stands over it, and a sample that was told before it, and comes late, does not.
    look(&feed, jumped + MINUTE, codex(told(55.0, jumped + MINUTE)));
    assert_eq!(holds(&feed), Some(55.0));
    look(&feed, jumped + 2 * MINUTE, codex(told(45.0, NOW + 30 * MINUTE)));
    assert_eq!(holds(&feed), Some(55.0));
}

#[test]
fn a_sample_that_was_read_before_the_clock_stepped_and_comes_back_after_it_does_not_take_the_place_of_one_that_was_read_after() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let feed = empty_feed();
    // The feed has what was read after the clock was put right, for every agent that is asked.
    lock(&feed).shown = every(&told(55.0, right));
    // A read that began while the clock was wrong comes back late with what it stamped then.
    let found = look(&feed, right + MINUTE, every(&told(40.0, wrong)));
    assert_eq!(asked_of(&found), [Some(55.0); 5], "none of the five takes it");
    assert_eq!(asked_of(&lock(&feed).shown), [Some(55.0); 5], "and the feed holds what it held");
    assert_eq!(used(found.claude.as_ref()), Some(40.0), "the file of Claude Code is read whole each time and is what it says");
    // A sample that is older and in reach is as little the later one: it is the ordinary case.
    let found = look(&feed, right + 2 * MINUTE, every(&told(30.0, right - 5 * MINUTE)));
    assert_eq!(asked_of(&found), [Some(55.0); 5]);
}

#[test]
fn a_reading_that_the_clock_stepped_back_from_gives_way_in_the_slot_of_every_agent_that_is_asked() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let feed = empty_feed();
    look(&feed, wrong, every(&told(40.0, wrong)));
    assert_eq!(asked_of(&lock(&feed).shown), [Some(40.0); 5]);
    let found = look(&feed, right, every(&told(55.0, right)));
    assert_eq!(asked_of(&found), [Some(55.0); 5]);
    assert_eq!(asked_of(&lock(&feed).shown), [Some(55.0); 5]);
}

#[test]
fn an_answer_takes_the_place_of_a_reading_that_the_clock_stepped_back_from_and_never_of_a_later_one() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let mut feed = Feed::empty();
    feed.shown.codex = Some(told(40.0, wrong));
    feed.answered(Product::Codex.name(), told(55.0, right), right);
    assert_eq!(used(feed.shown.codex.as_ref()), Some(55.0), "the answer that the clock can have told stands over what it could not");
    // What the files of Codex said while the question was out, and is later than the answer, stays; one that is older does not take the place either.
    feed.shown.codex = Some(told(60.0, right + MINUTE));
    feed.answered(Product::Codex.name(), told(55.0, right), right + 2 * MINUTE);
    assert_eq!(used(feed.shown.codex.as_ref()), Some(60.0), "a later reading stays");
    feed.answered(Product::Codex.name(), told(70.0, right + MINUTE), right + 2 * MINUTE);
    assert_eq!(used(feed.shown.codex.as_ref()), Some(70.0), "at one time the answer is the one that was asked for");
    // The answer goes into the slot of its own agent and into no other, and an agent that has no slot is given none.
    feed.answered(Product::Omp.name(), told(10.0, right), right);
    feed.answered("an agent that is not one of those that tell", told(99.0, right), right);
    assert_eq!(asked_of(&feed.shown), [Some(70.0), None, None, None, Some(10.0)]);
}

#[test]
fn an_answer_is_not_held_back_by_a_reading_that_the_clock_stepped_back_from_in_a_feed_that_has_been_polled() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let feed = empty_feed();
    look(&feed, wrong, codex(told(40.0, wrong)));
    lock(&feed).answered(Product::Codex.name(), told(55.0, right), right);
    assert_eq!(holds(&feed), Some(55.0));
    // The poll that follows does not put the old one back: what it finds is the answer, which the files of Codex do not say yet, and nothing else.
    let found = look(&feed, right + MINUTE, Shown::default());
    assert_eq!(used(found.codex.as_ref()), Some(55.0));
}

#[test]
fn a_reading_that_the_clock_stepped_back_from_is_not_brought_back_by_a_switch_of_the_account() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let feed = empty_feed();
    look_on(&feed, &both("work", "work"), wrong, codex(told(40.0, wrong)));
    assert_eq!(holds(&feed), Some(40.0));
    // The account moves to `team` after the clock was put right: what `work` told is let go of whatever its time, and `team` has what was read of it.
    let found = look_on(&feed, &both("team", "work"), right, codex(told(10.0, right - 5 * MINUTE)));
    assert_eq!(used(found.codex.as_ref()), Some(10.0));
    // Back to `work`: nothing of what it told when the clock was wrong is there, and what it tells next, by the clock that is right, is.
    let found = look_on(&feed, &both("work", "work"), right + MINUTE, Shown::default());
    assert_eq!(found.codex, None);
    let found = look_on(&feed, &both("work", "work"), right + 2 * MINUTE, codex(told(55.0, right + 2 * MINUTE)));
    assert_eq!(used(found.codex.as_ref()), Some(55.0));
}

#[test]
fn a_switch_of_the_account_of_one_agent_leaves_the_other_to_the_first_read_that_the_clock_can_have_told() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let feed = empty_feed();
    look_on(&feed, &both("work", "work"), wrong, Shown { codex: Some(told(40.0, wrong)), omp: Some(told(30.0, wrong)), ..Shown::default() });
    // Codex moves to `team` and omp stays on `work`: Codex shows nothing of `work`, and omp's reading, which stands where the clock stepped back from, gives way to the read of the new time.
    let found = look_on(&feed, &both("team", "work"), right, Shown { omp: Some(told(35.0, right)), ..Shown::default() });
    assert_eq!(found.codex, None, "`work` told it, and `team` has told none");
    assert_eq!(used(found.omp.as_ref()), Some(35.0));
    assert_eq!(used(lock(&feed).shown.omp.as_ref()), Some(35.0));
}

#[test]
fn what_the_last_run_kept_at_a_time_that_the_clock_has_not_reached_gives_way_to_what_is_told_since() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let usage = folder("kept");
    // The last run kept Codex as it was told when the clock was three hours ahead.
    last::keep_at(&usage, &codex(told(40.0, wrong)), &Logins::none(), wrong).unwrap();
    // In a feed that holds something of Codex already (an answer that came before the first look), what the clock can have told stands.
    let feed = empty_feed();
    lock(&feed).shown.codex = Some(told(55.0, right));
    seed(&feed, &usage, right, &Logins::none());
    assert_eq!(holds(&feed), Some(55.0));
    // In an empty feed what was kept is all there is, and it stands for the first look, with no age to say (as it does for any time that no clock could have told) ...
    let feed = empty_feed();
    seed(&feed, &usage, right, &Logins::none());
    assert_eq!(holds(&feed), Some(40.0));
    // ... until the first read, which takes the place whatever the time that was kept says.
    look(&feed, right + MINUTE, codex(told(58.0, right + MINUTE)));
    assert_eq!(holds(&feed), Some(58.0));
    let _ = fs::remove_dir_all(&usage);
}

/// What a rollout of Codex says: both windows, the 5 hours as `used`.
fn rates(used: f32) -> String {
    let resets = NOW + WEEK;
    format!(
        r#"{{"primary":{{"used_percent":{used},"window_minutes":300,"resets_at":{resets}}},"secondary":{{"used_percent":5.0,"window_minutes":10080,"resets_at":{}}}}}"#,
        resets + 500_000
    )
}

/// A rollout file of Codex in the sessions of `home`, the file of a Thread that told `used` of the 5 hours at `at` (`YYYY-MM-DDThh:mm:ssZ`).
fn rollout(home: &Path, name: &str, used: f32, at: &str) {
    let day = home.join("sessions/2026/10/12");
    fs::create_dir_all(&day).unwrap();
    let line = format!(r#"{{"timestamp":"{at}","ordinal":7,"type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{}}}}}"#, rates(used));
    fs::write(day.join(name), line + "\n").unwrap();
}

/// The 5 hours that the newest rollout of `home` says are used, by the clock `now` (`YYYY-MM-DDThh:mm:ssZ`).
fn newest_by(home: &Path, now: &str) -> Option<f32> {
    used(newest_codex(&home.join("sessions"), rfc3339(now).unwrap()).as_ref())
}

#[test]
fn of_the_rollouts_of_codex_the_one_told_at_a_time_that_the_clock_has_not_reached_is_not_the_latest() {
    let home = folder("rollouts");
    // A Thread told 40 when the clock was three hours ahead; another told 55 after it was put right.
    rollout(&home, "rollout-2026-10-12T13-00-00-a.jsonl", 40.0, "2026-10-12T13:00:00Z");
    assert_eq!(newest_by(&home, "2026-10-12T10:25:00Z"), Some(40.0), "alone, it is all that Codex said, and is read as it was");
    rollout(&home, "rollout-2026-10-12T10-20-00-b.jsonl", 55.0, "2026-10-12T10:20:00Z");
    assert_eq!(newest_by(&home, "2026-10-12T10:25:00Z"), Some(55.0), "the clock is right and the later reading that it can have told stands");
    // The clock goes on to the time that the first one says: the two are in reach, and in order by their times, as ever.
    assert_eq!(newest_by(&home, "2026-10-12T13:00:00Z"), Some(40.0));
    // Of two that no clock could have told yet, the later is the later one.
    let both_wrong = folder("rollouts-both-wrong");
    rollout(&both_wrong, "rollout-2026-10-12T13-00-00-a.jsonl", 40.0, "2026-10-12T13:00:00Z");
    rollout(&both_wrong, "rollout-2026-10-12T14-00-00-b.jsonl", 70.0, "2026-10-12T14:00:00Z");
    assert_eq!(newest_by(&both_wrong, "2026-10-12T10:25:00Z"), Some(70.0));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&both_wrong);
}

#[test]
fn of_the_rollouts_of_codex_a_time_within_ten_minutes_of_the_clock_is_taken_as_it_is_and_one_second_more_is_not() {
    for (told_at, wins) in [("2026-10-12T10:34:59Z", true), ("2026-10-12T10:35:00Z", true), ("2026-10-12T10:35:01Z", false)] {
        let home = folder(&format!("rollouts-reach-{}", &told_at[11..19].replace(':', "-")));
        rollout(&home, "rollout-2026-10-12T10-20-00-a.jsonl", 55.0, "2026-10-12T10:20:00Z");
        rollout(&home, "rollout-2026-10-12T10-30-00-b.jsonl", 40.0, told_at);
        // The clock says 10:25:00: a reading that says up to 10:35:00 is in reach.
        assert_eq!(newest_by(&home, "2026-10-12T10:25:00Z"), Some(if wins { 40.0 } else { 55.0 }), "told at {told_at}");
        let _ = fs::remove_dir_all(&home);
    }
}

/// Gives the file `name` of the rollouts that `rollout` made the time `at` (Unix seconds) for when it was written to, which is what a clock that was ahead stamps a file with.
fn stamped(home: &Path, name: &str, at: i64) {
    crate::os_fs::set_modified(&home.join("sessions/2026/10/12").join(name), UNIX_EPOCH + Duration::from_secs(at as u64)).unwrap();
}

#[test]
fn of_the_rollouts_of_codex_the_files_that_a_clock_that_was_ahead_stamped_do_not_take_every_place_that_is_read() {
    let home = folder("rollouts-stamped");
    // Six Threads told their limits when the clock was three hours ahead, and the system stamped their files with that time: more of them than there are places for the files that are read.
    for n in 0..6u8 {
        let name = format!("rollout-2026-10-12T13-0{n}-00-wrong{n}.jsonl");
        rollout(&home, &name, 41.0 + f32::from(n), &format!("2026-10-12T13:0{n}:00Z"));
        stamped(&home, &name, NOW + 3 * HOUR + i64::from(n) * MINUTE);
    }
    // One Thread told its limits after the clock was put right: by the stamp of its file it is older than every one of the six.
    rollout(&home, "rollout-2026-10-12T10-20-00-right.jsonl", 55.0, "2026-10-12T10:20:00Z");
    stamped(&home, "rollout-2026-10-12T10-20-00-right.jsonl", NOW + 20 * MINUTE);
    assert_eq!(newest_by(&home, "2026-10-12T10:25:00Z"), Some(55.0), "the file that the clock can have stamped is read, and what it told stands");
    // Once the clock has gone on past all of them they are in order by their stamps, as ever, and the newest five are read.
    assert_eq!(newest_by(&home, "2026-10-12T14:00:00Z"), Some(46.0));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn of_what_claude_code_told_in_its_file_and_in_the_folder_of_the_account_the_reading_that_the_clock_can_have_told_is_the_later() {
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 20 * MINUTE;
    let usage = folder("claude-file");
    let store = folder("claude-store");
    let own = accounts::profile_dir_in(&store, Product::Claude, "work");
    fs::create_dir_all(&own).unwrap();
    // The status line told 40 for the account `work` when its clock was three hours ahead; the account's own folder has 55, told after the clock was put right.
    save_claude_as(&usage, &told(40.0, wrong), Some("work"), wrong).unwrap();
    save_claude_as(&own, &told(55.0, right), Some("work"), right).unwrap();
    assert_eq!(used(read_claude_in(&usage, Some(&store), right, Some("work")).as_ref()), Some(55.0));
    // Within the reach of the clock the later time stands, as it did.
    let near = NOW + 25 * MINUTE;
    save_claude_as(&usage, &told(48.0, near), Some("work"), near).unwrap();
    assert_eq!(used(read_claude_in(&usage, Some(&store), right, Some("work")).as_ref()), Some(48.0));
    // And with the clock that has passed both, the later of the two, as always.
    assert_eq!(used(read_claude_in(&usage, Some(&store), near + HOUR, Some("work")).as_ref()), Some(48.0));
    // Where the file is another account's it is left out, whatever its time, and an account that has no reading of its own has none.
    assert_eq!(used(read_claude_in(&usage, Some(&store), right, Some("team")).as_ref()), None);
    let _ = fs::remove_dir_all(&usage);
    let _ = fs::remove_dir_all(&store);
}
