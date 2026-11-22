//! What a Thread tells its agent about where it runs (b1544): a short paragraph, given to the agent as the system prompt of the session.
//!
//! The protocol lets a client add words to what an agent says of itself: `systemPrompt` in the requests that begin a session or go back to one
//! (`session/new`, `session/fork`, `session/load`, `session/resume`). An agent that did not say in `initialize` that it takes the field cannot
//! apply it, and answers the request with an error instead of making the session, so the field goes only where it was advertised (`advertised`).
//! The mode is always `append`: the other, `override`, would replace the agent's own prompt, and Cursio never asks for that.
//!
//! The words are pure: the same agent and the same tools give the same bytes every time, with no number, path, clock or random in them, because
//! Codex refuses a changed text for a thread that is at work and Claude Code keeps the first one it was given. Which agents have words is decided
//! here (`paragraph`): Claude Code and Codex, and no other.
//!
//! The same field carries the person's own instructions (`custom_instructions`, b2751) for those two agents, after the paragraph and in the same block: one text
//! that is read once by an engine, so that it is as pure as the words are. Every other agent, and those two where they did not advertise the field, is told the text
//! as a note at the first turn instead (`first_turn_note`), once.

use serde_json::{Value, json};

use crate::config::ChatTools;
use crate::vendors::VendorId;

/// Where the agent is. It is the sentence of the hint that the hooks and the tool server give (`hint::WHERE_LINE`), with the pane said as what it is
/// here, a Thread, and with no number of a pane in it: a test holds the two together, and the text must be the same for every Thread.
const WHERE: &str = "You are running inside Cursio, in a Thread: a pane of a tab with other panes; other agents may run in them.";

/// What an agent may do with the other agents, as the hint says it (`hint::ACT_LINE` opens with the same rule). It is true with no tools too: an agent
/// that has a shell has the `cursio` command in it.
const ACT: &str = "Start or message other agents only when the user asks.";

/// How Codex puts a question to the user. Codex has a question tool of its own in its Plan mode only, and none in the others, so Cursio gives it one
/// (`ask_user_question`, `VendorSpec::lacks_question_tool`): said only where the tool is in the request. Claude Code asks in every mode with its own.
const ASK: &str = "Outside Plan mode, ask the user with Cursio's ask_user_question tool, not in your reply.";

/// What a reply may draw when the person has turned the visuals on (`draw_visuals`): one page of HTML in a block whose language is `visual`, which the Thread shows in place in a view with no network. It is
/// said only while the switch is on and only inside the paragraph, so a Thread that does not draw them never mentions the block. Like the rest of the paragraph it has no number, path or sign in it.
const VISUALS: &str = "To draw a chart, mockup or demo in your reply, write one small page of HTML in a fenced block whose language is visual: it is shown in place with no network, so it must hold everything it needs.";

/// What the agent has of Cursio's tools, at the level that the request carries: none, the tools for looking only, the panes, the browser and the
/// project, or those and the screen with commits and pushes (the words of `ChatTools`).
fn tools_words(tools: ChatTools) -> &'static str {
    match tools {
        ChatTools::None => "You have none of Cursio's tools in this Thread.",
        ChatTools::Read => "You have Cursio's tools for panes, browser and project, for looking only.",
        ChatTools::Panes => "You have Cursio's tools for panes, browser and project.",
        ChatTools::All => "You have Cursio's tools for panes, browser, project, screen, commits and pushes.",
    }
}

/// The paragraph for `agent`, whose Thread has Cursio's tools at the level `tools`; none for an agent that has no words here. `question_tool` is whether
/// Cursio's own tool that asks the user is among the tools the agent is given: Codex is told to use it where it is, and not told of a tool it was not given.
///
/// Claude Code gets the paragraph of where it is and of what it has. Codex gets the same, and where it has Cursio's tools also how to put a
/// question to the user. Every other agent gets none: it did not advertise the field when this was written, or its Thread is not worded for yet.
#[cfg(test)]
pub(super) fn paragraph(agent: VendorId, tools: ChatTools, question_tool: bool) -> Option<String> {
    paragraph_with(agent, tools, question_tool, false)
}

/// `paragraph` for a Thread whose person has turned the visuals on (`visuals`): the same words, and after them the sentence that says what a reply may draw. Only the two agents that have a paragraph
/// have it, and the visuals bring none to an agent that has not.
pub(super) fn paragraph_with(agent: VendorId, tools: ChatTools, question_tool: bool, visuals: bool) -> Option<String> {
    let asks_with_ours = match agent {
        VendorId::Claude => false,
        VendorId::Codex => question_tool && tools != ChatTools::None,
        _ => return None,
    };
    let mut words = vec![WHERE, tools_words(tools), ACT];
    if asks_with_ours {
        words.push(ASK);
    }
    if visuals {
        words.push(VISUALS);
    }
    Some(words.join(" "))
}

/// The field of the request: the paragraph as the system prompt, added to what the agent says of itself (`append`), in one block of text. The mode is
/// never `override`, and never anything else, whatever the agent said it takes.
pub(super) fn system_prompt(text: &str) -> Value {
    json!({"mode": "append", "content": [{"type": "text", "text": text}]})
}

/// Whether the agent said in `initialize` that it takes a system prompt (`agentCapabilities.sessionCapabilities.systemPrompt`), from the part of
/// the answer that says what the agent can do. The field is an object whose members name what more the agent takes: Claude Code's adapter says
/// `{"mode":{"override":{}}}` and Codex's says `{}`, and either is a yes. Missing, `null` and anything that is not an object are a no: a request
/// that carries the field to an agent that cannot apply it fails the session, so what is not plainly a yes is not taken for one.
pub(super) fn advertised(capabilities: &Value) -> bool {
    capabilities.get("sessionCapabilities").and_then(|sessions| sessions.get("systemPrompt")).is_some_and(Value::is_object)
}

/// Whether the config says that a Thread tells its agent where it runs (`client_prompt`: on unless the file says `off`), as it is now. It is asked at
/// each request that begins a session or goes back to one, so a switch of the settings reaches the next start and never a session that runs.
pub(super) fn tells_where_by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    config.client_prompt.is_on()
}

/// Whether the config says that a reply draws visuals (`draw_visuals`: off unless the file says on), as it is now: asked with the one above at each request that begins a session or goes back to one.
pub(super) fn tells_visuals_by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    config.draw_visuals
}

/// The answer of an engine that nobody told to say where it runs: no. Only `cursio acp` makes an engine that does (`tells_where_by`).
pub(super) fn never() -> bool {
    false
}

/// The text of an engine that nobody told to read the person's instructions: none. Only `cursio acp` makes an engine that does (`custom_instructions_by`).
pub(super) fn no_custom() -> String {
    String::new()
}

/// The person's own instructions (`custom_instructions`, b2751) as the config says them now: trimmed and cut at the most, empty where there are none. An engine
/// asks once (`Engine::custom_text`), so a change of the setting reaches the next Thread and never one that is at work.
pub(super) fn custom_text_by_config() -> String {
    let (config, _) = crate::config::Config::load();
    config.custom_instructions_text()
}

/// Whether the person's instructions go in the system prompt of this agent: the two agents that `paragraph` has words for, and no other. A field that goes to an
/// agent that was not tried with it is a session that fails, so the others, whatever they advertise, are told in a note (`first_turn_note`).
pub(super) fn takes_field(agent: VendorId) -> bool {
    matches!(agent, VendorId::Claude | VendorId::Codex)
}

/// What an agent that is not told the person's instructions in its system prompt is told with its first message: the text, with one line that says whose it is
/// and where it was set, in a block of its own before the person's words.
pub(super) fn first_turn_note(text: &str) -> String {
    format!("Standing instructions from the user, set in Cursio's Settings for every agent:\n\n{text}")
}

/// Whether `text` begins with the first line of the note (`first_turn_note`). The standing instructions are no message of the person, so the replay of a session leaves out the block that
/// begins with that line (`transcript::Transcript::user_chunk`) and no session is titled by it (`sessions::title_of`). The line is read from the note itself and is typed nowhere else,
/// so that a change of its words changes what is left out with it. Only a text that BEGINS with the line is the note: one that mentions standing instructions, or quotes the line later, is a message.
pub(crate) fn begins_with_the_note(text: &str) -> bool {
    let note = first_turn_note("");
    let head = note.lines().next().unwrap_or_default();
    !head.is_empty() && text.trim_start().starts_with(head)
}
