//! What the last run kept stands at the first look and gives way to what is read and answered (`last`, `seed`, `poll_in`). Every test has a folder and a feed of its own: the program's feed (`FEED`) and the
//! person's own folder are never touched.

use super::*;

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-last-{}-{name}", std::process::id()));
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

fn every_agent() -> Shown {
    Shown {
        claude: Some(told(10.0, 20.0, 0)),
        codex: Some(Limits { plan: Some("pro".to_string()), ..told(41.5, 12.0, 300) }),
        antigravity: Some(told(0.0, 0.0, 60)),
        cursor: Some(Limits { five_hour: None, week: None, month: window(33.0, 20 * 86_400), ..told(0.0, 0.0, 90) }),
        grok: None,
        omp: Some(told(75.0, 5.0, 120)),
    }
}

#[test]
fn what_the_agents_that_are_asked_told_reads_back_as_it_was_told_and_claude_code_has_its_own_file() {
    let shown = every_agent();
    let text = last::text_of(&shown, &Logins::none()).expect("agents have told");
    let back = last::read_text(&text, NOW, &Logins::none());
    assert_eq!(back.claude, None, "Claude Code's numbers are in its file, which is read whole (`read_claude`)");
    assert_eq!(back.codex, shown.codex, "the windows, when it told and its plan");
    assert_eq!(back.antigravity, shown.antigravity, "nothing used is a figure of its own, and it is kept");
    assert_eq!(back.cursor, shown.cursor, "the month of a plan that has one stands in the week's place");
    assert_eq!(back.grok, None, "an agent that told nothing is kept as nothing");
    assert_eq!(back.omp, shown.omp);
    assert_eq!(last::text_of(&Shown { claude: shown.claude, ..Shown::default() }, &Logins::none()), None, "nothing is kept where none that is asked has told");
}

#[test]
fn a_window_that_has_reset_since_is_not_read_back_and_an_agent_with_none_left_is_not_there() {
    let text = last::text_of(&every_agent(), &Logins::none()).unwrap();
    let later = last::read_text(&text, NOW + 4 * 3600, &Logins::none());
    let codex = later.codex.expect("the week is not over");
    assert_eq!((codex.five_hour, codex.week.map(|week| week.used)), (None, Some(12.0)), "the 5 hours are over, and the week stays");
    let next_month = last::read_text(&text, NOW + 31 * 86_400, &Logins::none());
    assert_eq!(next_month, Shown::default(), "every window of every agent is over: nothing is read back");
}

#[test]
fn a_text_that_is_not_what_was_written_is_no_memory_and_what_cannot_be_dated_is_not_shown_as_new() {
    for text in ["", "{ not json", "[1, 2]", "null", r#"{"codex": 5}"#, r#"{"codex": {"rate_limits": {}}}"#, r#"{"codex": {"seen_at": 5}}"#, r#"{"Codex": {"seen_at": 5}}"#] {
        assert_eq!(last::read_text(text, NOW, &Logins::none()), Shown::default(), "{text:?}");
    }
    let window = format!(r#"{{"used_percentage": 40, "resets_at": {}}}"#, NOW + 3600);
    let key = at_hand::TELLERS.iter().find(|teller| teller.product == crate::sessions::Product::Codex).unwrap().product.key();
    let dated = |seen_at: &str| format!(r#"{{"{key}": {{"seen_at": {seen_at}, "rate_limits": {{"five_hour": {window}}}}}}}"#);
    assert!(last::read_text(&dated(&(NOW - 60).to_string()), NOW, &Logins::none()).codex.is_some(), "a text of the shape is read");
    for seen_at in ["0", "-5", "\"yesterday\"", "null"] {
        assert_eq!(last::read_text(&dated(seen_at), NOW, &Logins::none()).codex, None, "told {seen_at}: numbers with no age would be drawn as new");
    }
    let long_plan = format!(r#"{{"{key}": {{"seen_at": {}, "plan": "{}", "rate_limits": {{"five_hour": {window}}}}}}}"#, NOW - 60, "x".repeat(200));
    let read = last::read_text(&long_plan, NOW, &Logins::none()).codex.expect("the numbers are read, and a plan that long is not");
    assert_eq!(read.plan, None);
}

#[test]
fn it_is_one_small_private_write_that_is_made_again_only_when_the_numbers_changed() {
    let dir = folder("write");
    let usage = dir.join("usage");
    last::keep(&usage, &Shown::default(), &Logins::none()).unwrap();
    assert!(!usage.exists(), "no agent has told: no folder and no file are made");
    let shown = every_agent();
    last::keep(&usage, &shown, &Logins::none()).unwrap();
    let file = usage.join("limits-last.json");
    let first = fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(last::kept(&usage, NOW, &Logins::none()).codex, shown.codex, "what was kept is what the next run reads");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "for the person alone");
    }
    std::thread::sleep(Duration::from_millis(30));
    last::keep(&usage, &shown, &Logins::none()).unwrap();
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), first, "the same numbers are not written again");
    last::keep(&usage, &Shown { codex: Some(told(50.0, 12.0, 0)), ..shown }, &Logins::none()).unwrap();
    assert_ne!(fs::metadata(&file).unwrap().modified().unwrap(), first, "numbers that differ are");
    assert_eq!(last::kept(&usage, NOW, &Logins::none()).codex.map(|codex| codex.five_hour.map(|window| window.used)), Some(Some(50.0)));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_first_look_has_what_the_last_run_kept_with_its_age_and_the_numbers_of_claude_code() {
    let dir = folder("seed");
    let usage = usage_dir_in(&dir);
    fs::create_dir_all(&usage).unwrap();
    save_claude(&usage, &told(10.0, 20.0, 3 * 3600), NOW).unwrap();
    last::keep(&usage, &every_agent(), &Logins::none()).unwrap();
    let feed = empty_feed();
    seed(&feed, &usage, NOW, &Logins::none());
    let shown = lock(&feed).shown.clone();
    assert_eq!(shown.claude.as_ref().map(|claude| claude.five_hour.map(|window| window.used)), Some(Some(10.0)), "Claude Code's file is read as it is each time");
    for who in ["Codex", "Antigravity", "Cursor Agent", "omp"] {
        assert!(shown.of(who).is_some(), "{who} told in the last run: its line stands at once");
    }
    assert!(shown.grok.is_none(), "and one that did not has none");
    // Numbers of a minute ago are as new as can be; numbers of an hour ago say that they are old (and the list draws them quietly, with their age).
    let at = |who: &str, ago: i64| said_by(&Limits { seen_at: NOW - ago, ..shown.of(who).unwrap().clone() }, NOW, |_| 0).unwrap().old;
    assert_eq!(at("Codex", 60), None);
    assert!(at("Codex", 3600).is_some_and(|old| old.starts_with("as of ")));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn what_was_read_or_answered_before_the_first_look_is_later_than_what_was_kept_and_stays() {
    let dir = folder("later");
    let usage = usage_dir_in(&dir);
    last::keep(&usage, &Shown { codex: Some(told(41.0, 12.0, 3600)), omp: Some(told(75.0, 5.0, 3600)), ..Shown::default() }, &Logins::none()).unwrap();
    let feed = empty_feed();
    lock(&feed).shown.codex = Some(told(55.0, 14.0, 5));
    seed(&feed, &usage, NOW, &Logins::none());
    let shown = lock(&feed).shown.clone();
    assert_eq!(shown.codex.map(|codex| codex.five_hour.map(|window| window.used)), Some(Some(55.0)), "the answer of this run is the one that is shown");
    assert_eq!(shown.omp.map(|omp| omp.five_hour.map(|window| window.used)), Some(Some(75.0)), "and what only the last run knew fills the rest");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_read_that_finds_nothing_of_an_agent_leaves_what_the_feed_had_and_a_later_one_takes_its_place() {
    let feed = empty_feed();
    lock(&feed).shown = Shown { claude: Some(told(10.0, 20.0, 0)), codex: Some(told(41.0, 12.0, 3600)), ..Shown::default() };
    let found = poll_in(&feed, true, Shown::default).expect("it was due");
    assert_eq!(found.codex.as_ref().map(|codex| codex.seen_at), Some(NOW - 3600), "the agent that is asked has said nothing since: what it said stays, old by its age");
    assert_eq!(found.claude, None, "Claude Code's file is the whole of what it says: a read that finds none leaves none");
    assert_eq!(lock(&feed).shown, found, "and it is what the feed holds");

    lock(&feed).last = None;
    let found = poll_in(&feed, true, || Shown { codex: Some(told(50.0, 12.0, 20)), ..Shown::default() }).expect("due again");
    assert_eq!(found.codex.map(|codex| codex.five_hour.map(|window| window.used)), Some(Some(50.0)), "what is told later takes the place");

    lock(&feed).last = None;
    let found = poll_in(&feed, true, || Shown { codex: Some(told(41.0, 12.0, 7200)), ..Shown::default() }).expect("due again");
    assert_eq!(found.codex.map(|codex| codex.five_hour.map(|window| window.used)), Some(Some(50.0)), "and what is told earlier does not take it back");
}

#[test]
fn an_idle_report_clears_the_cached_ring_even_if_an_older_poll_finishes_later() {
    let dir = folder("idle-antigravity");
    let logins = Logins::none();
    let mut reading = every_agent();
    let idle = Shown { antigravity: Some(Limits { seen_at: NOW, ..Default::default() }), ..Default::default() };
    for shown in [&reading, &idle, &reading] {
        last::keep_at(&dir, shown, &logins, NOW).unwrap();
    }
    let restored = last::kept(&dir, NOW, &logins);
    assert_eq!(restored.antigravity, None);
    assert_eq!(restored.codex, reading.codex);
    reading.antigravity.as_mut().unwrap().seen_at = NOW + 1;
    last::keep_at(&dir, &reading, &logins, NOW + 1).unwrap();
    assert_eq!(last::kept(&dir, NOW + 1, &logins).antigravity, reading.antigravity);
    let _ = fs::remove_dir_all(dir);
}
