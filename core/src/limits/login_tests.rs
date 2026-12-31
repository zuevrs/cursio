//! A reading of the limits is of the login that told it, and the login is all that tells: two accounts of one provider may be on one plan and say the same words, and the account that was left must not
//! stand under the name of the one in use, however new its numbers are. Every test has a store of accounts, a folder and a feed of its own (`FEED`, the person's own store and folders are never touched),
//! nothing asks a program or an account, and the readings and the account folders are made up.

use super::*;
use crate::accounts;

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-login-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn window(used: f32, resets_in: i64) -> Option<Window> {
    Some(Window { used, resets_at: NOW + resets_in })
}

/// What an agent told `ago` seconds before `NOW`: the 5 hours reset in three, the week in three days, and the plan is `pro` for every account here.
fn told(five: f32, week: f32, ago: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(five, 3 * 3600), week: window(week, 3 * 86_400), month: None, seen_at: NOW - ago, plan: Some("pro".to_string()) }
}

fn empty_feed() -> Mutex<Feed> {
    Mutex::new(Feed::empty())
}

/// The logins of Claude Code, Codex and omp, all of one name: what a test says of who is in use.
fn on(login: &str) -> Logins {
    Logins::none().with(Product::Claude.name(), login).with(Product::Codex.name(), login).with(Product::Omp.name(), login)
}

/// The 5 hours that `shown` says the agent of this name has used.
fn five(shown: &Shown, name: &str) -> Option<f32> {
    shown.of(name)?.five_hour.map(|window| window.used)
}

#[test]
fn the_login_is_the_name_of_the_profile_in_use_and_the_own_login_where_none_is_or_the_person_chose_the_folder() {
    let store = folder("on");
    let var = accounts::env_var(Product::Codex).expect("Codex is given its folder by a variable");
    let own = login::On { login: OWN_LOGIN.to_string(), env: None };
    assert_eq!(login::on_in(&store, Product::Codex, |_| false), own, "no account is in use");
    let work = accounts::add_in(&store, Product::Codex, "work", NOW).unwrap();
    accounts::add_in(&store, Product::Codex, "team", NOW).unwrap();
    assert_eq!(login::on_in(&store, Product::Codex, |_| false), login::On { login: "work".to_string(), env: Some((var, work.dir.clone())) }, "the first account that is added is in use");
    let team = accounts::use_profile_in(&store, Product::Codex, "team", NOW).unwrap();
    assert_eq!(login::on_in(&store, Product::Codex, |_| false), login::On { login: "team".to_string(), env: Some((var, team.dir.clone())) });
    assert_eq!(login::on_in(&store, Product::Codex, |name| name == var), own, "a folder that the person set is theirs, and no profile replaces it");
    assert_eq!(login::on_in(&store, Product::Claude, |_| false), own, "each agent has its own accounts");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn a_reading_belongs_to_the_login_it_says_and_one_that_says_none_to_the_own_login_alone() {
    assert!(login::belongs(Some("work"), Some("work")));
    assert!(!login::belongs(Some("team"), Some("work")));
    assert!(!login::belongs(Some(OWN_LOGIN), Some("work")));
    assert!(!login::belongs(Some(""), Some("work")));
    assert!(!login::belongs(None, Some("work")), "it may be any login's, and is not put under this one's");
    assert!(login::belongs(None, Some(OWN_LOGIN)), "before logins were named there was the own login's alone");
    assert!(login::belongs(Some("work"), None) && login::belongs(None, None), "where no login in use is known every reading is taken, as it was");
}

#[test]
fn a_profiles_folder_is_read_for_its_login_alone_and_any_other_folder_for_the_own_login() {
    let store = folder("homes");
    let work = accounts::profile_dir_in(&store, Product::Codex, "work");
    let team = accounts::profile_dir_in(&store, Product::Codex, "team");
    let default_home = folder("homes-default");
    let in_use = |home: &Path, who: Option<&str>| login::home_is_in_use(&store, Product::Codex, home, who);
    assert!(in_use(&work, Some("work")));
    assert!(!in_use(&team, Some("work")), "the folder of another account");
    assert!(!in_use(&default_home, Some("work")), "what the own login's sessions say is not work's");
    assert!(in_use(&default_home, Some(OWN_LOGIN)));
    assert!(in_use(&default_home, None) && in_use(&team, None), "where no login is known, as it was");
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&default_home);
}

#[test]
fn the_logins_that_are_held_say_which_agent_moved_and_the_first_look_moves_none() {
    let mut held = Logins::none();
    assert!(held.settle_to(&on("work")).is_empty(), "none was held: nothing was told under a login that was left");
    assert!(held.settle_to(&on("work")).is_empty());
    assert_eq!(held.settle_to(&Logins::none().with(Product::Codex.name(), "team")), [Product::Codex.name()], "Codex moved from work to team");
    assert_eq!(held.of(Product::Codex.name()), Some("team"));
    assert_eq!(held.of(Product::Claude.name()), Some("work"), "an agent that is not named in what is settled to stays as it was");
    assert_eq!(held.of(Product::Antigravity.name()), None, "and one that never was named has none");
}

#[test]
fn two_logins_of_one_plan_say_alike_and_only_the_login_tells_whose_a_reading_is() {
    let feed = empty_feed();
    // `work` and `team` are both on `pro`. Work was told twenty seconds ago, and is the newer.
    let found = poll_for(&feed, true, &on("work"), || Shown { codex: Some(told(80.0, 40.0, 20)), ..Shown::default() }).expect("it was due");
    assert_eq!(five(&found, "Codex"), Some(80.0));
    // The person turns to `team`, whose own files say what was used ten minutes ago: older than work's, and all that is known of team.
    lock(&feed).last = None;
    let found = poll_for(&feed, true, &on("team"), || Shown { codex: Some(told(10.0, 5.0, 600)), ..Shown::default() }).expect("due again");
    assert_eq!(five(&found, "Codex"), Some(10.0), "team's own, and not work's 80 for being newer and of the same plan");
    assert_eq!(five(&lock(&feed).shown, "Codex"), Some(10.0), "and it is what the feed holds");
    assert_eq!(found.codex.as_ref().and_then(|codex| codex.plan.as_deref()), Some("pro"));
}

#[test]
fn a_login_that_has_told_nothing_yet_shows_nothing_and_not_the_numbers_of_the_one_before_or_a_zero() {
    let feed = empty_feed();
    poll_for(&feed, true, &on("work"), || Shown { codex: Some(told(80.0, 40.0, 20)), omp: Some(told(5.0, 5.0, 20)), ..Shown::default() }).expect("it was due");
    lock(&feed).last = None;
    let found = poll_for(&feed, true, &on("spare"), Shown::default).expect("due again");
    assert_eq!(found, Shown::default(), "unknown is no reading at all, so no line is drawn and no 0% stands in its place");
}

#[test]
fn the_agents_whose_login_did_not_move_keep_what_they_told() {
    let feed = empty_feed();
    let both = |codex: &str, omp: &str| Logins::none().with(Product::Codex.name(), codex).with(Product::Omp.name(), omp);
    poll_for(&feed, true, &both("work", "work"), || Shown { codex: Some(told(80.0, 40.0, 20)), omp: Some(told(30.0, 5.0, 20)), ..Shown::default() }).expect("it was due");
    lock(&feed).last = None;
    let found = poll_for(&feed, true, &both("team", "work"), Shown::default).expect("due again");
    assert_eq!(found.codex, None, "Codex is on team");
    assert_eq!(five(&found, "omp"), Some(30.0), "omp is on the same login, and what it told stands, old by its age");
}

#[test]
fn a_switch_and_a_switch_back_bring_nothing_of_the_other_login_either_and_a_failed_read_after_it_changes_nothing() {
    let feed = empty_feed();
    poll_for(&feed, true, &on("work"), || Shown { codex: Some(told(80.0, 40.0, 20)), ..Shown::default() }).expect("it was due");
    lock(&feed).last = None;
    poll_for(&feed, true, &on("team"), || Shown { codex: Some(told(10.0, 5.0, 600)), ..Shown::default() }).expect("due again");
    lock(&feed).last = None;
    let found = poll_for(&feed, true, &on("work"), Shown::default).expect("due again");
    assert_eq!(found.codex, None, "work again: team's 10 is not work's, and what work told before it was left is not kept for it either");
    // A read that finds nothing leaves the feed as it was: nothing.
    lock(&feed).last = None;
    assert_eq!(poll_for(&feed, true, &on("work"), Shown::default).expect("due again"), Shown::default());
    lock(&feed).last = None;
    let found = poll_for(&feed, true, &on("work"), || Shown { codex: Some(Limits { five_hour: None, ..told(0.0, 41.0, 5) }), ..Shown::default() }).expect("due again");
    assert_eq!((five(&found, "Codex"), found.codex.and_then(|codex| codex.week).map(|week| week.used)), (None, Some(41.0)), "a partial reading is shown as it is: no 5 hours, and no 0% in their place");
}

#[test]
fn what_an_agent_was_asked_is_let_go_of_with_the_login_it_was_asked_on() {
    let _answering = codex_ask::answer_in_test(Ok(told(61.0, 20.0, 10)));
    assert!(codex_ask::ask_now("Codex"));
    assert_eq!(codex_ask::asked(NOW).and_then(|asked| asked.five_hour).map(|window| window.used), Some(61.0), "work was asked");
    assert_eq!(at_hand::outcome_of("Codex"), Some(at_hand::Outcome::Told));
    let feed = empty_feed();
    poll_for(&feed, true, &on("work"), Shown::default).expect("it was due");
    assert!(codex_ask::asked(NOW).is_some(), "the same login: what it said is what the read takes");
    lock(&feed).last = None;
    poll_for(&feed, true, &on("team"), Shown::default).expect("due again");
    assert_eq!(codex_ask::asked(NOW), None, "team is in use: what work was asked is not team's");
    assert_eq!(at_hand::outcome_of("Codex"), None, "nor is what came of it");
}

#[test]
fn a_move_of_the_accounts_makes_the_next_look_read_at_once_and_that_read_lets_go_of_the_login_that_was_left() {
    let feed = empty_feed();
    poll_for(&feed, true, &on("work"), || Shown { codex: Some(told(80.0, 40.0, 20)), ..Shown::default() }).expect("it was due");
    assert!(!due(true, false, lock(&feed).last, Instant::now()), "a minute has not passed");
    nudge(&feed);
    assert!(due(true, false, lock(&feed).last, Instant::now()), "the accounts moved: the next look reads at once");
    let found = poll_for(&feed, true, &on("team"), Shown::default).expect("it was due");
    assert_eq!(found.codex, None);
}

#[test]
fn claude_codes_file_is_read_for_the_login_in_use_only_though_it_holds_what_the_account_that_told_last_said() {
    let dir = folder("claude");
    let usage = usage_dir_in(&dir);
    fs::create_dir_all(&usage).unwrap();
    let work = accounts::profile_dir_in(&dir, Product::Claude, "work");
    let team = accounts::profile_dir_in(&dir, Product::Claude, "team");
    let read = |whose: &Logins| read_claude_for(&usage, NOW, whose).and_then(|told| told.five_hour).map(|window| window.used);
    save_claude_on(&usage, &told(70.0, 30.0, 0), Some(work.as_path()), NOW).unwrap();
    assert_eq!(read(&on("work")), Some(70.0));
    assert_eq!(read(&on("team")), None, "the file holds work's reading, and it is not team's");
    assert_eq!(read(&on(OWN_LOGIN)), None, "nor the person's own login's");
    assert_eq!(read(&Logins::none()), Some(70.0), "where no login is known the file is read whole, as it was");
    // Team tells, on the same plan and with numbers that look just as good: the file is team's now, and work has none.
    save_claude_on(&usage, &told(12.0, 3.0, 0), Some(team.as_path()), NOW).unwrap();
    assert_eq!(read(&on("team")), Some(12.0));
    assert_eq!(read(&on("work")), None);
    // A status line that ran on no profile is the own login's, and a writer that could not say whose it is says nobody's.
    save_claude_on(&usage, &told(50.0, 10.0, 0), None, NOW + 1).unwrap();
    assert_eq!((read(&on(OWN_LOGIN)), read(&on("team"))), (Some(50.0), None));
    let _ = fs::remove_dir_all(&dir);
    let unnamed = folder("claude-unnamed");
    save_claude(&unnamed, &told(33.0, 10.0, 0), NOW).unwrap();
    let read_unnamed = |whose: &Logins| read_claude_for(&unnamed, NOW, whose).and_then(|told| told.five_hour).map(|window| window.used);
    assert_eq!((read_unnamed(&on(OWN_LOGIN)), read_unnamed(&on("work"))), (Some(33.0), None), "a reading that does not say whose it is, is the own login's and no account's");
    let _ = fs::remove_dir_all(&unnamed);
}

#[test]
fn what_claude_code_told_on_the_account_in_use_is_found_in_its_own_folder_where_the_shared_file_names_another() {
    let dir = folder("claude-own-folder");
    let usage = usage_dir_in(&dir);
    fs::create_dir_all(&usage).unwrap();
    let work = accounts::add_in(&dir, Product::Claude, "work", NOW).unwrap();
    let team = accounts::add_in(&dir, Product::Claude, "team", NOW).unwrap();
    let _held = accounts::accounts_dir_for_test(&dir);
    let read = |whose: &Logins| read_claude_for(&usage, NOW, whose).and_then(|told| told.five_hour).map(|window| window.used);
    // Team told ten minutes ago and its own folder kept it; then work told, and the file that is shared holds work's.
    save_claude(&team.dir, &told(12.0, 3.0, 600), NOW - 600).unwrap();
    save_claude_on(&usage, &told(70.0, 30.0, 0), Some(work.dir.as_path()), NOW).unwrap();
    assert_eq!(read(&on("work")), Some(70.0));
    assert_eq!(read(&on("team")), Some(12.0), "team's folder has what team told, old by its age, and what the file says is work's");
    assert_eq!(read(&on(OWN_LOGIN)), None, "the person's own login has no folder in the store, and the file is not its");
    assert_eq!(read(&on("spare")), None, "a login that the store has no folder for has nothing");
    // What team tells next is the later one, in the file and in its folder.
    save_claude_on(&usage, &told(15.0, 4.0, 0), Some(team.dir.as_path()), NOW + 1).unwrap();
    assert_eq!(read(&on("team")), Some(15.0));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_kept_reading_is_taken_by_the_login_it_was_told_on_and_by_no_other() {
    let dir = folder("kept");
    let usage = usage_dir_in(&dir);
    let shown = Shown { codex: Some(told(41.0, 12.0, 300)), omp: Some(told(75.0, 5.0, 120)), ..Shown::default() };
    last::keep(&usage, &shown, &on("work")).unwrap();
    assert_eq!(last::kept(&usage, NOW, &on("work")).codex, shown.codex, "the login that told it");
    assert_eq!(last::kept(&usage, NOW, &on("team")), Shown::default(), "another login of the same plan");
    assert_eq!(last::kept(&usage, NOW, &on(OWN_LOGIN)), Shown::default(), "and the person's own");
    assert_eq!(last::kept(&usage, NOW, &Logins::none()).codex, shown.codex, "where no login is known, as it was");
    let split = last::kept(&usage, NOW, &Logins::none().with(Product::Codex.name(), "work").with(Product::Omp.name(), "team"));
    assert_eq!((split.codex.is_some(), split.omp.is_some()), (true, false), "each agent is taken by its own login");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_was_kept_before_logins_were_named_is_the_own_logins_and_no_accounts() {
    let dir = folder("legacy");
    let usage = usage_dir_in(&dir);
    let shown = Shown { codex: Some(told(41.0, 12.0, 300)), ..Shown::default() };
    last::keep(&usage, &shown, &Logins::none()).unwrap();
    let text = fs::read_to_string(usage.join("limits-last.json")).unwrap();
    assert!(!text.contains("login"), "no login was known when it was kept: none is said");
    assert_eq!(last::kept(&usage, NOW, &on(OWN_LOGIN)).codex, shown.codex, "the person who has no account has what was kept");
    assert_eq!(last::kept(&usage, NOW, &on("work")), Shown::default(), "an account has not: it may be anybody's");
    // A word of a login that is not one is not one either: it is taken for none.
    let key = Product::Codex.key();
    let odd = |word: &str| format!(r#"{{"{key}": {{"seen_at": {}, "login": {word}, "rate_limits": {{"five_hour": {{"used_percentage": 40, "resets_at": {}}}}}}}}}"#, NOW - 60, NOW + 3600);
    for word in ["5", "null", "[]", "{}"] {
        assert_eq!(last::read_text(&odd(word), NOW, &on("work")), Shown::default(), "login {word}");
        assert!(last::read_text(&odd(word), NOW, &on(OWN_LOGIN)).codex.is_some(), "login {word}");
    }
    assert_eq!(last::read_text(&odd("\"\""), NOW, &on("work")), Shown::default(), "a login with no name is no login of a profile");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_run_on_another_login_starts_with_nothing_the_last_run_kept_and_one_on_the_same_login_with_it_old_by_its_age() {
    let dir = folder("restart");
    let usage = usage_dir_in(&dir);
    last::keep(&usage, &Shown { codex: Some(told(41.0, 12.0, 3600)), omp: Some(told(75.0, 5.0, 3600)), ..Shown::default() }, &on("work")).unwrap();
    let work = accounts::profile_dir_in(&dir, Product::Claude, "work");
    save_claude_on(&usage, &told(10.0, 20.0, 3600), Some(work.as_path()), NOW - 3600).unwrap();
    let seeded = |whose: &Logins| {
        let feed = empty_feed();
        seed(&feed, &usage, NOW, whose);
        let shown = lock(&feed).shown.clone();
        shown
    };
    let again = seeded(&on("work"));
    assert_eq!((five(&again, "Claude Code"), five(&again, "Codex"), five(&again, "omp")), (Some(10.0), Some(41.0), Some(75.0)), "work again: what work told, and its age says it is old");
    assert_eq!(seeded(&on("team")), Shown::default(), "team: nothing of work's, whatever the plan");
    assert_eq!(seeded(&on(OWN_LOGIN)), Shown::default(), "the person's own login: the same");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_run_that_has_told_nothing_leaves_what_another_login_kept_for_that_login_to_find_and_no_other() {
    let dir = folder("kept-aside");
    let usage = usage_dir_in(&dir);
    let shown = Shown { codex: Some(told(41.0, 12.0, 300)), ..Shown::default() };
    last::keep(&usage, &shown, &on("work")).unwrap();
    last::keep(&usage, &Shown::default(), &on("team")).unwrap();
    assert_eq!(last::kept(&usage, NOW, &on("work")).codex, shown.codex, "nothing was told on team, and what work kept is as it was");
    assert_eq!(last::kept(&usage, NOW, &on("team")), Shown::default());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn only_the_name_of_a_profile_is_kept_of_an_account_and_no_file_of_it_is_read_to_name_it() {
    let store = folder("name-only");
    let work = accounts::add_in(&store, Product::Codex, "work", NOW).unwrap();
    fs::write(work.dir.join("auth.json"), r#"{"marker":"CONTENT-OF-THE-ACCOUNT-FOLDER"}"#).unwrap();
    let logins = Logins::now_in(&store, |_| false);
    assert_eq!(logins.of("Codex"), Some("work"));
    let usage = folder("name-only-usage");
    last::keep(&usage, &Shown { codex: Some(Limits { plan: None, ..told(10.0, 5.0, 0) }), ..Shown::default() }, &logins).unwrap();
    let text = fs::read_to_string(usage.join("limits-last.json")).unwrap();
    assert!(!text.contains("CONTENT-OF-THE-ACCOUNT-FOLDER"), "nothing of what is in an account's folder is kept");
    let kept: Value = serde_json::from_str(&text).unwrap();
    let entry = kept.as_object().unwrap().get(Product::Codex.key()).and_then(Value::as_object).expect("Codex told");
    let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["login", "rate_limits", "seen_at"], "when it was told, what, and by whose name: nothing else of an account");
    assert_eq!(entry.get("login").and_then(Value::as_str), Some("work"));
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}
