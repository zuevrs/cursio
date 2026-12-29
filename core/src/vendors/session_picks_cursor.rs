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
//!
//! A chat that has sent nothing has no store (the first message makes it), so a mode chosen with Shift+Tab before it is in no file: it stands on the screen's own foot line, and
//! `mode_on_footer` reads it from the screen's text. OpenCode is the same (its session is in the database only after the first message, a Tab changes the agent in the program's
//! memory), and `mode_on_opencode_footer` reads the agent from its prompt box; they sit here beside `thread_mode` because they say the same words from a screen.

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
    // The unified program (what `cursor-agent` is once Grok Build's updater has run) keeps no chat store of Cursor's own: its picks are small files of its own folder (`session_picks_unified`).
    if super::cursor::kind::here().is_unified() {
        return super::session_picks_unified::read(look, since);
    }
    let Some(base) = crate::sessions::cursor_live::screen_base() else { return Found::default() };
    let chat = crate::cursor_store::chat_folder(&base, look.cwd, look.session).and_then(|dir| chat_in(&dir, since));
    // `cli-config.json` is one file for every screen of the agent on the machine: with another screen up it is not known to be this one's (`Look::alone`).
    let config = if look.alone { config_in(&base.join("cli-config.json")) } else { None };
    found_in(chat, config, since)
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

/// How many of the last rows that Cursor Agent drew are its foot: the line that names a mode stands over the model's line and the folder's, a few rows from the last.
const FOOT_ROWS: usize = 8;

/// What Cursor Agent draws after the name of a mode that is not its own (`Plan (shift+tab to cycle)`).
const CYCLE_HINT: &str = "(shift+tab to cycle)";

/// What OpenCode draws under its prompt box, and how many rows under the box's last line it may stand (the bar of `▀` is the row between).
const OPENCODE_HINTS: &str = "tab agents";
const HINTS_WITHIN: usize = 3;

/// The rows of a screen's text up to the last one that has anything drawn in it. A pane taller than what an agent has drawn has blank rows under it: Cursor Agent draws from the TOP of the
/// pane while its chat is new (14 of 34 rows in a real capture) and OpenCode's home screen stands its prompt in the middle, so the rows to look in are counted from the last drawn one.
fn drawn_rows(screen: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = screen.lines().collect();
    while rows.last().is_some_and(|row| row.trim().is_empty()) {
        rows.pop();
    }
    rows
}

/// The mode that the foot of Cursor Agent's screen shows, in the words of the chat's store (`plan`, `debug`, `search`; `thread_mode` turns them into the Thread's). The screen's own
/// words are the only trace of a mode that was chosen before the first message: Shift+Tab writes it to the chat's store, but the store is made BY that message, so a screen that has
/// sent nothing has no file that says it (a real v2026.11.05, 2026-11-10). The line is `Plan (shift+tab to cycle)`, `Debug (...)` or `Ask (...)`, over the model's line, within the
/// last `FOOT_ROWS` rows drawn; the agent's own mode has none, and so none is a screen that shows no mode. The words anywhere higher (a Thread's text that quotes them) are not read.
pub(super) fn mode_on_footer(screen: &str) -> Option<&'static str> {
    let rows = drawn_rows(screen);
    rows[rows.len().saturating_sub(FOOT_ROWS)..].iter().rev().find_map(|row| {
        let row = row.trim_start();
        if !row.contains(CYCLE_HINT) {
            return None;
        }
        [("Plan", "plan"), ("Debug", "debug"), ("Ask", "search")].into_iter().find_map(|(name, word)| {
            let rest = row.strip_prefix(name)?;
            rest.chars().next().is_none_or(|next| !next.is_alphanumeric()).then_some(word)
        })
    })
}

/// The agent of OpenCode's prompt box, `┃  Plan · glm-5.3-flash router`, as one word: what stands between the bar and the ` · ` after it.
fn agent_on_prompt_row(row: &str) -> Option<&str> {
    let rest = row.trim_start().strip_prefix('┃')?;
    let (word, _) = rest.trim_start().split_once(" · ")?;
    (!word.is_empty() && !word.contains(char::is_whitespace)).then_some(word)
}

/// The agent (`build`, `plan`) that OpenCode's prompt box shows, for a session that is not in its database yet: a Tab on the screen changes the agent in the program's memory, and the
/// database has the session only after the first message (a real 1.19.0, 2026-11-10), so the box's own words are the only trace. The box's last line is `Build · model provider` (and
/// ` · variant`), over a bar of `▀` and the row of hints `tab agents  ctrl+p commands`; the box stands in the middle of the pane while the screen is new and at its foot once a turn runs,
/// so the whole drawn screen is looked at and it is the hints within `HINTS_WITHIN` rows under a line that make it the box. The last such line decides. A person's own agent (any word
/// but `Build` and `Plan`) is not guessed, and a screen with no such box shows no agent.
pub(super) fn mode_on_opencode_footer(screen: &str) -> Option<&'static str> {
    let rows = drawn_rows(screen);
    let agent = rows.iter().enumerate().rev().find_map(|(at, row)| {
        let agent = agent_on_prompt_row(row)?;
        rows[at + 1..].iter().take(HINTS_WITHIN).any(|below| below.contains(OPENCODE_HINTS)).then_some(agent)
    })?;
    match agent {
        "Build" => Some("build"),
        "Plan" => Some("plan"),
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
