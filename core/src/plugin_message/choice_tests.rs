//! Which plugin draws the messages (`plugin_message::choice`): only the one a person chose, and only while it can.

use super::choice::*;
use super::{API, Role};
use crate::config::Config;

fn candidate(id: &str, chosen: bool, runs: bool) -> Candidate {
    Candidate { id: id.to_string(), api: API, roles: vec![Role::Agent, Role::User], runs, chosen }
}

fn plugin(id: &str) -> Resolved {
    Resolved::Plugin(Provider { id: id.to_string(), roles: vec![Role::Agent, Role::User] })
}

#[test]
fn nothing_draws_until_a_person_chooses_a_plugin() {
    assert_eq!(resolve(&[]), Resolved::Stock);
    // A plugin that is installed, on, running and declares the table is still not chosen: turning it on changes nothing in a Thread.
    assert_eq!(resolve(&[candidate("a", false, true)]), Resolved::Stock);
    assert_eq!(resolve(&[candidate("a", false, true), candidate("b", false, true)]), Resolved::Stock);
}

#[test]
fn the_one_that_is_chosen_and_runs_draws() {
    assert_eq!(resolve(&[candidate("a", false, true), candidate("b", true, true)]), plugin("b"));
}

#[test]
fn a_plugin_that_is_chosen_and_does_not_run_gives_the_thread_back_to_cursio() {
    assert_eq!(resolve(&[candidate("a", true, false)]), Resolved::Stock);
    // It draws again as soon as it runs, with nothing said by the person.
    assert_eq!(resolve(&[candidate("a", true, true)]), plugin("a"));
}

#[test]
fn two_switches_on_mean_that_none_draws_and_both_are_named_in_order() {
    assert_eq!(resolve(&[candidate("b", true, true), candidate("a", true, true)]), Resolved::Conflict(vec!["a".to_string(), "b".to_string()]));
    // It is a mistake even where only one of them could draw, for the person did not choose between them.
    assert_eq!(resolve(&[candidate("a", true, false), candidate("b", true, true)]), Resolved::Conflict(vec!["a".to_string(), "b".to_string()]));
}

#[test]
fn a_contract_this_cursio_does_not_speak_is_never_drawn_with_and_never_in_the_way() {
    let mut other = candidate("a", true, true);
    other.api = API + 1;
    assert_eq!(resolve(std::slice::from_ref(&other)), Resolved::Stock);
    assert_eq!(resolve(&[other, candidate("b", true, true)]), plugin("b"));
}

#[test]
fn a_plugin_that_asks_for_no_kind_of_message_draws_none() {
    let mut none = candidate("a", true, true);
    none.roles.clear();
    assert_eq!(resolve(&[none]), Resolved::Stock);
}

#[test]
fn a_provider_draws_the_kinds_it_asked_for() {
    let provider = Provider { id: "a".to_string(), roles: vec![Role::Agent] };
    assert!(provider.draws(Role::Agent));
    assert!(!provider.draws(Role::User));
}

#[test]
fn the_choice_is_the_switch_that_is_on_and_nothing_else() {
    let config = Config::parse(
        "[plugin.e]\nmessages = true\n[plugin.a]\nmessages = true\n[plugin.b]\nmessages = false\n[plugin.c]\nmessages = \"true\"\n[plugin.d]\nparallax = \"deep\"\n",
    )
    .unwrap();
    assert_eq!(chosen(&config), vec!["a".to_string(), "e".to_string()]);
    assert!(chosen(&Config::default()).is_empty());
}
