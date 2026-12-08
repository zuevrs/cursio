//! An adapter is no sign of its agent. The three agents that go through an npm adapter (Claude Code, Codex, pi) have an adapter fact in the model, and a first screen whose Continue puts the
//! adapters of the agents that are ready on the computer: neither says a word of an adapter for an agent whose own program is not here, whatever an older Cursio or a window left in the
//! folder of the adapters (the owner's Mac had no Codex and no Claude Code, and his Thread listed `codex` as an adapter of Cursio's).

use super::*;
use crate::firstrun::{Probe, Row};
use crate::vendors;
use crate::welcome::{self, Agent, Standing};

fn with_adapter() -> Vec<&'static VendorSpec> {
    vendors::all().iter().map(|id| id.spec()).filter(|card| adapter_of(card).is_some()).collect()
}

#[test]
fn an_adapter_in_place_makes_no_agent_that_is_not_installed_look_ready() {
    let cards = with_adapter();
    assert!(cards.len() >= 3, "Claude Code, Codex and pi go through an adapter: {:?}", cards.iter().map(|card| card.key).collect::<Vec<_>>());
    for card in cards {
        let pin = adapter_of(card).and_then(|adapter| adapter.pin);
        for disk in [OnDisk::Nothing, OnDisk::DidNotStart, OnDisk::Installed { version: None, trial: false }, OnDisk::Installed { version: pin.clone(), trial: false }] {
            let found = Found { here: false, adapter: Some(AdapterFound { disk: disk.clone(), cached: Some("1.0.0".into()) }), ..Found::default() };
            let fact = judge(card, &found, false).fact(Kind::Adapter).clone();
            assert_eq!(fact.grade, Grade::Unknown, "{}: {disk:?} is no sign that the agent is installed", card.key);
            assert_eq!(fact.line(), "It is not installed", "{}: {disk:?}", card.key);
        }
        // The same folder of adapters beside an agent that IS installed is a fact about it.
        let here = Found { here: true, adapter: Some(AdapterFound { disk: OnDisk::Installed { version: None, trial: false }, cached: None }), ..Found::default() };
        assert_eq!(judge(card, &here, false).fact(Kind::Adapter).grade, Grade::Ok, "{}", card.key);
    }
}

#[test]
fn an_agent_that_starts_its_own_program_has_no_adapter_to_say_anything_of_either_way() {
    for id in vendors::all() {
        let card = id.spec();
        if adapter_of(card).is_some() {
            continue;
        }
        for here in [false, true] {
            let fact = judge(card, &Found { here, ..Found::default() }, false).fact(Kind::Adapter).clone();
            assert_eq!(fact.grade, Grade::Ok, "{} (here {here}): there is no adapter to be missing", card.key);
        }
    }
}

#[test]
fn the_first_screen_puts_no_adapter_on_the_computer_for_an_agent_that_is_not_here() {
    // Everything that could look like a sign of the agent is there: its hooks stand done and what it said when it was asked is that it is signed in. Only its program is not.
    let row = |agent: Agent, here: bool| Row {
        agent,
        here,
        program: None,
        probe: Probe::Answered { version: Some("1.0".into()), signed_in: Some(true) },
        hooks: Standing::Done,
        place: String::new(),
    };
    let absent: Vec<Row> = Agent::all().iter().copied().map(|agent| row(agent, false)).collect();
    assert!(welcome::plan::plan(&absent, true).adapters().is_empty(), "no agent is here, so Continue has no adapter to put in");
    let present: Vec<Row> = Agent::all().iter().copied().map(|agent| row(agent, true)).collect();
    let adapters = welcome::plan::plan(&present, true).adapters();
    assert!(!adapters.is_empty(), "with every agent here Continue puts in the adapters of those that have one");
    for key in adapters {
        assert!(vendors::by_key(key).is_some_and(|id| adapter_of(id.spec()).is_some()), "{key} is the key of an agent that goes through an adapter");
    }
}
