//! A Thread of one account is shown what the feed holds of THAT account and of no other (`shown_on`, `feed_is_of`). The feed holds what the account in use told, so a Thread that was begun on the first
//! account of an agent and stands where it was while the second is in use has nothing in it that is its own: not the numbers, and not the time at which a window resets. Two accounts that are made up, in a
//! store and folders of the test's own; no agent is run, nothing is asked of one and no login is read. What the plan chip, the line under the field and the strip of a limit ahead say for a Thread is
//! `said_on`, made of the same reading; what stands in the feed of a snapshot that was left (the feed that has not yet seen the account move, and the file that a run kept) is looked at here with a feed
//! of the test's own.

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
    Limits { pools: Vec::new(), five_hour: Some(Window { used: 100.0, resets_at: NOW + five_in }), week: None, month: None, seen_at: NOW, plan: Some("pro".to_string()) }
}

/// What an agent told: `used` per cent of the 5 hours, which reset `five_in` seconds after `NOW`.
fn partly(used: f32, five_in: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: NOW + five_in }), week: None, month: None, seen_at: NOW, plan: Some("pro".to_string()) }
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
    let other = format!("{long}b");
    assert!(!on(&other).is_on("Codex", Some(&told)), "a shared prefix is not a shared reset");
    assert!(!on(&long).is_on("Codex", Some(&long[..64])), "an older, ambiguous label proves no account");
    assert!(!crate::vendors::session_actions::Said::full_account_name(&told));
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

/// What a feed says to the Thread of each account, in this order: the first's, the second's, one on the person's own login, and one that told nothing of its account. The time at which the 5 hours reset.
fn said_to_threads(feed: &Feed) -> [Option<i64>; 4] {
    [Some("first"), Some("second"), Some(""), None].map(|account| reset(feed.reading_on("Codex", account)))
}

#[test]
fn a_snapshot_in_a_feed_that_has_not_seen_the_account_move_is_the_first_threads_alone_and_nobodys_once_it_has_until_the_second_tells() {
    let store = two_accounts(Product::Codex, "stale-feed");
    let _held = accounts::accounts_dir_for_test(&store);
    let mut feed = Feed::empty();
    feed.settle(&Logins::now());
    feed.shown.put("Codex", partly(40.0, 3000));
    assert_eq!(said_to_threads(&feed), [Some(NOW + 3000), None, None, Some(NOW + 3000)], "the first account is in use and told: its Thread has it and the second's has none of it");

    // The person turns to the second account. Until the feed has seen it move (the window does at its next tick) it still holds the first's numbers, which are the first's alone: the second's Thread is not
    // shown them as its own in that moment, and the first's is shown what is true of it.
    accounts::use_profile_in(&store, Product::Codex, "second", NOW).unwrap();
    assert_eq!(said_to_threads(&feed), [Some(NOW + 3000), None, None, Some(NOW + 3000)], "a snapshot of the first, said to the first");
    feed.settle(&Logins::now());
    assert_eq!(said_to_threads(&feed), [None, None, None, None], "the second is in use and has told nothing yet: not known, for the old Thread of the first or for the second's; not the first's numbers, and not a zero");
    feed.shown.put("Codex", partly(90.0, 7000));
    assert_eq!(said_to_threads(&feed), [None, Some(NOW + 7000), None, Some(NOW + 7000)], "the second told: its Thread has the time of its own, and the old Thread of the first has none of it");

    // And back to the first, with the same moment in between: the feed holds the second's numbers for the second's Thread alone, and nothing for the first's until the first tells again.
    accounts::use_profile_in(&store, Product::Codex, "first", NOW).unwrap();
    assert_eq!(said_to_threads(&feed), [None, Some(NOW + 7000), None, Some(NOW + 7000)], "a snapshot of the second, said to the second");
    feed.settle(&Logins::now());
    assert_eq!(said_to_threads(&feed), [None, None, None, None], "the first is in use again and has told nothing yet: not known, and not the second's time under the first's name");
    feed.shown.put("Codex", partly(40.0, 3000));
    assert_eq!(said_to_threads(&feed), [Some(NOW + 3000), None, None, Some(NOW + 3000)], "its own again");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn what_a_run_kept_of_one_account_is_taken_up_by_a_run_on_that_account_alone_and_is_never_the_threads_of_another() {
    let store = two_accounts(Product::Codex, "kept");
    let _held = accounts::accounts_dir_for_test(&store);
    let usage = folder("kept-usage");
    // What the feed of a run that is begun on the logins in use holds after it took up what the last run kept, said to the Thread of each of the two accounts.
    let begun = |logins: &Logins| {
        let feed = Mutex::new(Feed::empty());
        seed(&feed, &usage, NOW, logins);
        let feed = lock(&feed);
        let seen = [Some("first"), Some("second")].map(|account| reset(feed.reading_on("Codex", account)));
        seen
    };
    // A run on the first account told, and kept what it told.
    last::keep(&usage, &Shown { codex: Some(partly(40.0, 3000)), ..Shown::default() }, &Logins::now()).unwrap();
    assert_eq!(begun(&Logins::now()), [Some(NOW + 3000), None], "begun again on the first: its Thread has what it kept, and the second's has none of it");

    // The person turned to the second account and the app is begun anew: what the first kept is not the second's, and nothing stands in its place for either Thread.
    accounts::use_profile_in(&store, Product::Codex, "second", NOW).unwrap();
    assert_eq!(begun(&Logins::now()), [None, None], "a run on the second has nothing of the first's, and has told nothing of its own yet");
    // The second told in its turn and kept it: that is what a run on the second finds, and the old Thread of the first still has none of it.
    last::keep(&usage, &Shown { codex: Some(partly(90.0, 7000)), ..Shown::default() }, &Logins::now()).unwrap();
    assert_eq!(begun(&Logins::now()), [None, Some(NOW + 7000)], "the second's own time, for the second's Thread");

    // Back on the first: what stands kept is the second's, which a run on the first does not take up, and the first's Thread has no time that is not its own.
    accounts::use_profile_in(&store, Product::Codex, "first", NOW).unwrap();
    assert_eq!(begun(&Logins::now()), [None, None], "not the second's under the first's name");
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn what_is_said_of_the_plan_is_said_to_the_thread_of_the_account_that_told_it_and_to_no_other_and_it_follows_the_switch_and_the_return() {
    let store = two_accounts(Product::Codex, "said");
    let _held = accounts::accounts_dir_for_test(&store);
    // A reading that is live at the moment this runs: what is said leaves out a window that has reset.
    let at = now();
    let told = |used: f32, five_in: i64| Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: at + five_in }), week: None, month: None, seen_at: at, plan: Some("pro".to_string()) };
    // What is said of the 5 hours to the Thread of the first, of the second, of the person's own login, and to one that told nothing of its account: how much is used.
    let used = || [Some("first"), Some("second"), Some(""), None].map(|account| said_on("Codex", account).and_then(|said| said.five).map(|part| part.percent));
    codex_ask::settle(Ok(told(40.0, 3000)), at, "first");
    assert_eq!(used(), [Some(40), None, None, Some(40)], "the first is in use and told");

    // The second account is in use. The feed lets go of what the login that was left told (`forget_asked`) and the second tells in its turn.
    accounts::use_profile_in(&store, Product::Codex, "second", at).unwrap();
    codex_ask::forget();
    assert_eq!(used(), [None, None, None, None], "nothing of the second's is known yet: not the first's under its name, and not a zero");
    codex_ask::settle(Ok(told(90.0, 7000)), at, "second");
    assert_eq!(used(), [None, Some(90), None, Some(90)], "the second's Thread has the second's figure and the old Thread of the first has none of it");

    // And back to the first.
    accounts::use_profile_in(&store, Product::Codex, "first", at).unwrap();
    codex_ask::forget();
    assert_eq!(used(), [None, None, None, None]);
    codex_ask::settle(Ok(told(40.0, 3000)), at, "first");
    assert_eq!(used(), [Some(40), None, None, Some(40)], "its own again, and the second's Thread has none of it");
    codex_ask::forget();
    let _ = fs::remove_dir_all(&store);
}
