//! What an agent that says its name in Warp's way is called (`agent_name`): an agent with a card is called by its card, so a name that a card already says
//! needs no arm of its own in the list of the few that have none, and a word that nothing knows is shown as it came.

use super::agent_name;

#[test]
fn an_agent_with_a_card_is_called_by_its_card_and_the_few_without_one_by_their_own_names() {
    for &id in crate::vendors::all() {
        let card = id.spec();
        assert_eq!(agent_name(card.key), card.display_name, "{}", card.key);
    }
    // Droid is the one that stood in both places once: its card says it, and nothing else has to.
    assert_eq!(agent_name("droid"), "Droid");
    assert_eq!(
        ["auggie", "amp", "copilot"].map(agent_name),
        ["Auggie", "Amp", "Copilot"],
        "the agents that have no card are called as they always were"
    );
    assert_eq!(agent_name("an-agent-from-next-year"), "an-agent-from-next-year");
}
