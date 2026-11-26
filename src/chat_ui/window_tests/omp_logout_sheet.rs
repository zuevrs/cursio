//! The window of the accounts that omp can sign out of over the Thread (`chat_ui::omp_sheets::logout`, b2394): how it opens (typed `/logout`), what it lists, and what a pick tells
//! omp. No agent runs: what omp says of its accounts is told to the Thread's log as the program tells it, and the Thread says it is omp.

use super::*;
use crate::chat::LogoutAccount;
use std::time::Duration;

/// What the window says when omp does not answer: the test holds the words.
const NO_ANSWER: &str = "omp has not answered. If a sign-in is still waiting for its browser, omp answers when it ends.";

/// The Thread of `who`, ready, in the folder `/w`.
fn logout_thread(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) };
    let (guard, handle, terminal, view) = slash_window(cx, vec![hello]);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn account(provider: &str, name: &str, id: u64, label: &str) -> LogoutAccount {
    LogoutAccount { provider: provider.into(), provider_name: name.into(), id, label: label.into() }
}

/// What omp has a login for: two accounts of one provider and one of another, as `get_logout_accounts` gave them for each.
fn the_accounts() -> Vec<LogoutAccount> {
    vec![
        account("anthropic", "Anthropic (Claude Pro/Max)", 11, "work@example.com"),
        account("anthropic", "Anthropic (Claude Pro/Max)", 12, "home@example.com"),
        account("github-copilot", "GitHub Copilot", 21, "zuevrs"),
    ]
}

/// omp tells the Thread's log the accounts, or why it could not, as the program does.
fn omp_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, accounts: Vec<LogoutAccount>, error: Option<&str>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::LogoutAccounts { accounts, error: error.map(str::to_string) }], cx);
            // The pane says so when output has come in, as `Room::hears` does.
            cx.notify();
        })
    });
    cx.run_until_parked();
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| write_and_send(view, text, window, cx)).unwrap();
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the window is open")
    })
    .unwrap()
}

fn is_shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_report(cx).is_none()).unwrap()
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn typed_logout_opens_the_window_asks_omp_for_the_accounts_and_lists_them_in_omps_order(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    forget_told();
    typed(cx, handle, &view, "/logout");
    let opened = report(cx, handle, &view);
    assert!(opened.starts_with("picker omp-logout: Sign out | reading"), "{opened}");
    assert_eq!(said_so(), [chat::Input::ReadLogoutAccounts], "omp is asked for the accounts, and no word of the command goes to the model: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as for any command that was run")).unwrap();
    omp_says(cx, &terminal, the_accounts(), None);
    let listed = report(cx, handle, &view);
    assert!(listed.contains("| ready |") && listed.contains("| 3 accounts |") && listed.contains("buttons [Close, Sign out]"), "{listed}");
    assert!(listed.contains("rows [work@example.com | home@example.com | zuevrs]"), "{listed}");
}

#[gpui_kit::test]
fn words_after_the_command_go_into_the_search_and_the_provider_is_searched_too(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    typed(cx, handle, &view, "/logout copilot");
    omp_says(cx, &terminal, the_accounts(), None);
    let said = report(cx, handle, &view);
    assert!(said.contains("search \"copilot\"") && said.contains("rows [zuevrs]"), "{said}");
}

#[gpui_kit::test]
fn a_pick_closes_the_window_and_tells_omp_to_forget_that_account_with_the_names_of_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    typed(cx, handle, &view, "/logout");
    omp_says(cx, &terminal, the_accounts(), None);
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains("lit home@example.com"));
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view), "the window goes away: what comes next is said in the Thread");
    assert_eq!(
        said_so(),
        [chat::Input::SignOut { provider: "anthropic".into(), credential: 12, label: "home@example.com".into(), name: "Anthropic (Claude Pro/Max)".into() }],
        "{:?}",
        said_so()
    );
}

#[gpui_kit::test]
fn an_omp_that_could_not_list_its_accounts_says_why_in_the_place_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    typed(cx, handle, &view, "/logout");
    omp_says(cx, &terminal, Vec::new(), Some("Unknown command: get_login_providers"));
    let said = report(cx, handle, &view);
    assert!(said.contains("failed: omp could not list its accounts: Unknown command: get_login_providers"), "{said}");
}

#[gpui_kit::test]
fn an_omp_with_no_account_says_so_as_an_empty_list_and_is_not_a_failure(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    typed(cx, handle, &view, "/logout");
    omp_says(cx, &terminal, Vec::new(), None);
    let said = report(cx, handle, &view);
    // A list that is read and has no row says `empty:` and its words, as every list of the picker does (`view.rs`: `Load::Ready` with no rows), not `ready`.
    assert!(said.contains("| empty: omp has no account to sign out of |") && !said.contains("failed"), "{said}");
}

#[gpui_kit::test]
fn an_omp_that_does_not_answer_is_told_in_words_after_the_wait_and_a_list_that_comes_later_takes_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    typed(cx, handle, &view, "/logout");
    assert!(report(cx, handle, &view).contains("| reading |"));
    cx.executor().advance_clock(Duration::from_secs(9));
    cx.run_until_parked();
    let said = report(cx, handle, &view);
    assert!(said.contains(&format!("failed: {NO_ANSWER}")), "{said}");
    omp_says(cx, &terminal, the_accounts(), None);
    let later = report(cx, handle, &view);
    assert!(later.contains("| ready |") && later.contains("rows [work@example.com | home@example.com | zuevrs]"), "{later}");
}

#[gpui_kit::test]
fn a_list_that_was_told_before_the_window_opened_is_not_the_windows_and_is_asked_for_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = logout_thread(cx, "omp");
    omp_says(cx, &terminal, vec![account("old", "Old One", 1, "old@example.com")], None);
    typed(cx, handle, &view, "/logout");
    let opened = report(cx, handle, &view);
    assert!(opened.contains("| reading |") && !opened.contains("old@example.com"), "what an earlier reading said is not shown as the answer: {opened}");
    omp_says(cx, &terminal, the_accounts(), None);
    assert!(report(cx, handle, &view).contains("rows [work@example.com | home@example.com | zuevrs]"));
}

#[gpui_kit::test]
fn a_thread_of_another_agent_has_no_window_of_accounts_and_asks_nothing_of_omp(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = logout_thread(cx, "claude");
    forget_told();
    typed(cx, handle, &view, "/logout");
    assert!(is_shut(cx, handle, &view));
    assert!(!said_so().contains(&chat::Input::ReadLogoutAccounts), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_on_another_computer_is_not_signed_out_from_here(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = logout_thread(cx, "omp");
    view.update(cx, |view, _| view.local = false);
    forget_told();
    typed(cx, handle, &view, "/logout");
    assert!(is_shut(cx, handle, &view), "no window: the accounts are those of the computer where omp runs");
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn the_row_of_the_menu_for_logout_is_the_windows_own_and_says_where_it_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = logout_thread(cx, "omp");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/logo", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/logout").count(), 1, "one row, and not the row of omp's screen beside it: {rows:?}");
    })
    .unwrap();
}
