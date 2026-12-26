//! The accounts on the card of an agent in the window (`accounts_page.rs`): every account of the agent in the order the rotation tries them, with a bar for each window it was told, how it stands, and
//! `Sign in again`. The part is a look: nothing here moves an account, and a press on a row's button asks the window for the agent's own sign-in in a new tab, with the account's folder in it, as
//! `Add account` does. The store is a folder of the test's own (`accounts_stand_in`) and what a tab is asked to type is only heard, never typed anywhere; what an account was told is the file
//! that the agent keeps in the account's folder, written here by hand. The card is opened AFTER the store is told, so that nothing of this computer's accounts is ever read.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_calm::{open_panel, press_into};
use super::*;
use crate::accounts;
use crate::catalogue::State;
use crate::sessions::Product;
use crate::testkit::atomic_file::kit;

/// The tabs that the window asked for: the line and whether it is run.
pub(super) type Tabs = Rc<RefCell<Vec<(String, bool)>>>;

pub(super) fn listen_for_tabs(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Tabs, gpui_kit::Subscription) {
    let lines = Tabs::default();
    let heard = lines.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::StartChat(line) => heard.borrow_mut().push((line.clone(), true)),
            SettingsEvent::TypeInNewTab(line) => heard.borrow_mut().push((line.clone(), false)),
            _ => {}
        })
    });
    (lines, listening)
}

/// What an account was told of its windows, in the shape of Claude Code's status line, in the account's own folder: where `accounts::list_in` reads it.
pub(super) fn told(dir: &std::path::Path, five: f64, week: f64, now: i64) {
    let statusline = serde_json::json!({
        "seen_at": now,
        "rate_limits": {
            "five_hour": { "used_percentage": five, "resets_at": now + 2 * 3600 },
            "seven_day": { "used_percentage": week, "resets_at": now + 3 * 86_400 }
        }
    });
    std::fs::write(dir.join("claude-limits.json"), statusline.to_string()).unwrap();
}

/// Four accounts of Claude Code. By the order of their names they are close, spare, team and work; `work` is in use, so the rotation tries them close, spare, team: `team` is the first that is
/// ready and is next, `close` is near its limit and `spare` is out of it. The page lists them work, team, close, spare.
pub(super) fn four_accounts(base: &std::path::Path, now: i64) {
    for name in ["work", "team", "close", "spare"] {
        accounts::add_in(base, Product::Claude, name, now).unwrap();
    }
    for (name, five, week) in [("work", 62.0, 31.0), ("team", 8.0, 40.0), ("close", 95.0, 20.0), ("spare", 100.0, 100.0)] {
        told(&accounts::profile_dir_in(base, Product::Claude, name), five, week, now);
    }
}

/// The agents that keep accounts, as the catalogue names them.
pub(super) const KEEPERS: [&str; 6] = ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "omp", "pi"];

/// The card of Claude Code over the store in `base`.
pub(super) fn the_page(cx: &mut TestAppContext, base: &std::path::Path) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    the_page_of(cx, base, "Claude Code")
}

/// The card of the agent called `name`, as a hand opens it from the list: the window has every agent that keeps accounts ready in its list (their files in a home of the test's own), is told the
/// store, and the press on the row reads the store out of the window's way; the read is waited for.
pub(super) fn the_page_of(cx: &mut TestAppContext, base: &std::path::Path, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of("accounts-card");
    let agents = entries_named(&KEEPERS).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(base.to_path_buf()))).expect("the window is open");
    open_card(cx, handle, &view, name);
    (guard, handle, view)
}

/// The card of another agent, as a hand opens it: back to the list, a press on the row, and the accounts that it keeps are read.
pub(super) fn open_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    let id = entries_named(&[name]).remove(0).id;
    open_panel(cx, handle, view, &id);
    cx.run_until_parked();
    drawn(cx, handle);
}

/// The lines that the page says of its accounts, as a script reads them.
pub(super) fn accounts_said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    said(cx, view).lines().filter(|line| line.starts_with("  account: ")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn the_accounts_are_listed_in_the_order_the_rotation_tries_them_with_a_bar_for_each_window_each_was_told(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-page-order");
    four_accounts(&base, crate::limits::now());
    // Mended to the NEW fact (the review of a switch): an account is said to be next in line only where Claude Code is set to move to the next account at a limit, so the rotation is on here.
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let (_guard, handle, view) = the_page(cx, &base);

    let lines = accounts_said(cx, &view);
    let begins = ["work in-use ok", "team next ok", "close warning", "spare exhausted"].map(|rest| format!("  account: Claude Code {rest}"));
    assert_eq!(lines.len(), 4, "{lines:?}");
    for (line, begin) in lines.iter().zip(&begins) {
        assert!(line.starts_with(begin.as_str()), "{line} should begin {begin}");
    }
    assert!(lines[0].contains("5h 62%") && lines[0].contains("week 31%"), "the windows that the account was told, the figures as the plan's card says them: {}", lines[0]);

    // Drawn in that order, one under the other, each with the button that signs in again and the bars of its windows.
    let boxes = drawn(cx, handle);
    let rows: Vec<Spot> = ["work", "team", "close", "spare"].iter().map(|name| boxes.at(&format!("accounts-row-claude-{name}"))).collect();
    for pair in rows.windows(2) {
        assert!(pair[0].bottom() <= pair[1].y + 1.0, "one under the other, in the order said: {pair:?}");
    }
    for name in ["work", "team", "close", "spare"] {
        assert!(boxes.has(&format!("accounts-sign-in-claude-{name}")), "{name} can be signed in to again");
        let (first, second) = (boxes.at(&format!("accounts-window-claude-{name}-0-meter")), boxes.at(&format!("accounts-window-claude-{name}-1-meter")));
        assert!(first.w > 0.0 && first.right() <= second.x + 1.0, "{name}: two bars side by side, the one that presses most first: {first:?} {second:?}");
    }
    // The one in use and the one that is next are said; the others are not, and how an account stands is said only where it is not ready.
    assert!(boxes.has("accounts-place-claude-work") && boxes.has("accounts-place-claude-team"));
    assert!(!boxes.has("accounts-place-claude-close") && !boxes.has("accounts-place-claude-spare"));
    assert!(!boxes.has("accounts-status-claude-work") && !boxes.has("accounts-status-claude-team"));
    assert!(boxes.has("accounts-status-claude-close") && boxes.has("accounts-status-claude-spare"));
    // Where the agent is not set to move on at a limit nothing moves, so no account is next in line: the one in use is still said, and the order and the windows stay as they were.
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), false).unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-place-claude-work") && !boxes.has("accounts-place-claude-team"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("accounts-place")).collect::<Vec<_>>());
    assert!(boxes.has("accounts-window-claude-team-0-meter"), "the windows of the account that is no longer next are still told");
    // The accounts are a part of the card of their agent: the card of an agent that has none has no row of an account.
    open_card(cx, handle, &view, "Codex");
    let boxes = drawn(cx, handle);
    assert!(!boxes.0.keys().any(|name| name.starts_with("accounts-row-")), "{:?}", boxes.0.keys().filter(|name| name.starts_with("accounts-")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_account_that_is_next_in_line_is_the_one_the_rotation_moves_to(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-page-next");
    let now = crate::limits::now();
    four_accounts(&base, now);
    // The rotation itself, asked of the store as it stands: it moves to the account that the page says is next.
    let moves_to = accounts::another_ready_profile_in(&base, Product::Claude, now).expect("an account is ready").profile;
    let (_guard, _handle, view) = the_page(cx, &base);
    let lines = accounts_said(cx, &view);
    let next: Vec<&String> = lines.iter().filter(|line| line.contains(" next ")).collect();
    assert_eq!(next.len(), 1, "one account is next: {lines:?}");
    assert!(next[0].contains(&format!("Claude Code {moves_to} ")), "the account that the page says is next is the one the rotation moves to ({moves_to}): {lines:?}");
}

#[gpui_kit::test]
fn sign_in_again_asks_for_the_agents_own_sign_in_in_a_new_tab_with_the_folder_of_that_account_and_moves_nothing(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-page-sign-in");
    // One moment for both reads: an account that is exhausted says since when with the moment it is asked at, so two reads a second apart would differ by that alone.
    let now = crate::limits::now();
    four_accounts(&base, now);
    let (_guard, handle, view) = the_page(cx, &base);
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    let before = accounts::list_in(&base, Some(Product::Claude), now);
    press_into(cx, handle, &view, "accounts-sign-in-claude-team");
    let folder = accounts::profile_dir_in(&base, Product::Claude, "team").display().to_string();
    let expected = crate::os_shell::typed_form().with_variable("CLAUDE_CONFIG_DIR", &folder, "claude auth login").expect("a folder with no control character");
    assert_eq!(*tabs.borrow(), [(expected, true)], "one tab, run, with the variable that names the account's folder and for nothing else");
    assert_eq!(accounts::list_in(&base, Some(Product::Claude), now), before, "no account was switched to, made or changed");
}

#[gpui_kit::test]
fn sign_in_return_and_retry_stay_with_the_requested_profile(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-retry");
    four_accounts(&base, crate::limits::now());
    let (_guard, handle, view) = the_page(cx, &base);
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    for attempt in 1..=2 {
        press_into(cx, handle, &view, "accounts-sign-in-claude-team");
        assert_eq!(tabs.borrow().len(), attempt);
        assert!(drawn(cx, handle).has("accounts-return-claude-team"));
        assert!(!drawn(cx, handle).has("accounts-return-claude-work"));
        press_into(cx, handle, &view, "accounts-refresh-claude-team");
        assert!(drawn(cx, handle).has("accounts-return-claude-team"));
        assert!(!drawn(cx, handle).has("accounts-return-claude-work"));
        press_into(cx, handle, &view, "accounts-dismiss-claude-team");
        assert!(!drawn(cx, handle).has("accounts-return-claude-team"));
        assert_eq!(tabs.borrow().len(), attempt);
    }
}

#[gpui_kit::test]
fn an_agent_that_tells_no_windows_is_listed_with_its_status_alone_and_says_so(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-page-no-windows");
    let now = crate::limits::now();
    accounts::add_in(&base, Product::OpenCode, "main", now).unwrap();
    accounts::add_in(&base, Product::OpenCode, "other", now).unwrap();
    let (_guard, handle, view) = the_page_of(cx, &base, "OpenCode");
    let lines = accounts_said(cx, &view);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().all(|line| line.contains("OpenCode") && !line.contains("5h ") && !line.contains("week ")), "no windows are said for an agent that tells none: {lines:?}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-row-opencode-main") && boxes.has("accounts-sign-in-opencode-main"), "the rows and the way to sign in are there all the same");
    assert!(!boxes.0.keys().any(|name| name.starts_with("accounts-bars-opencode")), "and no bars: {:?}", boxes.0.keys().filter(|name| name.starts_with("accounts-")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn an_account_that_has_been_told_nothing_has_a_quiet_line_where_the_bars_would_be(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-page-nothing");
    let now = crate::limits::now();
    accounts::add_in(&base, Product::Claude, "work", now).unwrap();
    accounts::add_in(&base, Product::Claude, "team", now).unwrap();
    told(&accounts::profile_dir_in(&base, Product::Claude, "work"), 12.0, 5.0, now);
    let (_guard, handle, _view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-window-claude-work-0-meter"), "the account that was told has its bars");
    assert!(boxes.has("accounts-nothing-claude-team") && !boxes.has("accounts-window-claude-team-0-meter"), "the one that was not has the line and no bar: {:?}", boxes.0.keys().filter(|name| name.starts_with("accounts-")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn with_no_account_the_page_says_where_to_make_one_and_the_read_comes_again_while_it_is_open_and_stops_when_it_is_left(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-page-empty");
    let (_guard, handle, view) = the_page(cx, &base);
    assert!(accounts_said(cx, &view).is_empty());
    assert!(cx.update(|cx| view.read(cx).accounts_page.is_polling()), "the page that is open reads again now and then");
    // An account is made while the page is open (by the Agents page, or by the command line): the next read has it.
    let now = crate::limits::now();
    accounts::add_in(&base, Product::Claude, "work", now).unwrap();
    told(&accounts::profile_dir_in(&base, Product::Claude, "work"), 30.0, 10.0, now);
    cx.executor().advance_clock(std::time::Duration::from_secs(16));
    cx.run_until_parked();
    drawn(cx, handle);
    let lines = accounts_said(cx, &view);
    assert_eq!(lines.len(), 1, "the next read has the account: {lines:?}");
    assert!(lines[0].contains("5h 30%"), "{lines:?}");
    // Leaving the page lets the timer go.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Appearance, window, cx))).expect("the window is open");
    assert!(!cx.update(|cx| view.read(cx).accounts_page.is_polling()), "a page that is not open reads nothing");
}
