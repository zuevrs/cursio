//! The first screen reads the model of how each agent is and keeps no second set of facts (`build231_agents_page_health`, item 3, the owner's A703).
//! Its dots, its plan, its word of how an agent is watched and the adapters that Continue puts in all come from `agents_health` and from the card; these
//! tests put the screen's rows beside the model's facts for every card, in every way the first run can find an agent, so that a second set of facts cannot
//! grow back unseen. The Agents page's half of the pin (the page's states against the screen's rows) is `settings_ui::tests::agents_health_said`.

use super::plan::{self, Dot, Gets, Watching};
use super::{Agent, Standing};
use crate::agents_health::{self, Found, Grade, Kind};
use crate::firstrun::{Probe, Row};

fn row(agent: Agent, here: bool, probe: Probe) -> Row {
    Row { agent, here, program: None, probe, hooks: Standing::Done }
}

fn answered(signed_in: Option<bool>) -> Probe {
    Probe::Answered { version: Some("1.0".into()), signed_in }
}

/// Every way the first run can find an agent (whether it is here, what it said when it was asked) and the dot that the first screen draws for it. Mended to the new fact (b4738): an agent that
/// is here and said nothing of being signed in (not asked yet, silent, or asked and unable to say) is FOUND, and only one that said it is signed in is ready: a mark says only what Cursio knows.
fn ways() -> Vec<(bool, Probe, Dot)> {
    vec![
        (false, Probe::Pending, Dot::NotInstalled),
        (false, Probe::Silent, Dot::NotInstalled),
        (false, answered(Some(true)), Dot::NotInstalled),
        (true, Probe::Pending, Dot::Found),
        (true, Probe::Silent, Dot::Found),
        (true, answered(None), Dot::Found),
        (true, answered(Some(false)), Dot::NeedsSignIn),
        (true, answered(Some(true)), Dot::Ready),
        // Mended to the new fact: a program that is here and cannot be run was read as found (`Silent`) and showed a green word over it; it is its own dot now, and the model's `Installed` is not fine for it.
        (true, Probe::Broken("it ended with exit code 127".into()), Dot::Broken),
    ]
}

#[test]
fn the_dot_of_every_card_is_what_the_model_says_of_its_installed_and_signed_in_facts_in_every_way_the_first_run_finds_it() {
    for agent in Agent::all().iter().copied() {
        for (here, probe, want) in ways() {
            let row = row(agent, here, probe.clone());
            let health = agents_health::judge(agent.spec(), &Found::of_row(&row), false);
            assert_eq!(Dot::of_row(&row), want, "{agent:?}, here {here}, {probe:?}");
            assert_eq!(Dot::of(&health), want, "{agent:?}, here {here}, {probe:?}: the model's own reading");
            // The two facts that the dot is read from: here is `Installed` being fine unless the program cannot be run, and `Signed out` is only ever said of an agent that is here and said so.
            let cannot_run = matches!(probe, Probe::Broken(_));
            assert_eq!(matches!(health.fact(Kind::Installed).grade, Grade::Ok), here && !cannot_run, "{agent:?}, {probe:?}: installed");
            let said_so = matches!(probe, Probe::Answered { signed_in: Some(false), .. });
            assert_eq!(matches!(health.fact(Kind::SignedIn).grade, Grade::Missing(_)), here && said_so, "{agent:?}, here {here}, {probe:?}: signed in");
        }
    }
}

#[test]
fn the_plan_and_the_readiness_are_of_the_agents_whose_facts_say_ready_found_and_signed_out() {
    for agent in Agent::all().iter().copied() {
        for (here, probe, want) in ways() {
            let rows = [row(agent, here, probe.clone())];
            // Mended to the new fact (the card of Droid): the plan is of the agents that are served (ready or only found) AND that Continue has something to write for (hooks, or a link of a skill of an
            // agent that tells Cursio by itself). A served agent whose card has neither is left out of it, so that the screen never says of it that something is written. Mended again (b4738): a found
            // agent is served as a ready one is, for what Continue writes does not depend on whether the agent is signed in.
            let in_the_plan = want.serves() && plan::continue_can_write_for(agent.spec());
            assert_eq!(plan::plan(&rows, true).agents(), if in_the_plan { vec![agent] } else { Vec::new() }, "{agent:?}, here {here}, {probe:?}: the plan");
            assert_eq!(plan::served(&rows), if want.serves() { vec![agent] } else { Vec::new() }, "{agent:?}, here {here}, {probe:?}: served");
            let readiness = plan::readiness(&rows);
            assert_eq!(readiness.ready, if want == Dot::Ready { vec![agent] } else { Vec::new() }, "{agent:?}, here {here}, {probe:?}: ready");
            assert_eq!(readiness.found, if want == Dot::Found { vec![agent] } else { Vec::new() }, "{agent:?}, here {here}, {probe:?}: found");
            assert_eq!(readiness.needs_sign_in, if want == Dot::NeedsSignIn { vec![agent] } else { Vec::new() }, "{agent:?}, here {here}, {probe:?}: signs in");
            assert_eq!(readiness.broken, if want == Dot::Broken { vec![agent] } else { Vec::new() }, "{agent:?}, here {here}, {probe:?}: cannot be run");
        }
    }
}

#[test]
fn the_first_screens_word_of_how_an_agent_is_watched_is_the_cards_and_the_models_where_it_tells_itself() {
    for agent in Agent::all().iter().copied() {
        let card = agent.spec();
        // The first screen used to say it from `hooks.is_some()`; the model says it from the card's own word. They are one fact for every card, so
        // that moving to the model changed nothing that was drawn.
        // Mended to the new fact (the card of Droid): they were one fact while the only card with no hooks was omp's. A card that tells Cursio by itself has no hooks (nothing is written to
        // watch it), and a card with no hooks that does not tell itself is one that Continue has nothing to write for. Droid was such a card (its pages showed no file for its hooks) until the real
        // Droid 1.17.0 of 2026-11-21 gave it its hooks (`droid_hooks_tests`); no card is of that kind now, and the rule stands for the card that is added.
        assert!(!agents_health::tells_itself(card) || card.hooks.is_none(), "{agent:?}: a card that tells Cursio by itself has no hooks");
        assert_eq!(card.hooks.is_none() && !agents_health::tells_itself(card), !plan::continue_can_write_for(card), "{agent:?}: no hooks and no word of itself is nothing for Continue to write");
        assert_eq!(Gets::of(agent).watching == Watching::Itself, agents_health::tells_itself(card), "{agent:?}: the word of the plan");
        // And the model, given what the first run reads of a card that tells itself, says it is fine and not that something is missing.
        let itself = Row { hooks: Standing::Itself, ..row(agent, true, answered(None)) };
        let health = agents_health::judge(card, &Found::of_row(&itself), false);
        if agents_health::tells_itself(card) {
            assert_eq!(health.fact(Kind::Hooks).grade, Grade::Ok, "{agent:?}: it tells Cursio by itself");
        }
    }
}

#[test]
fn the_adapters_that_continue_puts_in_are_the_cards_that_have_one_and_in_the_order_of_the_cards() {
    let rows: Vec<Row> = Agent::all().iter().copied().map(|agent| row(agent, true, answered(Some(true)))).collect();
    let named = plan::plan(&rows, true).adapters();
    let known = crate::adapters::known();
    let wanted: Vec<&str> = Agent::all().iter().map(|agent| agent.spec().key).filter(|key| known.iter().any(|adapter| adapter.name == *key)).collect();
    assert!(!wanted.is_empty(), "some cards go through an adapter");
    assert_eq!(named, wanted);
    // The model's fact of an adapter is of the same cards: the others say that nothing is needed.
    for agent in Agent::all().iter().copied() {
        let card = agent.spec();
        let health = agents_health::judge(card, &Found { here: true, ..Found::default() }, false);
        let needed = agents_health::adapter_of(card).is_some();
        assert_eq!(needed, wanted.contains(&card.key), "{agent:?}");
        // A card that needs none is never `Unknown` for it: it is `Ok`, with the note that nothing is needed.
        assert_eq!(health.fact(Kind::Adapter).grade == Grade::Unknown, needed, "{agent:?}: not looked at is said only of an adapter that is needed");
    }
}
