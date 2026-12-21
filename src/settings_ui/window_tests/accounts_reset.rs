//! The card of the accounts at the second a window of a limit resets, with the order a person put the accounts in and a project that works on an account of its own (`accounts_page.rs`). The clock is the
//! test's own (`testkit::limits::clock_in_test`) and goes where the test moves it, together with the timers of the window (`advance_clock` of the executor), and a read can be held on its way back to the window
//! (`accounts_hold_reads`): each step is where the test put it, and no time passes that the test did not say. The store is a folder of the test's own and every reading is written here by hand.

use super::account_order::{in_use_of, next_of};
use super::accounts_page::{accounts_said, the_page};
use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::atomic_file::kit;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The time that the card, the store and the offers of the Thread read, in Unix seconds.
const NOW: i64 = 1_800_000_000;

/// What `name` was told of its five-hour window, as Claude Code keeps it in the account's folder: `used` per cent of it, resetting at `resets_at`.
fn five_hour_of(base: &Path, name: &str, used: f64, resets_at: i64) {
    let reading = serde_json::json!({ "rate_limits": { "five_hour": { "used_percentage": used, "resets_at": resets_at } }, "seen_at": NOW });
    std::fs::write(accounts::profile_dir_in(base, Product::Claude, name).join("claude-limits.json"), reading.to_string()).unwrap();
}

/// Claude Code with `alpha` in use and the rotation on, and the accounts put in the order `alpha`, `bravo`, `delta`, `charlie` by hand. `bravo` is close to its limit until `bravo_back`; the others are
/// ready. The project `acme` works on `charlie`, which comes last in the order.
fn stand(label: &str, bravo_back: i64) -> (PathBuf, PathBuf) {
    let base = kit::folder(label);
    for name in ["alpha", "bravo", "charlie", "delta"] {
        accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    for (name, used, resets_at) in [("alpha", 20.0, NOW + 7_200), ("bravo", 85.0, bravo_back), ("charlie", 10.0, NOW + 7_200), ("delta", 10.0, NOW + 7_200)] {
        five_hour_of(&base, name, used, resets_at);
    }
    // The person let `delta` go on `charlie`: from below it goes over it.
    let shown: Vec<String> = ["alpha", "bravo", "charlie", "delta"].map(String::from).to_vec();
    accounts::order::moved_in_a_click(&base, Product::Claude, "delta", "charlie", &shown).unwrap();
    let names: Vec<String> = accounts::list_in(&base, Some(Product::Claude), NOW).into_iter().map(|info| info.profile).collect();
    assert_eq!(names, ["alpha", "bravo", "delta", "charlie"], "the order that the person put");
    let acme = kit::folder(&format!("{label}-acme"));
    accounts::use_for_project_in(&base, Product::Claude, &acme, Some("charlie")).unwrap();
    (base, acme)
}

/// What `Switch account` offers a Thread that works in `folder`: an account to move to.
fn offered(base: &Path, folder: Option<&Path>, now: i64) -> Option<String> {
    accounts::another_ready_profile_for_in(base, Product::Claude, folder, now).map(|info| info.profile)
}

/// The project `acme` is on `charlie`, the account it was given, and nothing is offered for its folder; a folder that is in no project is on the account in use.
fn the_project_stays(base: &Path, acme: &Path, now: i64) {
    let folder_of = |name: &str| Some(accounts::profile_dir_in(base, Product::Claude, name));
    assert_eq!(accounts::project_account_in(base, Product::Claude, acme).as_deref(), Some("charlie"));
    assert_eq!(accounts::active_env_for_in(base, Product::Claude, Some(acme), now).map(|(_, dir)| dir), folder_of("charlie"));
    assert_eq!(accounts::active_env_for_in(base, Product::Claude, None, now).map(|(_, dir)| dir), folder_of("alpha"));
    assert!(offered(base, Some(acme), now).is_none(), "nothing is offered for the folder of a project that has an account of its own");
}

/// Why the card says the rotation passes each account over (`close` or `out`), account by account in the order of their names: none for the account in use and for one that is ready.
fn passed_over(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<(String, Option<String>)> {
    let mut said: Vec<(String, Option<String>)> = accounts_said(cx, view)
        .iter()
        .map(|line| {
            let name = line.strip_prefix("  account: Claude Code ").and_then(|rest| rest.split(' ').next()).unwrap_or_default();
            (name.to_string(), line.rsplit_once(" passed-over:").map(|(_, why)| why.to_string()))
        })
        .collect();
    said.sort();
    said
}

#[gpui_kit::test]
fn a_window_that_resets_while_the_card_is_open_changes_the_next_in_line_at_that_second_and_the_project_stays_on_its_account(cx: &mut TestAppContext) {
    let clock = crate::testkit::limits::clock_in_test(NOW);
    let (base, acme) = stand("accounts-reset-open", NOW + 10);
    let (_guard, _handle, view) = the_page(cx, &base);
    // `bravo` is close to its limit for ten seconds more, so the rotation passes it by for `delta`, which is ready and comes before `charlie`. `Switch account` offers the account that the card says.
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("delta")));
    assert_eq!(offered(&base, None, NOW).as_deref(), Some("delta"));
    the_project_stays(&base, &acme, NOW);

    // The second comes and nothing is pressed. The timed read is fifteen seconds off, so the card reads for the second itself: `bravo` is ready and the first after `alpha` in the order.
    clock.set(NOW + 11);
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("bravo")), "the card says the account that Switch account and the rotation take");
    assert_eq!(offered(&base, None, NOW + 11).as_deref(), Some("bravo"));
    the_project_stays(&base, &acme, NOW + 11);
}

#[gpui_kit::test]
fn the_reason_an_account_is_passed_over_goes_at_the_second_it_is_ready_again_and_the_project_stays_on_its_account_while_that_account_is_out(cx: &mut TestAppContext) {
    let clock = crate::testkit::limits::clock_in_test(NOW);
    let (base, acme) = stand("accounts-reset-reasons", NOW + 10);
    // The account that the project was given is out of its window for ten seconds more than `bravo` is close to its limit.
    five_hour_of(&base, "charlie", 100.0, NOW + 20);
    let (_guard, _handle, view) = the_page(cx, &base);
    let says = |bravo: Option<&str>, charlie: Option<&str>| -> Vec<(String, Option<String>)> {
        [("alpha", None), ("bravo", bravo), ("charlie", charlie), ("delta", None)].map(|(name, why)| (name.to_string(), why.map(str::to_string))).to_vec()
    };
    // `bravo` is close to its limit while `delta` is ready, and `charlie`, which the person put last, is out: the rotation passes both over, each for its own reason, and `delta` is next.
    assert_eq!(passed_over(cx, &view), says(Some("close"), Some("out")));
    assert_eq!(next_of(cx, &view).as_deref(), Some("delta"));
    the_project_stays(&base, &acme, NOW);

    // The window of `bravo` is over: no reason is said of it and it is next by the person's order. The project is still on `charlie` while that is out: a pin is not moved for it.
    clock.set(NOW + 11);
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    assert_eq!(passed_over(cx, &view), says(None, Some("out")));
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("bravo")));
    assert_eq!(offered(&base, None, NOW + 11).as_deref(), Some("bravo"));
    the_project_stays(&base, &acme, NOW + 11);

    // `charlie` is back at its second, with no one touching the card: nothing is passed over any more, and the project has been on its account all the while.
    clock.set(NOW + 21);
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    assert_eq!(passed_over(cx, &view), says(None, None));
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("bravo")));
    the_project_stays(&base, &acme, NOW + 21);
}

#[gpui_kit::test]
fn a_read_that_began_before_a_window_reset_and_comes_after_it_is_let_go_of_and_the_card_says_the_account_after_the_reset(cx: &mut TestAppContext) {
    let clock = crate::testkit::limits::clock_in_test(NOW);
    let (base, acme) = stand("accounts-reset-late", NOW + 10);
    let (_guard, handle, view) = the_page(cx, &base);
    assert_eq!(next_of(cx, &view).as_deref(), Some("delta"));

    // A read begins and has read the files, in which the window of `bravo` is not over; it is held on its way back to the window.
    let mut held = cx
        .update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                let held = view.accounts_hold_reads();
                view.accounts_read(cx);
                held
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    // The second of the reset comes while it waits, and the card reads again for it.
    clock.set(NOW + 11);
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    // The read that waited comes now. It is of the time before the reset, and the card does not say it: it says what the files say at the second.
    held.come();
    cx.run_until_parked();
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("bravo")), "the card says the account after the reset");
    assert_eq!(offered(&base, None, NOW + 11).as_deref(), Some("bravo"));
    the_project_stays(&base, &acme, NOW + 11);
}
