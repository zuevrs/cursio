//! Claude Code and Codex in a Thread, from the first message to the way back: the engine against what each of the two really said first (the answers
//! to `initialize` and to `session/new` that were recorded from the adapter that the cards pin, `src/acp/tests/captures/`), and what it sends next to the
//! agent after a thing that a person did in the window. The proofs that stand already are not made again here: what each agent's Thread shows of its
//! actions (`vendors::session_actions`, `said_others`), how a send that failed is taken back (`send_policy`, `sends_kept`), the four requests that begin
//! a session (`claude_delivery`), the levels of effort that the models name (`real_effort_levels`). What is read here is the next line that goes out.
//!
//! The agents are stand-ins made of what was recorded: no real program, account or provider is touched, and nothing here is a look.

use super::*;
use crate::vendors::VendorId;

mod account;
mod asks;
mod interrupted;
mod media;
mod negotiation;
mod options;
mod usage;

/// What a real agent said first: the answers to `initialize` and to `session/new` of a recording.
#[derive(Clone)]
pub(super) struct Heard {
    pub(super) init: Value,
    pub(super) session: Value,
}

/// The recording of Claude Code 0.115.1 (the adapter that the card pins).
pub(super) const CLAUDE_WIRE: &str = "claude-2026-12-10-permission.jsonl";
/// The recording of Codex 2.13.0 (the adapter that the card pins).
pub(super) const CODEX_WIRE: &str = "codex-2.13.0-background-command.jsonl";

/// Every line that the agent of a recording said, in the order it said them.
pub(super) fn recorded(file: &str) -> Vec<Value> {
    let path = crate::testkit::tree::root().join("core/src/acp/tests/captures").join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{file}: {why}"));
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|row| row["d"] == "<")
        .filter_map(|row| serde_json::from_str::<Value>(row["line"].as_str()?).ok())
        .collect()
}

/// The answers of a recording to `initialize` and to the first `session/new`, with the session called `s1` as the stand-ins of these tests call theirs.
pub(super) fn heard_in(file: &str) -> Heard {
    let frames = recorded(file);
    let init = frames.iter().find(|frame| frame["result"]["agentInfo"].is_object()).unwrap_or_else(|| panic!("{file} holds no answer to initialize"))["result"].clone();
    let mut session = frames.iter().find(|frame| frame["result"]["sessionId"].is_string()).unwrap_or_else(|| panic!("{file} holds no answer to session/new"))["result"].clone();
    session["sessionId"] = json!("s1");
    Heard { init, session }
}

/// The line that a Thread of the agent is started with (`default_acp_command` of its card), as the engine is given it.
pub(super) fn card_line(id: VendorId) -> Vec<String> {
    id.spec().default_acp_command.expect("a line").split_whitespace().map(str::to_string).collect()
}

pub(super) fn claude_options() -> Options {
    Options { command: card_line(VendorId::Claude), ..chatty() }
}

pub(super) fn codex_options() -> Options {
    Options { command: card_line(VendorId::Codex), ..chatty() }
}

impl Talk {
    /// The agent says what it is (`init`), and the session that it begins (`session`), as a recording has them; nothing is asked of it after.
    pub(super) fn begins_with(&mut self, heard: &Heard) {
        self.ev(Ev::Start);
        assert_eq!(self.sent[0]["method"], "initialize", "{:?}", self.sent_methods());
        let id = last_id(self);
        self.hears(json!({"jsonrpc": "2.0", "id": id, "result": heard.init.clone()}));
        let new = self.sent.last().expect("something was asked").clone();
        assert_eq!(new["method"], "session/new", "{:?}", self.sent_methods());
        self.hears(json!({"jsonrpc": "2.0", "id": new["id"].clone(), "result": heard.session.clone()}));
    }
}

/// A Thread of the agent's card that has what the recording said, and nothing asked of it after. What the window was told so far is read (`heard`) and put away.
pub(super) fn begun(options: Options, heard: &Heard) -> Talk {
    let mut talk = Talk::new(options);
    talk.begins_with(heard);
    talk.heard();
    talk
}

pub(super) fn claude_thread() -> Talk {
    begun(claude_options(), &heard_in(CLAUDE_WIRE))
}

pub(super) fn codex_thread() -> Talk {
    begun(codex_options(), &heard_in(CODEX_WIRE))
}

/// The requests that went out after the `from`th line, as `method` and `params`.
pub(super) fn out_since(talk: &Talk, from: usize) -> Vec<(String, Value)> {
    talk.sent[from..].iter().map(|line| (line["method"].as_str().unwrap_or("(answer)").to_string(), line["params"].clone())).collect()
}

pub(super) fn set(talk: &mut Talk, id: &str, value: &str) {
    talk.says(chat::Input::Set { id: id.into(), value: value.into() });
}

/// The changes of an option that went out after the `from`th line: the number of the request, the option and the value.
pub(super) fn asked(talk: &Talk, from: usize) -> Vec<(u64, String, Value)> {
    talk.sent[from..]
        .iter()
        .filter(|line| line["method"] == "session/set_config_option")
        .map(|line| (line["id"].as_u64().expect("a request"), line["params"]["configId"].as_str().unwrap_or_default().to_string(), line["params"]["value"].clone()))
        .collect()
}

pub(super) fn answer(talk: &mut Talk, call: u64, options: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": options}}));
}

pub(super) fn refuse(talk: &mut Talk, call: u64, words: &str) {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": words}}));
}

pub(super) fn update(talk: &mut Talk, options: Value) {
    talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": options}));
}

/// What a chip says now and the values that it offers, as a window that came at this moment would be told.
pub(super) fn chip(talk: &mut Talk, id: &str) -> (String, Vec<String>) {
    let item = settings_now(talk).into_iter().find(|item| item.id == id).unwrap_or_else(|| panic!("the window has no chip {id}"));
    (item.current, item.choices.into_iter().map(|choice| choice.value).collect())
}

pub(super) fn levels(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// The options of a session with the one called `id` at `value`.
pub(super) fn with_current(options: &Value, id: &str, value: &str) -> Value {
    let mut options = options.clone();
    for option in options.as_array_mut().expect("options") {
        if option["id"] == id {
            option["currentValue"] = json!(value);
        }
    }
    options
}
