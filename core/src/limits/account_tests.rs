//! The file that the chip reads (`claude-limits.json` in the shared folder) is one for all the accounts of Claude Code, and it holds what ONE of them told: the windows of two accounts begin and end at
//! their own times, and the adapter tells a window at a time, so the merge that puts what is told with what was known (`merge`) must never be a merge of two people's. Every test has a folder of its
//! own and clocks that it sets, and nothing asks a program or an account: the readings are made up.

use super::*;

const NOW: i64 = 1_790_000_000;
const THREE_DAYS: i64 = 3 * 86_400;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-account-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn window(used: f32, resets_in: i64) -> Option<Window> {
    Some(Window { used, resets_at: NOW + resets_in })
}

/// What the adapter tells of the 5 hours at `at`: it tells one window at a time.
fn five(used: f32, at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(used, 2 * 3600), week: None, month: None, seen_at: at, plan: None }
}

/// What the adapter tells of the week at `at`.
fn week(used: f32, at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: None, week: window(used, THREE_DAYS), month: None, seen_at: at, plan: None }
}

/// The two windows that a status line tells together.
fn both(five_used: f32, week_used: f32, at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(five_used, 2 * 3600), week: window(week_used, THREE_DAYS), month: None, seen_at: at, plan: None }
}

/// The 5 hours and the week of what the shared folder holds, as the chip reads them at `at`.
fn chip(usage: &Path, at: i64) -> Option<(Option<Window>, Option<Window>)> {
    read_claude(usage, at).map(|kept| (kept.five_hour, kept.week))
}

#[test]
fn what_two_accounts_told_is_never_put_together_in_the_file_that_the_chip_reads() {
    let usage = folder("two");
    // `work` tells its 5 hours; then `team` tells its week. The 5 hours that the file has are not team's.
    save_claude_as(&usage, &five(30.0, NOW), Some("work"), NOW).unwrap();
    assert_eq!(chip(&usage, NOW), Some((window(30.0, 2 * 3600), None)));
    save_claude_as(&usage, &week(10.0, NOW + 5), Some("team"), NOW + 5).unwrap();
    assert_eq!(chip(&usage, NOW + 5), Some((None, window(10.0, THREE_DAYS))), "team's week, and no 5 hours that team did not tell");
    // And back: the week that the file has is not work's.
    save_claude_as(&usage, &five(35.0, NOW + 10), Some("work"), NOW + 10).unwrap();
    assert_eq!(chip(&usage, NOW + 10), Some((window(35.0, 2 * 3600), None)), "work's 5 hours, and no week that work did not tell");
    // Two readings of one window of two accounts: the later takes the file, and the figure is its own (the merge would keep the larger).
    save_claude_as(&usage, &five(5.0, NOW + 20), Some("team"), NOW + 20).unwrap();
    assert_eq!(chip(&usage, NOW + 20), Some((window(5.0, 2 * 3600), None)));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn one_account_that_tells_a_window_at_a_time_has_them_put_together_as_before() {
    let usage = folder("one");
    save_claude_as(&usage, &five(30.0, NOW), Some("work"), NOW).unwrap();
    save_claude_as(&usage, &week(40.0, NOW + 5), Some("work"), NOW + 5).unwrap();
    assert_eq!(chip(&usage, NOW + 5), Some((window(30.0, 2 * 3600), window(40.0, THREE_DAYS))), "both windows of the one account");
    // A window of the same reset that is told again says what is used so far, and a window never gives back.
    save_claude_as(&usage, &five(20.0, NOW + 9), Some("work"), NOW + 9).unwrap();
    assert_eq!(chip(&usage, NOW + 9).map(|(five, _)| five), Some(window(30.0, 2 * 3600)));
    // A window that is over is gone from what is read, and it does not come back with a reading of the other.
    assert_eq!(chip(&usage, NOW + 2 * 3600 + 1), Some((None, window(40.0, THREE_DAYS))));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_writer_that_says_no_account_and_a_file_that_says_none_are_taken_for_each_other_as_they_were() {
    let usage = folder("own");
    let label = |usage: &Path| serde_json::from_str::<Value>(&fs::read_to_string(usage.join(CLAUDE_FILE)).unwrap()).unwrap().get("account").cloned();
    // Writers that do not say put their windows together, as they did, and leave no name in the file.
    save_claude(&usage, &five(30.0, NOW), NOW).unwrap();
    save_claude(&usage, &week(40.0, NOW + 5), NOW + 5).unwrap();
    assert_eq!(chip(&usage, NOW + 5), Some((window(30.0, 2 * 3600), window(40.0, THREE_DAYS))));
    assert_eq!(label(&usage), None);
    // A file that says nobody's is taken up by the first account that names itself, which puts its window with what was known and says the name.
    save_claude_as(&usage, &five(35.0, NOW + 9), Some("work"), NOW + 9).unwrap();
    assert_eq!(chip(&usage, NOW + 9), Some((window(35.0, 2 * 3600), window(40.0, THREE_DAYS))));
    assert_eq!(label(&usage), Some(json!("work")));
    // MENDED to the new fact (it said that the window of a writer that does not say whose it is was added to the file of `work`): what it tells may be any login's, so a file that names an account is that
    // account's alone, and the week of the one that cannot say is not put in `work`'s windows. The name stays, and so do the windows as they were (`save_claude_as`).
    save_claude(&usage, &week(45.0, NOW + 12), NOW + 12).unwrap();
    assert_eq!(chip(&usage, NOW + 12), Some((window(35.0, 2 * 3600), window(40.0, THREE_DAYS))));
    assert_eq!(label(&usage), Some(json!("work")));
    // Another account that names itself takes the file whole, and the file says its name.
    save_claude_as(&usage, &week(7.0, NOW + 15), Some("team"), NOW + 15).unwrap();
    assert_eq!(chip(&usage, NOW + 15), Some((None, window(7.0, THREE_DAYS))));
    assert_eq!(label(&usage), Some(json!("team")));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_writer_that_knows_where_claude_code_ran_names_an_account_by_its_folder_and_the_own_login_by_none() {
    let usage = folder("on");
    let label = |usage: &Path| serde_json::from_str::<Value>(&fs::read_to_string(usage.join(CLAUDE_FILE)).unwrap()).unwrap().get("account").cloned();
    let work = usage.join("claude").join("work");
    save_claude_on(&usage, &five(30.0, NOW), Some(work.as_path()), NOW).unwrap();
    assert_eq!(label(&usage), Some(json!("work")), "the folder of the profile is its name");
    // The own login is no name that an account has: it takes the file whole from the account, and then puts its own readings together.
    save_claude_on(&usage, &week(10.0, NOW + 5), None, NOW + 5).unwrap();
    assert_eq!(chip(&usage, NOW + 5), Some((None, window(10.0, THREE_DAYS))));
    assert_ne!(label(&usage), Some(json!("work")));
    save_claude_on(&usage, &five(20.0, NOW + 9), None, NOW + 9).unwrap();
    assert_eq!(chip(&usage, NOW + 9), Some((window(20.0, 2 * 3600), window(10.0, THREE_DAYS))));
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn what_a_file_says_of_whose_it_is_is_no_business_of_whoever_reads_the_windows() {
    let usage = folder("label");
    let told = both(23.9, 41.2, NOW);
    save_claude_as(&usage, &told, Some("work"), NOW).unwrap();
    let path = usage.join(CLAUDE_FILE);
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(parse_claude_statusline(&text), Some(told.clone()), "the reader of the shape that Claude Code tells in reads the same windows, and the same time");
    assert_eq!(read_saved(&path), Some(told.clone()));
    assert_eq!(read_saved_of(&path), Some((told.clone(), Some("work".to_string()))));
    // The account's own folder has no name in it: it is one account's by where it is.
    let own = folder("label-own");
    save_claude(&own, &told, NOW).unwrap();
    assert_eq!(read_saved_of(&own.join(CLAUDE_FILE)), Some((told, None)));
    // A name that is not text is no name, and a file that has none says nobody's.
    fs::write(&path, r#"{"seen_at":1790000000,"account":5,"rate_limits":{"five_hour":{"used_percentage":1,"resets_at":1790007200}}}"#).unwrap();
    assert_eq!(read_saved_of(&path).map(|(_, account)| account), Some(None));
    let _ = fs::remove_dir_all(&usage);
    let _ = fs::remove_dir_all(&own);
}

/// What Claude Code gives its status line, as it says it: both windows.
fn report(five_used: f32, week_used: Option<f32>) -> String {
    let week = week_used.map_or(String::new(), |used| format!(r#","seven_day":{{"used_percentage":{used},"resets_at":{}}}"#, NOW + THREE_DAYS));
    format!(r#"{{"session_id":"s","workspace":{{"current_dir":"/w"}},"rate_limits":{{"five_hour":{{"used_percentage":{five_used},"resets_at":{}}}{week}}}}}"#, NOW + 2 * 3600)
}

/// A status line that is run on a profile of the store (`CLAUDE_CONFIG_DIR` is the profile's folder) tells the shared file whose it is, and one that is run on no profile says it is the person's own
/// login: two terminals on two logins do not give the chip a 5 hours of the one and a week of the other. The reports are stand-ins' (the words Claude Code writes on the command's input), never a real run.
#[test]
fn a_status_line_run_on_an_account_says_whose_reading_it_keeps_and_the_accounts_own_folders_stay_as_they_were() {
    let store = folder("store");
    let work = crate::accounts::add_in(&store, Product::Claude, "work", NOW).unwrap();
    let spare = crate::accounts::add_in(&store, Product::Claude, "spare", NOW).unwrap();
    let usage = store.join("usage");
    let _ = statusline(report(23.9, Some(41.2)).as_bytes(), &usage, Some(work.dir.as_path()), NOW);
    assert_eq!(chip(&usage, NOW), Some((window(23.9, 2 * 3600), window(41.2, THREE_DAYS))));
    // The other account tells its 5 hours alone: the file is its, and has no week.
    let _ = statusline(report(3.0, None).as_bytes(), &usage, Some(spare.dir.as_path()), NOW + 60);
    assert_eq!(chip(&usage, NOW + 60), Some((window(3.0, 2 * 3600), None)));
    // Each account's own folder has what that account told, and not what the other did.
    assert_eq!(read_claude(&work.dir, NOW + 60).map(|kept| (kept.five_hour, kept.week)), Some((window(23.9, 2 * 3600), window(41.2, THREE_DAYS))));
    assert_eq!(read_claude(&spare.dir, NOW + 60).map(|kept| (kept.five_hour, kept.week)), Some((window(3.0, 2 * 3600), None)));
    // A status line on no profile of the store is the person's own login, and the file says so: it takes the file whole from the account that told before it, and no window of that account's stays.
    let _ = statusline(report(1.0, Some(61.0)).as_bytes(), &usage, None, NOW + 120);
    assert_eq!(chip(&usage, NOW + 120), Some((window(1.0, 2 * 3600), window(61.0, THREE_DAYS))));
    // The own login puts its readings together as an account does (the same window keeps the larger figure).
    let _ = statusline(report(5.0, None).as_bytes(), &usage, None, NOW + 180);
    assert_eq!(chip(&usage, NOW + 180), Some((window(5.0, 2 * 3600), window(61.0, THREE_DAYS))));
    // MENDED to the new fact (it said that a writer that names no account joined what the file has, and the week became 70): a file that says it is the own login's is as named as an account's, and what a
    // writer that cannot say whose it is tells may be another login's, so the file stays as the own login left it (`save_claude_as`).
    save_claude(&usage, &week(70.0, NOW + 200), NOW + 200).unwrap();
    assert_eq!(chip(&usage, NOW + 200), Some((window(5.0, 2 * 3600), window(61.0, THREE_DAYS))));
    // And an account that tells after it takes the file whole again.
    let _ = statusline(report(2.0, None).as_bytes(), &usage, Some(spare.dir.as_path()), NOW + 240);
    assert_eq!(chip(&usage, NOW + 240), Some((window(2.0, 2 * 3600), None)));
    let _ = fs::remove_dir_all(&store);
}

/// What the file says whose reading it is, as it stands in the file: the name, and none where it says nobody's.
fn named(usage: &Path) -> Option<String> {
    read_saved_of(&usage.join(CLAUDE_FILE)).and_then(|(_, account)| account)
}

#[test]
fn a_writer_that_cannot_say_whose_reading_it_tells_leaves_the_reading_of_a_named_login_as_it_is() {
    let usage = folder("unnamed");
    save_claude_as(&usage, &both(30.0, 40.0, NOW), Some("work"), NOW).unwrap();
    let kept = fs::read_to_string(usage.join(CLAUDE_FILE)).unwrap();
    // It tells a later 5 hours (which the merge would have taken in place of `work`'s) and a lower week: they are not `work`'s, whoever's they are.
    let other = Limits { pools: Vec::new(), five_hour: Some(Window { used: 90.0, resets_at: NOW + 4 * 3600 }), week: window(2.0, THREE_DAYS), month: None, seen_at: NOW + 5, plan: None };
    save_claude(&usage, &other, NOW + 5).unwrap();
    assert_eq!(fs::read_to_string(usage.join(CLAUDE_FILE)).unwrap(), kept, "not a byte of the file moved");
    assert_eq!(chip(&usage, NOW + 5), Some((window(30.0, 2 * 3600), window(40.0, THREE_DAYS))));
    assert_eq!(named(&usage), Some("work".to_string()));
    // The person's own login is a login that names itself, and it is left as much alone as an account is.
    save_claude_on(&usage, &five(10.0, NOW + 10), None, NOW + 10).unwrap();
    assert_eq!((named(&usage).as_deref(), chip(&usage, NOW + 10)), (Some(OWN_LOGIN), Some((window(10.0, 2 * 3600), None))));
    save_claude(&usage, &week(99.0, NOW + 20), NOW + 20).unwrap();
    assert_eq!(chip(&usage, NOW + 20), Some((window(10.0, 2 * 3600), None)), "the week of one that cannot say is not the own login's");
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_writer_that_cannot_say_whose_reading_it_tells_takes_a_file_of_which_nothing_is_live_and_the_file_says_nobodys() {
    let usage = folder("unnamed-over");
    save_claude_as(&usage, &five(10.0, NOW), Some("work"), NOW).unwrap();
    // The 5 hours that the file holds are over: no reading of `work` is left to spoil, and a name that holds nothing is no reason to throw away what an agent tells.
    let later = NOW + 2 * 3600 + 1;
    assert_eq!(chip(&usage, later), None);
    save_claude(&usage, &week(3.0, later), later).unwrap();
    assert_eq!(chip(&usage, later), Some((None, window(3.0, THREE_DAYS))));
    assert_eq!(named(&usage), None);
    // From then on it is what it was before accounts were told apart: what cannot say joins it, and the first login that names itself takes it up.
    save_claude(&usage, &week(4.0, later + 5), later + 5).unwrap();
    assert_eq!(chip(&usage, later + 5), Some((None, window(4.0, THREE_DAYS))));
    save_claude_as(&usage, &week(2.0, later + 9), Some("team"), later + 9).unwrap();
    assert_eq!((named(&usage), chip(&usage, later + 9)), (Some("team".to_string()), Some((None, window(4.0, THREE_DAYS)))));
    let _ = fs::remove_dir_all(&usage);
}

/// The windows that the card of a reading says, in the order that presses most first, each with its period and its whole percent (`Said::ranked`), and the one that presses (`Said::pressing`).
fn card_of(usage: &Path, now: i64) -> Option<(Vec<(Period, u32)>, Option<(Period, u32)>)> {
    let card = said(&read_claude(usage, now)?, now, 0)?;
    Some((card.ranked().iter().map(|share| (share.period, share.part.percent)).collect(), card.pressing().map(|share| (share.period, share.part.percent))))
}

#[test]
fn after_a_switch_a_zero_that_the_new_account_just_told_and_the_windows_of_the_old_that_are_over_are_told_apart() {
    let usage = folder("switch-zero");
    let (work, team) = (usage.join("claude").join("work"), usage.join("claude").join("team"));
    // `work` has used much of both windows, and its week is what presses.
    save_claude_on(&usage, &both(55.0, 70.0, NOW), Some(work.as_path()), NOW).unwrap();
    assert_eq!(card_of(&usage, NOW), Some((vec![(Period::Week, 70), (Period::Five, 55)], Some((Period::Week, 70)))));
    // The person switches to `team`, whose 5 hours were just renewed: its 0% is a figure and the only one, and the 70% of the week of `work` is not behind it.
    save_claude_on(&usage, &five(0.0, NOW + 60), Some(team.as_path()), NOW + 60).unwrap();
    assert_eq!(card_of(&usage, NOW + 60), Some((vec![(Period::Five, 0)], Some((Period::Five, 0)))), "a zero that was told is a window, and it presses when it is all there is");
    // Where the new account told a week as well, the zero ranks under it, and when both are zero the card's order (the 5 hours first) says which presses.
    save_claude_on(&usage, &both(0.0, 12.0, NOW + 90), Some(team.as_path()), NOW + 90).unwrap();
    assert_eq!(card_of(&usage, NOW + 90), Some((vec![(Period::Week, 12), (Period::Five, 0)], Some((Period::Week, 12)))));
    save_claude_on(&usage, &both(0.0, 0.0, NOW + 100), Some(work.as_path()), NOW + 100).unwrap();
    assert_eq!(card_of(&usage, NOW + 100), Some((vec![(Period::Five, 0), (Period::Week, 0)], Some((Period::Five, 0)))), "work's own fresh zeros: neither is the other account's 12");
    // A window that is over is not a zero: when the 5 hours of `team` are past, its week is all that is told, and where nothing is left there is no card, and no 0%.
    save_claude_on(&usage, &both(0.0, 12.0, NOW + 110), Some(team.as_path()), NOW + 110).unwrap();
    let over = NOW + 2 * 3600 + 1;
    assert_eq!(card_of(&usage, over), Some((vec![(Period::Week, 12)], Some((Period::Week, 12)))), "the 5 hours that were over are no 0% beside the week");
    let gone = NOW + THREE_DAYS + 1;
    assert_eq!(card_of(&usage, gone), None, "every window is over: nothing is told, which is not the same as a figure of 0");
    let _ = fs::remove_dir_all(&usage);
}
