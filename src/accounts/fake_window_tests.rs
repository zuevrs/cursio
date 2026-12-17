//! The decisions of the rotation against windows that a fake agent told (a reading in the folder of each account, a limit that was stored by an error): a window that resets while the page is open, a
//! reading that is older than what a limit stored, accounts that reset in the same second, a limit that said no time, the limit of one model, and the same accounts put in another order. The page, the
//! offer of `Switch account` and the rotation must name the same account in each. No real agent, account or login is used: every folder is the test's own and every reading is written by the test.

use super::order_tests::put;
use super::standing::{Place, Standing, standings_in};
use super::tried::Skip;
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;

/// A store of Claude Code with the accounts `a`, `b` and `c`, `a` in use, and the order put where it is `Some`.
fn stand(label: &str, order: Option<&[&str]>) -> PathBuf {
    let base = kit::folder(label);
    for name in ["a", "b", "c"] {
        add_in_a_click(&base, Product::Claude, name, NOW).unwrap();
    }
    use_profile_in(&base, Product::Claude, "a", NOW).unwrap();
    if let Some(order) = order {
        put(&base, order);
    }
    base
}

/// What a fake agent told in the folder of `name`: its five-hour window `used` per cent, resetting at `resets_at`, written at `seen_at` (the shape of what Cursio keeps there for an agent that reports its limits).
fn told(base: &Path, name: &str, used: f64, resets_at: i64, seen_at: i64) {
    let reading = serde_json::json!({ "rate_limits": { "five_hour": { "used_percentage": used, "resets_at": resets_at } }, "seen_at": seen_at });
    std::fs::write(profile_dir_in(base, Product::Claude, name).join("claude-limits.json"), reading.to_string()).unwrap();
}

fn next_of(rows: &[Standing]) -> Option<String> {
    rows.iter().find(|row| row.place == Place::Next).map(|row| row.info.profile.clone())
}

fn skipped(rows: &[Standing], name: &str) -> Option<Skip> {
    rows.iter().find(|row| row.info.profile == name).and_then(|row| row.skip)
}

/// What `Switch account` offers: an account to move to, and not the one in use.
fn offered(base: &Path, now: i64) -> Option<String> {
    another_ready_profile_in(base, Product::Claude, now).filter(|info| !info.active).map(|info| info.profile)
}

#[test]
fn an_account_whose_window_resets_while_the_page_is_open_is_out_for_the_page_and_ready_for_the_decision_that_comes_after() {
    let base = stand("windows-reset", None);
    told(&base, "b", 100.0, NOW + 60, NOW - 5);
    told(&base, "c", 100.0, NOW + 120, NOW - 5);
    let page = |now: i64| standings_in(&base, Product::Claude, now, 0);
    assert_eq!((next_of(&page(NOW)), offered(&base, NOW)), (None, None), "both are out: nothing is ready to move to");
    assert_eq!(skipped(&page(NOW), "b"), Some(Skip::Out { reset_at: Some(NOW + 60) }));
    // The page was read at `NOW` and said `b` was out. The decision made a minute on sees it ready, and so does the page read then.
    assert_eq!((next_of(&page(NOW + 60)), offered(&base, NOW + 60)), (Some("b".to_string()), Some("b".to_string())));
    assert_eq!(skipped(&page(NOW + 60), "c"), Some(Skip::Out { reset_at: Some(NOW + 120) }));
    assert_eq!(offered(&base, NOW + 59), None, "a second before, it is still out");
    // At the second both are back and the order the person put them in decides, both ways.
    assert_eq!(offered(&base, NOW + 120).as_deref(), Some("b"));
    put(&base, &["a", "c", "b"]);
    assert_eq!((next_of(&page(NOW + 120)), offered(&base, NOW + 120)), (Some("c".to_string()), Some("c".to_string())));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn accounts_that_reset_in_the_same_second_are_taken_in_the_order_the_person_put_them() {
    let base = stand("windows-same-second", None);
    told(&base, "b", 100.0, NOW + 60, NOW - 5);
    told(&base, "c", 100.0, NOW + 60, NOW - 5);
    assert_eq!(offered(&base, NOW + 59), None);
    assert_eq!(offered(&base, NOW + 60).as_deref(), Some("b"), "by the names, `b` is first");
    put(&base, &["a", "c", "b"]);
    assert_eq!(offered(&base, NOW + 60).as_deref(), Some("c"));
    let rows = standings_in(&base, Product::Claude, NOW + 60, 0);
    assert_eq!(rows.iter().map(|row| (row.info.profile.as_str(), row.place)).collect::<Vec<_>>(), [("a", Place::InUse), ("c", Place::Next), ("b", Place::Later)]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_reading_that_is_older_than_what_a_limit_stored_does_not_lift_it_and_a_newer_one_does() {
    let base = stand("windows-stale", None);
    // `b` ran into its limit at `NOW` and the engine stored it: out for an hour.
    set_status_in(&base, Product::Claude, "b", QuotaStatus::Exhausted { reset_at: Some(NOW + 3_600) }, NOW).unwrap();
    // The folder of `b` still holds a reading from before, which says it was at 10 per cent.
    told(&base, "b", 10.0, NOW + 7_200, NOW - 600);
    let page = |now: i64| standings_in(&base, Product::Claude, now, 0);
    assert_eq!(skipped(&page(NOW + 60), "b"), Some(Skip::Out { reset_at: Some(NOW + 3_600) }), "what was read before the limit does not say what the limit said");
    assert_eq!(offered(&base, NOW + 60).as_deref(), Some("c"), "so `c` is the one to move to, by the page and by the decision alike");
    // A reading made after the limit says what the agent knows now.
    told(&base, "b", 10.0, NOW + 7_200, NOW + 30);
    assert_eq!(skipped(&page(NOW + 60), "b"), None);
    assert_eq!((next_of(&page(NOW + 60)), offered(&base, NOW + 60)), (Some("b".to_string()), Some("b".to_string())));
    // And a fresh reading that says an account that was never limited is used up puts it out.
    told(&base, "c", 100.0, NOW + 900, NOW + 40);
    assert_eq!(skipped(&page(NOW + 60), "c"), Some(Skip::Out { reset_at: Some(NOW + 900) }));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_limit_that_said_no_time_is_out_until_the_ceiling_and_ready_from_then_for_the_page_and_the_decision() {
    let base = stand("windows-no-time", None);
    set_status_in(&base, Product::Claude, "b", QuotaStatus::Exhausted { reset_at: None }, NOW).unwrap();
    let page = |now: i64| standings_in(&base, Product::Claude, now, 0);
    let just_before = NOW + EXHAUSTED_CEILING - 1;
    assert_eq!(skipped(&page(just_before), "b"), Some(Skip::Out { reset_at: None }));
    assert_eq!((next_of(&page(just_before)), offered(&base, just_before)), (Some("c".to_string()), Some("c".to_string())));
    let at = NOW + EXHAUSTED_CEILING;
    assert_eq!((skipped(&page(at), "b"), next_of(&page(at)), offered(&base, at)), (None, Some("b".to_string()), Some("b".to_string())));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_limit_of_one_model_writes_nothing_off_and_moves_to_the_first_account_of_the_order_put() {
    let base = stand("windows-model", Some(&["c", "b", "a"]));
    let said = "You've hit your Opus limit \u{b7} resets 6:20pm (UTC)";
    let rows = |base: &Path| -> Vec<(String, Place, Option<Skip>)> {
        standings_in(base, Product::Claude, NOW, 0).into_iter().map(|row| (row.info.profile, row.place, row.skip)).collect()
    };
    let before = rows(&base);
    let outcome = on_rate_limit_in(&base, Product::Claude, said, NOW).expect("it is told");
    assert_eq!(outcome.exhausted_profile, "a");
    assert_eq!(outcome.next_profile.as_ref().map(|info| info.profile.as_str()), Some("c"), "after `a`, the last, the order goes round to `c`");
    assert!(!outcome.auto_rotated);
    assert_eq!(rows(&base), before, "nothing was written off, and so nothing on the page moved");
    assert_eq!(before[0], ("c".to_string(), Place::Next, None), "and `c` is what the page said was next");
    // With the rotation on the Thread goes to it, and the account left is not out either.
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let outcome = on_rate_limit_in(&base, Product::Claude, said, NOW).expect("it is told");
    assert!(outcome.auto_rotated);
    assert_eq!(active_profile_in(&base, Product::Claude, NOW).map(|info| info.profile).as_deref(), Some("c"));
    assert!(list_in(&base, Some(Product::Claude), NOW).iter().all(|info| info.status == QuotaStatus::Ok));
    // The limit of the account is written off.
    let outcome = on_rate_limit_in(&base, Product::Claude, "You've hit your limit \u{b7} resets 6:20pm (UTC)", NOW).expect("it is told");
    assert_eq!(outcome.exhausted_profile, "c");
    assert_eq!(outcome.next_profile.as_ref().map(|info| info.profile.as_str()), Some("b"), "`b` follows `c` in the order put");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn windows_told_by_a_fake_agent_give_the_page_the_offer_and_the_rotation_the_same_account_in_either_order() {
    let mut cases = 0;
    for used_b in [0.0, 85.0, 100.0] {
        for used_c in [0.0, 85.0, 100.0] {
            for order in [["a", "b", "c"], ["a", "c", "b"]] {
                let base = stand("windows-grid", Some(&order));
                told(&base, "b", used_b, NOW + 3_000, NOW - 5);
                told(&base, "c", used_c, NOW + 3_000, NOW - 5);
                let rows = standings_in(&base, Product::Claude, NOW, 0);
                let at = format!("b at {used_b}, c at {used_c}, order {order:?}");
                let next = next_of(&rows);
                assert_eq!(next, offered(&base, NOW), "{at}");
                // The first that is ready, else the first that is close, in the order put: the only way an account is moved to.
                let ready = |name: &str| list_in(&base, Some(Product::Claude), NOW).into_iter().find(|info| info.profile == name).map(|info| info.status);
                let by_hand = order[1..].iter().find(|name| ready(name) == Some(QuotaStatus::Ok)).or_else(|| order[1..].iter().find(|name| ready(name) == Some(QuotaStatus::Warning)));
                assert_eq!(next.as_deref(), by_hand.copied(), "{at}");
                let moved = rotate_on_limit_in(&base, Product::Claude, "a", NOW).unwrap().map(|info| info.profile);
                assert_eq!(moved, next, "{at}");
                let _ = std::fs::remove_dir_all(&base);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 18);
}
