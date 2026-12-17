//! A limit met while no account is in use (`on_rate_limit_in`, `limit_of_own_login`): the agent ran on its own login, so no account of the store met it. Before, the first account of the list took the
//! blame, was written off and the rotation moved on from it: with the accounts in an order a person put them in, that is the account they care for most. Now none is written off, the one the rotation
//! tries first is the one to move to, and the note says the login that was limited is `default`. Every file is in a folder of the test's own.

use super::order_tests::put;
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;

/// A store of Claude Code with the accounts `a`, `b` and `c` and none in use.
fn stand(label: &str) -> PathBuf {
    let base = kit::folder(label);
    for name in ["a", "b", "c"] {
        add_in_a_click(&base, Product::Claude, name, NOW).unwrap();
    }
    base
}

fn status_of(base: &Path, name: &str) -> QuotaStatus {
    list_in(base, Some(Product::Claude), NOW).into_iter().find(|info| info.profile == name).unwrap().status
}

#[test]
fn a_limit_with_no_account_in_use_writes_no_account_off_and_offers_the_first_of_the_order_put() {
    let base = stand("own-login-offers");
    put(&base, &["c", "a", "b"]);
    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW).expect("it is told");
    assert_eq!(outcome.exhausted_profile, "default", "the login of the agent is what met it");
    assert_eq!(outcome.next_profile.as_ref().map(|info| info.profile.as_str()), Some("c"));
    assert!(!outcome.auto_rotated && outcome.not_saved.is_none(), "{outcome:?}");
    for name in ["a", "b", "c"] {
        assert_eq!(status_of(&base, name), QuotaStatus::Ok, "{name} did not meet it");
    }
    assert!(active_profile_in(&base, Product::Claude, NOW).is_none(), "with the rotation off nothing is switched");
    assert_eq!(outcome.note(), "Rate limit reached on profile default; next ready profile: c");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn with_the_rotation_on_the_agent_goes_to_the_first_account_that_is_ready_and_one_that_is_out_is_passed_by() {
    let base = stand("own-login-rotates");
    put(&base, &["c", "a", "b"]);
    set_status_in(&base, Product::Claude, "c", QuotaStatus::Exhausted { reset_at: Some(NOW + 600) }, NOW).unwrap();
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW).expect("it is told");
    assert!(outcome.auto_rotated, "{outcome:?}");
    assert_eq!(outcome.next_profile.as_ref().map(|info| info.profile.as_str()), Some("a"), "`c` is first in the order, and is out");
    assert_eq!(active_profile_in(&base, Product::Claude, NOW).map(|info| info.profile).as_deref(), Some("a"));
    assert_eq!((status_of(&base, "a"), status_of(&base, "b")), (QuotaStatus::Ok, QuotaStatus::Ok));
    assert_eq!(outcome.handoff_env.as_ref().map(|(_, dir)| dir.clone()), Some(profile_dir_in(&base, Product::Claude, "a")));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn where_every_account_is_out_nothing_is_offered_and_nothing_is_switched() {
    let base = stand("own-login-all-out");
    for name in ["a", "b", "c"] {
        set_status_in(&base, Product::Claude, name, QuotaStatus::Exhausted { reset_at: Some(NOW + 600) }, NOW).unwrap();
    }
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW).expect("it is told");
    assert!(outcome.next_profile.is_none() && !outcome.auto_rotated && outcome.handoff_env.is_none(), "{outcome:?}");
    assert_eq!(outcome.note(), "Rate limit reached on profile default; no other ready profile available");
    assert!(active_profile_in(&base, Product::Claude, NOW).is_none());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_limit_of_one_model_is_no_account_s_either_when_none_is_in_use_and_an_agent_with_no_accounts_has_nothing_to_note() {
    let base = stand("own-login-model");
    let outcome = on_rate_limit_in(&base, Product::Claude, "You've hit your Opus limit", NOW).expect("it is told");
    assert_eq!(outcome.exhausted_profile, "default");
    assert_eq!(outcome.next_profile.as_ref().map(|info| info.profile.as_str()), Some("a"), "by the names, `a` is first");
    for name in ["a", "b", "c"] {
        assert_eq!(status_of(&base, name), QuotaStatus::Ok, "{name}");
    }
    let none = kit::folder("own-login-none");
    assert_eq!(on_rate_limit_in(&none, Product::Claude, "HTTP 429: rate_limit_error", NOW), None);
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&none);
}
