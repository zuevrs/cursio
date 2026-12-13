//! A Thread that has no agent in it (`ChatLog::agentless`) is saved as that, and under no name of an agent. A record with the name `Agent` was judged, when the window was opened again, as an
//! agent of that name whose program is not installed, and the Thread came back as a card that said so.

use super::*;

fn record(agent: &str) -> SavedAgent {
    SavedAgent { agent: agent.to_string(), chat: true, ..SavedAgent::default() }
}

#[test]
fn a_thread_with_no_agent_is_saved_under_no_name_and_is_known_again_by_that() {
    let thread = record_of_agentless(false, false, 7);
    assert_eq!(thread.agent, "", "no word stands in the place of an agent");
    assert!(thread.is_agentless_thread() && !thread.is_bare_page());
    assert_eq!((thread.product, thread.command.as_deref(), thread.session.as_deref(), thread.seen_at), (None, None, None, 7));
    // The page over a Thread that nobody answered is still the page, cold where it was; a Thread with no page over it is no cold page.
    let page = record_of_agentless(true, true, 7);
    assert!(page.is_bare_page() && page.cold && !page.is_agentless_thread());
    assert!(!record_of_agentless(false, true, 7).cold);
}

#[test]
fn a_record_that_an_earlier_build_wrote_with_the_name_agent_is_read_as_a_thread_with_no_agent() {
    assert!(record("Agent").is_agentless_thread());
    assert!(record(tr!("Agent")).is_agentless_thread(), "in the language of the window that wrote it as well");
    assert!(record("  ").is_agentless_thread());
}

#[test]
fn the_record_of_an_agent_is_never_taken_for_a_thread_with_no_agent() {
    let with = |change: fn(&mut SavedAgent)| {
        let mut saved = record("Agent");
        change(&mut saved);
        saved
    };
    assert!(!with(|saved| saved.command = Some("\"$CURSIO_BIN\" acp --name \"Agent\" -- agent-bin".to_string())).is_agentless_thread(), "an agent of the person's that is called Agent has its line");
    assert!(!with(|saved| saved.session = Some("sess-1".to_string())).is_agentless_thread());
    assert!(!with(|saved| saved.product = Some(Product::Claude)).is_agentless_thread());
    assert!(!with(|saved| saved.chat = false).is_agentless_thread(), "a screen is no Thread");
    assert!(!with(|saved| saved.page = true).is_agentless_thread(), "the page over a Thread is the page");
    assert!(!record("Claude Code").is_agentless_thread());
}
