//! A turn of the real Devin CLI that read a file over ACP (3000.14.30821, 2026-11-21, through a local router, no account of anybody's), given to the engine as the program sent it. The record of that
//! run keeps each frame to its first 300 characters, so a frame is here as far as it was kept: the `initialize` answer ends inside its session capabilities, the answer of `session/new` inside
//! the name of its last mode (`Bypass Pe...`; the name below is the one that fits those letters and is not asserted anywhere), the `tool_call` inside its `rawInput` (not given here), and the last
//! `tool_call_update` inside its `_meta` (not given here). Every id, path and word that IS given is the record's, the session's name among them: two words, not a UUID.
//!
//! What the test pins is what the card says in `acp_quirks`: nothing in such a turn needs a way to read a result, so the engine tells the call as it tells any agent's, one row that began as a read and ended well,
//! and no question for the person. Mended to the new fact (b5377): the title of the read, `Read file`, names no file, so the card says the read from the file that the call named, and the row began as `Read`
//! and that path where these pins said `Read file`. How Devin words a COMMAND's result was not in that turn, and nothing here says it.

use super::*;

const SESSION: &str = "carnelian-dumpling";
const CALL: &str = "call_6aaf595f45f3425f84d76c8c";

fn devin_command() -> Vec<String> {
    crate::vendors::VendorId::Devin.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

/// A notification of the session, as the program wrote it.
fn update(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": SESSION, "update": update}})
}

/// The answer to `initialize`, to where the record keeps it.
fn initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true, "_meta": {"cognition.ai/untrustedPageContent": true}},
            "mcpCapabilities": {"http": true, "sse": true},
        },
    }})
}

/// The answer to `session/new`, to where the record keeps it: the session's name and its five modes, the first of them the one it began in.
fn new_session() -> Value {
    json!({"jsonrpc": "2.0", "id": 2, "result": {
        "sessionId": SESSION,
        "modes": {
            "currentModeId": "accept-edits",
            "availableModes": [
                {"id": "accept-edits", "name": "Code"}, {"id": "smart", "name": "Smart"}, {"id": "ask", "name": "Ask"}, {"id": "plan", "name": "Plan"},
                {"id": "bypass", "name": "Bypass Permissions"},
            ],
        },
    }})
}

/// Everything the engine told a window while this read turn went through it, in the order the program wrote the frames.
fn the_read_turn() -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { command: devin_command(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(initialize());
    // What the program wrote for the new session before it answered: the mode it is in, and the commands it has.
    talk.hears(json!({"jsonrpc": "2.0", "method": "_cognition.ai/mcp/serversChanged", "params": {}}));
    talk.hears(update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "accept-edits"})));
    talk.hears(new_session());
    talk.says(chat::Input::Say { text: "Read the file notes.txt in the current folder with your read tool and tell me its first word.".into(), files: Vec::new() });
    let prompt = talk.sent.last().and_then(|sent| sent["id"].as_u64()).expect("the prompt was sent with an id");
    talk.hears(update(json!({
        "sessionUpdate": "session_info_update",
        "title": "Read the file notes.txt in the current folder with your read tool and tell me it..."
    })));
    talk.hears(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "title": "Read file", "kind": "read",
        "locations": [{"path": "/private/tmp/orb_agents_work/devin_acp/notes.txt"}]
    })));
    for _ in 0..2 {
        talk.hears(update(json!({
            "sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "in_progress", "_meta": {"cognition.ai/inferenceToolName": "read"}
        })));
    }
    talk.hears(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "1 lines"}}]
    })));
    talk.hears(update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "The first word is **orb**."}})));
    talk.hears(json!({"jsonrpc": "2.0", "method": "_cognition.ai/turn_stats", "params": {"sessionId": SESSION}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn", "usage": {"totalTokens": 0, "inputTokens": 0, "outputTokens": 0}}}));
    let told = talk.heard();
    (talk, told)
}

// Mended to the new fact (b5377): the card names ONE quirk now, the words of a read whose title names no file (`reword_call`); the test said that it names none and was called
// `the_card_keeps_the_default_wording_of_tool_results_because_the_read_that_was_seen_needed_no_quirk`. The results of that read still need no other.
#[test]
fn the_card_names_one_quirk_for_a_read_that_names_no_file_and_no_way_to_read_a_result() {
    assert!(
        !std::ptr::addr_eq(crate::vendors::VendorId::Devin.spec().acp_quirks, &crate::vendors::NO_QUIRKS as &dyn crate::vendors::VendorAcpQuirks),
        "the card says a read from the file that the call named, where its title names none"
    );
    let card = crate::vendors::VendorId::Devin.spec().acp_quirks;
    assert!(card.read_result_without_numbers("1 lines").is_none() && !card.stop_ends_commands(), "and says nothing else: the words of its results are the default's");
}

#[test]
fn the_read_that_the_real_devin_made_is_told_as_one_row_that_began_and_ended_well_and_asks_nothing() {
    let (talk, told) = the_read_turn();
    let began: Vec<(String, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { title, kind, .. } => Some((title.clone(), kind.clone())),
            _ => None,
        })
        .collect();
    let ended: Vec<bool> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolEnded { ok, .. } => Some(*ok),
            _ => None,
        })
        .collect();
    // Mended to the new fact (b5377): the row begins as `Read` and the file that the call named, where the program titled it `Read file`.
    assert_eq!(began, [("Read /private/tmp/orb_agents_work/devin_acp/notes.txt".to_string(), "read".to_string())], "one row begins, as the card says the program's read: {told:?}");
    assert_eq!(ended, [true], "and it ends well, once, whatever the three updates were (two `in_progress` that say the same, then `completed`): {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "a read that Devin made asked nothing, and nothing asks the person: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "and no frame of the run (a mode, a title, a notification of its own) is told as a fault: {told:?}");
    assert_eq!(talk.exit, None, "and the Thread goes on");
}

#[test]
fn what_the_program_said_in_the_end_of_the_read_is_in_the_row_that_ended() {
    let (_, told) = the_read_turn();
    let details = told
        .iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { details, .. } => Some(details.clone()),
            _ => None,
        })
        .expect("the row ended");
    // The engine's own run of the real program (`cursio` against `devin acp`, 2026-11-21) drew this row as `Read file  read` with `2 lines` under it for a two-line file: the result is the text of
    // the `completed` update, which Devin words as a count of lines and not as the file's text.
    assert!(
        details.iter().any(|detail| format!("{detail:?}").contains("1 lines")),
        "the words of the update are on the row: {details:?}"
    );
}
