//! A limit that is met at a retry, on a clock of the test's own (`NOW` and a number of seconds after it) and accounts of its own: which account the Thread goes on with, which one is written off, and that
//! the account the page of the accounts says is next in line is the one that the pick gives, at the second a window resets and either side of it. A project that works on an account of its own stays on it
//! whatever the person's order and the rotation do, and nothing moves an account by itself while the clock runs: the order is read at a limit and at a press, never between. No account of a person, no agent
//! and no network: every file is in a folder of the test's own.

use super::order_tests::put;
use super::standing::{Place, soonest_return, standings_in};
use super::standing_tests::three;
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;
const CLAUDE: Product = Product::Claude;
/// What Claude Code says at the limit of an account: no model is named, and the window gives its time.
const LIMIT: &str = "You've hit your limit, resets in 2h";

/// The account that the page of the accounts marks as next in line at `now`.
fn next_on_page(base: &Path, now: i64) -> Option<String> {
    standings_in(base, CLAUDE, now, 0).into_iter().find(|row| row.place == Place::Next).map(|row| row.info.profile)
}

/// The account in use, as the store says it.
fn in_use(base: &Path) -> Option<String> {
    active_profile_in(base, CLAUDE, NOW).map(|info| info.profile)
}

/// What an account is at `now`: ready, close to its limit, or out.
fn standing_of(base: &Path, name: &str, now: i64) -> QuotaStatus {
    list_in(base, Some(CLAUDE), now).into_iter().find(|info| info.profile == name).map(|info| info.status.effective(now)).unwrap()
}

/// The three accounts `a`, `b` and `c` with the rotation on, `in_use` the one the Thread runs on.
fn stand(name: &str, in_use: usize) -> PathBuf {
    let base = kit::folder(name);
    three(&base, Some(in_use), [0, 0, 0]);
    set_auto_rotate_in(&base, Some(CLAUDE), true).unwrap();
    base
}

#[test]
fn a_limit_met_on_the_account_that_was_left_is_that_accounts_and_moves_nobody() {
    let base = stand("accounts-retry-left", 0);
    // Two Threads run on `a`. The first meets the limit: `a` is written off and the rotation moves to `b`, which is what the page said.
    assert_eq!(next_on_page(&base, NOW).as_deref(), Some("b"));
    let first = on_rate_limit_of_in(&base, CLAUDE, Some("a"), LIMIT, NOW).unwrap();
    assert_eq!((first.exhausted_profile.as_str(), first.auto_rotated), ("a", true));
    assert_eq!(first.next_profile.map(|info| info.profile).as_deref(), Some("b"));
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    // The second Thread meets the same limit a moment later, still on `a`. It is `a`'s limit: `b` did not meet it, so `b` is not written off and the account in use is not moved on to `c`.
    let second = on_rate_limit_of_in(&base, CLAUDE, Some("a"), LIMIT, NOW + 4).unwrap();
    assert_eq!((second.exhausted_profile.as_str(), second.auto_rotated, second.not_saved), ("a", false, None));
    assert_eq!(second.next_profile.map(|info| info.profile).as_deref(), Some("b"), "the Thread goes on with the account that is in use");
    assert_eq!(second.handoff_env.map(|(_, dir)| dir), Some(profile_dir_in(&base, CLAUDE, "b")));
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    assert_eq!(standing_of(&base, "b", NOW + 4), QuotaStatus::Ok);
    assert_eq!(standing_of(&base, "c", NOW + 4), QuotaStatus::Ok);
    assert!(standing_of(&base, "a", NOW + 4).is_exhausted(NOW + 4));
    // The time that the last message gave stands; a limit that has none of its own neither shortens nor lifts it.
    let third = on_rate_limit_of_in(&base, CLAUDE, Some("a"), "You've hit your limit", NOW + 9).unwrap();
    assert_eq!(third.exhausted_profile, "a");
    assert_eq!(standing_of(&base, "a", NOW + 9), QuotaStatus::Exhausted { reset_at: Some(NOW + 4 + 7_200) });
    // What the page said is next after `b` is what `b`'s own limit then does.
    let page = next_on_page(&base, NOW + 10);
    assert_eq!(page.as_deref(), Some("c"));
    let own = on_rate_limit_of_in(&base, CLAUDE, Some("b"), LIMIT, NOW + 10).unwrap();
    assert_eq!((own.exhausted_profile.as_str(), own.auto_rotated), ("b", true));
    assert_eq!(own.next_profile.map(|info| info.profile), page);
    assert_eq!(in_use(&base).as_deref(), Some("c"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_account_that_an_agent_began_on_is_told_by_its_folder_and_no_other_folder_is_an_account() {
    let base = stand("accounts-retry-folder", 0);
    assert_eq!(profile_of_folder_in(&base, CLAUDE, &profile_dir_in(&base, CLAUDE, "b")).as_deref(), Some("b"));
    assert_eq!(profile_of_folder_in(&base, CLAUDE, &profile_dir_in(&base, CLAUDE, "nobody")), None, "a name that is no account of the store");
    assert_eq!(profile_of_folder_in(&base, CLAUDE, &kit::folder("accounts-retry-folder-own").join("b")), None, "a folder of that name that is not the account's");
    assert_eq!(profile_of_folder_in(&base, CLAUDE, &profile_dir_in(&base, Product::Codex, "b")), None, "the folder of another agent's account is not this agent's");
    assert_eq!(profile_of_folder_in(&base, CLAUDE, Path::new("/")), None);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_limit_of_the_account_in_use_is_what_it_always_was_whoever_it_is_told_of() {
    // The agent that began on the account in use, an agent whose account is not told, and one that ran on the person's own login (no account of the store) all meet the limit of the account in use.
    for (what, ran_on) in [("the account in use", Some("b")), ("none told", None), ("no account of the store", Some("someone-else"))] {
        let base = stand("accounts-retry-in-use", 1);
        let page = next_on_page(&base, NOW);
        let outcome = on_rate_limit_of_in(&base, CLAUDE, ran_on, LIMIT, NOW).unwrap();
        assert_eq!((outcome.exhausted_profile.as_str(), outcome.auto_rotated), ("b", true), "{what}");
        assert_eq!(outcome.next_profile.map(|info| info.profile), page, "{what}");
        assert_eq!(in_use(&base).as_deref(), Some("c"), "{what}");
        let _ = std::fs::remove_dir_all(&base);
    }
    // The old door is the same as the one that tells nothing of the account.
    let (old, new) = (stand("accounts-retry-door-old", 0), stand("accounts-retry-door-new", 0));
    let (said_old, said_new) = (on_rate_limit_in(&old, CLAUDE, LIMIT, NOW), on_rate_limit_of_in(&new, CLAUDE, None, LIMIT, NOW));
    assert_eq!(said_old.map(|o| (o.exhausted_profile, o.auto_rotated, o.next_profile.map(|p| p.profile))), said_new.map(|o| (o.exhausted_profile, o.auto_rotated, o.next_profile.map(|p| p.profile))));
    for base in [old, new] {
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn the_limit_of_one_model_on_the_account_that_was_left_writes_nothing_and_the_account_in_use_is_told_as_next_only_while_it_is_ready() {
    let base = stand("accounts-retry-model", 0);
    on_rate_limit_of_in(&base, CLAUDE, Some("a"), LIMIT, NOW).unwrap();
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    // Another Thread on `a` is told that its Opus is out: `a` stays as it is, out for the reason that it is, and nothing else is written.
    let before = standing_of(&base, "a", NOW + 1);
    let model = on_rate_limit_of_in(&base, CLAUDE, Some("a"), "You've hit your Opus limit", NOW + 1).unwrap();
    assert_eq!((model.exhausted_profile.as_str(), model.auto_rotated, model.not_saved), ("a", false, None));
    assert_eq!(standing_of(&base, "a", NOW + 1), before);
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    // The account in use runs out in its turn; a Thread that is still on `a` meets the limit then and the Thread has no account to go on with: none is told as next, and nothing is moved.
    set_status_in(&base, CLAUDE, "b", QuotaStatus::Exhausted { reset_at: Some(NOW + 600) }, NOW + 2).unwrap();
    let none = on_rate_limit_of_in(&base, CLAUDE, Some("a"), LIMIT, NOW + 3).unwrap();
    assert_eq!((none.exhausted_profile.as_str(), none.auto_rotated), ("a", false));
    assert!(none.next_profile.is_none() && none.handoff_env.is_none(), "the account in use is out: it is not offered");
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_account_that_comes_back_at_its_reset_is_the_one_the_page_named_that_second_and_nothing_moves_by_itself() {
    // `c` is in use, the person's order is `a`, `b`, `c`, and `a` is out until `NOW + 60`.
    let base = stand("accounts-retry-clock", 2);
    put(&base, &["a", "b", "c"]);
    set_status_in(&base, CLAUDE, "a", QuotaStatus::Exhausted { reset_at: Some(NOW + 60) }, NOW - 100).unwrap();
    assert_eq!(next_on_page(&base, NOW + 59).as_deref(), Some("b"), "a second before the reset `a` is out and passed by");
    assert_eq!(next_on_page(&base, NOW + 60).as_deref(), Some("a"), "at the reset `a` is ready, and first in the order");
    // The Thread on `c` meets its limit at `NOW + 10`: the pick is the page's.
    let page = next_on_page(&base, NOW + 10);
    let first = on_rate_limit_of_in(&base, CLAUDE, Some("c"), LIMIT, NOW + 10).unwrap();
    assert_eq!((first.next_profile.map(|info| info.profile), first.auto_rotated), (page, true));
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    // The retry on `b` meets the limit before `a` is back: no account is ready, nothing is told as next and nothing moves; `b` stays the account in use.
    assert_eq!(next_on_page(&base, NOW + 30), None);
    let stuck = on_rate_limit_of_in(&base, CLAUDE, Some("b"), LIMIT, NOW + 30).unwrap();
    assert_eq!((stuck.exhausted_profile.as_str(), stuck.auto_rotated), ("b", false));
    assert!(stuck.next_profile.is_none(), "{stuck:?}");
    // The clock runs through the reset. The account in use is `b` at every reading: `a` comes back and is first in the order, and the store is not touched for it.
    for second in [31, 59, 60, 61, 600] {
        assert_eq!(in_use(&base).as_deref(), Some("b"), "{second}");
        assert_eq!(next_on_page(&base, NOW + second), (second >= 60).then(|| "a".to_string()), "{second}");
    }
    // The retry on `b` at `NOW + 61` meets the limit again: the pick is what the page said that second, and it is made on the clock of that second, not on the page of the one before.
    let page = next_on_page(&base, NOW + 61);
    let retry = on_rate_limit_of_in(&base, CLAUDE, Some("b"), LIMIT, NOW + 61).unwrap();
    assert_eq!((retry.exhausted_profile.as_str(), retry.auto_rotated), ("b", true));
    assert_eq!(retry.next_profile.map(|info| info.profile), page);
    assert_eq!(in_use(&base).as_deref(), Some("a"));
    // `c` and `b` stay out until the times their own limits gave, not the time of another's.
    assert_eq!(standing_of(&base, "c", NOW + 62), QuotaStatus::Exhausted { reset_at: Some(NOW + 10 + 7_200) });
    assert_eq!(standing_of(&base, "b", NOW + 62), QuotaStatus::Exhausted { reset_at: Some(NOW + 61 + 7_200) });
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_project_that_works_on_an_account_of_its_own_stays_on_it_whatever_the_order_the_clock_and_the_rotation_do() {
    // `b` is in use and the person's order is `c`, `b`, `a`; the project `acme` works on `a`, which is the last of them.
    let base = stand("accounts-retry-project", 1);
    put(&base, &["c", "b", "a"]);
    let (acme, elsewhere) = (kit::folder("accounts-retry-project-acme"), kit::folder("accounts-retry-project-elsewhere"));
    use_for_project_in(&base, CLAUDE, &acme, Some("a")).unwrap();
    let account_of = |folder: &Path, now: i64| active_env_for_in(&base, CLAUDE, Some(folder), now).map(|(_, dir)| dir);
    let dir = |name: &str| Some(profile_dir_in(&base, CLAUDE, name));
    assert_eq!((account_of(&acme, NOW), account_of(&elsewhere, NOW)), (dir("a"), dir("b")));
    // The project's Thread meets the limit of `a`: it is `a`'s, nothing is rotated, and the project waits for `a` and is offered no other account.
    let (account, not_saved) = note_limit_of_project_in(&base, CLAUDE, Some(&acme), Some("a"), LIMIT, NOW + 10).unwrap();
    assert_eq!((account.as_str(), not_saved), ("a", None));
    assert_eq!(in_use(&base).as_deref(), Some("b"));
    assert_eq!(account_of(&acme, NOW + 11), dir("a"), "the account of a project is not given up while it is out");
    assert!(another_ready_profile_for_in(&base, CLAUDE, Some(&acme), NOW + 11).is_none());
    assert_eq!(note_limit_of_project_in(&base, CLAUDE, Some(&elsewhere), Some("b"), LIMIT, NOW + 12), None, "the limit of any other folder is the one in use's");
    // A Thread elsewhere meets the limit of `b`. `a` comes after it in the order but is out (the project met its limit), so the rotation passes it by and lands on `c`, as the page said, and the project is where it was.
    let page = next_on_page(&base, NOW + 20);
    assert_eq!(page.as_deref(), Some("c"));
    let moved = on_rate_limit_of_in(&base, CLAUDE, Some("b"), LIMIT, NOW + 20).unwrap();
    assert_eq!(moved.next_profile.map(|info| info.profile), page);
    assert_eq!((in_use(&base).as_deref(), account_of(&acme, NOW + 21)), (Some("c"), dir("a")));
    // The clock passes the reset of `a`, and then that of `b`. Nothing is moved by it: the project is on `a`, the account in use is `c`, whatever the page says is next.
    for second in [7_209, 7_210, 7_211, 7_220, 7_221, 9_000] {
        assert_eq!((in_use(&base).as_deref(), account_of(&acme, NOW + second)), (Some("c"), dir("a")), "{second}");
    }
    // The page does not know the project, and says what the rotation will do for the account in use: `b` is back at `NOW + 7_220` and comes first after `c`.
    assert_eq!(next_on_page(&base, NOW + 7_219).as_deref(), Some("a"), "`a` is back, and `b` is not yet");
    assert_eq!(next_on_page(&base, NOW + 7_220).as_deref(), Some("b"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_offer_that_went_stale_is_refused_at_the_press_and_no_other_account_is_chosen_in_its_place() {
    let base = stand("accounts-retry-offer", 0);
    let acme = kit::folder("accounts-retry-offer-acme");
    let offered = another_ready_profile_for_in(&base, CLAUDE, None, NOW).map(|info| info.profile).unwrap();
    assert_eq!(offered, "b");
    // `b` meets its own limit in another Thread before the press.
    set_status_in(&base, CLAUDE, "b", QuotaStatus::Exhausted { reset_at: Some(NOW + 600) }, NOW + 5).unwrap();
    let refused = switch_to_offered_in(&base, CLAUDE, None, &offered, NOW + 6).unwrap_err();
    assert!(refused.starts_with("b has reached its limit"), "{refused}");
    assert_eq!(in_use(&base).as_deref(), Some("a"), "`c` is not chosen in its place");
    // The offer that is drawn next names the account that is next in line, and the press on it switches.
    let next = another_ready_profile_for_in(&base, CLAUDE, None, NOW + 6).map(|info| info.profile).unwrap();
    assert_eq!(next, "c");
    assert_eq!(switch_to_offered_in(&base, CLAUDE, None, &next, NOW + 7).map(|info| info.profile).as_deref(), Ok("c"));
    assert_eq!(in_use(&base).as_deref(), Some("c"));
    // `b` is back at its reset and first in the order, and the offer that said `a` before still switches to `a`: the press does what the button said.
    let base_two = stand("accounts-retry-offer-two", 2);
    put(&base_two, &["a", "b", "c"]);
    set_status_in(&base_two, CLAUDE, "a", QuotaStatus::Exhausted { reset_at: Some(NOW + 60) }, NOW - 100).unwrap();
    let said = another_ready_profile_for_in(&base_two, CLAUDE, None, NOW + 59).map(|info| info.profile);
    assert_eq!(said.as_deref(), Some("b"));
    assert_eq!(switch_to_offered_in(&base_two, CLAUDE, None, "b", NOW + 61).map(|info| info.profile).as_deref(), Ok("b"), "the account named is the one switched to, not the first in the order at the press");
    assert_eq!(in_use(&base_two).as_deref(), Some("b"));
    // A folder that was given an account of its own after the offer was drawn is not moved by the press, and an account that is gone is not switched to.
    use_for_project_in(&base, CLAUDE, &acme, Some("a")).unwrap();
    assert!(switch_to_offered_in(&base, CLAUDE, Some(&acme), "a", NOW + 8).is_err());
    assert_eq!(in_use(&base).as_deref(), Some("c"));
    assert!(switch_to_offered_in(&base, CLAUDE, None, "gone", NOW + 8).unwrap_err().contains("gone"));
    for base in [base, base_two] {
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn the_page_is_told_to_read_again_at_the_second_that_what_it_says_is_next_changes_by_itself() {
    // `c` is in use, the order is `a`, `b`, `c`, `a` is out until `NOW + 60`, and `b` until `NOW + 600` (and a limit of the account in use does not count: it stays in use).
    let base = stand("accounts-retry-reread", 2);
    put(&base, &["a", "b", "c"]);
    set_status_in(&base, CLAUDE, "a", QuotaStatus::Exhausted { reset_at: Some(NOW + 60) }, NOW - 100).unwrap();
    set_status_in(&base, CLAUDE, "b", QuotaStatus::Exhausted { reset_at: Some(NOW + 600) }, NOW - 100).unwrap();
    set_status_in(&base, CLAUDE, "c", QuotaStatus::Exhausted { reset_at: Some(NOW + 20) }, NOW - 100).unwrap();
    let rows = |now: i64| standings_in(&base, CLAUDE, now, 0);
    let first = soonest_return(&rows(NOW + 10), NOW + 10).expect("an account is out until a time that is to come");
    assert_eq!(first, 50, "`a` is the first of the accounts passed by to be back; `c` is in use and is not passed by");
    // The answer the page gives is the same until that second and another from it.
    assert_eq!(next_on_page(&base, NOW + 10), None);
    assert_eq!(next_on_page(&base, NOW + 10 + first - 1), None);
    assert_eq!(next_on_page(&base, NOW + 10 + first).as_deref(), Some("a"));
    // From there the next change is `b`'s return; and with every account back, or out for no time that was said, there is none to wait for.
    assert_eq!(soonest_return(&rows(NOW + 60), NOW + 60), Some(540));
    assert_eq!(soonest_return(&rows(NOW + 600), NOW + 600), None);
    set_status_in(&base, CLAUDE, "b", QuotaStatus::Exhausted { reset_at: None }, NOW + 700).unwrap();
    assert_eq!(soonest_return(&rows(NOW + 701), NOW + 701), None, "an account that is out for no time that was said has none to wait for");
    let _ = std::fs::remove_dir_all(&base);
}
