//! What the parity tests share: a recording of an agent read for what it OFFERED when its session began, and a Thread of that agent's own card that is told exactly that.

use super::*;
#[cfg(feature = "gui")]
use crate::chat_offer;
use crate::chat_options::{self, Footer};
use crate::vendors::VendorId;
use std::collections::HashMap;

/// One recording that an agent's Thread is held to.
pub(super) struct Shape {
    pub agent: VendorId,
    pub file: &'static str,
}

/// The newest recording of each of the thirteen agents' own start (the answers to `initialize` and `session/new` as the agent gave them), the one that its Thread is held to.
pub(super) const CANON: [Shape; 13] = [
    Shape { agent: VendorId::Claude, file: "core/src/acp/tests/captures/claude-2026-12-10-history.jsonl" },
    Shape { agent: VendorId::Codex, file: "core/src/acp/tests/captures/codex-2026-12-10-history.jsonl" },
    Shape { agent: VendorId::Omp, file: "core/src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl" },
    Shape { agent: VendorId::Pi, file: "core/src/vendors/traces/pi/pi_first.jsonl" },
    Shape { agent: VendorId::Cursor, file: "core/src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl" },
    Shape { agent: VendorId::OpenCode, file: "core/src/acp/tests/captures/opencode-2026-12-11-history.jsonl" },
    Shape { agent: VendorId::Dsh, file: "core/src/acp/tests/wires/dsh-0.0.1-handshake.jsonl" },
    Shape { agent: VendorId::Droid, file: "core/src/acp/tests/captures/droid-2026-12-10-history.jsonl" },
    Shape { agent: VendorId::Hermes, file: "core/src/acp/tests/captures/hermes-1.0.0-history.jsonl" },
    Shape { agent: VendorId::Antigravity, file: "core/src/acp/tests/captures/antigravity-2026-12-10-history.jsonl" },
    Shape { agent: VendorId::Devin, file: "core/src/acp/tests/captures/devin-2026-12-11-history.jsonl" },
    Shape { agent: VendorId::Gemini, file: "core/src/acp/tests/captures/gemini-2026-12-11-history.jsonl" },
    Shape { agent: VendorId::Grok, file: "core/src/acp/tests/captures/grok-2026-12-11-history.jsonl" },
];

/// The same agents as an older version said their start, where that differs in what is offered.
pub(super) const OLDER: [Shape; 6] = [
    Shape { agent: VendorId::Claude, file: "core/src/acp/tests/wires/claude-0.99.0-handshake.jsonl" },
    Shape { agent: VendorId::Codex, file: "core/src/acp/tests/wires/codex-2.3.0-handshake.jsonl" },
    Shape { agent: VendorId::OpenCode, file: "core/src/acp/tests/captures/opencode-1.19.5-long-command.jsonl" },
    Shape { agent: VendorId::Hermes, file: "core/src/acp/tests/captures/hermes-0.23.2-tool-search.jsonl" },
    Shape { agent: VendorId::Gemini, file: "core/src/acp/tests/captures/gemini-0.68.0-edit-permission.jsonl" },
    Shape { agent: VendorId::Dsh, file: "core/src/acp/tests/captures/dsh-0.0.1-history.jsonl" },
];

/// What each agent that can go back to a session said when its session was gone back to (`session/load`, or `session/resume` for dsh).
pub(super) const REOPENED: [Shape; 10] = [
    Shape { agent: VendorId::Claude, file: "core/src/acp/tests/captures/claude-2026-12-10-history-reopen.jsonl" },
    Shape { agent: VendorId::Codex, file: "core/src/acp/tests/captures/codex-2026-12-10-history-reopen.jsonl" },
    Shape { agent: VendorId::Antigravity, file: "core/src/acp/tests/captures/antigravity-2026-12-10-history-reopen.jsonl" },
    Shape { agent: VendorId::Devin, file: "core/src/acp/tests/captures/devin-2026-12-11-history-reopen.jsonl" },
    Shape { agent: VendorId::Droid, file: "core/src/acp/tests/captures/droid-2026-12-10-history-reopen.jsonl" },
    Shape { agent: VendorId::Gemini, file: "core/src/acp/tests/captures/gemini-2026-12-11-history-reopen.jsonl" },
    Shape { agent: VendorId::Grok, file: "core/src/acp/tests/captures/grok-2026-12-11-history-reopen.jsonl" },
    Shape { agent: VendorId::Hermes, file: "core/src/acp/tests/captures/hermes-1.0.0-history-reopen.jsonl" },
    Shape { agent: VendorId::OpenCode, file: "core/src/acp/tests/captures/opencode-2026-12-11-history-reopen.jsonl" },
    Shape { agent: VendorId::Dsh, file: "core/src/acp/tests/captures/dsh-0.0.1-history-reopen.jsonl" },
];

/// Recordings in which the window changed a setting and the agent answered with its options as they stood after it (the mode, for four of the agents).
pub(super) const CHANGED: [Shape; 5] = [
    Shape { agent: VendorId::Antigravity, file: "core/src/acp/tests/captures/antigravity-1.5.14-plan-file.jsonl" },
    Shape { agent: VendorId::Claude, file: "core/src/acp/tests/captures/claude-2026-12-10-permission.jsonl" },
    Shape { agent: VendorId::Devin, file: "core/src/acp/tests/captures/devin-2026-12-11-plan-mode-approve-8e18.jsonl" },
    Shape { agent: VendorId::Droid, file: "core/src/acp/tests/captures/droid-1.25.0-ask-user-and-read.jsonl" },
    Shape { agent: VendorId::Droid, file: "core/src/acp/tests/captures/droid-2026-12-10-plan.jsonl" },
];

/// The recordings of a new session that a Thread is held to, newest first for each agent: the canonical ones, then the older shapes.
pub(super) fn starts() -> impl Iterator<Item = &'static Shape> {
    CANON.iter().chain(OLDER.iter())
}

/// Everything a footer lets a person send, as `(setting id, value, where)`: each row of the model's menu, of its levels, its window, its fast switch, of the mode and of every other option,
/// with the two values of a switch.
pub(super) fn sendable(footer: &Footer) -> Vec<(String, String, &'static str)> {
    fn other(out: &mut Vec<(String, String, &'static str)>, control: &chat_options::OtherControl, place: &'static str) {
        match &control.kind {
            chat_options::OtherKind::Switch { on_value, off_value, .. } => {
                out.push((control.id.clone(), on_value.clone(), place));
                out.push((control.id.clone(), off_value.clone(), place));
            }
            chat_options::OtherKind::Values => out.extend(control.rows.iter().map(|row| (control.id.clone(), row.value.clone(), place))),
        }
    }
    let mut out = Vec::new();
    if let Some(model) = &footer.model {
        out.extend(model.rows.iter().map(|row| (model.id.clone(), row.value.clone(), "model row")));
        if let Some(id) = &model.levels_id {
            out.extend(model.levels.iter().map(|level| (id.clone(), level.value.clone(), "level")));
        }
        if let Some(context) = &model.context {
            out.extend(context.rows.iter().map(|row| (context.id.clone(), row.value.clone(), "window")));
        }
        if let Some(fast) = &model.fast {
            other(&mut out, fast, "fast switch");
        }
    }
    if let Some(mode) = &footer.mode {
        out.extend(mode.rows.iter().map(|row| (mode.id.clone(), row.value.clone(), "mode row")));
    }
    // The row that the model's menu holds (Fast mode) is among the others for the commands, and the window draws it once.
    for control in footer.others.iter().filter(|control| !footer.in_model_menu(control)) {
        other(&mut out, control, "other");
    }
    out
}

/// The methods with which a window asks an agent to change one of its settings.
pub(super) const CHANGES: [&str; 4] = ["session/set_config_option", "session/set_mode", "session/set_model", "session/set_session_model"];

/// One change that the window asked for in a recording, and what the agent answered.
#[derive(Clone)]
pub(super) struct Change {
    pub method: String,
    pub params: Value,
    /// The `result` of the answer, or its `error`; null where the recording ends before an answer.
    pub answer: Value,
    pub refused: bool,
}

/// A recording read for what the agent said about its settings: the answers of `initialize` and of the first `session/new`, `session/load` or `session/resume`, the first list of
/// commands, the notices that name a setting and every change that the window asked for with its answer. Nothing here is made up: a part the recording does not hold is empty.
#[derive(Clone)]
pub(super) struct Recording {
    pub file: &'static str,
    pub init: Value,
    pub opened: Value,
    /// Which request `opened` answered (`session/new` for a recording that kept no requests).
    pub via: String,
    pub commands: Vec<Value>,
    /// The `update` of each `config_option_update`, `current_mode_update` and `current_model_update`, in order.
    pub notices: Vec<Value>,
    pub changes: Vec<Change>,
}

impl Recording {
    /// The two shapes of the tree: plain lines of JSON-RPC (a trace, the agent's side only) and `{"t", "d", "line"}` (a capture or a wire; `>` is what the window said).
    pub(super) fn read(file: &'static str) -> Recording {
        let text = std::fs::read_to_string(crate::testkit::tree::root().join(file)).unwrap_or_else(|why| panic!("{file}: {why}"));
        let mut rec = Recording { file, init: Value::Null, opened: Value::Null, via: "session/new".into(), commands: Vec::new(), notices: Vec::new(), changes: Vec::new() };
        let mut asked: HashMap<String, String> = HashMap::new();
        let mut change_at: HashMap<String, usize> = HashMap::new();
        for raw in text.lines().filter(|line| !line.trim().is_empty()) {
            let Ok(outer) = serde_json::from_str::<Value>(&raw.replace("<removed>", "null")) else { continue };
            let (from_window, message) = match outer.get("line").and_then(Value::as_str) {
                Some(inner) => {
                    let Ok(message) = serde_json::from_str::<Value>(&inner.replace("<removed>", "null")) else { continue };
                    (outer.get("d").and_then(Value::as_str) == Some(">"), message)
                }
                None => (false, outer),
            };
            let id = message.get("id").map(Value::to_string);
            if let (Some(method), Some(id), true) = (message.get("method").and_then(Value::as_str), id.as_ref(), from_window) {
                asked.insert(id.clone(), method.to_string());
                if CHANGES.contains(&method) {
                    change_at.insert(id.clone(), rec.changes.len());
                    rec.changes.push(Change { method: method.to_string(), params: message["params"].clone(), answer: Value::Null, refused: false });
                }
            }
            if message.get("method").and_then(Value::as_str) == Some("session/update") {
                let update = &message["params"]["update"];
                match update.get("sessionUpdate").and_then(Value::as_str) {
                    Some("available_commands_update") if rec.commands.is_empty() => {
                        rec.commands = update.get("availableCommands").and_then(Value::as_array).cloned().unwrap_or_default();
                    }
                    Some("config_option_update" | "current_mode_update" | "current_model_update") => rec.notices.push(update.clone()),
                    _ => {}
                }
                continue;
            }
            if message.get("result").is_none() && message.get("error").is_none() {
                continue;
            }
            let method = id.as_ref().and_then(|id| asked.get(id)).map(String::as_str);
            let result = message.get("result").cloned().unwrap_or(Value::Null);
            if let Some(at) = id.as_ref().and_then(|id| change_at.get(id)).copied() {
                rec.changes[at].refused = message.get("error").is_some();
                rec.changes[at].answer = message.get("error").cloned().unwrap_or(result);
                continue;
            }
            let initializes = method == Some("initialize") || (method.is_none() && result.get("agentCapabilities").is_some());
            if initializes && rec.init.is_null() {
                rec.init = result;
                continue;
            }
            let lists = ["configOptions", "modes", "models"].iter().any(|key| result.get(*key).is_some());
            let opens = matches!(method, Some("session/new" | "session/load" | "session/resume")) || (method.is_none() && result.get("sessionId").is_some());
            if opens && lists && rec.opened.is_null() {
                rec.via = method.unwrap_or("session/new").to_string();
                rec.opened = result;
            }
        }
        assert!(!rec.init.is_null(), "{file}: no answer to initialize");
        assert!(!rec.opened.is_null(), "{file}: no answer that lists settings");
        rec
    }

    /// The options that the agent offered, as `(id, category, kind, values)`: its `configOptions`, with the values of a grouped option flattened in order.
    pub(super) fn options(&self) -> Vec<Offered> {
        self.opened.get("configOptions").and_then(Value::as_array).map(|options| options.iter().map(Offered::of).collect()).unwrap_or_default()
    }

    /// The ids of the modes the agent listed the legacy way (`modes.availableModes`), and the one it said was on.
    pub(super) fn legacy_modes(&self) -> (Vec<String>, Option<String>) {
        let modes = &self.opened["modes"];
        let ids = modes["availableModes"].as_array().map(|list| list.iter().filter_map(|mode| mode["id"].as_str().map(str::to_string)).collect()).unwrap_or_default();
        (ids, modes["currentModeId"].as_str().map(str::to_string))
    }

    /// The same for the models (`models.availableModels`, `modelId`).
    pub(super) fn legacy_models(&self) -> (Vec<String>, Option<String>) {
        let models = &self.opened["models"];
        let ids = models["availableModels"].as_array().map(|list| list.iter().filter_map(|model| model["modelId"].as_str().map(str::to_string)).collect()).unwrap_or_default();
        (ids, models["currentModelId"].as_str().map(str::to_string))
    }
}

/// One option of a `configOptions` list as the agent worded it.
#[derive(Clone, Debug)]
pub(super) struct Offered {
    pub id: String,
    pub category: String,
    pub boolean: bool,
    pub current: String,
    pub values: Vec<(String, String)>,
}

impl Offered {
    fn of(option: &Value) -> Offered {
        let text = |key: &str| option.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let boolean = text("type") == "boolean";
        let mut values = Vec::new();
        for item in option.get("options").and_then(Value::as_array).into_iter().flatten() {
            match item.get("options").and_then(Value::as_array) {
                Some(group) => values.extend(group.iter().map(|inner| (inner["value"].as_str().unwrap_or_default().to_string(), inner["name"].as_str().unwrap_or_default().to_string()))),
                None => values.push((item["value"].as_str().unwrap_or_default().to_string(), item["name"].as_str().unwrap_or_default().to_string())),
            }
        }
        let current = match option.get("currentValue") {
            Some(Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        Offered { id: text("id"), category: text("category"), boolean, current, values }
    }

    pub(super) fn has(&self, value: &str) -> bool {
        self.values.iter().any(|(own, _)| own == value)
    }
}

/// A Thread of one agent, started on that agent's own card, told what a recording says and nothing else.
pub(super) struct Thread {
    pub agent: VendorId,
    pub talk: Talk,
    pub settings: Vec<chat::Setting>,
    pub commands: Vec<chat::Command>,
    pub efforts: Vec<chat::ModelEfforts>,
    pub recommended: Vec<(String, String)>,
    /// Every event told so far, the newest last.
    pub events: Vec<chat::Event>,
}

impl Thread {
    /// Hears what the Thread told its window since the last time, keeps the latest of each state and returns the new events.
    pub(super) fn hear(&mut self) -> Vec<chat::Event> {
        let told = self.talk.heard();
        for event in &told {
            match event {
                chat::Event::Settings { items } => self.settings = items.clone(),
                chat::Event::Commands { items } => self.commands = items.clone(),
                chat::Event::Efforts { table } => self.efforts = table.clone(),
                chat::Event::Recommended { values } => self.recommended = values.clone(),
                _ => {}
            }
        }
        self.events.extend(told.iter().cloned());
        told
    }

    pub(super) fn name(&self) -> &'static str {
        self.agent.spec().display_name
    }

    pub(super) fn footer(&self) -> Footer {
        chat_options::footer(self.name(), &self.settings)
    }

    /// What the slash menu and Enter read of this Thread (the window's own list: not in a build with no window).
    #[cfg(feature = "gui")]
    pub(super) fn offer(&self) -> chat_offer::Talk {
        chat_offer::Talk { who: self.name().to_string(), ready: true, settings: self.settings.clone(), commands: self.commands.clone(), screen: true, ..Default::default() }
    }

    /// The setting of the Thread by its id.
    pub(super) fn setting(&self, id: &str) -> Option<&chat::Setting> {
        self.settings.iter().find(|setting| setting.id == id)
    }

    /// What the next request to the agent says, as a window's change of `id` to `value` makes it.
    pub(super) fn set(&mut self, id: &str, value: &str) -> Value {
        self.talk.says(chat::Input::Set { id: id.into(), value: value.into() });
        let sent = self.talk.sent.last().cloned().unwrap_or(Value::Null);
        self.hear();
        sent
    }
}

/// The program that the agent's card names, as a start line (`/opt/fake/claude --acp`): the Thread finds its card by it, as a window does.
fn options_of(agent: VendorId) -> Options {
    let spec = agent.spec();
    Options { command: vec![format!("/opt/fake/{}", spec.binaries[0]), "--acp".into()], name: Some(spec.display_name.to_string()), ..chatty() }
}

/// A Thread of `agent` that has been told what `rec` says: `initialize` answered with what the agent answered (and no sign-in asked for), the session opened with the agent's own
/// answer, and the first list of its commands. The window has heard it all when this returns.
pub(super) fn begin(agent: VendorId, rec: &Recording) -> Thread {
    let name = agent.spec().display_name;
    // A recording of a session that was gone back to is told to a Thread that is asked to go back to one (`session/load`, or `session/resume` where the agent only goes on from it).
    let mut options = options_of(agent);
    if rec.via != "session/new" {
        options.resume = Some("s1".into());
    }
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize", "{name}: {}", rec.file);
    let mut init = rec.init.clone();
    init["authMethods"] = json!([]);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": init}));
    let request = talk
        .sent
        .iter()
        .rev()
        .find(|message| matches!(message["method"].as_str(), Some("session/new" | "session/load" | "session/resume")))
        .unwrap_or_else(|| panic!("{name}: {} asked for no session: {:?}", rec.file, talk.sent_methods()))
        .clone();
    assert_eq!(request["method"], rec.via.as_str(), "{name}: the Thread asked for another start than the recording holds");
    let mut session = rec.opened.clone();
    session["sessionId"] = json!("s1");
    talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": session}));
    let mut thread = Thread { agent, talk, settings: Vec::new(), commands: Vec::new(), efforts: Vec::new(), recommended: Vec::new(), events: Vec::new() };
    thread.hear();
    if !rec.commands.is_empty() {
        thread.talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": rec.commands}));
        thread.hear();
    }
    thread
}

/// Ends a table test: every fault of every recording at once, so that one red test says what changed.
pub(super) fn no_faults(faults: Vec<String>, what: &str) {
    assert!(faults.is_empty(), "{what}:\n{}", faults.join("\n"));
}
