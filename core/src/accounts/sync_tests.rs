//! Which writes of the accounts store wait for the disk (b56). The switch of the active profile is a click in the window (the chip of the
//! Sessions card, the settings page, the retry of a failed turn) and does not wait: a flush is held against the window's thread, and
//! the store is made again by the next switch (b38). What runs off that thread does wait, once each time: `cursio account`, and the
//! note of a rate limit that the engine of a Thread makes, with the rotation that goes with it. A store that a power cut cut in the
//! middle of is a person's accounts gone, and the profiles' folders stay with no list that knows them. Every file is in a folder of
//! the test's own.

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

/// How many times the disk was waited for while `act` ran.
fn syncs(act: impl FnOnce()) -> usize {
    let before = kit::synced_here();
    act();
    kit::synced_here() - before
}

fn active(base: &Path, product: Product) -> Option<String> {
    list_in(base, Some(product), 1_000).into_iter().find(|info| info.active).map(|info| info.profile)
}

#[test]
fn the_switch_of_the_active_profile_is_a_click_in_the_window_and_does_not_wait_for_the_disk() {
    let base = kit::folder("accounts-click");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "team", 100).unwrap();
    assert_eq!(syncs(|| drop(use_profile_in(&base, Product::Claude, "team", 101).unwrap())), 0, "the switch of a profile waits");
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("team"));
    assert_eq!(syncs(|| drop(cycle_profile_in(&base, Product::Claude, 102).unwrap())), 0, "the cycle to the next profile waits");
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("work"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn what_is_written_off_the_windows_thread_waits_for_the_disk_once_each_time() {
    let base = kit::folder("accounts-background");
    assert_eq!(syncs(|| drop(add_in(&base, Product::Claude, "work", 100).unwrap())), 1, "`cursio account add`");
    assert_eq!(syncs(|| drop(add_in(&base, Product::Claude, "team", 100).unwrap())), 1, "`cursio account add`, the second");
    assert_eq!(syncs(|| set_status_in(&base, Product::Claude, "work", QuotaStatus::Warning, 101).unwrap()), 1, "`cursio account status`");
    assert_eq!(syncs(|| set_auto_rotate_in(&base, Some(Product::Claude), false).unwrap()), 1, "`cursio account auto-rotate`");
    assert_eq!(syncs(|| drop(rotate_on_limit_in(&base, Product::Claude, "work", 102))), 1, "`cursio account rotate`");
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("team"));
    // A rate limit that the engine of a Thread meets: the profile is noted, and with the rotation on the next one is switched to.
    assert_eq!(syncs(|| drop(on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", 103))), 1, "the note of a rate limit");
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    set_status_in(&base, Product::Claude, "work", QuotaStatus::Ok, 104).unwrap();
    assert_eq!(syncs(|| drop(on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", 105))), 1, "the note with the rotation");
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("work"), "the rotation switched");
    // Written whole, and for the person alone, as it was (a mode is a Unix's: a Windows has none to read back).
    #[cfg(unix)]
    assert_eq!(std::fs::metadata(state_file(&base)).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(state_file(&base)).unwrap()).is_ok());
    let _ = std::fs::remove_dir_all(&base);
}
