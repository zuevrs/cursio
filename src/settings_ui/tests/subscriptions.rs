//! The data of the Subscriptions page (`build280_subscriptions_place`, the owner's A812): whose use of the tokens a card of a plan is given, in what order the cards stand, where the page stands in
//! the list of pages and what the page's own words are. No window is drawn here (`window_tests/subscriptions.rs` draws the page).

use super::*;
use crate::sessions::{Kinds, Usage};
use crate::{limits, sessions};

fn used(fresh: u64) -> Usage {
    Usage { fresh, out: fresh / 4, cached: 0, wrote_5m: 0, wrote_1h: 0 }
}

#[test]
fn an_agent_that_has_a_plan_is_given_its_own_use_and_none_of_another_agents() {
    let all = Kinds { claude: used(1_000), codex: used(400), omp: used(50), ..Kinds::default() };
    let claude = subscriptions_page::kinds_of("Claude Code", &all).expect("Claude Code used some");
    assert_eq!((claude.claude, claude.codex, claude.omp), (all.claude, Usage::default(), Usage::default()), "only its own use is its own");
    let codex = subscriptions_page::kinds_of("Codex", &all).expect("Codex used some");
    assert_eq!((codex.codex, codex.claude, codex.omp), (all.codex, Usage::default(), Usage::default()));
    assert_eq!(subscriptions_page::kinds_of("Codex", &Kinds { claude: used(5), ..Kinds::default() }), None, "it used none, and none is not said");
    assert_eq!(subscriptions_page::kinds_of("omp", &all), None, "an agent that tells no plan has no card, and no line of its use in one");
    assert_eq!(subscriptions_page::kinds_of("No Such Agent", &all), None);
}

#[test]
fn the_cards_of_the_plans_are_claude_codes_and_codexs_in_that_order_and_the_feed_knows_both_by_those_names() {
    assert_eq!(subscriptions_page::PLAN_AGENTS, ["Claude Code", "Codex"]);
    // `limits::Shown` is where the plans of these two are kept, by the names that the rail and the sessions' panel call the agents by: a third agent that learns to tell is a change here too.
    let shown = limits::Shown { claude: None, codex: None, antigravity: None, cursor: None, grok: None, omp: None };
    for name in subscriptions_page::PLAN_AGENTS {
        assert!(shown.of(name).is_none(), "{name}");
        assert!(sessions::Product::named(name).is_some(), "{name} is a name that the sessions know an agent by");
    }
    // Mended to the new fact: Antigravity has a sign too (its CLI answers a command), so the sign is no longer Codex's alone; Claude Code still has none, its status line tells its limits.
    assert!(limits::can_ask("Codex") && !limits::can_ask("Claude Code"), "the refresh sign is not Claude Code's");
}

#[test]
fn the_agents_that_are_asked_and_not_read_are_antigravity_and_cursor_agent_and_they_are_known_by_the_name_the_sessions_use() {
    // Mended to the new fact: the unified Cursor Agent has a command that prints its plan's usage limit, so it is asked as Antigravity is (`limits::cursor_ask`).
    assert_eq!(subscriptions_page::ASKED_AGENTS, ["Antigravity", "Cursor Agent"]);
    let shown = limits::Shown::default();
    for name in subscriptions_page::ASKED_AGENTS {
        assert!(shown.of(name).is_none(), "{name}: nothing is known of its quotas until it is asked");
        assert!(sessions::Product::named(name).is_some(), "{name} is a name that the sessions know an agent by");
        assert!(limits::can_ask(name), "{name} has the sign that asks it");
        assert!(!subscriptions_page::PLAN_AGENTS.contains(&name), "the plans that are read from files are the other two");
    }
}

#[test]
fn the_plans_have_no_row_in_the_list_because_the_accounts_page_has_them_with_the_accounts() {
    assert_eq!(
        (Page::Subscriptions.title(), Page::Subscriptions.name()),
        // Mended to the new fact (fix417, his A852, rule 8): the title is Usage and limits; the name that scripts open it by is the same. The group `Agents` that the page also had is gone with the groups.
        ("Usage and limits", "subscriptions".to_string())
    );
    // Mended to the new fact (the calm Accounts page, rule 8): the plans and the accounts are ONE page, so the plans have no row of their own, as the sheet of Customize has none.
    assert!(!Page::Subscriptions.listed() && Page::Accounts.listed(), "the plans are drawn on the page of the accounts");
    assert!(!Page::listed_pages().contains(&Page::Subscriptions));
}

#[test]
fn the_page_says_what_it_is_in_one_sentence_and_what_to_do_when_no_agent_has_told() {
    // The pin that the lead says `resets` is DELETED (a word of the window, rule 8): the bars say when each window resets, the lead says what the page is.
    assert!(subscriptions_page::WHAT_IT_IS.contains("plan"));
    assert!(subscriptions_page::NOTHING_TOLD.contains("Codex") && subscriptions_page::NOTHING_TOLD.contains("Claude Code"), "both ways in");
    assert!(subscriptions_page::HERE_ONLY.contains("this computer"));
    assert!(subscriptions_page::AWAY.contains("not reached"));
}
