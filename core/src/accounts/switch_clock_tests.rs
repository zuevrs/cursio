//! The card of the accounts, `Switch account` of a Thread and the rotation at a limit where the order a person put the accounts in, a project that works on an account of its own and the clock that resets a
//! window meet. They name the same account at every second, a project stays on its account, and a limit that a Thread meets late, after the account in use or the project's account was moved to another and back,
//! is the limit of the account that Thread ran on and moves nothing that it did not run on. No account of a person, no agent and no network: every file is in a folder of the test's own and every reading is written
//! by the test.

use super::order_tests::put;
use super::standing::{Place, Standing, soonest_change, soonest_return, standings_in};
use super::tried::Skip;
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;
const CLAUDE: Product = Product::Claude;
/// What Claude Code says at the limit of an account: no model is named, and the window gives its time.
const LIMIT: &str = "You've hit your limit, resets in 2h";

/// The accounts `a`, `b` and `c` of Claude Code with the rotation on, `a` in use and the order that the person put them in.
fn stand(label: &str, order: &[&str]) -> PathBuf {
    let base = kit::folder(label);
    for name in ["a", "b", "c"] {
        add_in_a_click(&base, CLAUDE, name, NOW).unwrap();
    }
    use_profile_in(&base, CLAUDE, "a", NOW).unwrap();
    set_auto_rotate_in(&base, Some(CLAUDE), true).unwrap();
    put(&base, order);
    base
}

/// What a fake agent told in the folder of `name`: its five-hour window `used` per cent, resetting at `resets_at` (the shape of what Cursio keeps there for an agent that reports its limits).
fn told(base: &Path, name: &str, used: f64, resets_at: i64) {
    let reading = serde_json::json!({ "rate_limits": { "five_hour": { "used_percentage": used, "resets_at": resets_at } }, "seen_at": NOW - 5 });
    std::fs::write(profile_dir_in(base, CLAUDE, name).join("claude-limits.json"), reading.to_string()).unwrap();
}

/// The accounts as the card lists them at `now`.
fn rows(base: &Path, now: i64) -> Vec<Standing> {
    standings_in(base, CLAUDE, now, 0)
}

/// The account that the card says is next in line.
fn next_of(rows: &[Standing]) -> Option<String> {
    rows.iter().find(|row| row.place == Place::Next).map(|row| row.info.profile.clone())
}

/// Why the rotation passes the account `name` by, where it does.
fn skip_of(rows: &[Standing], name: &str) -> Option<Skip> {
    rows.iter().find(|row| row.info.profile == name).and_then(|row| row.skip)
}

/// What `Switch account` offers a Thread of `folder`: an account to move to, and not the one in use.
fn offered(base: &Path, folder: Option<&Path>, now: i64) -> Option<String> {
    another_ready_profile_for_in(base, CLAUDE, folder, now).filter(|info| !info.active).map(|info| info.profile)
}

/// The account in use, as the store says it.
fn in_use(base: &Path) -> Option<String> {
    active_profile_in(base, CLAUDE, NOW).map(|info| info.profile)
}

/// What an account is at `now`: ready, close to its limit, or out.
fn status_of(base: &Path, name: &str, now: i64) -> QuotaStatus {
    list_in(base, Some(CLAUDE), now).into_iter().find(|info| info.profile == name).map(|info| info.status.effective(now)).unwrap()
}

#[test]
fn a_window_that_resets_while_the_card_is_open_changes_the_next_account_at_that_second_for_the_card_the_offer_and_the_rotation_and_a_project_stays_on_its_own() {
    // `a` is in use and the person's order is `a`, `b`, `c`. `b` is close to its limit until `NOW + 90`, `c` is ready, and the project `acme` works on `c`.
    let base = stand("switch-clock-close", &["a", "b", "c"]);
    let acme = kit::folder("switch-clock-close-acme");
    use_for_project_in(&base, CLAUDE, &acme, Some("c")).unwrap();
    told(&base, "b", 85.0, NOW + 90);
    told(&base, "c", 10.0, NOW + 7_200);
    let account_of = |folder: Option<&Path>, now: i64| active_env_for_in(&base, CLAUDE, folder, now).map(|(_, dir)| dir);
    let dir = |name: &str| Some(profile_dir_in(&base, CLAUDE, name));

    // A ready account goes before one that is close to its limit, so `c` is next and `b` is passed by. No account is out, so none is waited for: the window of `b` is what changes the answer, and the card is to
    // read again for it at that second.
    let early = rows(&base, NOW + 10);
    assert_eq!(next_of(&early).as_deref(), Some("c"));
    assert_eq!(skip_of(&early, "b"), Some(Skip::Close));
    assert_eq!(soonest_return(&early, NOW + 10), None, "no account is out");
    assert_eq!(soonest_change(&early, NOW + 10), Some(80), "the window of `b` resets at `NOW + 90`, and that of `c` far later");
    assert_eq!(offered(&base, None, NOW + 10).as_deref(), Some("c"));
    // A second before the reset it is the same. At the second `b` is ready and the first in the order, for the card and for the offer alike.
    assert_eq!((next_of(&rows(&base, NOW + 89)), offered(&base, None, NOW + 89)), (Some("c".to_string()), Some("c".to_string())));
    let at = rows(&base, NOW + 90);
    assert_eq!((next_of(&at), offered(&base, None, NOW + 90)), (Some("b".to_string()), Some("b".to_string())));
    assert_eq!(skip_of(&at, "b"), None);
    assert_eq!(soonest_change(&at, NOW + 90), Some(7_110), "what is left to wait for is the window of `c`, which the timed reads look at");
    // The project does not move with any of it: it is on `c` before, at and after the second, nothing is offered for its folder, and a folder in no project is on the account in use.
    for second in [10, 89, 90, 91] {
        assert_eq!((account_of(Some(&acme), NOW + second), account_of(None, NOW + second)), (dir("c"), dir("a")), "{second}");
        assert!(another_ready_profile_for_in(&base, CLAUDE, Some(&acme), NOW + second).is_none(), "{second}");
    }
    // The limit of the account in use after that second moves to the account that the card said was next, and not to the account of the project.
    let page = next_of(&rows(&base, NOW + 91));
    let moved = rotate_on_limit_in(&base, CLAUDE, "a", NOW + 91).unwrap().map(|info| info.profile);
    assert_eq!(moved, page);
    assert_eq!((in_use(&base).as_deref(), account_of(Some(&acme), NOW + 92)), (Some("b"), dir("c")));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&acme);
}

#[test]
fn a_limit_met_late_by_a_thread_that_ran_on_another_account_than_its_project_has_now_is_that_accounts_and_the_account_of_the_project_is_not_written_off() {
    // The person gave the project `acme` the account `b`, then `c`, then `b` again. A Thread that began while it was on `c` is still on `c`, and one that began on `b` is on `b`.
    let base = stand("switch-clock-project-back", &["a", "b", "c"]);
    let acme = kit::folder("switch-clock-project-back-acme");
    for account in ["b", "c", "b"] {
        use_for_project_in(&base, CLAUDE, &acme, Some(account)).unwrap();
    }
    let project_is_on = || active_env_for_in(&base, CLAUDE, Some(&acme), NOW).map(|(_, dir)| dir);
    assert_eq!(project_is_on(), Some(profile_dir_in(&base, CLAUDE, "b")));
    // The Thread that began on `c` meets the limit. The project has `b`, which did not meet it: nothing is noted against the project, and the limit is `c`'s, written down as that of an account that was left.
    // Nothing moves: `a` is in use and stays, and `b` is ready.
    assert_eq!(note_limit_of_project_in(&base, CLAUDE, Some(&acme), Some("c"), LIMIT, NOW + 10), None);
    let left = on_rate_limit_of_in(&base, CLAUDE, Some("c"), LIMIT, NOW + 10).unwrap();
    assert_eq!((left.exhausted_profile.as_str(), left.auto_rotated), ("c", false));
    assert!(status_of(&base, "c", NOW + 11).is_exhausted(NOW + 11));
    assert_eq!((status_of(&base, "b", NOW + 11), in_use(&base).as_deref()), (QuotaStatus::Ok, Some("a")));
    assert_eq!(project_is_on(), Some(profile_dir_in(&base, CLAUDE, "b")));
    // The Thread that began on `b` meets it afterwards: that is the project's account, noted against it, and nothing is rotated for it.
    let (account, not_saved) = note_limit_of_project_in(&base, CLAUDE, Some(&acme), Some("b"), LIMIT, NOW + 20).unwrap();
    assert_eq!((account.as_str(), not_saved), ("b", None));
    assert!(status_of(&base, "b", NOW + 21).is_exhausted(NOW + 21));
    assert_eq!(in_use(&base).as_deref(), Some("a"));
    // Both are out, each until the time that its own limit gave. The card, the offer and the rotation name the same account at every second in the person's order: `c` is back first, then `b`.
    let agree = |now: i64| (next_of(&rows(&base, now)), offered(&base, None, now));
    assert_eq!(agree(NOW + 30), (None, None));
    assert_eq!(agree(NOW + 7_209), (None, None), "a second before `c` is back");
    assert_eq!(agree(NOW + 7_210), (Some("c".to_string()), Some("c".to_string())));
    assert_eq!(agree(NOW + 7_220), (Some("b".to_string()), Some("b".to_string())));
    assert!(another_ready_profile_for_in(&base, CLAUDE, Some(&acme), NOW + 7_220).is_none(), "and the project is offered no other account");
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&acme);
}

#[test]
fn a_limit_met_late_by_a_thread_of_the_account_that_was_moved_off_and_back_to_writes_off_the_account_it_ran_on_and_the_selection_stays() {
    // The order is `a`, `c`, `b`. The person moved the account in use to `b` and back to `a`. A Thread began on `b` meanwhile, and one began on `a` before.
    let base = stand("switch-clock-there-and-back", &["a", "c", "b"]);
    for (name, at) in [("b", NOW + 1), ("a", NOW + 2)] {
        use_profile_in(&base, CLAUDE, name, at).unwrap();
    }
    assert_eq!(in_use(&base).as_deref(), Some("a"));
    // The card, the offer and the rotation agree on `c`, as the order put says.
    assert_eq!((next_of(&rows(&base, NOW + 5)), offered(&base, None, NOW + 5)), (Some("c".to_string()), Some("c".to_string())));
    // The Thread that began on `b` meets its limit late. It is `b`'s: `b` is written off, and `a`, which did not meet it, is neither written off nor moved. The next in line is still `c`.
    let late = on_rate_limit_of_in(&base, CLAUDE, Some("b"), LIMIT, NOW + 10).unwrap();
    assert_eq!((late.exhausted_profile.as_str(), late.auto_rotated), ("b", false));
    assert!(status_of(&base, "b", NOW + 11).is_exhausted(NOW + 11));
    assert_eq!((status_of(&base, "a", NOW + 11), status_of(&base, "c", NOW + 11), in_use(&base).as_deref()), (QuotaStatus::Ok, QuotaStatus::Ok, Some("a")));
    assert_eq!((next_of(&rows(&base, NOW + 11)), offered(&base, None, NOW + 11)), (Some("c".to_string()), Some("c".to_string())));
    // The Thread that began on `a` meets its limit afterwards: `a` is written off and the rotation goes where the card said, to `c`. `b` stays out until the time that its own limit gave.
    let page = next_of(&rows(&base, NOW + 12));
    let own = on_rate_limit_of_in(&base, CLAUDE, Some("a"), LIMIT, NOW + 12).unwrap();
    assert_eq!((own.exhausted_profile.as_str(), own.auto_rotated), ("a", true));
    assert_eq!(own.next_profile.map(|info| info.profile), page);
    assert_eq!(in_use(&base).as_deref(), Some("c"));
    assert_eq!(status_of(&base, "b", NOW + 13), QuotaStatus::Exhausted { reset_at: Some(NOW + 10 + 7_200) });
    let _ = std::fs::remove_dir_all(&base);
}
