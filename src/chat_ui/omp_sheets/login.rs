//! The providers that omp can sign in to, as the picker lists them: `/login` typed in the Thread of omp is this window, as omp's own screen has a selector of
//! the same list. A row is a provider; its badges say whether omp has a login for it already and whether omp lists it as not available; a pick asks omp to
//! begin the sign-in, and the page and the code that come after it are a note and a question of the Thread, where the person already answers the agent.
//! Nothing here draws a window or asks omp: this is the plain half of the window, what it lists and says.

use super::picker::{Action, Badge, Do, Group, Item, Layout, Mood, Props, Size};
use crate::assets;
use crate::chat::LoginProvider;

/// What the list says when there is nothing in it, and when the words that were typed find nothing of it.
pub(super) const EMPTY: &str = tr_const!("omp has no provider to sign in to");
pub(super) const NO_MATCH: &str = tr_const!("No matching providers");

/// The line under the head while nothing else is to be said: what a pick does.
pub(super) const WHAT_IT_DOES: &str = tr_const!("Pick a provider: its page opens in your browser, and a code that omp asks for comes as a question in the Thread.");
/// The line while the providers are on their way.
pub(super) const READING: &str = tr_const!("Asking omp which providers it can sign in to\u{2026}");
/// What the window says when omp does not answer: omp takes no other command while a sign-in waits for its browser, so a list that is asked for then comes
/// after it.
pub(super) const NO_ANSWER: &str = tr_const!("omp has not answered. If a sign-in is still waiting for its browser, omp answers when it ends.");
/// What the line under the head says when a pick names a provider that the list no longer has.
pub(super) const GONE: &str = tr_const!("That provider is no longer in the list. Open the window again.");

/// What the window knows when its rows are made.
#[derive(Default)]
pub(super) struct Facts<'a> {
    /// The providers, in the order omp gave them; none while they are on their way.
    pub providers: Option<&'a [LoginProvider]>,
    /// Why the last pick was refused.
    pub said: Option<&'a str>,
}

/// What a window of the providers lists.
pub(super) fn props(facts: &Facts) -> Props {
    Props {
        title: tr!("Sign in").to_string(),
        subtitle: tr!("Pick a provider").to_string(),
        placeholder: tr!("Search providers\u{2026}").to_string(),
        icon: assets::LOCK_OPEN,
        noun: tr_const!("providers"),
        size: Size::Md,
        layout: Layout::Plain,
        groups: vec![Group { label: String::new() }],
        items: facts.providers.map(rows).unwrap_or_default(),
        actions: actions(),
        empty: tr!(EMPTY).to_string(),
        no_match: tr!(NO_MATCH),
        note: note(facts),
        ..Props::default()
    }
}

/// The line under the head: why a pick was refused first, then what a pick does once the providers are here, and else that they are on their way.
fn note(facts: &Facts) -> String {
    match (facts.said, facts.providers) {
        (Some(said), _) => said.to_string(),
        (None, Some(_)) => tr!(WHAT_IT_DOES).to_string(),
        (None, None) => tr!(READING).to_string(),
    }
}

/// The buttons of the foot: Close, and the main one, last.
fn actions() -> Vec<Action> {
    vec![
        Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None },
        Action { what: Do::Pick, label: tr!("Sign in").to_string(), key: "\u{21b5}", primary: true, left: false, off: None },
    ]
}

/// The rows: one for each provider, those that omp lists as available first and the others after them, each group in the order omp gave.
fn rows(providers: &[LoginProvider]) -> Vec<Item> {
    let (here, elsewhere): (Vec<&LoginProvider>, Vec<&LoginProvider>) = providers.iter().partition(|provider| provider.available);
    here.into_iter().chain(elsewhere).map(row).collect()
}

fn row(provider: &LoginProvider) -> Item {
    let mut badges = Vec::new();
    if provider.authenticated {
        badges.push(Badge::new(tr!("signed in"), Mood::Good, tr!("omp has a login for this provider already")));
    }
    if !provider.available {
        badges.push(Badge::new(tr!("not available"), Mood::Plain, tr!("omp lists this provider as not available to sign in to; a pick asks it all the same and says what it answers")));
    }
    Item {
        id: provider.id.clone(),
        label: name_of_row(provider),
        badges,
        faint: !provider.available,
        // The id is what omp calls it in its settings and its errors, so it is found by that too.
        also: provider.id.clone(),
        ..Item::default()
    }
}

fn name_of_row(provider: &LoginProvider) -> String {
    if provider.name.trim().is_empty() { provider.id.clone() } else { provider.name.trim().to_string() }
}

/// The name a note says for the provider `id` of `providers`: its name where omp gave one, and else its id.
pub(super) fn name_of(providers: &[LoginProvider], id: &str) -> String {
    providers.iter().find(|provider| provider.id == id).map(name_of_row).unwrap_or_else(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::omp_sheets::picker::shown;

    fn provider(id: &str, name: &str, available: bool, authenticated: bool) -> LoginProvider {
        LoginProvider { id: id.to_string(), name: name.to_string(), available, authenticated }
    }

    fn five() -> Vec<LoginProvider> {
        vec![
            provider("anthropic", "Anthropic (Claude Pro/Max)", true, true),
            provider("openrouter", "OpenRouter", false, false),
            provider("github-copilot", "GitHub Copilot", true, false),
            provider("openai-codex", "ChatGPT Plus/Pro (Codex)", true, false),
            provider("custom", "", false, false),
        ]
    }

    #[test]
    fn the_providers_omp_lists_as_available_stand_first_in_the_order_omp_gave_and_the_others_after_them_quiet() {
        let providers = five();
        let p = props(&Facts { providers: Some(&providers), ..Facts::default() });
        let ids: Vec<&str> = p.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["anthropic", "github-copilot", "openai-codex", "openrouter", "custom"]);
        assert_eq!(p.items.iter().map(|item| item.faint).collect::<Vec<_>>(), [false, false, false, true, true]);
    }

    #[test]
    fn a_row_says_whether_omp_has_a_login_for_it_and_whether_omp_lists_it_as_not_available() {
        let providers = five();
        let p = props(&Facts { providers: Some(&providers), ..Facts::default() });
        let badges = |id: &str| p.items.iter().find(|item| item.id == id).map(|item| item.badges.iter().map(|badge| badge.text.clone()).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(badges("anthropic"), ["signed in"]);
        assert_eq!(badges("github-copilot"), Vec::<String>::new());
        assert_eq!(badges("openrouter"), ["not available"]);
        assert!(p.items.iter().all(|item| !item.current), "a pick of a provider that is signed in is a sign-in again, no change that is refused");
    }

    #[test]
    fn a_provider_with_no_name_is_listed_by_its_id_and_the_search_finds_a_row_by_either() {
        let providers = five();
        let p = props(&Facts { providers: Some(&providers), ..Facts::default() });
        assert_eq!(p.items.iter().find(|item| item.id == "custom").map(|item| item.label.as_str()), Some("custom"));
        let found = |query: &str| {
            let mut ids: Vec<String> = shown(&p, query).items().map(|at| p.items[at].id.clone()).collect();
            ids.sort();
            ids
        };
        assert_eq!(found("copilot"), ["github-copilot"], "by the name, and by the id");
        assert_eq!(found("codex"), ["openai-codex"]);
        assert!(found("zebra").is_empty());
        assert_eq!((p.empty.as_str(), p.no_match), (EMPTY, NO_MATCH));
    }

    #[test]
    fn the_line_under_the_head_says_what_is_going_on_and_a_refusal_comes_first() {
        let providers = five();
        let line = |providers: Option<&[LoginProvider]>, said: Option<&str>| props(&Facts { providers, said }).note;
        assert_eq!(line(None, None), READING);
        assert_eq!(line(Some(&providers), None), WHAT_IT_DOES);
        assert_eq!(line(Some(&providers), Some(GONE)), GONE);
        assert_eq!(line(None, Some(GONE)), GONE, "a refusal comes before the rest");
    }

    #[test]
    fn a_note_names_a_provider_by_its_name_and_else_by_its_id() {
        let providers = five();
        assert_eq!(name_of(&providers, "github-copilot"), "GitHub Copilot");
        assert_eq!(name_of(&providers, "custom"), "custom");
        assert_eq!(name_of(&providers, "unknown-one"), "unknown-one");
    }

    #[test]
    fn the_buttons_are_close_and_sign_in_and_sign_in_is_last() {
        let p = props(&Facts::default());
        assert_eq!(
            p.actions.iter().map(|action| (action.label.as_str(), action.key, action.primary)).collect::<Vec<_>>(),
            [("Close", "Esc", false), ("Sign in", "\u{21b5}", true)]
        );
        assert!(p.items.is_empty() && p.empty == EMPTY, "no providers yet: an empty list, and the line under the head says why");
    }
}
