//! An agent is offered, started as a Thread and counted as there where its OWN program is found on the Mac, and never for the adapter that its Thread would fetch. Claude Code, Codex and pi go
//! through an npm adapter (`npx -y PACKAGE`): where `npx` is there and the agent is not, the old rule offered it all the same, and a Thread of it fetched the adapter's own copy of the
//! program and ran it against the vendor's servers (the owner's Mac: omp, OpenCode and dsh, no Codex and no Claude Code, and a failure of the network to Claude's servers for an agent
//! that was never there). The tables here are the Mac's programs (`found`), as `available`, `start_line` and `needs_over_acp` take them.

use super::*;
use crate::vendors::{self, VendorId};

/// The owner's Mac: omp, OpenCode and dsh, and Node.js with the launcher of the adapters. No Codex, no Claude Code, no pi.
fn his_mac() -> HashSet<String> {
    ["omp", "opencode", "dsh", "npx", "node", "npm"].iter().map(|word| word.to_string()).collect()
}

/// His Mac with one more program on it.
fn his_mac_and(program: &str) -> HashSet<String> {
    let mut found = his_mac();
    found.insert(program.to_string());
    found
}

fn offered(found: &HashSet<String>) -> Vec<String> {
    available(&candidates(&Config::default()), found, false).into_iter().map(|agent| agent.name).collect()
}

fn is_offered(shown: &[String], id: VendorId) -> bool {
    shown.iter().any(|name| vendors::by_name(name) == Some(id))
}

/// The agents that go through an adapter, with the program of each.
const THROUGH_AN_ADAPTER: [(&str, &str); 3] = [("Claude Code", "claude"), ("Codex", "codex"), ("pi", "pi")];

#[test]
fn his_mac_is_offered_the_agents_whose_program_it_has_and_none_for_an_adapter_that_could_be_fetched() {
    let shown = offered(&his_mac());
    for id in [VendorId::Omp, VendorId::OpenCode, VendorId::Dsh] {
        assert!(is_offered(&shown, id), "{id:?} has its program on the Mac: {shown:?}");
    }
    for id in [VendorId::Claude, VendorId::Codex, VendorId::Pi] {
        assert!(!is_offered(&shown, id), "{id:?} has no program on the Mac, only an adapter that npx could fetch: {shown:?}");
    }
    // The rule is for every card and not for these three: what is offered has its own program on the Mac.
    for name in &shown {
        if let Some(id) = vendors::by_name(name) {
            assert!(his_mac().contains(id.spec().tui_binary), "{name} is offered with no program of its own on the Mac: {shown:?}");
        }
    }
}

#[test]
fn an_agent_that_goes_through_an_adapter_is_offered_with_its_program_and_not_without_the_launcher_of_its_adapter() {
    for (name, program) in THROUGH_AN_ADAPTER {
        let id = vendors::by_name(name).expect("a card");
        assert!(is_offered(&offered(&his_mac_and(program)), id), "{name}: its program and npx are there");
        // Its program and no `npx`: the program starts as its own screen, and a Thread has nothing to run its adapter with.
        let shown = offered(&[program.to_string()].into());
        assert!(is_offered(&shown, id), "{name}: its program alone is the agent, in the form that can start: {shown:?}");
        let agent = available(&candidates(&Config::default()), &[program.to_string()].into(), false).into_iter().find(|agent| agent.name == name).expect("offered");
        assert!(agent.programs().iter().all(|needed| *needed == program), "{name}: the form that is offered needs nothing but its program: {:?}", agent.programs());
    }
}

#[test]
fn a_bare_agent_name_starts_as_a_thread_only_where_its_own_program_is_found() {
    let words = |word: &str| vec![word.to_string()];
    for (name, program) in THROUGH_AN_ADAPTER {
        let typed = StartLine::AsGiven(program.to_string());
        assert_eq!(start_line(&words(program), &Config::default(), &his_mac()), typed, "{name}: the adapter could be fetched and the agent is not here, so it is the line as it was typed");
        assert!(matches!(start_line(&words(program), &Config::default(), &his_mac_and(program)), StartLine::Thread(_)), "{name}: its program and npx are here");
        let only_program: HashSet<String> = [program.to_string()].into();
        assert_eq!(start_line(&words(program), &Config::default(), &only_program), typed, "{name}: nothing to run the adapter with");
    }
}

#[test]
fn the_program_that_a_thread_needs_to_count_as_there_is_the_agents_own() {
    for (name, program) in THROUGH_AN_ADAPTER.into_iter().chain([("OpenCode", "opencode")]) {
        assert_eq!(needs_over_acp(name), Some(program), "{name}");
    }
    assert_eq!(needs_over_acp("Nobody's Agent"), None, "a name that is no card's");
}

#[test]
fn an_agent_that_only_an_adapter_could_run_lacks_its_own_program_in_either_form() {
    let agents = candidates(&Config::default());
    for (name, program) in THROUGH_AN_ADAPTER {
        let agent = agents.iter().find(|agent| agent.name == name).expect("a known agent");
        assert!(lacks_own_program(agent, &his_mac()), "{name}");
        assert!(!lacks_own_program(agent, &his_mac_and(program)), "{name}");
        assert!(!lacks_own_program(agent, &[program.to_string()].into()), "{name}: nothing in this rule is about npx");
    }
    // An agent whose Thread is its own program's is never short of it by this rule, and the rule says nothing of the programs that are not found at all.
    let opencode = agents.iter().find(|agent| agent.name == "OpenCode").expect("a known agent");
    assert!(!lacks_own_program(opencode, &HashSet::new()));
}

#[test]
fn the_program_of_an_adapters_line_is_read_from_the_line_and_from_nothing_else() {
    for (name, program) in THROUGH_AN_ADAPTER {
        let chat = known().iter().find(|(known, _)| *known == format!("{name} (ACP)")).map(|(_, command)| *command).expect("a Thread form");
        assert_eq!(adapted_program(chat), Some(program), "{name}: the line as `cursio acp` is given it");
        let after_the_dashes = acp_command_of(chat).expect("it runs `cursio acp`");
        assert_eq!(adapted_program(after_the_dashes), Some(program), "{name}: the line after the `--`");
        // On Windows npm makes `npx.cmd`: the launcher with the ending of a program is the launcher.
        let shim = after_the_dashes.replacen("npx", "npx.cmd", 1);
        assert_eq!(adapted_program(&shim), Some(program), "{name}: {shim}");
    }
    for line in ["opencode acp", "npx -y left-pad", "", "claude", "npx -y @agentclientprotocol/claude-agent-acp@0.0.1", "npx --package left-pad claude"] {
        assert_eq!(adapted_program(line), None, "{line:?} is no adapter's line");
    }
}
