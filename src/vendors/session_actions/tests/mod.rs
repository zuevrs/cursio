//! What a session can do (`vendors::session_actions`), by topic: the resolver from fixtures of agents that spoke in full, in part and not at all; the guard of the target; the way a
//! message travels; the three things that are called voice. No test here reads a card's wording or a look: they hold what is concluded from what.

mod native_record;
mod resolve;
mod target;
mod three_agents;
mod voice;
mod ways;

use super::ways::{Message, Want, Way};
use super::*;
use crate::vendors::VendorId;

/// What Claude Code's adapter said in its recorded start (`src/acp/tests/wires/claude-0.99.0-handshake.jsonl`): it loads and resumes, forks, takes pictures and embedded text, and says at the
/// top of its answer that it takes a message into the turn that runs.
fn claude_said() -> Said {
    Said {
        run: 1,
        spoke: true,
        agent: "claude".into(),
        name: "@agentclientprotocol/claude-agent-acp".into(),
        version: "0.99.0".into(),
        load: true,
        resume: true,
        fork: Fork::Session,
        image: true,
        embedded: true,
        steering: true,
        whole_in_turn: true,
        ..Said::default()
    }
}

/// What Codex's adapter said in its recorded start (`codex-2.3.0-handshake.jsonl`): the same things, and the same word of steering, which Cursio has no request for in this adapter, so the
/// message does not go into the turn whole; Codex is steered by its own request (`turn/steer`), which carries words only.
fn codex_said() -> Said {
    Said { agent: "codex".into(), name: "@agentclientprotocol/codex-acp".into(), version: "2.3.0".into(), whole_in_turn: false, ..claude_said() }
}

/// What the bridge of omp's RPC answers in the agent's place: it has the words that Cursio audited of omp's surface, and the follow-up of omp carries words and nothing else.
fn omp_said() -> Said {
    Said {
        run: 1,
        spoke: true,
        agent: "omp".into(),
        name: "omp".into(),
        version: "rpc".into(),
        route: Route::OmpRpc,
        load: true,
        resume: true,
        fork: Fork::Session,
        image: true,
        embedded: true,
        link_loses_address: true,
        ..Said::default()
    }
}

/// An agent that answered `initialize` and said nothing of what a Thread asks of it.
fn silent(agent: &str) -> Said {
    Said { run: 1, spoke: true, agent: agent.into(), ..Said::default() }
}

fn view_of(said: &Said, live: &Live) -> SessionActions {
    SessionActions::of(Target::default(), said, live)
}

fn here(agent: &str, session: &str) -> Target {
    Target {
        project: "/work/project".into(),
        agent: agent.into(),
        session: Some(session.into()),
        generation: Target::generation_of(1, Some(session)),
        ..Target::default()
    }
}

#[test]
fn the_names_of_the_actions_are_the_ones_written_into_events_and_never_change() {
    let names: Vec<String> = Action::ALL.iter().map(|action| serde_json::to_string(action).unwrap().trim_matches('"').to_string()).collect();
    assert_eq!(
        names,
        [
            "resume",
            "fork",
            "fork_at_message",
            "brief",
            "text",
            "pictures",
            "files",
            "steer",
            "steer_files",
            "queue",
            "stop_and_send",
            "cancel",
            "allow_once",
            "allow_always",
            "deny",
            "questions",
            "dictation",
            "conversation",
            "native_call"
        ]
    );
    for action in Action::ALL {
        let again: Action = serde_json::from_str(&serde_json::to_string(&action).unwrap()).unwrap();
        assert_eq!(again, action);
    }
}

#[test]
fn a_said_goes_through_json_and_an_older_or_newer_one_is_read_as_far_as_it_goes() {
    let said = Said { refused: vec![Action::Cancel], account: "work".into(), ..claude_said() };
    let again: Said = serde_json::from_str(&serde_json::to_string(&said).unwrap()).unwrap();
    assert_eq!(again, said);
    // A window that is older than the program it hears says nothing of what it does not know, and a newer one hears an older program's shorter word as the agent that said nothing.
    let newer: Said = serde_json::from_str(r#"{"run":3,"spoke":true,"agent":"claude","a_word_of_a_later_version":1}"#).unwrap();
    assert_eq!((newer.run, newer.spoke, newer.agent.as_str()), (3, true, "claude"));
    assert!(!newer.load && !newer.whole_in_turn && newer.refused.is_empty());
    let empty: Said = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Said::default());
}

#[test]
fn what_an_agent_calls_itself_is_cut_short_and_kept_on_one_line() {
    let mut said = Said::default();
    said.named(&format!("name\nwith  lines {}", "x".repeat(500)), "1.0\r\n");
    assert!(!said.name.contains('\n') && !said.name.contains("  "));
    assert!(said.name.chars().count() <= 64);
    assert_eq!(said.version, "1.0");
}

#[test]
fn the_fixtures_name_cards_that_exist() {
    for said in [claude_said(), codex_said(), omp_said()] {
        assert!(crate::vendors::by_key(&said.agent).is_some(), "{} names no card", said.agent);
    }
    assert_eq!(VendorId::Claude.spec().key, "claude");
}
