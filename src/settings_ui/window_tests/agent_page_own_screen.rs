//! The last line of the fold More of the page of one agent (`agent_page`, `more_screen_line`): it says where the things that only the agent's own screen sets are. It is drawn for an agent whose
//! card names such a thing and for no other, and for none that is not here, since there is no screen to open. The window has the files of the agents in a home of the test's own: nothing of this
//! computer's agents is read, written or run.

use super::agent_page::{pick, pick_open, the_page};
use super::*;
use crate::catalogue::State;
use crate::welcome::Agent;

/// Whether the card of this agent names a thing that only its screen sets.
fn names_a_thing(agent: Agent) -> bool {
    let card = agent.spec();
    !card.own_screen.settings(card.screen_only).is_empty()
}

#[gpui_kit::test]
fn the_page_of_an_agent_that_is_here_has_the_line_of_its_own_screen_where_its_card_names_a_thing_and_no_line_where_it_names_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-own-screen", &[]);
    let mut with_a_line = 0;
    for agent in Agent::all() {
        let boxes = pick_open(cx, handle, &view, agent.spec().key);
        let drawn_line = boxes.has("agent-page-own-screen");
        assert_eq!(drawn_line, names_a_thing(*agent), "{}: the line is drawn only for a card that names a thing", agent.title());
        with_a_line += usize::from(drawn_line);
    }
    assert!(with_a_line > 0, "some agent has the line");
}

#[gpui_kit::test]
fn the_page_of_an_agent_that_is_not_here_has_no_line_of_its_own_screen_though_its_card_names_things(cx: &mut TestAppContext) {
    let agent = Agent::all().iter().copied().find(|agent| names_a_thing(*agent)).expect("some card names a thing");
    let key = agent.spec().key;
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-own-screen-missing", &[(key, State::NotFound)]);
    let boxes = pick(cx, handle, key);
    // The rows of the program are drawn (they are all that the page of an agent that is not here has of More), and the line that comes after them is not.
    assert!(boxes.has("agent-page-command"), "{}: the program rows are drawn", agent.title());
    assert!(!boxes.has("agent-page-own-screen"), "{}: there is no screen to open", agent.title());
}
