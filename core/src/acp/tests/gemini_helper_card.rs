//! The call of Gemini CLI that hands work to a helper (`invoke_agent`; its docs call the helper the `Generalist Agent`). Its `toolCallId` is `NAME__NAME_<the time in milliseconds>_<a count>`, so the name of the tool is the
//! part before the two underscores, and a frame has no `name` of its own. The one frame that was SEEN is the refusal: ONE `tool_call_update` for `invoke_agent__invoke_agent_...`, kind `think`, status `failed`, NO title, NO
//! earlier `tool_call`, whose content is the one text `Tool execution for "Generalist Agent" denied by policy.`; before this it was a row titled `tool call`. A call that was let through was not seen: the frames of one are a
//! stand-in here that follows the shape of the others (no real agent is run).

use super::helper_card_support::*;
use super::*;
use crate::vendors::VendorId;

const REFUSED: &str = "invoke_agent__invoke_agent_1796514280606_0";
const LET_THROUGH: &str = "invoke_agent__invoke_agent_1796514331871_0";
const READ: &str = "read_file__read_file_1796514280606_1";
const POLICY: &str = "Tool execution for \"Generalist Agent\" denied by policy.";

/// The frame that was seen: the refusal, with nothing before it.
fn refusal(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "failed", "kind": "think",
        "content": [{"type": "content", "content": {"type": "text", "text": POLICY}}],
    })
}

/// The title that the Thread of an agent gives the refusal `id`: for an agent whose card says nothing of such a frame, the title as the Thread has always made it.
fn title_in(vendor: VendorId, id: &str) -> Option<String> {
    let mut talk = at_work(vendor);
    talk.update(refusal(id));
    row(&talk.heard(), id).map(|row| row.title)
}

#[test]
fn a_refusal_that_no_call_began_is_a_failed_helper_card_that_says_the_policys_own_words() {
    let mut talk = at_work(VendorId::Gemini);
    talk.update(refusal(REFUSED));
    let told = talk.heard();
    assert!(!has_nameless_row(&told), "no row titled `tool call`: {told:?}");
    let found = cards(&told);
    assert_eq!(found.len(), 1, "a helper entry, whatever its kind of frame was: {told:?}");
    // Mended to the new fact: the row was named by the tool that the id says (`invoke_agent`), a word that is no one's for a person; the sentence of the policy names the helper, and the row says that.
    assert_eq!((found[0].id.as_str(), found[0].title.as_str()), (REFUSED, "Generalist Agent"), "named by the helper that the refusal names: {told:?}");
    assert_eq!(endings(&told, REFUSED), [(false, POLICY.to_string())], "failed, with the agent's own words and nothing else: {told:?}");
    assert_eq!(rows(&told).len(), 1, "{told:?}");
}

#[test]
fn a_call_that_was_let_through_is_a_helper_card_like_any_other() {
    // A stand-in: the call, then its completion. The title is the helper's name as Gemini's docs say it.
    let mut talk = at_work(VendorId::Gemini);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": LET_THROUGH, "status": "in_progress", "title": "Generalist Agent", "kind": "think", "content": []}));
    let told = talk.heard();
    let found = cards(&told);
    assert_eq!(found.len(), 1, "{told:?}");
    assert_eq!((found[0].id.as_str(), found[0].title.as_str()), (LET_THROUGH, "Generalist Agent"), "{told:?}");
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": LET_THROUGH, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "The first line of README.md is: # Orb test"}}],
    }));
    let told = talk.heard();
    assert_eq!(endings(&told, LET_THROUGH), [(true, "The first line of README.md is: # Orb test".to_string())], "{told:?}");
    assert!(rows(&told).is_empty(), "{told:?}");
}

#[test]
fn a_call_of_another_tool_is_not_a_helper_and_a_title_less_update_of_it_is_named_by_its_id() {
    let mut talk = at_work(VendorId::Gemini);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": READ, "status": "in_progress", "title": "notes.txt", "kind": "read", "locations": [{"path": "/work/project/notes.txt"}], "content": []}));
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "a read is no helper: {told:?}");
    let read = row(&told, READ).expect("a row");
    assert_eq!(read.kind, "read", "said as it was: {told:?}");
    assert!(read.title.contains("notes.txt"), "said by the file it read: {told:?}");
    // An update with no call before it and no title: the row is named by the id, where it was `tool call`.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "run_shell_command__run_shell_command_1796514290001_0", "status": "completed", "kind": "execute", "content": []}));
    let told = talk.heard();
    let said = row(&told, "run_shell_command__run_shell_command_1796514290001_0").expect("a row");
    assert_eq!(said.title, "run_shell_command", "{told:?}");
    assert_eq!(said.kind, "execute", "it is no helper, so nothing of it is turned into one: {told:?}");
}

#[test]
fn an_id_of_another_shape_is_read_as_it_was() {
    for id in [
        "invoke_agent",
        "invoke_agent__invoke_agent",
        "invoke_agent__invoke_agent_",
        "invoke_agent__invoke_agent_now",
        "invoke_agent__other_1796514280606_0",
        "invoke_agent__invoke_agent_1796514280606_0_1",
        "__invoke_agent_1796514280606",
        "mcp__server__invoke_agent_1796514280606",
    ] {
        let mut talk = at_work(VendorId::Gemini);
        talk.update(refusal(id));
        let told = talk.heard();
        assert!(cards(&told).is_empty(), "{id}: {told:?}");
        assert_eq!(row(&told, id).map(|row| row.title), title_in(VendorId::Claude, id), "{id}: the title that a card with nothing to say of such a frame gives it, as before: {told:?}");
    }
}

#[test]
fn another_agents_id_with_two_underscores_is_read_as_it_was() {
    for vendor in [VendorId::Claude, VendorId::Cursor, VendorId::Hermes, VendorId::Grok] {
        let mut talk = at_work(vendor);
        talk.update(refusal(REFUSED));
        let told = talk.heard();
        assert!(cards(&told).is_empty(), "{vendor:?}: {told:?}");
        let title = row(&told, REFUSED).map(|row| row.title);
        assert!(title.as_deref().is_some_and(|title| !title.contains("invoke_agent")), "{vendor:?}: the id is no name of a tool here: {told:?}");
        assert_eq!(title, title_in(VendorId::Claude, REFUSED), "{vendor:?}: the same for every agent whose card says nothing of such a frame: {told:?}");
    }
}

/// The title that the row of a refusal whose one text is `words` is given.
fn title_of_refusal(words: &str) -> String {
    let mut talk = at_work(VendorId::Gemini);
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": REFUSED, "status": "failed", "kind": "think",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}],
    }));
    let told = talk.heard();
    let found = cards(&told);
    assert_eq!(found.len(), 1, "{words:?}: {told:?}");
    found[0].title.clone()
}

/// The sentence of the policy names the helper that it refused, and the row says that name; a refusal that does not say it in exactly that shape is a helper with no name, and the Thread has its own word for one.
#[test]
fn a_refused_helper_is_named_by_the_policys_sentence_and_by_the_threads_word_for_a_helper_when_it_names_none() {
    assert_eq!(title_of_refusal(POLICY), "Generalist Agent");
    assert_eq!(title_of_refusal("  Tool execution for \"Code Reviewer\" denied by policy.\n"), "Code Reviewer", "blanks round the sentence are no part of its shape");
    assert_eq!(title_of_refusal("Tool execution for \"Team: Reviewer\" denied by policy."), "Team: Reviewer", "a colon is part of a name");
    for words in [
        "Tool execution for \"Generalist Agent\" was denied by policy.",
        "Tool execution for \"Generalist Agent\" denied by policy. Try again.",
        "The user said: Tool execution for \"Generalist Agent\" denied by policy.",
        "Tool execution for Generalist Agent denied by policy.",
        "Tool execution for \"\" denied by policy.",
        "Tool execution for \"   \" denied by policy.",
        "Tool execution for \"The \"Big\" Agent\" denied by policy.",
        "Tool execution for \"Bad\tName\" denied by policy.",
        "Tool execution for \"Bad\nName\" denied by policy.",
        "A tool call was denied by policy.",
        "denied by policy",
        "",
    ] {
        assert_eq!(title_of_refusal(words), "Subagent", "{words:?} names no helper");
    }
    // Mended to the new fact: this list had a bell inside the name. What an agent says is made inert before a card reads it (`wire::inert`), so the bell is gone by then and the name is the rest of it,
    // where a tab or a line break stays and is no name.
    assert_eq!(title_of_refusal("Tool execution for \"Bad\u{7}Name\" denied by policy."), "BadName");
    // A name that is long is no name: a sentence that holds a paragraph between its quotes is not the shape.
    let long = format!("Tool execution for \"{}\" denied by policy.", "A".repeat(200));
    assert_eq!(title_of_refusal(&long), "Subagent");
}

/// A refusal that carries no text at all, or whose content is not a list of blocks, is the helper with no name too, and says its end as it did.
#[test]
fn a_refusal_with_no_text_is_a_helper_with_no_name_that_failed() {
    for content in [json!([]), json!(null), json!("denied"), json!([{"type": "diff"}])] {
        let mut talk = at_work(VendorId::Gemini);
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": REFUSED, "status": "failed", "kind": "think", "content": content}));
        let told = talk.heard();
        let found = cards(&told);
        assert_eq!(found.len(), 1, "{content}: {told:?}");
        assert_eq!(found[0].title, "Subagent", "{content}: {told:?}");
        assert!(endings(&told, REFUSED).iter().all(|(ok, _)| !ok), "{content}: failed: {told:?}");
    }
}
