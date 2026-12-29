//! Two questions that stand next to each other, of two sessions, and what an answer can and cannot do to them. The agents send the request of a permission with the id of the
//! request, the session and the call; an answer that a window gives is for a card that was drawn, and what the program says back to the agent is for the request that the card was
//! drawn from. The other asks (`ask_second_answer`, `permission_overtaken`, `stop_*`) are for one agent in general; this is the pair that the same call id and the same option ids
//! make look alike, from the options that Claude Code's recorded request had, and for both agents. Stand-ins made of recorded answers, never a real agent.

use super::*;

fn say(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: Vec::new() });
}

/// The request of a permission as the recorded Claude Code put it (its three options, by their ids and kinds), from `session`, for `call`.
fn ask(id: u64, session: &str, call: &str, command: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": session,
        "toolCall": {"toolCallId": call, "title": format!("Run {command}"), "kind": "execute", "rawInput": {"command": command}},
        "options": [
            {"optionId": "allow-once", "name": "Yes", "kind": "allow_once"},
            {"optionId": "allow-with-updates", "name": "Yes, and do not ask again", "kind": "allow_always"},
            {"optionId": "reject", "name": "No", "kind": "reject_once"},
        ],
    }})
}

/// What the program said back to the request `id`, each answer of it.
fn replies(talk: &Talk, id: u64) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["id"] == id && line.get("method").is_none()).map(|line| line["result"].clone()).collect()
}

fn chose(option: &str) -> Value {
    json!({"outcome": {"outcome": "selected", "optionId": option}})
}

fn gave_up() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}

fn position(offers: &[String], name: &str) -> usize {
    offers.iter().position(|offer| offer == name).unwrap_or_else(|| panic!("{name} in {offers:?}"))
}

fn both() -> [(&'static str, fn() -> Options, &'static str); 2] {
    [("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE), ("Codex", codex_options as fn() -> Options, CODEX_WIRE)]
}

/// A Thread at work on a turn with two questions open: the first of the session `s1` and the second of `s2`, for the same call id.
fn two_open(options: Options, wire: &str) -> Talk {
    let mut talk = begun(options, &heard_in(wire));
    say(&mut talk, "go");
    talk.heard();
    talk.hears(ask(40, "s1", "t1", "rm -rf build"));
    talk.hears(ask(41, "s2", "t1", "ls"));
    talk
}

#[test]
fn two_questions_of_two_sessions_for_the_same_call_are_answered_one_after_the_other_each_by_its_own_request() {
    for (name, options, wire) in both() {
        let mut talk = two_open(options(), wire);
        let told = talk.heard();
        let (first, _, title, offers) = ask_of(&told);
        assert!(title.contains("rm -rf build"), "{name}: the one that is drawn is the one that came first: {title}");
        assert_eq!(talk.engine.asks.len(), 2, "{name}");
        // The first answer goes to the first request alone, with the option of the card that was picked.
        talk.says(chat::Input::Answer { ask: first, choice: Some(position(&offers, "Yes")) });
        assert_eq!(replies(&talk, 40), [chose("allow-once")], "{name}");
        assert!(replies(&talk, 41).is_empty(), "{name}: the second is still waiting for a person");
        let told = talk.heard();
        let (second, _, title, offers) = ask_of(&told);
        assert_ne!(first, second, "{name}: the second has a card of its own");
        assert!(title.ends_with("ls") || title.contains("Run ls"), "{name}: {title}");
        // The answer of the first card said again (a click that came twice) is nobody's answer: the second is not allowed by it.
        talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
        assert!(replies(&talk, 41).is_empty(), "{name}: a card that was answered authorizes nothing more");
        assert_eq!(replies(&talk, 40).len(), 1, "{name}: and the first is not answered twice");
        // An option that the card does not have is no answer either.
        talk.says(chat::Input::Answer { ask: second, choice: Some(9) });
        assert!(replies(&talk, 41).is_empty(), "{name}");
        talk.says(chat::Input::Answer { ask: second, choice: Some(position(&offers, "No")) });
        assert_eq!(replies(&talk, 41), [chose("reject")], "{name}");
        assert!(talk.engine.asks.is_empty(), "{name}");
    }
}

#[test]
fn the_end_of_a_call_never_allows_a_tool_it_only_takes_a_question_away_and_the_agent_is_told_it_was_given_up() {
    for (name, options, wire) in both() {
        let mut talk = two_open(options(), wire);
        talk.heard();
        talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s2", "update": {"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}}}));
        for id in [40, 41] {
            assert!(replies(&talk, id).iter().all(|reply| *reply == gave_up()), "{name}: request {id} is never allowed by an update: {:?}", replies(&talk, id));
            assert!(replies(&talk, id).len() <= 1, "{name}: and never answered twice");
        }
    }
}

#[test]
fn a_stop_gives_both_questions_up_once_and_no_answer_that_comes_after_it_allows_anything() {
    for (name, options, wire) in both() {
        let mut talk = two_open(options(), wire);
        let told = talk.heard();
        let (first, ..) = ask_of(&told);
        talk.says(chat::Input::Cancel);
        assert_eq!(replies(&talk, 40), [gave_up()], "{name}");
        assert_eq!(replies(&talk, 41), [gave_up()], "{name}");
        // The cards were drawn before the Stop and a window that did not hear of it yet answers them: whichever card, nothing is sent.
        for card in 0..first + 8 {
            talk.says(chat::Input::Answer { ask: card, choice: Some(0) });
        }
        assert_eq!(replies(&talk, 40), [gave_up()], "{name}");
        assert_eq!(replies(&talk, 41), [gave_up()], "{name}");
        assert!(talk.engine.asks.is_empty(), "{name}");
    }
}

#[test]
fn an_answer_that_was_meant_for_the_question_of_a_turn_that_ended_does_not_allow_the_same_tool_asked_in_the_next_turn() {
    for (name, options, wire) in both() {
        let mut talk = begun(options(), &heard_in(wire));
        say(&mut talk, "go");
        talk.hears(ask(40, "s1", "t1", "rm -rf build"));
        let (old, _, _, offers) = ask_of(&talk.heard());
        // The turn ends with the question open: the agent is told it was given up.
        prompt_ends(&mut talk);
        assert_eq!(replies(&talk, 40), [gave_up()], "{name}");
        talk.heard();
        // The next turn asks for the same call by the same words and the same options: it is a new request and a new card.
        say(&mut talk, "again");
        talk.hears(ask(50, "s1", "t1", "rm -rf build"));
        let (now, _, _, new_offers) = ask_of(&talk.heard());
        assert_ne!(old, now, "{name}: a card is never drawn under the number of a card that is gone");
        talk.says(chat::Input::Answer { ask: old, choice: Some(position(&offers, "Yes")) });
        assert!(replies(&talk, 50).is_empty(), "{name}: the answer of the old card is nobody's answer to this one");
        talk.says(chat::Input::Answer { ask: now, choice: Some(position(&new_offers, "No")) });
        assert_eq!(replies(&talk, 50), [chose("reject")], "{name}");
        assert_eq!(replies(&talk, 40), [gave_up()], "{name}: the first is still the one answer it had");
    }
}
