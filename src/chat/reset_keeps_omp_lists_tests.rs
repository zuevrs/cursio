//! The lists that omp's sign-in and sign-out windows are made of, when another window asks for the conversation again. The telling again begins with `Reset`, which every window that
//! is open hears. A window that has one of those lists open keeps it: the list is told to the window that asked and to none that comes later, so nothing would tell it again, and
//! the window would be left empty (or would refuse the provider that the person picks as one the list no longer has).

use super::*;

#[test]
fn a_telling_again_leaves_the_providers_and_the_accounts_that_an_open_window_was_told() {
    let mut log = ChatLog::default();
    log.apply(Event::LoginProviders { providers: vec![LoginProvider { id: "anthropic".into(), ..LoginProvider::default() }], error: None });
    log.apply(Event::LogoutAccounts { accounts: vec![LogoutAccount { provider: "anthropic".into(), id: 3, ..LogoutAccount::default() }], error: None });
    let (providers, accounts) = (log.login_providers.clone(), log.logout_accounts.clone());
    assert!(providers.is_some() && accounts.is_some(), "the window was told both");
    log.apply(Event::Reset);
    assert_eq!(log.login_providers, providers, "the window that has the providers open still has them after the telling again");
    assert_eq!(log.logout_accounts, accounts, "and so has the window that has the accounts open");
}

#[test]
fn the_lists_told_after_a_telling_again_are_counted_on_from_the_ones_that_were_kept() {
    let mut log = ChatLog::default();
    log.apply(Event::LoginProviders { providers: Vec::new(), error: Some("omp has no such command".into()) });
    log.apply(Event::Reset);
    log.apply(Event::LoginProviders { providers: vec![LoginProvider { id: "openai".into(), ..LoginProvider::default() }], error: None });
    // An open window takes a list whose count is above the one it opened on: a count that began again from one would put the next list at or below it, and the window would never see it.
    assert_eq!(log.login_providers.as_ref().map(|told| told.seq), Some(2));
}
