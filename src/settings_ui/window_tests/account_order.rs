//! The accounts of an agent put in an order by hand (`catalogue_page/account_order.rs`, `accounts::order`): a row of the card is taken and let go on another, or moved with the secondary key and the arrows, and
//! the order is what the store keeps; the card, `Next in line` and the rotation follow it. The store is a folder of the test's own (`accounts_stand_in`). The pointer is moved with the button down, as a hand does it,
//! so what is tried is the kit's own drag; a key goes through the window's own dispatch to the row that has the keyboard.

use super::accounts_page::{accounts_said, told, the_page};
use super::agent_list::scrolled_to;
use super::agents_calm::press_into;
use super::computers_order::{carry_to, release};
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::atomic_file::kit;

/// Four accounts of Claude Code that are all ready: `alpha` is the first made and so the one in use, and the rotation moves to `bravo`, `charlie` and `delta` in the order of their names.
fn four_ready(base: &std::path::Path, now: i64) {
    for name in ["alpha", "bravo", "charlie", "delta"] {
        accounts::add_in(base, Product::Claude, name, now).unwrap();
        told(&accounts::profile_dir_in(base, Product::Claude, name), 10.0, 5.0, now);
    }
    accounts::set_auto_rotate_in(base, Some(Product::Claude), true).unwrap();
}

/// The accounts of the card by name, in the order the card lists them.
fn listed(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    accounts_said(cx, view).iter().filter_map(|line| line.strip_prefix("  account: Claude Code ")).filter_map(|rest| rest.split(' ').next()).map(str::to_string).collect()
}

/// The account that the card says is in use.
pub(super) fn in_use_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    let lines = accounts_said(cx, view);
    let line = lines.iter().find(|line| line.contains(" in-use"))?;
    line.strip_prefix("  account: Claude Code ")?.split(' ').next().map(str::to_string)
}

/// The account that the card says is next in line.
pub(super) fn next_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    let lines = accounts_said(cx, view);
    let next: Vec<String> = lines.iter().filter(|line| line.contains(" next ")).filter_map(|line| line.strip_prefix("  account: Claude Code ")).filter_map(|rest| rest.split(' ').next()).map(str::to_string).collect();
    assert!(next.len() <= 1, "one account at the most is next: {lines:?}");
    next.into_iter().next()
}

/// The accounts as the store lists them: the order the rotation takes them in.
fn stored(base: &std::path::Path, now: i64) -> Vec<String> {
    accounts::list_in(base, Some(Product::Claude), now).into_iter().map(|info| info.profile).collect()
}

/// The keyboard is put on the stop of the account `name`, as a hand that tabs to it puts it there.
fn keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    let stop = format!("agent-account-stop-claude-{name}");
    cx.update_window(handle, |_, window, cx| {
        let stop = view.update(cx, |view, cx| view.stop(&stop, cx));
        window.focus(&stop, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The secondary key and `arrow` on the row that has the keyboard. The order is written at once, but the card lists the accounts of its last read, which comes back a moment after the key (`accounts_read_again`),
/// so the read is let come and the page drawn again before the card and the row that keeps the keyboard are looked at, as a hand sees the card change just after the key.
fn moved_by_key(cx: &mut TestAppContext, handle: AnyWindowHandle, arrow: &str) {
    tap(cx, handle, &crate::testkit::chords::secondary(arrow));
    cx.run_until_parked();
    drawn(cx, handle);
}

#[gpui_kit::test]
fn an_account_taken_by_hand_and_let_go_on_another_takes_its_place_and_the_rotation_follows_it(cx: &mut TestAppContext) {
    let base = kit::folder("account-order-drag");
    let now = crate::limits::now();
    four_ready(&base, now);
    let (_guard, handle, view) = the_page(cx, &base);
    assert_eq!(listed(cx, &view), ["alpha", "bravo", "charlie", "delta"]);
    assert_eq!(next_of(cx, &view).as_deref(), Some("bravo"), "nobody has put them in an order: the names decide");
    assert!(!drawn(cx, handle).has("agent-account-order-reset-claude"), "there is no way back to an order that nobody left");

    // The rows are taken into the body of the page first, as a script scrolls (a press on a row below the window falls on nothing).
    scrolled_to(cx, handle, &view, "agent-account-drag-claude-bravo");
    let end = carry_to(cx, handle, "agent-account-drag-claude-delta", "agent-account-drag-claude-bravo");
    // While it is carried the row that it would take the place of is lit, and a card with its name follows the pointer.
    let carried = drawn(cx, handle);
    assert!(carried.has("agent-account-lit-claude-bravo") && !carried.has("agent-account-lit-claude-delta"), "{:?}", carried.0.keys().collect::<Vec<_>>());
    assert!(carried.has("account-ghost"), "{:?}", carried.0.keys().collect::<Vec<_>>());
    release(cx, handle, end);

    // From below it goes over the row it is let go on; the store has the whole list in that order, and the card, the page's `next` and the rotation all agree with it.
    assert_eq!(stored(&base, now), ["alpha", "delta", "bravo", "charlie"]);
    assert_eq!(listed(cx, &view), ["alpha", "delta", "bravo", "charlie"]);
    assert_eq!(next_of(cx, &view).as_deref(), Some("delta"));
    let moves_to = accounts::another_ready_profile_in(&base, Product::Claude, now).expect("an account is ready").profile;
    assert_eq!(moves_to, "delta", "the account that is said to be next is the one the rotation moves to");
    assert!(said(cx, &view).contains("accounts-order: Claude Code put"), "{}", said(cx, &view));
    let after = drawn(cx, handle);
    assert!(!after.has("agent-account-lit-claude-bravo") && !after.has("account-ghost"), "nothing is lit or carried once it is let go");
    assert!(after.has("agent-account-order-reset-claude"), "the way back to the order of the names is there once an order was put");
    // Nothing of an account went with its place: the one in use is the one that was.
    assert!(accounts_said(cx, &view)[0].starts_with("  account: Claude Code alpha in-use"), "{:?}", accounts_said(cx, &view));
}

#[gpui_kit::test]
fn an_account_let_go_on_its_own_row_moves_nothing(cx: &mut TestAppContext) {
    let base = kit::folder("account-order-own-row");
    let now = crate::limits::now();
    four_ready(&base, now);
    let (_guard, handle, view) = the_page(cx, &base);
    scrolled_to(cx, handle, &view, "agent-account-drag-claude-charlie");
    let end = carry_to(cx, handle, "agent-account-drag-claude-charlie", "agent-account-drag-claude-charlie");
    assert!(!drawn(cx, handle).has("agent-account-lit-claude-charlie"), "an account is not lit over its own row");
    release(cx, handle, end);
    assert!(!accounts::order::is_ordered_in(&base, Product::Claude), "nothing was written");
    assert_eq!(listed(cx, &view), ["alpha", "bravo", "charlie", "delta"]);
}

#[gpui_kit::test]
fn the_secondary_key_and_an_arrow_move_the_account_the_keyboard_is_on_and_the_keyboard_stays_on_it(cx: &mut TestAppContext) {
    let base = kit::folder("account-order-keys");
    let now = crate::limits::now();
    four_ready(&base, now);
    let (_guard, handle, view) = the_page(cx, &base);
    // The keyboard comes to the accounts as a hand brings it: Tab stops on the first row of the list, where nothing in it has the keyboard, and the arrow walks down to `charlie`. Forcing the focus onto the
    // row would skip the traversal into the list.
    assert!(tab_to(cx, handle, &view, "agent-account-stop-claude-alpha", 250), "Tab comes to the accounts, at the first row");
    tap(cx, handle, "down");
    tap(cx, handle, "down");
    assert_eq!(keyboard_is(cx, &view).0, "agent-account-stop-claude-charlie");

    // The arrow alone only walks the keyboard from row to row, as it did; nothing is moved.
    tap(cx, handle, "up");
    assert_eq!(keyboard_is(cx, &view).0, "agent-account-stop-claude-bravo");
    assert!(!accounts::order::is_ordered_in(&base, Product::Claude), "an arrow alone moves no account");
    tap(cx, handle, "down");
    assert_eq!(keyboard_is(cx, &view).0, "agent-account-stop-claude-charlie");

    // With the secondary key the account goes up one place, and the keyboard is on it still: the stop is named by the account and not by its place.
    moved_by_key(cx, handle, "up");
    assert_eq!(stored(&base, now), ["alpha", "charlie", "bravo", "delta"]);
    assert_eq!(listed(cx, &view), ["alpha", "charlie", "bravo", "delta"]);
    assert_eq!(keyboard_is(cx, &view).0, "agent-account-stop-claude-charlie");
    moved_by_key(cx, handle, "up");
    assert_eq!(stored(&base, now), ["charlie", "alpha", "bravo", "delta"]);
    assert_eq!(keyboard_is(cx, &view).0, "agent-account-stop-claude-charlie");
    assert_eq!(next_of(cx, &view).as_deref(), Some("bravo"), "the one in use is still alpha, and the rotation goes on from it");

    // At the top there is no place above: nothing is written, and nothing is said.
    let before = std::fs::read(base.join("accounts.json")).expect("the store was written");
    moved_by_key(cx, handle, "up");
    assert_eq!(std::fs::read(base.join("accounts.json")).unwrap(), before);
    assert_eq!(stored(&base, now), ["charlie", "alpha", "bravo", "delta"]);

    // And down again.
    moved_by_key(cx, handle, "down");
    assert_eq!(stored(&base, now), ["alpha", "charlie", "bravo", "delta"]);
    assert_eq!(keyboard_is(cx, &view).0, "agent-account-stop-claude-charlie");
}

#[gpui_kit::test]
fn usual_order_lets_go_of_the_order_a_person_put_and_the_names_decide_again(cx: &mut TestAppContext) {
    let base = kit::folder("account-order-reset");
    let now = crate::limits::now();
    four_ready(&base, now);
    let (_guard, handle, view) = the_page(cx, &base);
    keyboard_to(cx, handle, &view, "delta");
    tap(cx, handle, &crate::testkit::chords::secondary("up"));
    assert_eq!(stored(&base, now), ["alpha", "bravo", "delta", "charlie"]);
    assert!(drawn(cx, handle).has("agent-account-order-reset-claude"));

    press_into(cx, handle, &view, "agent-account-order-reset-claude");
    assert!(!accounts::order::is_ordered_in(&base, Product::Claude), "the order is let go of");
    assert_eq!(stored(&base, now), ["alpha", "bravo", "charlie", "delta"]);
    assert_eq!(listed(cx, &view), ["alpha", "bravo", "charlie", "delta"]);
    assert!(!said(cx, &view).contains("accounts-order:"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("agent-account-order-reset-claude"), "and there is nothing to go back to");
}

#[gpui_kit::test]
fn a_lone_account_has_no_order_to_change(cx: &mut TestAppContext) {
    let base = kit::folder("account-order-lone");
    let now = crate::limits::now();
    accounts::add_in(&base, Product::Claude, "alpha", now).unwrap();
    told(&accounts::profile_dir_in(&base, Product::Claude, "alpha"), 10.0, 5.0, now);
    let (_guard, handle, _view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-row-claude-alpha"));
    assert!(!boxes.has("agent-account-drag-claude-alpha"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("agent-account")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_card_says_why_the_rotation_passes_an_account_over_only_where_it_moves(cx: &mut TestAppContext) {
    let base = kit::folder("account-order-skips");
    let now = crate::limits::now();
    super::accounts_page::four_accounts(&base, now);
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let (_guard, handle, view) = the_page(cx, &base);
    let lines = accounts_said(cx, &view);
    let line = |name: &str| lines.iter().find(|line| line.starts_with(&format!("  account: Claude Code {name} "))).unwrap_or_else(|| panic!("{name}: {lines:?}")).clone();
    assert!(line("close").ends_with(" passed-over:close"), "close to its limit while another is ready: {lines:?}");
    assert!(line("spare").ends_with(" passed-over:out"), "at its limit: {lines:?}");
    assert!(!line("team").contains("passed-over") && !line("work").contains("passed-over"), "the next one and the one in use are not passed over: {lines:?}");
    assert!(drawn(cx, handle).has("accounts-status-claude-close"), "and the row says it under the name");

    // Where nothing moves at a limit nothing is passed over.
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), false).unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.accounts_read_again(cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(accounts_said(cx, &view).iter().all(|line| !line.contains("passed-over")), "{:?}", accounts_said(cx, &view));
}

/// The time that the card, the store and the offers of the Thread read, in Unix seconds, where a test sets the clock (`testkit::limits::clock_in_test`).
const NOW: i64 = 1_800_000_000;

// The read that is under way when the account in use is moved is held on its way back (`accounts_hold_reads`), so that it comes after the second move and not before it: a card that shows a late read
// says `charlie` here, and a card that lets it go says `alpha`.
#[gpui_kit::test]
fn an_account_moved_to_and_back_while_a_read_is_under_way_leaves_the_card_saying_the_account_in_use_and_the_next_in_line_of_the_end(cx: &mut TestAppContext) {
    let _clock = crate::testkit::limits::clock_in_test(NOW);
    let base = kit::folder("account-order-there-and-back");
    four_ready(&base, NOW);
    // The project `acme` works on `delta`, whatever account is in use.
    let acme = kit::folder("account-order-there-and-back-acme");
    accounts::use_for_project_in(&base, Product::Claude, &acme, Some("delta")).unwrap();
    let (_guard, handle, view) = the_page(cx, &base);
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("bravo")));
    let use_account = |cx: &mut TestAppContext, name: &str| {
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.agent_page_use_account(Product::Claude, name, cx))).expect("the window is open");
    };

    // The person moves to `charlie`: the card reads the accounts at once, and that read, which says `charlie` in use and `delta` next, is held on its way back to the window.
    let mut held = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_hold_reads())).expect("the window is open");
    use_account(cx, "charlie");
    cx.run_until_parked();
    // While it waits the person moves back to `alpha`.
    use_account(cx, "alpha");
    cx.run_until_parked();
    // The read comes now, late, and is of the time that `charlie` was in use. The card does not say it: the account in use is `alpha` and the next in line is `bravo`, as the store says.
    held.come();
    cx.run_until_parked();
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, NOW).map(|info| info.profile).as_deref(), Some("alpha"), "the store has the account that was moved back to");
    assert_eq!((in_use_of(cx, &view).as_deref(), next_of(cx, &view).as_deref()), (Some("alpha"), Some("bravo")), "the card says what the store says");
    // What the Thread offers is what the card says, and the project is where it was: on its own account, with nothing offered for its folder.
    assert_eq!(accounts::another_ready_profile_for_in(&base, Product::Claude, None, NOW).map(|info| info.profile).as_deref(), Some("bravo"));
    assert!(accounts::another_ready_profile_for_in(&base, Product::Claude, Some(&acme), NOW).is_none());
    assert_eq!(accounts::project_account_in(&base, Product::Claude, &acme).as_deref(), Some("delta"));
    assert_eq!(accounts::active_env_for_in(&base, Product::Claude, Some(&acme), NOW).map(|(_, dir)| dir), Some(accounts::profile_dir_in(&base, Product::Claude, "delta")));
}
