//! What a Thread tells its agent of the window that the person may lend it (`Fact::Window`): that it exists, that nothing is lent before the person says yes in the Thread, and the one command that
//! says the rest. The fact is the agent's to know and lends nothing: the lending is the person's own yes on the screen (`attended_host`), and no word of any agent gives it.

use super::*;
use crate::config::ChatTools;
use crate::hint::{Kept, Line};
use crate::screen::attended_agent::capabilities::{OFFERED_TO, offered_here};
use crate::vendors::VendorId;

#[test]
fn the_window_only_server_has_a_tool_even_though_it_has_no_general_tool_level() {
    let given = attended_briefing(false, Kept::NONE);
    assert_eq!(given.facts(), vec![Fact::Tools]);
    let tools = given.words_of(Fact::Tools).unwrap();
    assert!(tools.contains("screen_attended"));
    assert!(!tools.contains(NO_TOOLS));
    let ordinary = thread_briefing(None, ChatTools::None, false, false, Kept::NONE);
    assert_eq!(ordinary.words_of(Fact::Tools), Some(NO_TOOLS));
}

/// The agents whose Thread tells the fact when it has the tools at `tools`.
fn told_of(tools: ChatTools) -> Vec<VendorId> {
    VendorId::ALL.into_iter().filter(|agent| thread_briefing(Some(agent.spec()), tools, true, false, Kept::TODAY).facts().contains(&Fact::Window)).collect()
}

#[test]
fn only_the_agents_that_window_control_is_offered_to_are_told_of_it_and_the_list_is_the_hosts_and_stays_as_it_was() {
    // The list belongs to the host that binds a Thread to an agent: telling an agent of the window adds none to it.
    assert_eq!(OFFERED_TO, [VendorId::Claude, VendorId::Codex, VendorId::Omp]);
    let told = told_of(ChatTools::Panes);
    if cfg!(target_os = "macos") {
        assert!(told.len() == OFFERED_TO.len() && OFFERED_TO.iter().all(|agent| told.contains(agent)), "a Mac tells the agents that it offers the window to: {told:?}");
    } else {
        assert!(told.is_empty(), "only a Mac has a window to lend: {told:?}");
    }
    for agent in VendorId::ALL {
        assert_eq!(told.contains(&agent), offered_here(agent), "{agent:?}: told exactly where it is offered");
    }
    // It is a fact of the agent and of the computer: no level of the tools brings it or takes it away.
    for tools in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        assert_eq!(told_of(tools), told, "{tools:?}");
    }
    // A program that is no known agent is not told, and nothing but a Thread tells it.
    assert!(!thread_briefing(None, ChatTools::All, true, true, Kept::TODAY).facts().contains(&Fact::Window));
    for surface in [Surface::Terminal, Surface::Either] {
        let inputs = Inputs { window: true, ..Inputs::of_lines(Kept::TODAY) };
        assert!(!briefing(surface, &inputs).facts().contains(&Fact::Window), "{surface:?}");
    }
}

#[test]
fn the_fact_comes_after_the_tools_before_the_rest_and_a_switch_does_not_take_it_out() {
    let inputs = Inputs { window: true, tools: Some("look".to_string()), ..Inputs::of_lines(Kept::TODAY) };
    let facts = briefing(Surface::Thread, &inputs).facts();
    let at = |fact: Fact| facts.iter().position(|other| *other == fact).unwrap_or_else(|| panic!("{fact:?} is told: {facts:?}"));
    assert_eq!(at(Fact::Window), at(Fact::Tools) + 1, "right after what the tools let the agent do");
    assert!(at(Fact::Window) < at(Fact::Act), "{facts:?}");
    // The five switches keep the core; the fact is not a line of them (the person who turned a line off is not asked about the window, which is theirs to lend), so every one leaves it as it is.
    for line in Line::SWITCHED {
        let kept = Kept::TODAY.with(line, false);
        let said = briefing(Surface::Thread, &Inputs { kept, ..inputs.clone() });
        assert!(said.facts().contains(&Fact::Window), "{line:?}");
    }
    assert!(briefing(Surface::Thread, &Inputs { kept: Kept::NONE, ..inputs }).facts().contains(&Fact::Window));
}

#[test]
fn the_words_name_the_command_and_the_yes_in_the_thread_and_lend_nothing() {
    let words = fact_words(Fact::Window, Surface::Thread);
    assert_eq!(words, WINDOW);
    // The rest is told by the command itself, by the very words that are typed to run it (`screen::attended_help_tests` holds that the command answers them).
    assert!(words.contains("`cursio screen attended --help`"), "{words}");
    // The yes is the person's, in the Thread: the words say that nothing is lent before it, and say no way to a lending of any other kind.
    assert!(words.contains("until they say yes in this Thread"), "{words}");
    for lending in ["you may use", "you are allowed", "you have been given", "is lent to you", "approved"] {
        assert!(!words.contains(lending), "{lending}: {words}");
    }
    // The same on every surface that could carry it, and the same bytes every time (a changed text is refused by Codex for a thread at work).
    for surface in Surface::ALL {
        assert_eq!(fact_words(Fact::Window, surface), words, "{surface:?}");
    }
}
