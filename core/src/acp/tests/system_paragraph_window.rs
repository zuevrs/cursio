//! The fact that the briefing of a Thread has about the window that the person may lend (`briefing::Fact::Window`) as the agent receives it: by the field of the system prompt where its card says that
//! the agent takes it, by the note of the first turn for every other, and only for the agents that window control is offered to. It is words alone: nothing in them lends a window or opens a door, and
//! no agent is started by a test here.

use crate::acp::first_turn_note_with;
use crate::acp::system_paragraph::{paragraph, paragraph_with};
use crate::briefing::{Fact, Surface, fact_words, thread_briefing};
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::screen::attended_agent::capabilities::offered_here;
use crate::vendors::VendorId;

const LEVELS: [ChatTools; 4] = [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All];

#[test]
fn an_agent_that_window_control_is_offered_to_is_told_of_it_by_the_way_its_card_says_and_no_other_agent_is() {
    let words = fact_words(Fact::Window, Surface::Thread);
    for agent in VendorId::ALL {
        for tools in LEVELS {
            let said = thread_briefing(Some(agent.spec()), tools, true, false, Kept::TODAY).text();
            assert_eq!(said.contains(&words), offered_here(agent), "{agent:?}, {tools:?}: the briefing of its Thread");
            // The note of the first turn carries the briefing of every agent, the field only that of the agents that take it.
            assert_eq!(first_turn_note_with(Some(&said), "").contains(&words), offered_here(agent), "{agent:?}, {tools:?}: the note of the first turn");
            if let Some(field) = paragraph(agent, tools, true) {
                assert!(agent.spec().delivery.takes_the_field(), "{agent:?}: only an agent that takes the field has one");
                assert_eq!(field.contains(&words), offered_here(agent), "{agent:?}, {tools:?}: the field");
            }
        }
    }
}

#[test]
fn the_field_says_it_once_after_the_tools_and_in_the_same_bytes_every_time() {
    let words = fact_words(Fact::Window, Surface::Thread);
    for agent in [VendorId::Claude, VendorId::Codex] {
        for tools in LEVELS {
            for visuals in [false, true] {
                let text = paragraph_with(agent, tools, true, visuals).expect("words");
                assert_eq!(text.matches(&words).count(), usize::from(offered_here(agent)), "{agent:?}, {tools:?}: told once, where it is offered");
                if offered_here(agent) {
                    let lines: Vec<&str> = text.lines().collect();
                    let at = lines.iter().position(|line| *line == words).expect("a line of its own");
                    assert!(lines[at - 1].contains("Cursio's tools"), "{agent:?}, {tools:?}: after what the tools let it do: {text}");
                }
                for _ in 0..3 {
                    assert_eq!(paragraph_with(agent, tools, true, visuals).as_deref(), Some(text.as_str()));
                }
            }
        }
    }
}
