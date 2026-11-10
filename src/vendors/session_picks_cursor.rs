//! Cursor Agent's reader for `session_picks`: what its own screen leaves in its folder that a person did there.
//!
//! The screen files a chat in `chats/<hash>/<id>/`: a SQLite store whose `meta` table has ONE row (key `0`), a hex-encoded JSON of the chat's own facts, and a `meta.json` beside it
//! that says when the chat's last turn was (`updatedAtMs`). Two words of that row are read, and no other: `mode` (`default`, `plan`, `debug`, `search`: the screen writes it the moment a
//! mode is chosen with Shift+Tab, `/plan` or `/ask`) and `lastUsedModel` (the model of the last message sent). The row also holds the key that opens the store's blobs: it is never taken
//! out of the row, and the blobs are never read. The model that is picked in the screen's `/model` menu, and its parameters (how much it thinks, a fast switch), are written at once to
//! `cli-config.json` in the same folder (`selectedModel`, and `modelParameters` for each model last used), before any message is sent, so the newer of the two files says the model.
//!
//! A reading counts only what was written after the screen began (the store's own time, the later of `store.db` and its write-ahead log; the turn's time in `meta.json`; the config's time).
//! The agent writes some of these files itself when it starts a chat up again, so what lies within the first seconds (`STORED_GRACE`) is not a pick. The store is read with
//! `sqlite3 -readonly` when the files say something is new, and a reading that fails for any reason finds nothing.

use super::session_picks::{Found, Look, Pick};
use super::session_picks_read::{ANSWER_WITHIN, STORED_GRACE, text};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// A file that is longer than this is let go of: no store's row and no config is that long.
const MOST_FILE: u64 = 1 << 20;

/// A model has a handful of parameters; more than this is not a config of the agent's.
const MOST_PARAMETERS: usize = 32;

/// What the chat's store and its `meta.json` say.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Chat {
    /// When the store was last written, in Unix seconds: the later of `store.db` and `store.db-wal`.
    pub at: u64,
    /// When the chat's last turn was, from `meta.json`, in Unix seconds.
    pub turn_at: Option<u64>,
    /// The chat's mode in the agent's own words.
    pub mode: Option<String>,
    /// The model of the last message that was sent.
    pub model: Option<String>,
}

/// What `cli-config.json` says: the model that was picked last, and the parameters that each model was last used with (the picked model's own first).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Config {
    /// When the file was written, in Unix seconds.
    pub at: u64,
    pub model: Option<String>,
    pub parameters: Vec<(String, Vec<(String, String)>)>,
}

impl Config {
    fn parameters_of(&self, model: &str) -> Option<&[(String, String)]> {
        self.parameters.iter().find(|(own, _)| own == model).map(|(_, parameters)| parameters.as_slice())
    }
}

/// What the screen of Cursor Agent left in its folder after `since` (Unix seconds).
pub(super) fn read(look: &Look, since: u64) -> Found {
    let Some(base) = crate::sessions::cursor_live::screen_base() else { return Found::default() };
    let chat = crate::cursor_store::chat_folder(&base, look.cwd, look.session).and_then(|dir| chat_in(&dir, since));
    found_in(chat, config_in(&base.join("cli-config.json")), since)
}

/// What the chat and the config say together. The mode is the chat's, as its Thread words it. The model is the newer witness's: a pick in the menu is in the config only, a message sent
/// after it says the same model and its turn is later. The model's parameters are the config's for that model, laid over the options of the Thread by their own ids.
pub(super) fn found_in(chat: Option<Chat>, config: Option<Config>, since: u64) -> Found {
    let mode = chat.as_ref().filter(|chat| chat.at >= since + STORED_GRACE).and_then(|chat| chat.mode.as_deref()).and_then(thread_mode).map(|mode| Pick::Is(mode.to_string()));
    let mut found = Found { mode, ..Found::default() };
    let config = config.filter(|config| config.at >= since + STORED_GRACE);
    // A turn in the first seconds is the screen opening the chat again, not a message that the person sent.
    let sent = chat.as_ref().and_then(|chat| Some((chat.turn_at.filter(|at| *at >= since + STORED_GRACE)?, chat.model.clone()?)));
    let picked = config.as_ref().and_then(|config| Some((config.at, config.model.clone()?)));
    let model = match (sent, picked) {
        (Some((sent_at, sent)), Some((picked_at, picked))) => if picked_at >= sent_at { picked } else { sent },
        (Some((_, model)), None) | (None, Some((_, model))) => model,
        (None, None) => return found,
    };
    if let Some(parameters) = config.as_ref().and_then(|config| config.parameters_of(&model)) {
        found.named = parameters.iter().filter(|(id, _)| !matches!(id.as_str(), "model" | "mode")).cloned().collect();
    }
    found.model = Some(Pick::Is(model));
    found
}

/// The word of the Thread's mode (`agent`, `plan`, `ask`) for the chat's own: the agent's `debug` mode is its agent mode with another prompt, and `search` is the question mode.
/// Any other word is no mode that the Thread has.
pub(super) fn thread_mode(word: &str) -> Option<&'static str> {
    match word.trim().to_ascii_lowercase().as_str() {
        "default" | "debug" => Some("agent"),
        "plan" => Some("plan"),
        "search" => Some("ask"),
        _ => None,
    }
}

/// The chat in `dir`, when a file of it was written at or after `since`: nothing newer means nothing was done, and no program is started to look.
fn chat_in(dir: &Path, since: u64) -> Option<Chat> {
    let store = dir.join("store.db");
    let at = ["store.db", "store.db-wal"].iter().filter_map(|name| written_at(&dir.join(name))).max().filter(|at| *at >= since)?;
    let turn_at = std::fs::metadata(dir.join("meta.json"))
        .ok()
        .filter(|meta| meta.is_file() && meta.len() <= MOST_FILE)
        .and_then(|_| std::fs::read_to_string(dir.join("meta.json")).ok())
        .and_then(|json| turn_in(&json));
    let mut command = crate::os_exec::command(crate::agents::on_path("sqlite3"));
    command.args(["-readonly", "-json"]).arg(&store).arg("select value from meta where key = '0'");
    let answer = crate::sessions::codex::run_within(command, ANSWER_WITHIN)?;
    let (mode, model) = row_in(&answer)?;
    Some(Chat { at, turn_at, mode, model })
}

/// When a file was written, in Unix seconds.
fn written_at(file: &Path) -> Option<u64> {
    std::fs::metadata(file).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|after| after.as_secs())
}

/// The time of the chat's last turn in its `meta.json` (`updatedAtMs`), in Unix seconds.
pub(super) fn turn_in(json: &str) -> Option<u64> {
    serde_json::from_str::<Value>(json).ok()?.get("updatedAtMs").and_then(Value::as_u64).map(|millis| millis / 1000)
}

/// The two words that are read of the store's one row: `sqlite3`'s JSON answer holds the row's `value`, the chat's facts in hex (or as JSON itself, where a version of the agent writes
/// it so). Only `mode` and `lastUsedModel` are deserialised, so the key that is in the row is skipped, never held.
pub(super) fn row_in(answer: &[u8]) -> Option<(Option<String>, Option<String>)> {
    #[derive(Deserialize)]
    struct Facts {
        mode: Option<String>,
        #[serde(rename = "lastUsedModel")]
        last_used_model: Option<String>,
    }
    let rows: Vec<Value> = serde_json::from_slice(answer).ok()?;
    let value = rows.first()?.get("value").and_then(Value::as_str).filter(|value| value.len() as u64 <= MOST_FILE)?;
    let bytes = if value.trim_start().starts_with('{') { value.as_bytes().to_vec() } else { unhex(value)? };
    let facts: Facts = serde_json::from_slice(&bytes).ok()?;
    let word = |word: Option<String>| word.map(|word| word.trim().to_string()).filter(|word| !word.is_empty());
    Some((word(facts.mode), word(facts.last_used_model)))
}

/// The bytes that a hex text stands for: none where it is not whole.
fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim().as_bytes();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let digit = |byte: u8| (byte as char).to_digit(16).map(|digit| digit as u8);
    text.chunks(2).map(|pair| Some((digit(pair[0])? << 4) | digit(pair[1])?)).collect()
}

/// `cli-config.json`, when it can be read.
fn config_in(file: &Path) -> Option<Config> {
    let meta = std::fs::metadata(file).ok().filter(|meta| meta.is_file() && meta.len() <= MOST_FILE)?;
    let at = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    config_json_in(&std::fs::read_to_string(file).ok()?, at)
}

/// The model that was picked last (`selectedModel.modelId`) and the parameters of each model (`modelParameters`), the picked one's own (`selectedModel.parameters`) first. A parameter
/// is an `id` and a `value`; a switch that the agent keeps as a boolean is the word `true` or `false`, which is how its Thread lists the choices.
pub(super) fn config_json_in(json: &str, at: u64) -> Option<Config> {
    let value: Value = serde_json::from_str(json).ok()?;
    let selected = value.get("selectedModel");
    let model = selected.and_then(|selected| text(selected, "modelId")).map(str::to_string);
    let mut parameters = Vec::new();
    if let (Some(model), Some(list)) = (&model, selected.and_then(|selected| selected.get("parameters"))) {
        parameters.push((model.clone(), parameters_in(list)));
    }
    if let Some(each) = value.get("modelParameters").and_then(Value::as_object) {
        for (own, list) in each.iter().take(MOST_PARAMETERS * 8) {
            if !parameters.iter().any(|(model, _)| model == own) {
                parameters.push((own.clone(), parameters_in(list)));
            }
        }
    }
    Some(Config { at, model, parameters })
}

fn parameters_in(list: &Value) -> Vec<(String, String)> {
    let Some(list) = list.as_array() else { return Vec::new() };
    list.iter()
        .take(MOST_PARAMETERS)
        .filter_map(|parameter| {
            let value = match parameter.get("value")? {
                Value::String(word) => word.trim().to_string(),
                Value::Bool(on) => on.to_string(),
                Value::Number(number) => number.to_string(),
                _ => return None,
            };
            Some((text(parameter, "id")?.to_string(), value)).filter(|(_, value)| !value.is_empty())
        })
        .collect()
}
