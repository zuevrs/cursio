//! Whether the agent that was set up can be used: a refusal says what to do, what is not known is not a refusal, and no other agent takes the place of the one that was set up.

use super::agent::{Blocked, Facts, Next, Part, Ready, Standing, Unconfirmed, Why, resolve};
use super::fixtures::{empty, personal, seat};
use super::record::{Draft, Seat};
use crate::adapters::OnDisk;
use crate::agents_health::{AdapterFound, Found, Health, Kind, adapter_of, judge};
use crate::vendors::VendorSpec;
use crate::vendors::session_actions::{Action, Said};

fn card(key: &str) -> &'static VendorSpec {
    crate::vendors::by_key(key).unwrap().spec()
}

/// What the computer would say of the agent `key` for what was `found` of it.
fn health(key: &str, found: Found) -> Health {
    judge(card(key), &found, false)
}

fn here_and_signed_in() -> Found {
    Found { here: true, signed_in: Some(true), ..Found::default() }
}

fn with_model(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.into(), model: Some(model.into()) }
}

fn must_be_ready(standing: Standing) -> Ready {
    match standing {
        Standing::Ready(ready) => ready,
        Standing::Blocked(stop) => panic!("it should be ready, and it was refused: {}", stop.words),
    }
}

fn must_be_refused(standing: Standing) -> Blocked {
    match standing {
        Standing::Blocked(stop) => stop,
        Standing::Ready(ready) => panic!("it should be refused, and it was ready: {ready:?}"),
    }
}

fn models(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn an_agent_that_is_here_and_signed_in_is_ready_for_both_parts_and_is_the_one_that_was_set_up() {
    let health = health("claude", here_and_signed_in());
    let facts = Facts { health: Some(&health), ..Facts::default() };
    for part in [Part::Talks, Part::Works] {
        let ready = must_be_ready(resolve(&seat("claude"), part, &facts));
        assert_eq!(ready.key, "claude");
        assert_eq!(ready.model, None);
        assert!(!ready.unconfirmed.contains(&Unconfirmed::Health) && !ready.unconfirmed.contains(&Unconfirmed::SignIn), "{:?}", ready.unconfirmed);
    }
}

#[test]
fn every_card_is_found_by_its_own_key_and_a_ready_agent_is_never_another_one() {
    let cards = crate::vendors::all();
    assert!(cards.len() > 1);
    for id in cards {
        let key = id.spec().key;
        let ready = must_be_ready(resolve(&seat(key), Part::Talks, &Facts::default()));
        assert_eq!(ready.key, key);
    }
}

#[test]
fn an_agent_that_is_not_installed_is_refused_and_the_one_thing_to_do_is_to_install_it() {
    let health = health("claude", Found::default());
    let facts = Facts { health: Some(&health), ..Facts::default() };
    for part in [Part::Talks, Part::Works] {
        let stop = must_be_refused(resolve(&seat("claude"), part, &facts));
        assert_eq!((&stop.why, stop.next), (&Why::NotInstalled, Next::Install));
        assert!(stop.words.contains(card("claude").display_name), "{}", stop.words);
    }
}

#[test]
fn a_program_that_is_here_and_does_not_start_is_a_fault_to_mend_in_the_computers_words() {
    let found = Found { broken: Some("it does not start".into()), ..here_and_signed_in() };
    let health = health("claude", found);
    let facts = Facts { health: Some(&health), ..Facts::default() };
    let stop = must_be_refused(resolve(&seat("claude"), Part::Talks, &facts));
    assert_eq!(stop.why, Why::Faulty { kind: Kind::Installed, why: "it does not start".into() });
    assert_eq!(stop.next, Next::Repair);
    assert!(stop.words.contains("it does not start"), "{}", stop.words);
}

#[test]
fn an_agent_that_is_signed_out_is_refused_with_the_way_to_sign_in_and_one_that_cannot_be_told_is_not() {
    let out = health("claude", Found { here: true, signed_in: Some(false), ..Found::default() });
    let stop = must_be_refused(resolve(&seat("claude"), Part::Talks, &Facts { health: Some(&out), ..Facts::default() }));
    assert_eq!((&stop.why, stop.next), (&Why::SignedOut, Next::SignIn));
    assert!(card("claude").sign_in.is_empty() || stop.words.contains(card("claude").sign_in), "{}", stop.words);

    // No file says it is signed in, and none says it is not: a keychain may hold it. That is told as not confirmed and the agent is not refused.
    let unsaid = health("claude", Found { here: true, signed_in: None, ..Found::default() });
    let ready = must_be_ready(resolve(&seat("claude"), Part::Talks, &Facts { health: Some(&unsaid), ..Facts::default() }));
    assert!(ready.unconfirmed.contains(&Unconfirmed::SignIn));
    assert!(!ready.unconfirmed.contains(&Unconfirmed::Health));
}

#[test]
fn no_facts_at_all_is_not_a_refusal_and_is_said_to_be_unconfirmed() {
    let ready = must_be_ready(resolve(&seat("claude"), Part::Talks, &Facts::default()));
    assert_eq!(ready.unconfirmed, vec![Unconfirmed::Health]);
}

#[test]
fn facts_of_another_agent_are_never_taken_for_this_ones() {
    let theirs_gone = health("codex", Found::default());
    let theirs_ok = health("codex", here_and_signed_in());
    let ours_ok = health("claude", here_and_signed_in());
    // Codex is not installed: that says nothing of Claude, which is neither refused nor confirmed by it.
    let ready = must_be_ready(resolve(&seat("claude"), Part::Talks, &Facts { health: Some(&theirs_gone), ..Facts::default() }));
    assert_eq!(ready.unconfirmed, vec![Unconfirmed::Health]);
    // Claude is signed in: that does not confirm Codex.
    let ready = must_be_ready(resolve(&seat("codex"), Part::Talks, &Facts { health: Some(&ours_ok), ..Facts::default() }));
    assert_eq!((ready.key, ready.unconfirmed), ("codex", vec![Unconfirmed::Health]));
    let ready = must_be_ready(resolve(&seat("codex"), Part::Talks, &Facts { health: Some(&theirs_ok), ..Facts::default() }));
    assert!(ready.unconfirmed.is_empty(), "{:?}", ready.unconfirmed);
}

#[test]
fn an_agent_that_is_switched_off_is_refused_and_nothing_else_is_started_for_it() {
    let health = health("claude", here_and_signed_in());
    let facts = Facts { health: Some(&health), switched_off: true, ..Facts::default() };
    for part in [Part::Talks, Part::Works] {
        let stop = must_be_refused(resolve(&seat("claude"), part, &facts));
        assert_eq!((&stop.why, stop.next), (&Why::SwitchedOff, Next::TurnOn));
        assert!(stop.words.contains(card("claude").display_name), "{}", stop.words);
    }
}

#[test]
fn an_agent_that_this_build_has_no_card_for_is_refused_and_a_look_alike_word_is_not_taken_for_a_key() {
    let stop = must_be_refused(resolve(&seat("an-agent-of-a-later-build"), Part::Talks, &Facts::default()));
    assert_eq!((&stop.why, stop.next), (&Why::UnknownAgent { key: "an-agent-of-a-later-build".into() }, Next::PickAgent));
    // The display name of a card finds the card for `by_key`, and is still not its key.
    let name = card("claude").display_name;
    assert_ne!(name, "claude");
    assert!(matches!(resolve(&seat(name), Part::Talks, &Facts::default()), Standing::Blocked(Blocked { why: Why::UnknownAgent { .. }, .. })));
}

#[test]
fn an_agent_is_kept_by_the_key_of_its_card_however_it_was_said_and_an_unknown_word_is_kept_as_it_is() {
    let mut all = empty();
    let said_by_name = all.create(Draft { talks: seat(card("claude").display_name), works: Some(seat("an-agent-of-a-later-build")), ..personal("Writer") }, 1).unwrap();
    let kept = all.get(&said_by_name).unwrap();
    assert_eq!(kept.talks.agent, "claude");
    assert_eq!(kept.works.as_ref().unwrap().agent, "an-agent-of-a-later-build");
    assert!(matches!(kept.standing(Part::Works, &Facts::default()), Standing::Blocked(Blocked { why: Why::UnknownAgent { .. }, .. })));
}

#[test]
fn the_work_is_done_by_the_agent_it_talks_with_unless_another_was_named() {
    let mut all = empty();
    let alone = all.create(personal("Alone"), 1).unwrap();
    let apart = all.create(Draft { works: Some(with_model("codex", "a-model")), ..personal("Apart") }, 1).unwrap();
    assert_eq!(all.get(&alone).unwrap().seat_for(Part::Works), all.get(&alone).unwrap().seat_for(Part::Talks));
    let apart = all.get(&apart).unwrap();
    assert_eq!(apart.seat_for(Part::Talks).agent, "claude");
    assert_eq!(apart.seat_for(Part::Works), &with_model("codex", "a-model"));
    // Each seat is asked about its own agent: Claude is signed out for the talking, and Codex is fine for the work.
    let claude = health("claude", Found { here: true, signed_in: Some(false), ..Found::default() });
    let codex = health("codex", here_and_signed_in());
    assert!(apart.standing(Part::Talks, &Facts { health: Some(&claude), ..Facts::default() }).blocked().is_some());
    let ready = must_be_ready(apart.standing(Part::Works, &Facts { health: Some(&codex), ..Facts::default() }));
    assert_eq!((ready.key, ready.model.as_deref()), ("codex", Some("a-model")));
}

#[test]
fn a_conversation_that_the_agent_cannot_go_back_to_stops_the_talking_and_a_stop_it_refused_stops_the_work() {
    let no_going_back = Said { agent: "claude".into(), spoke: true, load: false, resume: false, ..Said::default() };
    let facts = Facts { said: Some(&no_going_back), ..Facts::default() };
    let stop = must_be_refused(resolve(&seat("claude"), Part::Talks, &facts));
    assert_eq!((&stop.why, stop.next), (&Why::Cannot(Action::Resume), Next::PickAgent));
    assert!(stop.words.contains(card("claude").display_name), "{}", stop.words);
    must_be_ready(resolve(&seat("claude"), Part::Works, &facts));

    let no_stop = Said { agent: "claude".into(), refused: vec![Action::Cancel], ..Said::default() };
    let facts = Facts { said: Some(&no_stop), ..Facts::default() };
    let stop = must_be_refused(resolve(&seat("claude"), Part::Works, &facts));
    assert_eq!(stop.why, Why::Cannot(Action::Cancel));
    must_be_ready(resolve(&seat("claude"), Part::Talks, &facts));
}

#[test]
fn what_another_agent_said_of_itself_is_not_held_against_this_one() {
    let theirs = Said { agent: "codex".into(), spoke: true, load: false, resume: false, refused: vec![Action::Cancel], ..Said::default() };
    let facts = Facts { said: Some(&theirs), ..Facts::default() };
    for part in [Part::Talks, Part::Works] {
        must_be_ready(resolve(&seat("claude"), part, &facts));
    }
    must_be_refused(resolve(&seat("codex"), Part::Talks, &facts));
}

#[test]
fn a_model_that_the_agent_does_not_list_is_refused_and_one_that_it_lists_is_the_one_used() {
    let list = models(&["fast-one", "big-one"]);
    let listed = Facts { models: Some(&list), ..Facts::default() };
    let ready = must_be_ready(resolve(&with_model("claude", "big-one"), Part::Talks, &listed));
    assert_eq!(ready.model.as_deref(), Some("big-one"));
    assert!(!ready.unconfirmed.contains(&Unconfirmed::Model));

    let stop = must_be_refused(resolve(&with_model("claude", "gone-one"), Part::Talks, &listed));
    assert_eq!((&stop.why, stop.next), (&Why::ModelNotOffered { model: "gone-one".into() }, Next::PickModel));
    assert!(stop.words.contains("gone-one"), "{}", stop.words);
}

#[test]
fn a_model_that_cannot_be_checked_is_unconfirmed_and_an_agents_own_choice_is_never_checked() {
    let chosen = with_model("claude", "any-one");
    for facts in [Facts::default(), Facts { models: Some(&[]), ..Facts::default() }] {
        let ready = must_be_ready(resolve(&chosen, Part::Talks, &facts));
        assert!(ready.unconfirmed.contains(&Unconfirmed::Model), "{:?}", ready.unconfirmed);
        assert_eq!(ready.model.as_deref(), Some("any-one"));
    }
    let list = models(&["only-one"]);
    let ready = must_be_ready(resolve(&seat("claude"), Part::Talks, &Facts { models: Some(&list), ..Facts::default() }));
    assert_eq!(ready.model, None);
    assert!(!ready.unconfirmed.contains(&Unconfirmed::Model));
}

/// The key of an agent whose card names an adapter that Cursio keeps a version of.
fn agent_with_a_pinned_adapter() -> &'static str {
    crate::vendors::all().iter().map(|id| id.spec().key).find(|key| adapter_of(card(key)).is_some_and(|adapter| adapter.pin.is_some())).expect("some agent has a pinned adapter")
}

#[test]
fn an_adapter_that_did_not_start_stops_the_agent_and_one_of_another_version_does_not() {
    let key = agent_with_a_pinned_adapter();
    let found = |disk: OnDisk| Found { adapter: Some(AdapterFound { disk, cached: None }), ..here_and_signed_in() };

    let broken = health(key, found(OnDisk::DidNotStart));
    let stop = must_be_refused(resolve(&seat(key), Part::Talks, &Facts { health: Some(&broken), ..Facts::default() }));
    assert!(matches!(stop.why, Why::Faulty { kind: Kind::Adapter, .. }), "{:?}", stop.why);
    assert_eq!(stop.next, Next::Repair);

    // Another version of it is put right in the background and works until then.
    let older = health(key, found(OnDisk::Installed { version: Some("0.0.0-older".into()), trial: false }));
    must_be_ready(resolve(&seat(key), Part::Talks, &Facts { health: Some(&older), ..Facts::default() }));
}
