//! Whatever moves the account in use tells the feed that goes by login (`accounts_moved`), an order that only puts the accounts in another place moves no login, and after a rotation at a limit the feed
//! lets go of what the account that was left told and shows no figure for one that has told none. The accounts are made up in a folder of the test's own: no agent is run, no login is asked and nothing
//! of a person's is read. A test cannot see the shared feed nudged, so `MOVED` counts the telling for the test's thread, and `look` does what the window does with it.

use super::*;
use crate::accounts::{self, QuotaStatus};

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-moved-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A store with the Codex accounts `a` (in use), `b` and `c`.
fn three(name: &str) -> PathBuf {
    let store = folder(name);
    for profile in ["a", "b", "c"] {
        accounts::add_in(&store, Product::Codex, profile, NOW).unwrap();
    }
    store
}

/// What an agent told: `five` of the 5 hours used, the week a half of that, `ago` seconds before `NOW`.
fn told(five: f32, ago: i64) -> Limits {
    let window = |used: f32, resets_in: i64| Some(Window { used, resets_at: NOW + resets_in });
    Limits { pools: Vec::new(), five_hour: window(five, 3 * 3600), week: window(five / 2.0, 3 * 86_400), month: None, seen_at: NOW - ago, plan: Some("pro".to_string()) }
}

/// The 5 hours that the feed says Codex has used.
fn five(shown: &Shown) -> Option<f32> {
    shown.codex.as_ref()?.five_hour.map(|window| window.used)
}

/// The login that the store says Codex is on.
fn login_in(store: &Path) -> String {
    Logins::now_in(store, |_| false).of("Codex").expect("Codex has a login").to_string()
}

fn moved_so_far() -> u32 {
    MOVED.with(|moved| moved.get())
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

/// A look of the window at the feed: if the store was written since the last look the feed is told (what `accounts_moved` does in the app), and it reads with the logins that the store says are in use.
fn look(feed: &Mutex<Feed>, store: &Path, seen: &mut u32, read: impl FnOnce() -> Shown) -> Option<Shown> {
    if moved_so_far() != *seen {
        nudge(feed);
        *seen = moved_so_far();
    }
    poll_for(feed, true, &Logins::now_in(store, |_| false), read)
}

#[test]
fn whatever_moves_the_account_in_use_tells_the_feed_and_what_only_puts_the_accounts_in_another_order_leaves_the_login() {
    type Move = fn(&Path);
    let moves: [(&str, Move); 4] = [
        ("use", |store| {
            accounts::use_profile_in(store, Product::Codex, "b", NOW).unwrap();
        }),
        ("the chip", |store| {
            accounts::cycle_profile_in(store, Product::Codex, NOW).unwrap();
        }),
        ("the rotation at a limit", |store| {
            accounts::rotate_on_limit_in(store, Product::Codex, "a", NOW).unwrap().expect("b is ready");
        }),
        ("a limit met where the rotation is asked for", |store| {
            accounts::set_auto_rotate_in(store, Some(Product::Codex), true).unwrap();
            let outcome = accounts::on_rate_limit_in(store, Product::Codex, "You've hit your usage limit.", NOW).expect("Codex has accounts");
            assert!(outcome.auto_rotated, "the account in use was switched");
        }),
    ];
    for (what, make) in moves {
        let store = three("moves");
        assert_eq!(login_in(&store), "a");
        let before = moved_so_far();
        make(&store);
        assert_eq!(login_in(&store), "b", "{what}: the account in use moved");
        assert!(moved_so_far() > before, "{what}: the feed was not told that the accounts moved, so it shows what the account that was left told, under the name of the new one, until its next turn");
        let _ = fs::remove_dir_all(&store);
    }
    // A new order moves none of the logins, and the feed that was told is no worse for it: it reads at once and finds the same login.
    let store = three("orders");
    let feed = Mutex::new(Feed::empty());
    let mut seen = moved_so_far();
    look(&feed, &store, &mut seen, || Shown { codex: Some(told(40.0, 10)), ..Shown::default() }).expect("the first look");
    let shown = names(&["a", "b", "c"]);
    let put = accounts::order::moved_in_a_click(&store, Product::Codex, "c", "a", &shown).unwrap().expect("c is put before a");
    assert_eq!(login_in(&store), "a", "an order moves no account in use");
    let put = accounts::order::stepped_in_a_click(&store, Product::Codex, "b", true, &put).unwrap().expect("b is put one place up");
    assert_eq!(login_in(&store), "a");
    assert!(accounts::order::reset_in_a_click(&store, Product::Codex).unwrap(), "the order was put back to the names'");
    assert_eq!(login_in(&store), "a");
    let found = look(&feed, &store, &mut seen, Shown::default).expect("the writes told the feed, so this look is at once");
    assert_eq!(five(&found), Some(40.0), "the login did not move: what a told is still a's, old by its age");
    drop(put);
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn after_the_rotation_at_a_limit_the_feed_lets_go_of_the_account_that_was_left_and_shows_no_figure_for_the_one_that_has_told_none() {
    let store = three("rotation-feed");
    // The person's order puts c before a. b is close to its limit and c has told nothing: its remainder is unknown, which is ready, and ready goes before close.
    accounts::order::moved_in_a_click(&store, Product::Codex, "c", "a", &names(&["a", "b", "c"])).unwrap();
    accounts::set_status_in(&store, Product::Codex, "b", QuotaStatus::Warning, NOW).unwrap();
    let page = accounts::standing::standings_in(&store, Product::Codex, NOW, 0);
    let next = page.iter().find(|row| row.place == accounts::standing::Place::Next).map(|row| row.info.profile.clone());
    assert_eq!(next.as_deref(), Some("c"), "an unknown remainder is ready, and ready goes before close");
    assert_eq!(accounts::another_ready_profile_in(&store, Product::Codex, NOW).map(|profile| profile.profile), next, "`Switch account` offers the one the page calls next");

    let feed = Mutex::new(Feed::empty());
    let mut seen = moved_so_far();
    let found = look(&feed, &store, &mut seen, || Shown { codex: Some(told(97.0, 20)), ..Shown::default() }).expect("the first look");
    assert_eq!(five(&found), Some(97.0), "a is in use and told 97%");
    let moved = accounts::rotate_on_limit_with_error_in(&store, Product::Codex, "a", Some("You've hit your usage limit."), NOW).unwrap().expect("c is ready");
    assert_eq!(moved.profile, "c", "the rotation moves to the account that the page called next");
    assert_eq!(login_in(&store), "c");
    let found = look(&feed, &store, &mut seen, Shown::default).expect("the accounts moved: the next look reads at once, and not in a minute");
    assert_eq!(found.codex, None, "nothing of a's 97% stands under c, and no 0% is made up for it");
    let row = accounts::list_in(&store, Some(Product::Codex), NOW).into_iter().find(|row| row.profile == "c").expect("c is listed");
    assert_eq!((row.five_hour_pct, row.seven_day_pct), (None, None), "an account that has told none has no figure on the page either");
    assert_eq!(row.status.effective(NOW), QuotaStatus::Ok, "and it is ready");
    // c tells, and its own figure is what is shown.
    nudge(&feed);
    let found = look(&feed, &store, &mut seen, || Shown { codex: Some(told(12.0, 0)), ..Shown::default() }).expect("due again");
    assert_eq!(five(&found), Some(12.0));
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn a_reading_or_an_answer_that_comes_after_the_rotation_is_the_account_that_was_lefts_and_is_let_go_of() {
    // A read of the limits that began on a, and ends after the rotation moved the account in use to b.
    let store = three("late");
    let feed = Mutex::new(Feed::empty());
    let mut seen = moved_so_far();
    let on_a = Logins::now_in(&store, |_| false);
    poll_for(&feed, true, &on_a, || {
        accounts::rotate_on_limit_in(&store, Product::Codex, "a", NOW).unwrap().expect("b is ready");
        Shown { codex: Some(told(97.0, 0)), ..Shown::default() }
    })
    .expect("the first look");
    let found = look(&feed, &store, &mut seen, Shown::default).expect("the rotation told the feed, so the next look is at once");
    assert_eq!(found.codex, None, "what the read of a brought after the move does not stay under b");

    // An answer that a program gave to the question put to a, after the rotation moved the account in use.
    let asking = three("late-asked");
    let _held = accounts::accounts_dir_for_test(&asking);
    assert_eq!(login::on(Product::Codex).login, "a", "the question began on a");
    accounts::rotate_on_limit_in(&asking, Product::Codex, "a", NOW).unwrap().expect("b is ready");
    assert_eq!(login::on(Product::Codex).login, "b", "and the account in use moved before it was answered");
    codex_ask::settle(Ok(told(61.0, 0)), NOW, "a");
    assert_eq!(codex_ask::asked(NOW), None, "a's answer is not b's");
    assert_eq!(at_hand::outcome_of("Codex"), None, "nor is what came of the question");
    codex_ask::settle(Ok(told(15.0, 0)), NOW, "b");
    assert_eq!(codex_ask::asked(NOW).and_then(|asked| asked.five_hour).map(|window| window.used), Some(15.0), "the question that was put to b is b's own");
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&asking);
}
