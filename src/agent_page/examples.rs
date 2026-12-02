//! What the two fields of an agent's page say while they are empty: an example that is the agent's own, and none where Cursio has no example of that agent.
//!
//! The field `Model id` said `like claude-opus-4-1` and `Program and flags` said `like /opt/tools/gemini --experimental-acp` on the page of every agent, so Gemini CLI's page suggested a
//! Claude model and Claude Code's a Gemini flag. A model's id ages, so no id is written down here: the example is one that the agent itself listed, spelled as it spells it. The program's
//! example is the line that its own card starts it with.

use crate::vendors::VendorSpec;

/// A model id that the agent itself listed: the first of its list that has a digit in it. The ids that a person types by hand are the versioned ones, and a word such as `default` or `auto` is
/// no example of an id that the list does not have. None where the agent listed none that has one (or listed nothing yet): the field then says what it wants without `like`.
pub fn model_example(models: &[(String, String)]) -> Option<&str> {
    models.iter().map(|(id, _)| id.as_str()).find(|id| id.chars().any(|letter| letter.is_ascii_digit()))
}

/// The line that starts the agent as its card has it (`default_acp_command`). None for a card that has none, which is an agent that is only its screen: the field then gives no example.
pub fn program_example(card: &VendorSpec) -> Option<&'static str> {
    card.default_acp_command.map(str::trim).filter(|line| !line.is_empty())
}
