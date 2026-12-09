//! The call of Hermes Agent that hands work to helpers, `delegate_task`, as a real turn told it (0.23.6; a stand-in stream of its two frames, the goal cut as the record cut it: no real agent is run). The call is a
//! `tool_call` titled `delegate_task: N tasks: GOAL...` (the first goal cut at forty characters), kind `execute`, with no `name` and no `_meta`, whose content is one text, `Delegating N tasks`, a blank line and the goals
//! in a numbered list; a tenth of a second later an update completes it with the one text `{"status": "dispatched", "mode": "background", "count": N, "delegation_id": "deleg_...", "goals": [...]}`. The helpers' own
//! calls (`read_file: README.md`) are calls of the Thread's own, and the helpers' result comes later as a new message of the agent, which no frame names. Before this the call was an `execute` row whose output was that JSON.
//!
//! ONE card is made for the goals of one call, as the call is one and the helpers' words come in one message; its title says the first goal and how many more there are.

use super::helper_card_support::*;
use super::*;
use crate::vendors::VendorId;

const CALL: &str = "call_3b1f6a9c2d4e4f7081a5c6d9";
const GOAL: &str = "Read the file README.md in the folder /tmp/w and report its first line exactly as written.";
const OTHER: &str = "Count the lines of the file notes.txt in the same folder.";

/// The first frame, for these goals: the title that Hermes makes of them, and the numbered list in the content.
fn call(goals: &[&str]) -> Value {
    let cut: String = goals[0].chars().take(35).collect();
    let list: Vec<String> = goals.iter().enumerate().map(|(at, goal)| format!("{}. {goal}", at + 1)).collect();
    json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "kind": "execute",
        "title": format!("delegate_task: {} tasks: {cut}...", goals.len()),
        "content": [{"type": "content", "content": {"type": "text", "text": format!("Delegating {} tasks\n\n{}", goals.len(), list.join("\n"))}}],
    })
}

/// The update that completes it, with the text as Hermes writes it (a Python `json.dumps`, with a space after each colon and comma).
fn dispatched(goals: &[&str]) -> Value {
    let words = format!(
        r#"{{"status": "dispatched", "mode": "background", "count": {}, "delegation_id": "deleg_55571599", "goals": {}, "subagent_ids": ["sa-0-6c1d9e2a"]}}"#,
        goals.len(),
        json!(goals).to_string().replace("\",\"", "\", \"")
    );
    json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// The helper's own read: an ordinary row of the Thread's.
fn read() -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": "call_9a8b7c6d5e4f43a2b1c0d9e8", "kind": "read", "title": "read_file: README.md", "locations": [{"path": "README.md"}]})
}

#[test]
fn the_two_frames_make_one_card_with_the_goal_as_what_it_was_sent_to_do_and_no_raw_json() {
    let mut talk = at_work(VendorId::Hermes);
    talk.update(call(&[GOAL]));
    let told = talk.heard();
    let found = cards(&told);
    assert_eq!(found.len(), 1, "{told:?}");
    assert_eq!((found[0].id.as_str(), found[0].title.as_str()), (CALL, GOAL), "a helper card called by its goal, not `delegate_task: 1 tasks: ...`: {told:?}");
    assert_eq!(assigned(&told, CALL).as_deref(), Some(GOAL), "the goals are the card's prompt, without the number of the list: {told:?}");
    talk.update(dispatched(&[GOAL]));
    let told_next = talk.heard();
    // Mended to the new fact (the launch of a helper that goes on, `hermes_antigravity_helpers_held.rs`): the answer says `background`, so the card of the call stays at work with the helper and the roster has it; the pin said that the
    // card ended where the call did, in the plain words `dispatched in the background`. The JSON is still shown nowhere.
    assert!(endings(&told_next, CALL).is_empty(), "the card stays at work while its helper does: {told_next:?}");
    assert_eq!(roster(&told_next).iter().map(|helper| helper.parent_call.as_deref()).collect::<Vec<_>>(), [Some(CALL)], "the helper is the card's: {told_next:?}");
    assert!(rows(&told_next).iter().all(|row| row.id == CALL), "no other row: {told_next:?}");
    assert!(!format!("{told:?}{told_next:?}").contains("delegation_id"), "no raw JSON anywhere: {told:?} {told_next:?}");
    assert_eq!(rows(&told).len(), 1, "{told:?}");
}

#[test]
fn a_read_of_the_helper_is_an_ordinary_row_and_makes_no_card() {
    let mut talk = at_work(VendorId::Hermes);
    talk.update(read());
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "{told:?}");
    let row = row(&told, "call_9a8b7c6d5e4f43a2b1c0d9e8").expect("a row");
    assert_eq!((row.kind.as_str(), row.parent), ("read", None), "{told:?}");
    assert!(row.title.contains("README.md"), "{told:?}");
}

#[test]
fn two_goals_are_one_card_that_says_the_first_and_how_many_more_with_both_as_its_prompt() {
    let mut talk = at_work(VendorId::Hermes);
    talk.update(call(&[GOAL, OTHER]));
    talk.update(dispatched(&[GOAL, OTHER]));
    let told = talk.heard();
    let found = cards(&told);
    assert_eq!(found.len(), 1, "one card for one call: {told:?}");
    assert!(found[0].title.starts_with(GOAL) && found[0].title.contains("+1"), "the first goal and the number of the others: {told:?}");
    assert_eq!(assigned(&told, CALL), Some(format!("1. {GOAL}\n2. {OTHER}")), "both goals are the card's prompt, in the list that Hermes wrote: {told:?}");
    // Mended to the new fact (the launch of a helper that goes on): the card stays at work with its helper, and the two goals are ONE helper, as the call is one card and the helpers' words come in one message; the pin said that the card ended in plain words.
    assert!(endings(&told, CALL).is_empty(), "{told:?}");
    assert_eq!(roster(&told).len(), 1, "{told:?}");
}

#[test]
fn a_long_goal_is_cut_in_the_title_and_whole_in_the_prompt() {
    let long = format!("{GOAL} {}", "Then say so. ".repeat(40));
    let mut talk = at_work(VendorId::Hermes);
    talk.update(call(&[long.as_str()]));
    let told = talk.heard();
    let title = cards(&told).first().map(|card| card.title.clone()).expect("a card");
    assert!(title.chars().count() <= 120 && title.ends_with('\u{2026}'), "{title:?}");
    assert_eq!(assigned(&told, CALL).as_deref(), Some(long.trim()), "{told:?}");
}

#[test]
fn an_update_that_says_anything_but_dispatched_is_left_as_it_came() {
    let mut talk = at_work(VendorId::Hermes);
    talk.update(call(&[GOAL]));
    talk.heard();
    let said = r#"{"status": "completed", "results": [{"goal": "x", "summary": "done"}]}"#;
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": said}}]}));
    let told = talk.heard();
    let ended = endings(&told, CALL);
    assert_eq!(ended.len(), 1, "{told:?}");
    assert!(ended[0].1.contains("\"status\": \"completed\""), "a result that is not the dispatch is shown as the agent said it: {ended:?}");
}

#[test]
fn the_words_of_a_dispatch_in_the_result_of_another_call_are_left_as_they_are() {
    // Hostile: a read whose file holds exactly those words, and a delegation frame that is no `delegate_task`.
    let mut talk = at_work(VendorId::Hermes);
    talk.update(read());
    let words = dispatched(&[GOAL]);
    let mut update = words.clone();
    update["toolCallId"] = json!("call_9a8b7c6d5e4f43a2b1c0d9e8");
    talk.update(update);
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "{told:?}");
    assert!(endings(&told, "call_9a8b7c6d5e4f43a2b1c0d9e8").iter().all(|(_, said)| said.contains("delegation_id")), "{told:?}");
    // An update that no call began is no delegation either.
    talk.update(words);
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "{told:?}");
}

#[test]
fn another_agent_is_not_read_as_hermes_is() {
    let mut talk = at_work(VendorId::Claude);
    talk.update(call(&[GOAL]));
    talk.update(dispatched(&[GOAL]));
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "{told:?}");
    let row = row(&told, CALL).expect("a row");
    assert_eq!(row.kind, "execute", "{told:?}");
    assert!(row.title.starts_with("delegate_task:"), "{told:?}");
    assert!(endings(&told, CALL).iter().any(|(_, said)| said.contains("delegation_id")), "{told:?}");
}
