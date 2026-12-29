//! A call that the person turned down reads the same in a Thread that loads the session afterwards. The three agents that were really asked (`real_asks/*.json`, 2026-12-08) end such a call `failed`, with
//! words of their own that say the person refused it; the Thread that was there knows it was turned down (`Engine::turned_down`) and tells it as stopped, and the one that hears the same call again as the
//! history of a session has the words and nothing else. Those words are read as a stop (`dialect::is_aborted_text`), so that the row is stopped in both and counts no failed call.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::activity;
use crate::vendors::VendorId;

const GEMINI: &str = include_str!("real_asks/gemini-0.72.1-shell.json");
const GROK: &str = include_str!("real_asks/grok-1.0.106-bash.json");
const DROID: &str = include_str!("real_asks/droid-1.25.0-normal.json");

const RECORDED: [(&str, VendorId, &str); 3] = [("Gemini CLI", VendorId::Gemini, GEMINI), ("Grok", VendorId::Grok, GROK), ("Droid", VendorId::Droid, DROID)];

/// What the agent sent in a recording, in order, but the ask itself: what is said again of the call when the session is loaded.
fn history_of(text: &str) -> Vec<Value> {
    let file: Value = serde_json::from_str(text).expect("a recording");
    let frames = file["frames"].as_array().expect("its frames");
    frames.iter().filter(|line| line["from"] == "agent").map(|line| line["frame"].clone()).filter(|frame| frame["method"] != "session/request_permission").collect()
}

/// The words of the call's failed update in a recording: what the agent says of a call that was turned down.
fn refusal_in(text: &str) -> String {
    history_of(text)
        .iter()
        .map(|frame| &frame["params"]["update"])
        .find(|update| update["sessionUpdate"] == "tool_call_update" && update["status"] == "failed")
        .and_then(|update| update["content"][0]["content"]["text"].as_str())
        .expect("the words of the refusal")
        .to_string()
}

/// A Thread of the agent that was asked to run a command and hears what the agent sent, with no ask among it (nobody was asked in this Thread), and what the window was told.
fn told_of_history(vendor: VendorId, text: &str) -> Vec<chat::Event> {
    let frames = history_of(text);
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": frames[0]["params"]["sessionId"]}}));
    talk.heard();
    say(&mut talk, "run it");
    for mut frame in frames {
        if frame.get("method").is_none() && frame.get("result").is_some() {
            frame["id"] = json!(last_prompt(&talk));
        }
        talk.hears(frame);
    }
    talk.heard()
}

#[test]
fn the_words_that_each_agent_said_of_the_call_it_was_turned_down_for_are_read_as_a_stop() {
    for (agent, _, text) in RECORDED {
        let words = refusal_in(text);
        assert!(crate::acp::dialect::is_aborted_text(&words), "{agent}: {words}");
    }
    // Words of a call that failed for a reason of its own are not a stop, and a sentence that only begins like one is none.
    for failed in ["Error: command not found: probe", "Tool \"run_shell_command\" failed with exit code 1.", "Tool execution failed", "User rejected the offer of a coffee"] {
        assert!(!crate::acp::dialect::is_aborted_text(failed), "{failed}");
    }
}

#[test]
fn a_call_that_is_told_failed_with_those_words_is_a_stopped_row_that_counts_no_failure() {
    for (agent, _, text) in RECORDED {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::ToolBegan { id: "c1".into(), title: "Run".into(), kind: "execute".into(), parent: None, agent: None, args: None });
        log.apply(chat::Event::ToolEnded { id: "c1".into(), title: "Run".into(), ok: false, details: vec![chat::Detail::Output(refusal_in(text))], stopped: false });
        let tool = log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { Some(tool) } else { None }).expect("the call is a row of the Thread");
        assert_eq!(tool.state, chat::ToolState::Stopped, "{agent}: the agent says `failed`, and the person said no");
        assert!(!activity::went_badly(tool), "{agent}: a call that was turned down is no failed call");
    }
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::ToolBegan { id: "c2".into(), title: "Run".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    log.apply(chat::Event::ToolEnded { id: "c2".into(), title: "Run".into(), ok: false, details: vec![chat::Detail::Output("Error: command not found: probe".into())], stopped: false });
    let Some(chat::Item::Tool(tool)) = log.items.first() else { panic!("{:?}", log.items) };
    assert_eq!(tool.state, chat::ToolState::Failed, "a call that failed for its own reason is as it was");
}

#[test]
fn the_engine_tells_a_call_stopped_when_the_ask_was_never_made_in_this_thread() {
    for (agent, vendor, text) in RECORDED {
        let told = told_of_history(vendor, text);
        let ended: Vec<(bool, bool)> = told.iter().filter_map(|event| if let chat::Event::ToolEnded { ok, stopped, .. } = event { Some((*ok, *stopped)) } else { None }).collect();
        assert_eq!(ended, [(false, true)], "{agent}: the call that the agent says failed is told stopped: {told:?}");
    }
}
