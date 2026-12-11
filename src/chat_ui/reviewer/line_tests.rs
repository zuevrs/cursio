//! What starts the reviewer, for each of the ways an agent's card holds it to reading: the mode IS the guard
//! (`Held::Refuses`), the mode still asks and the window's refusal of every ask is the guard (`Held::AsksFirst`), the card has no way that only reads (`NO_SIDE`, so the
//! agent is not offered), and the way that is a pair of flags of the agent's own (omp's `flags`). The card has no third `Held`: what the task called a third kind is an
//! agent with no way at all, and it is here as the third.

use super::line::{no_line_words, no_way_words, review_line};
use crate::catalogue;
use crate::vendors::power::{self, Level};
use crate::vendors::side::Held;
use crate::welcome::Agent;

fn entry_of(agent: Agent) -> catalogue::Entry {
    catalogue::builtin()
        .into_iter()
        .find(|entry| entry.kind == catalogue::Kind::Acp && crate::vendors::by_name(&entry.name) == Some(agent.id()))
        .unwrap_or_else(|| panic!("the catalogue has a Thread entry for {}", agent.title()))
}

fn line_for(agent: Agent) -> Result<String, String> {
    let entry = entry_of(agent);
    review_line(&entry.start_line(), &entry.name, agent.spec())
}

#[test]
fn an_agent_whose_mode_is_the_guard_is_started_in_that_mode_and_as_a_session_of_its_own() {
    // Claude Code: in `plan` it has no tool that changes anything, in its own words.
    assert_eq!(Agent::Claude.spec().side.expect("a way").held, Held::Refuses);
    let line = line_for(Agent::Claude).expect("a line");
    assert!(line.contains(" --approve ask --tools none --side mode=plan -- "), "{line}");
    assert!(!line.contains("--fork") && !line.contains("--resume"), "a review has no session of the Thread's to fork or to go back to: {line}");
    assert!(matches!(power::asked_by(&line), Level::Safe | Level::Unknown), "the line asks for no more than reading: {line}");
}

#[test]
fn an_agent_whose_read_only_mode_still_asks_is_started_in_it_and_the_refusal_of_every_ask_is_what_holds_it() {
    // Codex's `read-only` asks before it changes anything: the mode alone would not hold it, and the window answers no to each ask (`run_tests`, the window tests).
    assert_eq!(Agent::Codex.spec().side.expect("a way").held, Held::AsksFirst);
    let line = line_for(Agent::Codex).expect("a line");
    assert!(line.contains(" --approve ask --tools none --side mode=read-only -- "), "{line}");
    assert!(!line.contains("--fork"), "{line}");
    assert!(matches!(power::asked_by(&line), Level::Safe | Level::Unknown), "{line}");
}

#[test]
fn an_agent_whose_card_names_no_way_that_only_reads_is_not_offered_and_no_line_is_made_for_it() {
    // Mended to the new fact, over the line: pi has a way now, so the agent that has none is the first of the cards with a Thread entry whose card says `NO_SIDE`: it is never started in a weaker one.
    let (card, entry) = Agent::all()
        .iter()
        .filter(|agent| agent.spec().side.is_none())
        .find_map(|agent| {
            catalogue::builtin().into_iter().find(|entry| entry.kind == catalogue::Kind::Acp && crate::vendors::by_name(&entry.name) == Some(agent.id())).map(|entry| (agent.spec(), entry))
        })
        .expect("an agent that has a Thread entry and no way that only reads");
    assert!(card.side.is_none());
    assert_eq!(review_line(&entry.start_line(), &entry.name, card), Err(no_way_words(&entry.name)));
    assert_eq!(no_way_words("pi"), "pi has no way that only reads, so it is not asked to review");
    // Every agent that has a Thread entry is one or the other: a line that only reads, or a refusal in words; never a line with more.
    for agent in Agent::all() {
        let Some(entry) =
            catalogue::builtin().into_iter().find(|entry| entry.kind == catalogue::Kind::Acp && crate::vendors::by_name(&entry.name) == Some(agent.id()))
        else {
            continue;
        };
        match review_line(&entry.start_line(), &entry.name, agent.spec()) {
            Ok(line) => {
                assert!(agent.spec().side.is_some(), "{}: a line was made for an agent whose card has no way", entry.name);
                assert!(line.contains(" --side "), "{}: {line}", entry.name);
                assert!(matches!(power::asked_by(&line), Level::Safe | Level::Unknown), "{}: {line}", entry.name);
            }
            Err(why) => assert!(agent.spec().side.is_none() || why == no_line_words(&entry.name), "{}: {why}", entry.name),
        }
    }
}

#[test]
fn an_agent_that_is_held_by_what_it_is_started_without_has_those_words_on_its_line_once() {
    // omp over its own protocol has no mode that only reads: it runs with no tools and no extensions (`SideWay::flags`).
    let way = Agent::Omp.spec().side.expect("a way");
    assert_eq!(way.flags, ["--no-tools", "--no-extensions"]);
    let line = line_for(Agent::Omp).expect("a line");
    for flag in way.flags {
        assert_eq!(line.matches(flag).count(), 1, "{flag} once: {line}");
    }
    assert!(line.contains(" --side mode=plan -- "), "{line}");
    // Given again by the entry's own words, a flag is not repeated.
    let entry = entry_of(Agent::Omp);
    let again = review_line(&format!("{} --no-tools", entry.start_line()), &entry.name, Agent::Omp.spec()).expect("a line");
    assert_eq!(again.matches("--no-tools").count(), 1, "{again}");
}

#[test]
fn a_word_of_the_agents_own_that_raises_it_above_reading_never_reaches_the_reviewers_line() {
    let entry = entry_of(Agent::Claude);
    let line = review_line(&format!("{} --dangerously-skip-permissions", entry.start_line()), &entry.name, Agent::Claude.spec()).expect("a line");
    assert!(!line.contains("--dangerously-skip-permissions"), "{line}");
    assert!(matches!(power::asked_by(&line), Level::Safe | Level::Unknown), "{line}");
}

#[test]
fn pi_is_reviewed_in_its_own_protocol_with_only_the_tools_that_look_and_as_a_session_of_its_own() {
    // pi has no mode that only reads: its review runs `pi --mode rpc` with the allowlist of the tools that look (`SideWay::flags`), which its bridge tells the engine as the mode (`acp::pi_rpc`).
    let way = Agent::Pi.spec().side.expect("a way");
    assert_eq!(way.flags, ["--tools", "read,grep,find,ls"]);
    let line = line_for(Agent::Pi).expect("a line");
    assert!(line.ends_with(" --side mode=plan -- pi --mode rpc --tools read,grep,find,ls"), "{line}");
    assert!(!line.contains("--fork") && !line.contains("--resume"), "a review has no session of the Thread's to fork or to go back to: {line}");
    assert!(matches!(power::asked_by(&line), Level::Safe | Level::Unknown), "{line}");
}
