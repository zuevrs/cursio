//! Which agents tell their own model that Cursio's tools went when their own screen is started without them (a slice of the card, in one place: one more agent is one more name).
//!
//! A Thread has Cursio's tools through its session (`session/new` and `session/load` carry the server), and the agent's own screen is a program of its own with no flag for a tool
//! server of one run: it starts only the tools on the agent's own list (`mcp_install`, the Tools page). An agent that keeps a catalogue of tools for each session shows the difference
//! to its model: Droid's harness adds a system reminder to the session at the first turn on its screen, `MCP server "cursio" disconnected or was disabled`, and the model says it to the person
//! as the integration being broken (SEEN, 2026-12-06, in the session file of a Thread that went to Droid's screen and in Droid's own log, where the server is stopped when the Thread's
//! process ends and is not there when the screen starts). Every other agent drops the tools of the Thread on its screen without a word, and there is nothing to explain there.

use super::VendorId;

/// Whether the agent's own screen says to its model that the tools of the Thread it came from are gone. The window says why before the model does, once the screen is up
/// (`workspace::switch_tools`); where nothing was seen, it says nothing.
pub fn tells_its_model(id: VendorId) -> bool {
    matches!(id, VendorId::Droid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_droid_is_known_to_tell_its_model_and_it_has_a_way_to_give_the_tools_on_its_own_list() {
        let told: Vec<&str> = VendorId::ALL.iter().filter(|id| tells_its_model(**id)).map(|id| id.spec().key).collect();
        assert_eq!(told, ["droid"]);
        // The line that the window says points at the Tools page, which only has a step for a card that can put Cursio on its list.
        assert!(VendorId::Droid.spec().mcp_install);
    }
}
