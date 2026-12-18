//! A Thread of one account is shown what the feed holds of THAT account and of no other (`shown_on`, `feed_is_of`). The feed holds what the account in use told, so a Thread that was begun on the first
//! account of an agent and stands where it was while the second is in use has nothing in it that is its own: not the numbers, and not the time at which a window resets. Two accounts that are made up, in a
//! store and folders of the test's own; no agent is run, nothing is asked of one and no login is read.

use super::*;
use crate::accounts;

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-thread-account-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// What an agent told: the 5 hours are full and reset `five_in` seconds after `NOW`.
fn full(five_in: i64) -> Limits {
    Limits { five_hour: Some(Window { used: 100.0, resets_at: NOW + five_in }), week: None, month: None, seen_at: NOW, plan: Some("pro".to_string()) }
}

/// When the 5 hours of a reading reset.
fn reset(told: Option<Limits>) -> Option<i64> {
    told?.five_hour.map(|window| window.resets_at)
}

/// A store with the made-up accounts `first` (in use, being the first) and `second` of `product`.
fn two_accounts(product: Product, name: &str) -> PathBuf {
    let store = folder(name);
    accounts::add_in(&store, product, "first", NOW).unwrap();
    accounts::add_in(&store, product, "second", NOW).unwrap();
    store
}

#[test]
fn a_thread_is_on_the_account_that_its_run_names_and_the_own_login_is_the_one_that_is_named_none() {
    let on = |login: &str| Logins::none().with("Codex", login);
    assert!(on("first").is_on("Codex", Some("first")));
    assert!(!on("first").is_on("Codex", Some("second")), "another account's");
    assert!(!on("first").is_on("Codex", Some("")), "and not the person's own login either");
    assert!(on(OWN_LOGIN).is_on("Codex", Some("")), "the person's own login is the run that names no folder");
    assert!(!on(OWN_LOGIN).is_on("Codex", Some("first")));
    // Nothing known of who is whose, or a Thread that told nothing of its account: it is taken to be on the one in use, as before accounts were told apart.
    for account in [Some("first"), Some(""), None] {
        assert!(Logins::none().is_on("Codex", account), "no login is known: {account:?}");
    }
    assert!(on("first").is_on("Codex", None) && on(OWN_LOGIN).is_on("Codex", None));
    // A run tells the name of a folder cut short, and the same cut is what it is held to.
    let long = "a".repeat(100);
    let told = crate::vendors::session_actions::Said::account_name(Path::new(&long));
    assert!(told.len() < long.len(), "the name that a run tells is cut");
    assert!(on(&long).is_on("Codex", Some(&told)));
}

#[test]
fn a_thread_of_the_first_account_is_shown_its_own_reset_and_never_the_seconds_while_the_second_is_in_use_and_again_when_the_first_is() {
    let store = two_accounts(Product::Codex, "flow");
    let _held = accounts::accounts_dir_for_test(&store);
    let (first_at, second_at) = (3000, 7000);
    assert_eq!(login::on(Product::Codex).login, "first");
    // The first account is in use, and what Codex told of it is in the feed.
    codex_ask::settle(Ok(full(first_at)), NOW, "first");
    assert_eq!(reset(shown_on("Codex", Some("first"))), Some(NOW + first_at));
    assert_eq!(shown_on("Codex", Some("second")), None, "a Thread of the second account has none of the first's");
    assert_eq!(shown_on("Codex", Some("")), None, "nor one on the person's own login");
    assert_eq!(reset(shown_on("Codex", None)), Some(NOW + first_at), "a Thread that told nothing of its account is on the one in use, as before");

    // The person turns to the second account: what Codex tells now is the second's, with a reset of its own.
    accounts::use_profile_in(&store, Product::Codex, "second", NOW).unwrap();
    assert_eq!(login::on(Product::Codex).login, "second");
    assert_eq!(shown_on("Codex", Some("first")), None, "the first account is not in use: what the feed holds is not its Thread's");
    codex_ask::settle(Ok(full(second_at)), NOW, "second");
    assert_eq!(shown_on("Codex", Some("first")), None, "the second's numbers are not shown to the old Thread of the first, and nothing stands in their place: not known is not a zero");
    assert_eq!(reset(shown_on("Codex", Some("second"))), Some(NOW + second_at), "the Thread of the second account has them");

    // And back to the first: its own reset is what its Thread is shown again, and the second's Thread has none of it.
    accounts::use_profile_in(&store, Product::Codex, "first", NOW).unwrap();
    assert_eq!(shown_on("Codex", Some("second")), None);
    codex_ask::settle(Ok(full(first_at)), NOW, "first");
    assert_eq!(reset(shown_on("Codex", Some("first"))), Some(NOW + first_at));
    assert_eq!(shown_on("Codex", Some("second")), None);
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn an_agent_that_has_no_accounts_keeps_showing_its_reading_to_its_threads_whatever_the_store_says() {
    let store = two_accounts(Product::Codex, "no-accounts");
    let _held = accounts::accounts_dir_for_test(&store);
    // Antigravity has no folder to be put on: its Threads run on the person's own login, which is the login the feed holds for it.
    antigravity_ask::settle(Ok(full(3000)), NOW, OWN_LOGIN);
    assert_eq!(reset(shown_on("Antigravity", Some(""))), Some(NOW + 3000));
    accounts::use_profile_in(&store, Product::Codex, "second", NOW).unwrap();
    assert_eq!(reset(shown_on("Antigravity", Some(""))), Some(NOW + 3000), "an account of Codex is nothing to it");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn what_the_feed_holds_is_of_the_login_it_was_settled_to_until_it_is_settled_again() {
    let store = two_accounts(Product::Codex, "settled");
    let _held = accounts::accounts_dir_for_test(&store);
    let mut feed = Feed::empty();
    feed.settle(&Logins::now());
    assert!(feed.logins.is_on("Codex", Some("first")) && !feed.logins.is_on("Codex", Some("second")));
    // The store is written: until the feed is read again (the window does it at once) it still holds the first account's numbers, and says so, which is true of them.
    accounts::use_profile_in(&store, Product::Codex, "second", NOW).unwrap();
    assert!(feed.logins.is_on("Codex", Some("first")), "what it holds is still the first's");
    assert!(!feed.logins.is_on("Codex", Some("second")), "and the second's Thread is not shown them in that moment");
    feed.settle(&Logins::now());
    assert!(!feed.logins.is_on("Codex", Some("first")) && feed.logins.is_on("Codex", Some("second")));
    let _ = fs::remove_dir_all(&store);
}
