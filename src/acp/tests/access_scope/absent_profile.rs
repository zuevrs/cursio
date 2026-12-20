//! A session that is made again for a Thread and says no access at all (`engine/scope.rs`): not a value that the Thread did not have, which the other files of this folder pin, but a list of options
//! with no `mode` in it, or no options. The agent is not asked for an access that it does not list, what waits stays where it is with a line that says why, and only the person's word lets it go: Send
//! now on a message that waits. A wider access that was picked while the agent was let go of is no more what the Thread had than it is where the agent lists it. The agents are stand-ins that say what
//! Codex's adapter and Claude Code's say; no agent runs, and nothing is kept outside the folders that each test makes.

use super::access_evidence::{AGENTS, Agent};
use super::*;

/// What an agent says of its session when it lists options and none of them is its access: a choice of models.
fn only_models() -> Value {
    let models = [("gpt-5", "GPT-5"), ("gpt-5-mini", "GPT-5 mini")];
    let listed: Vec<Value> = models.iter().map(|(id, name)| json!({"value": id, "name": name})).collect();
    json!({"sessionId": "s1", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "gpt-5", "options": listed}]})
}

/// What an agent says of its session when it lists no options at all.
fn no_options() -> Value {
    json!({"sessionId": "s1", "configOptions": []})
}

/// Whether the chips that the window was told last (`told`) hold the setting `id`: the menu that a person picks from.
fn chip_told(told: &[chat::Event], id: &str) -> bool {
    settings_told(told).iter().any(|setting| setting.id == id)
}

/// The Thread of `agent` that had its first mode and is let go of, and the next message wakes it: the session that it loads says `said`.
fn woken_into(agent: Agent, said: Value) -> Talk {
    let mut talk = agent.thread(agent.ids()[0]);
    wakes_saying(&mut talk, said);
    talk
}

#[test]
fn a_wake_that_lists_no_access_is_not_asked_for_one_and_holds_what_waits_until_the_person_says_so() {
    for agent in AGENTS {
        let [had_name, _] = agent.names();
        // What the program says, and whether it lists a model for the menu.
        let cases: [(&str, Value, bool); 2] = [("no options at all", no_options(), false), ("options and none of them its access", only_models(), true)];
        for (what, said, lists_a_model) in cases {
            let at = format!("{agent:?}, {what}");
            let mut talk = woken_into(agent, said);
            assert!(mode_asked(&talk).is_none(), "{at}: an access that is not listed is not asked for: {:?}", talk.sent_methods());
            let told = talk.heard();
            assert!(!chip_told(&told, "mode"), "{at}: the chip of an access that this program does not list is not left standing: {told:?}");
            assert_eq!(chip_told(&told, "model"), lists_a_model, "{at}: the menu is what this program lists: {told:?}");
            let said = access_notes(&told);
            assert_eq!(said.len(), 1, "{at}: {told:?}");
            assert!(said[0].1 && said[0].0.contains("does not say what access it has now") && said[0].0.contains(had_name), "{at}: it holds, and says what the Thread had: {said:?}");
            assert_eq!(prompts_sent(&talk), ["hi"], "{at}: the message that woke the agent is not sent in an access that nothing says: {:?}", talk.sent_methods());
            assert_eq!(talk.engine.queued_words(), ["again"], "{at}");
            // What is typed meanwhile waits behind it. The person's word lets the first go, once, and the one behind it follows the turn.
            say(&mut talk, "and this");
            assert_eq!(talk.engine.queued_words(), ["again", "and this"], "{at}");
            assert_eq!(prompts_sent(&talk), ["hi"], "{at}");
            talk.says(chat::Input::SendNow { at: 0, text: "again".into() });
            assert_eq!(prompts_sent(&talk), ["hi", "again"], "{at}");
            ends_turn(&mut talk, "end_turn");
            assert_eq!(prompts_sent(&talk), ["hi", "again", "and this"], "{at}");
            assert!(access_notes(&talk.heard()).is_empty(), "{at}: what the person accepted is not said again");
        }
    }
}

#[test]
fn an_agent_that_is_begun_again_and_lists_no_access_is_held_as_one_that_wakes() {
    for agent in AGENTS {
        let [had_name, _] = agent.names();
        let mut talk = agent.thread(agent.ids()[0]);
        talk.says(chat::Input::RestartAgent);
        assert_eq!(talk.wakes, ["s1"], "{agent:?}: the program is begun again for the session that the Thread has");
        answers_load(&mut talk, no_options());
        assert!(mode_asked(&talk).is_none(), "{agent:?}: an access that is not listed is not asked for: {:?}", talk.sent_methods());
        let told = talk.heard();
        assert!(!chip_told(&told, "mode"), "{agent:?}: a program that lists no options leaves no chip of the access that the one before it had: {told:?}");
        let said = access_notes(&told);
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains("does not say what access it has now") && said[0].0.contains(had_name), "{agent:?}: {told:?}");
        say(&mut talk, "go");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}: what is typed after it waits: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{agent:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["hi", "go"], "{agent:?}: the person's word lets it go, once");
    }
}

#[test]
fn a_wider_access_picked_while_the_agent_is_let_go_of_is_not_what_the_thread_had_when_it_wakes_listing_none() {
    for agent in AGENTS {
        let [had, _, wider] = agent.ids();
        let [had_name, _] = agent.names();
        let mut talk = agent.thread(had);
        talk.says(chat::Input::Sleep);
        assert_eq!(talk.sleeps, 1, "{agent:?}: the agent is let go of");
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        say(&mut talk, "again");
        assert_eq!(talk.wakes, ["s1"], "{agent:?}: and begun again for the next message");
        answers_load(&mut talk, no_options());
        assert!(mode_asked(&talk).is_none(), "{agent:?}: the pick is not asked of an agent that lists no access: {:?}", talk.sent_methods());
        let told = talk.heard();
        assert!(!chip_told(&told, "mode"), "{agent:?}: the chip that shows the pick is not left standing when the agent lists none: {told:?}");
        let said = access_notes(&told);
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains("does not say what access it has now") && said[0].0.contains(had_name), "{agent:?}: it says what the Thread had, and not the pick: {told:?}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{agent:?}: the pick is not an access that the agent has: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["again"], "{agent:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "again".into() });
        assert_eq!(prompts_sent(&talk), ["hi", "again"], "{agent:?}: the person's word lets it go, once");
    }
}
