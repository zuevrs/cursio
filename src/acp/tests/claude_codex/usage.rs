//! What the ring and the chips say of Claude Code and Codex when the agent has said what it says in its own recording: the count of tokens that the context holds is the ring, the totals of a
//! turn and the sum of its tokens are what a turn cost and draw none of it, and the parts of the context are told only where an agent said them (a `/context` that a person asked, read by
//! `context_parts_told`): neither pinned adapter has a channel that says them with a count, so none are made up here from the totals. And the model that a chip shows after the agent was
//! reached for again is the one the agent holds, or the person's pick for as long as it stands asked and unrefused. Stand-ins made of recorded answers.

use super::*;

fn say(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: Vec::new() });
}

#[test]
fn the_ring_is_what_the_agent_says_its_context_holds_and_the_totals_of_a_turn_draw_none_of_it_and_no_part_is_made_up() {
    for (name, options, wire, last, window) in [
        ("Claude Code", claude_options as fn() -> Options, "claude-2026-12-10-plan.jsonl", 23_539u64, 1_000_000u64),
        ("Codex", codex_options as fn() -> Options, "codex-2026-12-11-edit.jsonl", 10_594, 258_400),
    ] {
        let heard = heard_in(wire);
        let mut talk = begun(options(), &heard);
        say(&mut talk, "go");
        let mut ended = None;
        for frame in recorded(wire) {
            if frame["params"]["update"]["sessionUpdate"] == "usage_update" {
                let mut frame = frame.clone();
                frame["params"]["sessionId"] = json!("s1");
                talk.hears(frame);
            } else if frame["result"]["stopReason"].is_string() {
                ended = Some(frame["result"].clone());
            }
        }
        let ended = ended.expect("the recorded turn ended");
        let total = ended["usage"]["totalTokens"].as_u64().expect("the total of the turn");
        let id = last_prompt(&talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": ended}));
        let told = talk.heard();
        let used: Vec<u64> = told
            .iter()
            .filter_map(|event| match event {
                chat::Event::Usage { used, .. } => Some(*used),
                _ => None,
            })
            .collect();
        assert!(!used.is_empty(), "{name}: the agent said its usage and the Thread was told: {told:?}");
        assert!(!used.contains(&total), "{name}: what a turn spent in all ({total}) is no count of what the context holds: {used:?}");
        let mut log = chat::ChatLog::default();
        for event in &told {
            log.apply(event.clone());
        }
        assert!(
            matches!(log.readout.told(), Some(chat::Event::Usage { used, size, .. }) if used == last && size == window),
            "{name}: the ring ends at the last count that the agent said, whatever it said between: {:?}",
            log.readout.told()
        );
        assert!(!told.iter().any(|event| matches!(event, chat::Event::ContextParts { .. })), "{name}: no part is told that the agent did not say: {told:?}");
        assert!(log.readout.parts().is_none(), "{name}");
    }
}

#[test]
fn after_a_new_connection_the_model_chip_shows_what_the_agent_holds_and_a_pick_is_asked_once_and_may_be_refused() {
    for (name, options, wire, pick, held) in [
        ("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE, "haiku", "sonnet"),
        ("Codex", codex_options as fn() -> Options, CODEX_WIRE, "gpt-6.2-sol", "gpt-6.2-astra"),
    ] {
        let heard = heard_in(wire);
        let listed = heard.session["configOptions"].clone();
        let mut talk = begun(options(), &heard);
        let from = talk.sent.len();
        set(&mut talk, "model", pick);
        let call = asked(&talk, from).first().map(|(call, ..)| *call).unwrap_or_else(|| panic!("{name}: {:?}", out_since(&talk, from)));
        answer(&mut talk, call, with_current(&listed, "model", pick));
        assert_eq!(chip(&mut talk, "model").0, pick, "{name}");
        // The program is let go of and begun again for the same session, and the agent says what it holds there: another model than the pick.
        talk.says(chat::Input::RestartAgent);
        assert_eq!(talk.wakes, ["s1"], "{name}: begun again for the session that the Thread has");
        assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "{name}");
        let id = last_id(&talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": heard.init.clone()}));
        let back = talk.sent.last().unwrap().clone();
        assert!(matches!(back["method"].as_str(), Some("session/load" | "session/resume")), "{name}: {back}");
        assert_eq!(back["params"]["sessionId"], "s1", "{name}");
        let mut says = heard.session.clone();
        says.as_object_mut().expect("an object").remove("sessionId");
        says["configOptions"] = with_current(&listed, "model", held);
        let from = talk.sent.len();
        talk.hears(json!({"jsonrpc": "2.0", "id": back["id"].clone(), "result": says}));
        let asks = asked(&talk, from);
        if asks.is_empty() {
            assert_eq!(chip(&mut talk, "model").0, held, "{name}: nothing was asked, so the chip is what the agent holds");
        } else {
            assert_eq!(asks.len(), 1, "{name}: the pick is asked once: {asks:?}");
            assert_eq!((asks[0].1.as_str(), &asks[0].2), ("model", &json!(pick)), "{name}");
            refuse(&mut talk, asks[0].0, "that model is not offered here");
            assert_eq!(chip(&mut talk, "model").0, held, "{name}: a pick that the agent refused leaves the chip at what the agent holds");
        }
    }
}
