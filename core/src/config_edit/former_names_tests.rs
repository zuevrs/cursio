//! A choice saved under the name that a card had before it was renamed is found, kept and taken out by the name that the window shows now (Grok became Grok Build).

use super::*;

#[test]
fn an_agent_saved_as_grok_is_found_and_taken_out_by_the_name_grok_build() {
    let text = "acp_agents = [\"Grok\", \"Gemini CLI\"]\n";
    // Turned on under the new name it is on already: nothing is written. Turned off, the old spelling goes and the rest stays.
    assert_eq!(apply(text, &[Change::AddAcp("Grok Build".to_string())]).unwrap(), text);
    let off = apply(text, &[Change::RemoveAcp("Grok Build".to_string())]).unwrap();
    assert_eq!(Config::parse(&off).unwrap().acp_agents, ["Gemini CLI"], "{off}");
    // The screen is chosen in the same way.
    let own = "own_screen_agents = [\"Grok\"]\n";
    assert_eq!(apply(own, &[Change::AddOwnScreen("Grok Build".to_string())]).unwrap(), own);
    let back = apply(own, &[Change::RemoveOwnScreen("Grok Build".to_string())]).unwrap();
    assert!(Config::parse(&back).unwrap().own_screen_agents.is_empty(), "{back}");
}
