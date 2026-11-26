//! The accounts that omp has a login for, as the picker lists them: `/logout` typed in the Thread of omp is this window, as omp's own screen has a selector of the
//! providers and then one of the accounts of the provider picked. A row is an account, with the provider it is of in a column; a pick asks omp to forget that
//! account (`logout`), and what omp answers is a note of the Thread. Nothing here draws a window or asks omp: this is the plain half of the window, what it lists
//! and says.

use super::picker::{Action, Column, Do, Group, Item, Layout, Props, Size};
use crate::assets;
use crate::chat::LogoutAccount;

/// What the list says when there is nothing in it, and when the words that were typed find nothing of it.
pub(super) const EMPTY: &str = tr_const!("omp has no account to sign out of");
pub(super) const NO_MATCH: &str = tr_const!("No matching accounts");

/// The line under the head while nothing else is to be said: what a pick does.
pub(super) const WHAT_IT_DOES: &str = tr_const!("Pick an account: omp forgets its login, and the Thread says how it went.");
/// The line while the accounts are on their way.
pub(super) const READING: &str = tr_const!("Asking omp which accounts it has a login for\u{2026}");
/// What the window says when omp does not answer: omp takes no other command while a sign-in waits for its browser, so a list that is asked for then comes
/// after it.
pub(super) const NO_ANSWER: &str = tr_const!("omp has not answered. If a sign-in is still waiting for its browser, omp answers when it ends.");
/// What the line under the head says when a pick names an account that the list no longer has.
pub(super) const GONE: &str = tr_const!("That account is no longer in the list. Open the window again.");

/// What the window knows when its rows are made.
#[derive(Default)]
pub(super) struct Facts<'a> {
    /// The accounts, in the order omp gave them; none while they are on their way.
    pub accounts: Option<&'a [LogoutAccount]>,
    /// Why the last pick was refused.
    pub said: Option<&'a str>,
}

/// What a window of the accounts lists.
pub(super) fn props(facts: &Facts) -> Props {
    Props {
        title: tr!("Sign out").to_string(),
        subtitle: tr!("Pick an account").to_string(),
        placeholder: tr!("Search accounts\u{2026}").to_string(),
        icon: assets::LOCK,
        noun: tr_const!("accounts"),
        size: Size::Md,
        layout: Layout::Plain,
        columns: vec![Column { head: tr!("Provider"), width: 200.0 }],
        groups: vec![Group { label: String::new() }],
        items: facts.accounts.map(rows).unwrap_or_default(),
        actions: actions(),
        empty: tr!(EMPTY).to_string(),
        no_match: tr!(NO_MATCH),
        note: note(facts),
        ..Props::default()
    }
}

/// The line under the head: why a pick was refused first, then what a pick does once the accounts are here, and else that they are on their way.
fn note(facts: &Facts) -> String {
    match (facts.said, facts.accounts) {
        (Some(said), _) => said.to_string(),
        (None, Some(_)) => tr!(WHAT_IT_DOES).to_string(),
        (None, None) => tr!(READING).to_string(),
    }
}

/// The buttons of the foot: Close, and the main one, last.
fn actions() -> Vec<Action> {
    vec![
        Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None },
        Action { what: Do::Pick, label: tr!("Sign out").to_string(), key: "\u{21b5}", primary: true, left: false, off: None },
    ]
}

/// The rows: one for each account, in the order omp gave them, which is by provider.
fn rows(accounts: &[LogoutAccount]) -> Vec<Item> {
    accounts.iter().map(row).collect()
}

fn row(account: &LogoutAccount) -> Item {
    Item {
        id: id_of(account),
        label: label_of(account),
        facts: vec![provider_of(account)],
        // The id of the provider is what omp calls it in its settings and its errors, and its name is the column beside the label, so the row is found by both.
        also: format!("{} {}", account.provider, provider_of(account)),
        ..Item::default()
    }
}

/// What a pick gives back for an account: the provider and the number together, as two providers may each have an account of the same number.
pub(super) fn id_of(account: &LogoutAccount) -> String {
    format!("{}\u{1f}{}", account.provider, account.id)
}

/// The account that `id` (as `id_of` made it) names among `accounts`.
pub(super) fn find<'a>(accounts: &'a [LogoutAccount], id: &str) -> Option<&'a LogoutAccount> {
    accounts.iter().find(|account| id_of(account) == id)
}

/// What a row calls an account: the label omp gave it, and else its number.
fn label_of(account: &LogoutAccount) -> String {
    if account.label.trim().is_empty() { tr_f!("Account {number}", number = account.id) } else { account.label.trim().to_string() }
}

/// What a row and a note call the provider of an account: its name where omp gave one, and else its id.
pub(super) fn provider_of(account: &LogoutAccount) -> String {
    if account.provider_name.trim().is_empty() { account.provider.clone() } else { account.provider_name.trim().to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::omp_sheets::picker::shown;

    fn account(provider: &str, name: &str, id: u64, label: &str) -> LogoutAccount {
        LogoutAccount { provider: provider.to_string(), provider_name: name.to_string(), id, label: label.to_string() }
    }

    fn four() -> Vec<LogoutAccount> {
        vec![
            account("anthropic", "Anthropic (Claude Pro/Max)", 7, "work@example.com"),
            account("anthropic", "Anthropic (Claude Pro/Max)", 9, "home@example.com"),
            account("openai-codex", "ChatGPT Plus/Pro (Codex)", 7, "me@example.com"),
            account("custom", "", 1, ""),
        ]
    }

    #[test]
    fn a_row_is_an_account_in_the_order_omp_gave_with_its_provider_beside_it() {
        let accounts = four();
        let p = props(&Facts { accounts: Some(&accounts), ..Facts::default() });
        let rows: Vec<(&str, &str)> = p.items.iter().map(|item| (item.label.as_str(), item.facts[0].as_str())).collect();
        assert_eq!(
            rows[..3],
            [
                ("work@example.com", "Anthropic (Claude Pro/Max)"),
                ("home@example.com", "Anthropic (Claude Pro/Max)"),
                ("me@example.com", "ChatGPT Plus/Pro (Codex)"),
            ]
        );
        assert_eq!(rows[3].1, "custom", "a provider with no name is listed by its id");
        assert!(rows[3].0.contains('1'), "an account with no label is listed by its number: {:?}", rows[3]);
    }

    #[test]
    fn two_accounts_of_one_number_under_two_providers_are_two_rows_and_a_pick_gives_back_the_right_one() {
        let accounts = four();
        let p = props(&Facts { accounts: Some(&accounts), ..Facts::default() });
        let ids: Vec<&str> = p.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids.iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "no two rows share what a pick gives back: {ids:?}");
        let picked = find(&accounts, &id_of(&accounts[2])).expect("the account is found by its own id");
        assert_eq!((picked.provider.as_str(), picked.id), ("openai-codex", 7));
        assert!(find(&accounts, "anthropic\u{1f}8").is_none(), "an account that is not in the list is none");
        assert!(find(&accounts, "7").is_none(), "and a pick of nothing a row gave is none");
    }

    #[test]
    fn the_search_finds_an_account_by_its_label_by_its_provider_and_by_the_id_of_the_provider() {
        let accounts = four();
        let p = props(&Facts { accounts: Some(&accounts), ..Facts::default() });
        let found = |query: &str| -> Vec<String> {
            let mut labels: Vec<String> = shown(&p, query).items().map(|at| p.items[at].label.clone()).collect();
            labels.sort();
            labels
        };
        assert_eq!(found("home"), ["home@example.com"], "by the label");
        assert_eq!(found("chatgpt"), ["me@example.com"], "by the name of the provider");
        assert_eq!(found("openai-codex"), ["me@example.com"], "by the id of the provider");
        assert!(found("zebra").is_empty());
        assert_eq!((p.empty.as_str(), p.no_match), (EMPTY, NO_MATCH));
    }

    #[test]
    fn the_line_under_the_head_says_what_is_going_on_and_a_refusal_comes_first() {
        let accounts = four();
        let line = |accounts: Option<&[LogoutAccount]>, said: Option<&str>| props(&Facts { accounts, said }).note;
        assert_eq!(line(None, None), READING);
        assert_eq!(line(Some(&accounts), None), WHAT_IT_DOES);
        assert_eq!(line(Some(&accounts), Some(GONE)), GONE);
        assert_eq!(line(None, Some(GONE)), GONE, "a refusal comes before the rest");
    }

    #[test]
    fn the_buttons_are_close_and_sign_out_and_sign_out_is_last() {
        let p = props(&Facts::default());
        assert_eq!(
            p.actions.iter().map(|action| (action.what, action.primary)).collect::<Vec<_>>(),
            [(Do::Close, false), (Do::Pick, true)]
        );
        assert!(p.items.is_empty() && p.empty == EMPTY, "no accounts yet: an empty list, and the line under the head says why");
    }
}
