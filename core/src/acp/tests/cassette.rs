//! The cassette player (`fix128_recorded_wires`, w3): a recorded wire (`src/acp/tests/wires/NAME.jsonl`) played against the engine.
//!
//! A wire is what a real agent and the engine said to each other, one line at a time: `>` to the agent, `<` from it, `!` its standard error,
//! `x` the end. The player walks it in the order it was written and does two things:
//!
//! * For each `>` line it wants the engine to have SENT a request of the same method (omp's own protocol: the same `type`) by then, before the
//!   next `<` line is fed. What it compares is what the engine must get right: the protocol version, the keys of the client's capabilities,
//!   the text of a prompt. It never compares an id, a session id or the folder: those are the run's own. What a person did in the
//!   recording (a prompt, a stop) the player does in the window's place: it says it through the window's own door (`Input::Say`, `Input::Cancel`).
//! * Each `<` line is given to the engine as the agent's. A response has its `id` put to the id that the engine really used for that request;
//!   a notice is given as it stands.
//!
//! Standard error is not given to the engine, and the agent's own question of `session/list`, which a Thread never asks (the Sessions panel
//! does, `src/acp/list.rs`), is left out together with its answer. When a line of the wire and the engine do not meet the player stops and says,
//! in words, which line of the wire it was and what the engine did instead. What it gives back is what the window was told (`Talk::heard`),
//! in order, for the test that played it to say what it should have been.
//!
//! omp's own protocol (`omp --mode rpc`) is played through `OmpRpcBridge`, as `cursio acp` runs it: the engine's lines go through
//! `from_engine`, the agent's lines through `from_rpc`, and what the bridge writes to omp by itself (`set_ask_dialog`, `get_session_stats`)
//! counts as sent by the engine.

use super::wires_guard::wires_folder;
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use std::collections::{HashMap, HashSet};

/// What the canary asked and a Thread never does, so that the engine is not asked to have sent it.
const NEVER_SENT: [&str; 1] = ["session/list"];

/// One line of a recorded wire.
#[derive(Clone, Debug)]
pub(super) struct Line {
    /// The place in the file (from 1), for the words of a mismatch.
    pub(super) at: usize,
    pub(super) t: f64,
    /// `>`, `<`, `!` or `x`.
    pub(super) d: char,
    pub(super) text: String,
}

#[derive(Clone, Debug)]
pub(super) struct Cassette {
    pub(super) name: String,
    pub(super) lines: Vec<Line>,
}

impl Cassette {
    /// A wire of the folder `src/acp/tests/wires/`, by its name without `.jsonl`.
    pub(super) fn load(name: &str) -> Cassette {
        let path = wires_folder().join(format!("{name}.jsonl"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("the wire {name} is not read ({}): {error}", path.display()));
        Cassette::from_text(name, &text)
    }

    pub(super) fn from_text(name: &str, text: &str) -> Cassette {
        let mut lines = Vec::new();
        for (number, raw) in text.lines().enumerate().filter(|(_, raw)| !raw.trim().is_empty()) {
            let record: Value = serde_json::from_str(raw).unwrap_or_else(|error| panic!("{name}, line {}: not JSON: {error}", number + 1));
            let d = record["d"].as_str().and_then(|d| d.chars().next()).unwrap_or_else(|| panic!("{name}, line {}: no direction", number + 1));
            let (t, text) = (record["t"].as_f64().unwrap_or(0.0), record["line"].as_str().unwrap_or_default().to_string());
            lines.push(Line { at: number + 1, t, d, text });
        }
        Cassette { name: name.to_string(), lines }
    }

    /// The same wire with ONE word of it changed: in the first line that has it, wherever that line says it (an agent says a mode twice, in
    /// `modes` and in `configOptions`, and a Thread reads the second). A test-only seam, so that a test that is built on a wire is shown to go
    /// red when the wire says something else (it is a test of the player and of the tests).
    pub(super) fn changed(&self, old: &str, new: &str) -> Cassette {
        let mut other = self.clone();
        let line = other.lines.iter_mut().find(|line| line.d != 'x' && line.text.contains(old)).unwrap_or_else(|| panic!("{} has no {old:?} to change", self.name));
        line.text = line.text.replace(old, new);
        other
    }

    /// The same wire with a word changed in EVERY line of the agent or of the engine that has it: for what an agent says again and again (omp's
    /// own protocol tells the usage after each of two requests, and a Thread reads the last).
    pub(super) fn changed_everywhere(&self, old: &str, new: &str) -> Cassette {
        let mut other = self.clone();
        let mut found = false;
        for line in other.lines.iter_mut().filter(|line| line.d != 'x' && line.text.contains(old)) {
            line.text = line.text.replace(old, new);
            found = true;
        }
        assert!(found, "{} has no {old:?} to change", self.name);
        other
    }

    /// Whether it is omp's own protocol (frames with a `type` and no `jsonrpc`).
    pub(super) fn is_rpc(&self) -> bool {
        self.lines.iter().find(|line| line.d == '>').and_then(|line| serde_json::from_str::<Value>(&line.text).ok()).is_some_and(|first| first.get("jsonrpc").is_none() && first.get("type").is_some())
    }

    /// The program that the agent is run by, as the engine knows an agent: from the name of the file (`claude-0.99.0-handshake`).
    fn command(&self) -> Vec<String> {
        let words: &[&str] = match self.name.split('-').next().unwrap_or_default() {
            "claude" => &["/opt/fake/claude-agent-acp", "--acp"],
            "codex" => &["/opt/fake/codex-acp", "--acp"],
            "dsh" => &["/opt/fake/dsh", "--acp"],
            "pi" => &["/opt/fake/pi-acp", "--acp"],
            "omp" if self.is_rpc() => &["/opt/fake/omp", "--mode", "rpc"],
            "omp" => &["/opt/fake/omp", "acp"],
            other => panic!("{}: no agent is known by {other:?}", self.name),
        };
        words.iter().map(|word| word.to_string()).collect()
    }

    /// A conversation to play it in: a Thread of the agent that the file is named for, in the folder it was recorded in.
    pub(super) fn talk(&self) -> Talk {
        Talk::new(Options { command: self.command(), cwd: PathBuf::from("/tmp/work"), omp_rpc: self.is_rpc(), ..chatty() })
    }

    /// Plays the wire in a conversation of its own (`talk`) and says what the window was told.
    pub(super) fn heard(&self) -> Vec<chat::Event> {
        self.play(&mut self.talk())
    }

    /// Plays the wire in `talk`, and says what the window was told, in order. A line that the engine does not meet is a panic with its words.
    pub(super) fn play(&self, talk: &mut Talk) -> Vec<chat::Event> {
        self.try_play(talk).unwrap_or_else(|why| panic!("{why}"))
    }

    /// The same, and the words of what did not meet as the error.
    pub(super) fn try_play(&self, talk: &mut Talk) -> Result<Vec<chat::Event>, String> {
        let card = crate::vendors::acp_vendor(&self.command(), "", self.is_rpc());
        let kept_back = if card.is_some_and(|card| !card.acp_quirks.says_subagents()) { SUBAGENTS } else { &[] };
        let mut stated_since: Vec<&'static str> = Vec::new();
        if card.is_some_and(|card| card.acp_quirks.wants_plan_document()) {
            stated_since.extend(PLAN);
        }
        if card.is_some_and(|card| !card.air.is_empty()) {
            stated_since.extend(AIR);
        }
        if card.is_some_and(|card| card.acp_quirks.says_terminal_output_delta()) {
            stated_since.extend(TERMINAL_OUTPUT);
        }
        let mut player = Player { bridge: self.is_rpc().then(OmpRpcBridge::new), kept_back, stated_since, ..Player::default() };
        talk.ev(Ev::Start);
        player.settle(talk);
        for line in &self.lines {
            let at = format!("{}, line {} ({} at {}s)", self.name, line.at, line.d, line.t);
            match line.d {
                '>' => player.expect(talk, line).map_err(|why| format!("{at}: {why}"))?,
                '<' => player.feed(talk, line).map_err(|why| format!("{at}: {why}"))?,
                '!' => {}
                'x' => break,
                other => return Err(format!("{at}: {other:?} is no direction of a wire")),
            }
        }
        player.settle(talk);
        Ok(player.told)
    }
}

/// A request that the engine sent, and whether a line of the wire was met by it.
struct Sent {
    value: Value,
    met: bool,
}

#[derive(Default)]
struct Player {
    /// omp's own protocol: the bridge between the engine and omp.
    bridge: Option<OmpRpcBridge>,
    sent: Vec<Sent>,
    /// How many of what the engine said (`Talk::sent`) the bridge has been given.
    seen: usize,
    /// The id that a request had in the wire, to the id that the engine gave it.
    ids: HashMap<String, Value>,
    /// The ids of the requests that the wire has and the engine never sends (`NEVER_SENT`): their answers are left out.
    left_out: HashSet<String>,
    /// The keys of the client's capabilities that the wire was recorded with and that the card of its agent has stopped saying since (`SUBAGENTS`).
    kept_back: &'static [&'static str],
    /// The keys of the client's capabilities that the card of the agent says now and the wire was recorded without (`PLAN`, `AIR`).
    stated_since: Vec<&'static str>,
    told: Vec<chat::Event>,
}

/// What the recording of Claude Code's `initialize` says of the client and its card keeps back now: `subagents` makes the adapter show a helper in
/// a form that nothing here reads, so `VendorAcpQuirks::says_subagents` is false for it (`fix185` t1, b737). The recorded fact stays as it was
/// recorded, a fact about what was said then, and the pin is mended to the new one: the engine must say the wire's keys but these, and a card that
/// says one of them again is an extra key of the engine that the player refuses.
const SUBAGENTS: &[&str] = &["subagents", "_meta.subagents"];

/// What the card of Claude Code and of Codex says in `initialize` now and their recordings, which were made before, do not have: `plan`, the client that
/// takes the plan as a document (`VendorAcpQuirks::wants_plan_document`, b747). The recorded fact stays as it was recorded and the pin is mended to the new
/// one: the engine says the wire's keys and this one; a wire that has the key itself (a recording made since) is compared with it as it is.
const PLAN: &[&str] = &["plan"];

/// What the card of Claude Code and of Codex says in `initialize` now and their recordings, made before, do not have: `_meta.jetbrains`, the AIR extensions that the Thread takes
/// (`VendorSpec::air`, `build317_air_extensions_first`: the version and the two capabilities that something in the Thread reads). The recorded fact stays as it was recorded and
/// the pin is mended to the new one, as for `PLAN`: the engine says the wire's keys and this subtree; a wire that has it itself (a recording made since) is compared with it as it is.
/// What the engine says there, to the letter, is pinned by `air.rs` (`the_two_bridges_are_told_which_extensions_the_thread_takes`).
const AIR: &[&str] = &["_meta.jetbrains"];

/// What the card of Codex says in `initialize` now and its recording, made before, does not have: `_meta.terminal_output_delta`, the client that takes the output of a command as it is printed
/// (`VendorAcpQuirks::says_terminal_output_delta`). The recorded fact stays as it was recorded and the pin is mended to the new one, as for `PLAN`: the engine says the wire's keys and this one; a wire that has
/// the key itself (a recording made since) is compared with it as it is. What the engine says there is pinned by `air.rs` (`only_codex_is_told_that_the_thread_takes_the_output_of_a_command_as_it_is_printed`).
const TERMINAL_OUTPUT: &[&str] = &["_meta.terminal_output_delta"];

/// The value with the key at this path (`_meta.subagents`) taken out of it, when it has one.
fn without(value: &mut Value, path: &str) {
    match path.split_once('.') {
        Some((head, rest)) => {
            if let Some(inner) = value.get_mut(head) {
                without(inner, rest);
            }
        }
        None => {
            if let Some(map) = value.as_object_mut() {
                map.remove(path);
            }
        }
    }
}

/// Whether the value has a key at this path (`_meta.jetbrains`).
fn has(value: &Value, path: &str) -> bool {
    match path.split_once('.') {
        Some((head, rest)) => value.get(head).is_some_and(|inner| has(inner, rest)),
        None => value.get(path).is_some(),
    }
}

/// What names a request or a notice: its method, and in omp's own protocol its type.
fn kind(value: &Value) -> Option<&str> {
    value.get("method").or_else(|| value.get("type")).and_then(Value::as_str)
}

fn id_of(value: &Value) -> Option<String> {
    value.get("id").filter(|id| !id.is_null()).map(Value::to_string)
}

/// What the keys of an object are, all the way down: `fs.readTextFile`, `session.configOptions.boolean`.
fn key_paths(value: &Value, prefix: &str, into: &mut Vec<String>) {
    if let Value::Object(map) = value {
        for (key, inner) in map {
            let path = if prefix.is_empty() { key.clone() } else { format!("{prefix}.{key}") };
            into.push(path.clone());
            key_paths(inner, &path, into);
        }
    }
}

impl Player {
    /// What the engine has said since the last look is what it sent: with omp's own protocol the bridge words each line for omp, and what it
    /// answers by itself is given back to the engine; and what the window was told is gathered.
    fn settle(&mut self, talk: &mut Talk) {
        while self.seen < talk.sent.len() {
            let request = talk.sent[self.seen].clone();
            self.seen += 1;
            let Some(bridge) = self.bridge.as_mut() else {
                self.sent.push(Sent { value: request, met: false });
                continue;
            };
            let (to_omp, back) = bridge.from_engine(&request.to_string());
            self.sent.extend(to_omp.iter().map(|line| Sent { value: serde_json::from_str(line).expect("a line of omp's own JSON"), met: false }));
            for message in back {
                talk.ev(Ev::Agent(message));
            }
        }
        self.told.extend(talk.heard());
    }

    /// A line of the engine in the wire: the engine must have sent it by now.
    fn expect(&mut self, talk: &mut Talk, line: &Line) -> Result<(), String> {
        let wire: Value = serde_json::from_str(&line.text).map_err(|error| format!("it is not JSON: {error}"))?;
        let Some(want) = kind(&wire).map(str::to_string) else {
            return Err("the player knows no line of the engine that is no request, and this has no method".to_string());
        };
        if NEVER_SENT.contains(&want.as_str()) {
            self.left_out.extend(id_of(&wire));
            return Ok(());
        }
        self.do_for_the_person(talk, &wire);
        self.settle(talk);
        let Some(at) = self.sent.iter().position(|sent| !sent.met && kind(&sent.value) == Some(want.as_str())) else {
            let sent: Vec<&str> = self.sent.iter().map(|sent| kind(&sent.value).unwrap_or("(an answer)")).collect();
            return Err(format!("the wire has the engine send {want}; the engine did not send it, it has sent {}", sent.join(", ")));
        };
        let mut wire = wire;
        if want == "initialize" {
            for path in self.kept_back {
                without(&mut wire["params"]["clientCapabilities"], path);
            }
        }
        let mut said = self.sent[at].value.clone();
        if want == "initialize" {
            for path in &self.stated_since {
                if !has(&wire["params"]["clientCapabilities"], path) {
                    without(&mut said["params"]["clientCapabilities"], path);
                }
            }
        }
        compare(&want, &wire, &said)?;
        self.sent[at].met = true;
        if let (Some(id), Some(used)) = (id_of(&wire), self.sent[at].value.get("id")) {
            self.ids.insert(id, used.clone());
        }
        Ok(())
    }

    /// What a person did in the recording is what the window says here: the engine sends the request when it is told.
    fn do_for_the_person(&mut self, talk: &mut Talk, wire: &Value) {
        match kind(wire) {
            Some("session/prompt") => {
                let text = wire["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_string();
                talk.says(chat::Input::Say { text, files: Vec::new() });
            }
            Some("prompt") => {
                let text = wire["message"].as_str().unwrap_or_default().to_string();
                talk.says(chat::Input::Say { text, files: Vec::new() });
            }
            Some("session/cancel" | "abort") => talk.says(chat::Input::Cancel),
            _ => {}
        }
    }

    /// A line of the agent in the wire: given to the engine, a response with the id that the engine used.
    fn feed(&mut self, talk: &mut Talk, line: &Line) -> Result<(), String> {
        let mut wire: Value = serde_json::from_str(&line.text).map_err(|error| format!("it is not JSON: {error}"))?;
        let answer = if self.bridge.is_some() { wire["type"] == "response" } else { wire.get("method").is_none() && wire.get("id").is_some() };
        if answer {
            let id = id_of(&wire).ok_or("it is an answer with no id")?;
            if self.left_out.contains(&id) {
                return Ok(());
            }
            let Some(used) = self.ids.get(&id) else {
                let known: Vec<&String> = self.ids.keys().collect();
                return Err(format!("the agent answers the request {id}, which the engine never sent (what it sent and the wire has: {known:?})"));
            };
            wire["id"] = used.clone();
        }
        match self.bridge.as_mut() {
            None => talk.hears(wire),
            Some(bridge) => {
                let (to_omp, messages) = bridge.from_rpc(&wire.to_string());
                self.sent.extend(to_omp.iter().map(|line| Sent { value: serde_json::from_str(line).expect("a line of omp's own JSON"), met: false }));
                for message in messages {
                    talk.ev(Ev::Agent(message));
                }
            }
        }
        self.settle(talk);
        Ok(())
    }
}

/// What the engine must get right in what it sent, where the wire has it: not the ids and not the folder, which are the run's own.
fn compare(kind: &str, wire: &Value, sent: &Value) -> Result<(), String> {
    match kind {
        "initialize" => {
            let (was, is) = (&wire["params"]["protocolVersion"], &sent["params"]["protocolVersion"]);
            if was != is {
                return Err(format!("the engine's initialize says protocol version {is}, the wire's says {was}"));
            }
            let (mut was, mut is) = (Vec::new(), Vec::new());
            key_paths(&wire["params"]["clientCapabilities"], "", &mut was);
            key_paths(&sent["params"]["clientCapabilities"], "", &mut is);
            let (missing, extra): (Vec<&String>, Vec<&String>) = (was.iter().filter(|key| !is.contains(key)).collect(), is.iter().filter(|key| !was.contains(key)).collect());
            if !missing.is_empty() || !extra.is_empty() {
                return Err(format!("the capabilities of the client in the engine's initialize are not those of the wire: the wire has {missing:?} that the engine does not say, the engine says {extra:?} that the wire does not have"));
            }
        }
        "session/prompt" => {
            let (was, is) = (&wire["params"]["prompt"][0]["text"], &sent["params"]["prompt"][0]["text"]);
            if was != is {
                return Err(format!("the engine's prompt says {is}, the wire's says {was}"));
            }
        }
        "prompt" => {
            let (was, is) = (&wire["message"], &sent["message"]);
            if was != is {
                return Err(format!("the engine's prompt says {is}, the wire's says {was}"));
            }
        }
        _ => {}
    }
    Ok(())
}

// ---- for the tests that are built on a wire (`recorded_*.rs`)

/// What the agent said in the turn, as the window gets it: the pieces of its message, joined.
pub(super) fn answer_of(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The place in what the window was told of the first event that is of this kind.
pub(super) fn first_at(told: &[chat::Event], is: impl Fn(&chat::Event) -> bool) -> Option<usize> {
    told.iter().position(is)
}

/// The usage that the window was last told, as the agent said it: the tokens the context holds, the tokens it can hold, and the cost.
pub(super) fn last_usage(told: &[chat::Event]) -> Option<(u64, u64, Option<chat::Cost>)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Usage { used, size, cost } => Some((*used, *size, cost.clone())),
        _ => None,
    })
}

/// The turns that ended, in order, as how they ended.
pub(super) fn ends_of(told: &[chat::Event]) -> Vec<chat::How> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, .. } => Some(*how),
            _ => None,
        })
        .collect()
}

/// What the person who reads the Thread would be told of a turn that went wrong: a note that stays, or the end of the program.
pub(super) fn went_wrong(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. } | chat::Event::Over))
}

/// One expectation of what the window was told: the words that say what was wanted and what there was, when it does not hold.
pub(super) fn need(holds: bool, words: impl FnOnce() -> String) -> Result<(), String> {
    if holds {
        Ok(())
    } else {
        Err(words())
    }
}

/// What a test that is built on a wire owes: it is red when the recording says one word otherwise. `check` plays a wire and says what is wrong
/// with what the window was told (and with what was done after). On the wire as it was recorded it holds; on the wire with ONE word of an agent's
/// line changed (`old` to `new`) it must not, and the words it fails with are given back, so that the test that shows it can say that they name
/// what differs.
pub(super) fn red_when_changed(wire: &str, old: &str, new: &str, check: fn(&Cassette) -> Result<(), String>) -> String {
    red_when(wire, old, new, check, Cassette::changed)
}

/// The same for a word that the agent says in more than one line: it is changed in each of them.
pub(super) fn red_when_said_again_changed(wire: &str, old: &str, new: &str, check: fn(&Cassette) -> Result<(), String>) -> String {
    red_when(wire, old, new, check, Cassette::changed_everywhere)
}

fn red_when(wire: &str, old: &str, new: &str, check: fn(&Cassette) -> Result<(), String>, change: fn(&Cassette, &str, &str) -> Cassette) -> String {
    let cassette = Cassette::load(wire);
    if let Err(why) = check(&cassette) {
        panic!("{wire}: the expectation is red on the wire as it was recorded: {why}");
    }
    check(&change(&cassette, old, new)).expect_err(&format!("{wire}: with {old:?} changed to {new:?} the expectation is still green: it does not look at that word"))
}

// ---- the player's own tests: that it plays what is recorded, and says in words where the engine and the wire do not meet

/// The names of the wires that are in the folder.
pub(super) fn wire_names() -> Vec<String> {
    let mut names: Vec<String> = super::wires_guard::wire_files()
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn every_wire_of_the_folder_plays_whole_and_the_window_is_told_something() {
    let names = wire_names();
    assert!(!names.is_empty(), "no wire in {}", wires_folder().display());
    for name in names {
        let told = Cassette::load(&name).heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { .. } | chat::Event::Ask { .. } | chat::Event::Note { .. })), "{name}: the window is told nothing of the agent: {told:?}");
    }
}

/// A small wire that is made here, for the tests of the player itself: the handshake of an agent and what a person says. Its `initialize` is
/// what the engine says of itself, so the player's own tests do not depend on what a recorded wire says of the client.
fn tiny(prompt: &str, version: u64) -> Cassette {
    let mut probe = Talk::new(chatty());
    probe.ev(Ev::Start);
    let mut init = probe.sent[0].clone();
    init["id"] = json!(77);
    init["params"]["protocolVersion"] = json!(version);
    let records = [
        (">", init.to_string()),
        ("<", json!({"jsonrpc": "2.0", "id": 77, "result": {"protocolVersion": 1, "agentInfo": {"name": "dsh", "version": "9"}, "agentCapabilities": {}, "authMethods": []}}).to_string()),
        (">", json!({"jsonrpc": "2.0", "id": 78, "method": "session/new", "params": {"cwd": "/somewhere/else", "mcpServers": []}}).to_string()),
        ("<", json!({"jsonrpc": "2.0", "id": 78, "result": {"sessionId": "S1"}}).to_string()),
        (">", json!({"jsonrpc": "2.0", "id": 79, "method": "session/list", "params": {"cwd": "/somewhere/else"}}).to_string()),
        ("<", json!({"jsonrpc": "2.0", "id": 79, "result": {"sessions": []}}).to_string()),
        (">", json!({"jsonrpc": "2.0", "id": 80, "method": "session/prompt", "params": {"sessionId": "S1", "prompt": [{"type": "text", "text": prompt}]}}).to_string()),
        ("<", json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "S1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hi."}}}}).to_string()),
        ("<", json!({"jsonrpc": "2.0", "id": 80, "result": {"stopReason": "end_turn"}}).to_string()),
        ("x", "exit 0".to_string()),
    ];
    let text: Vec<String> = records.iter().enumerate().map(|(n, (d, line))| json!({"t": n as f64 * 0.5, "d": d, "line": line}).to_string()).collect();
    Cassette::from_text("dsh-0.0.1-tiny", &(text.join("\n") + "\n"))
}

#[test]
fn the_ids_of_the_wire_are_not_the_ids_of_the_engine_and_the_canarys_own_question_is_left_out() {
    let told = tiny("Say hi.", 1).heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Hi.")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "the answer to the prompt, which has the wire's id 80, ends the turn: {told:?}");
}

#[test]
fn where_the_engine_does_not_send_what_the_wire_has_the_player_says_which_line_and_what_was_sent() {
    let wire = tiny("Say hi.", 1);
    // The wire says session/new at line 3; the engine's is something else.
    let other = Cassette { lines: wire.lines.iter().cloned().map(|mut line| { line.text = line.text.replace("session/new", "session/load"); line }).collect(), ..wire.clone() };
    let why = other.try_play(&mut other.talk()).expect_err("the engine does not send session/load");
    assert!(why.contains("line 3") && why.contains("session/load") && why.contains("initialize, session/new"), "{why}");
    // The version of the protocol.
    let why = tiny("Say hi.", 2).try_play(&mut wire.talk()).expect_err("protocol 2 is not the engine's");
    assert!(why.contains("line 1") && why.contains("protocol version 1") && why.contains("wire's says 2"), "{why}");
    // The words of a prompt, and the folder that is the run's own.
    let (wire_prompt, sent_prompt) = (json!({"method": "session/prompt", "params": {"prompt": [{"text": "Say hi."}]}}), json!({"method": "session/prompt", "params": {"prompt": [{"text": "Say hi!"}]}}));
    let why = compare("session/prompt", &wire_prompt, &sent_prompt).expect_err("a prompt that says another thing");
    assert!(why.contains("Say hi!") && why.contains("Say hi."), "{why}");
    assert!(compare("session/new", &json!({"params": {"cwd": "/a"}}), &json!({"params": {"cwd": "/b"}})).is_ok(), "the folder is never compared");
    // An answer to a request that the engine never made.
    let mut stray = wire.clone();
    stray.lines.insert(3, Line { at: 99, t: 1.0, d: '<', text: json!({"jsonrpc": "2.0", "id": 5000, "result": {}}).to_string() });
    let why = stray.try_play(&mut stray.talk()).expect_err("an answer to nothing");
    assert!(why.contains("line 99") && why.contains("5000") && why.contains("never sent"), "{why}");
}

#[test]
fn one_word_changed_in_a_wire_is_a_wire_that_says_something_else() {
    let wire = tiny("Say hi.", 1);
    let other = wire.changed("Hi.", "Hello.");
    let told = other.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Hello.")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Hi.")));
    assert!(std::panic::catch_unwind(|| tiny("Say hi.", 1).changed("nothing like this", "x")).is_err(), "a word that the wire does not have is no change");
}
