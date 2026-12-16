//! The library's servers, given to the agents: an entry in the agent's own list of MCP servers, in the shape that
//! agent reads.
//!
//! `mcp_setup` puts one server in, Cursio's own, and is left as it is. This puts in any server of the library, and
//! what makes that safe is a ledger (`installed.toml` in the library): for each file of an agent it says whether
//! the file was there before, a fingerprint of that file as Cursio left it, and for each entry Cursio put in, a
//! fingerprint of the entry. So Cursio can tell what is its own (an entry that is as it left it), say "different"
//! of one that has been changed or that it never put there, and never touch either. The entries carry no marker
//! of their own because the agents' schemas are not ours to add keys to.
//!
//! The first change to a file that is there keeps it beside itself (`.cursio-backup`, the name the hooks and `mcp` use); a file that
//! Cursio made has no copy, then or later. Taking
//! the last of Cursio's entries out of a file that has not been touched since puts the file back from that copy,
//! byte for byte (and takes away a file that Cursio made); a file that has been touched since only has the entries
//! taken out. A file that cannot be written without losing something (JSON with comments in it, which would be
//! lost; YAML, which no agent here uses) is left as it is and the entry is shown to be put in by hand.
//!
//! Secrets: the values of `env` and `headers` are in the agent's file and in the library's `mcp.toml`, which are the
//! two places they have to be. Nowhere else: not the ledger (fingerprints only), not a dry run or a log (masked).

use std::collections::BTreeMap;
use std::io::Write as _;
use crate::os_fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::install::{backup_path, shown};
use crate::library::{Agent, Folders, Library, Line, MASK, Server, State, write_atomic};
use crate::mcp_setup::parse_lenient;
use crate::sha256;
use crate::vendors::{McpConfigShape, McpSwitch, VendorSpec};

/// The most of an agent's file that is read: Claude Code's `~/.claude.json` carries a person's whole history and is
/// big, but not this big.
const MOST: u64 = 64 * 1024 * 1024;

// ---- the shape each agent reads ------------------------------------------------------------

/// The key under which the agent lists its servers.
pub fn list_key(agent: Agent) -> &'static str {
    agent.spec().mcp_top_key()
}

// ---- an agent that runs now ---------------------------------------------------------------------

/// The agents that a pane of the session server has running in it (b4281): a pane whose program has not ended, and in which the agent called itself by a name that a card knows or
/// the program is one of a card's binaries. Each agent once, in the order of the panes; an agent that the Library writes no list for is left out.
pub fn running_in(panes: &[crate::wire::PaneInfo]) -> Vec<Agent> {
    let mut agents: Vec<Agent> = Vec::new();
    for pane in panes.iter().filter(|pane| pane.exited.is_none()) {
        let said = pane.status.as_ref().and_then(|status| status.agent.as_deref()).and_then(crate::vendors::by_name);
        let found = said.or_else(|| crate::vendors::by_binary(&pane.process));
        if let Some(agent) = found.and_then(|vendor| Agent::try_from(vendor).ok())
            && !agents.contains(&agent)
        {
            agents.push(agent);
        }
    }
    agents
}

/// The quiet line after servers were put in the list of `agent`, which is running (b4281): an agent reads its list when it starts, so what was written counts from its next session, and the
/// line says so in the agent's own name and the word that it has for its list (`list_key`), in the voice of the line that follows a plugin (`plugins::put`).
pub fn start_line(agent: Agent) -> Line {
    Line::said(format!("({} is running: it reads its `{}` when it starts, so this counts from its next session)", agent.title(), list_key(agent)))
}

#[cfg(test)]
std::thread_local! {
    /// The agents that a test says run now (none: none does). The session server of the person who runs the tests is never asked from one.
    static RUNNING_IN_TEST: std::cell::RefCell<Vec<Agent>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs `body` with `agents` saying they run, on this test thread alone, and puts back what was said before when it ends, also when it panics.
#[cfg(test)]
pub(crate) fn as_running<R>(agents: &[Agent], body: impl FnOnce() -> R) -> R {
    struct Put(Vec<Agent>);
    impl Drop for Put {
        fn drop(&mut self) {
            let before = std::mem::take(&mut self.0);
            RUNNING_IN_TEST.with(|slot| *slot.borrow_mut() = before);
        }
    }
    let _put = Put(RUNNING_IN_TEST.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), agents.to_vec())));
    body()
}

/// The agents that run now, as this computer's session server says them. None where no server answers: what is not known is not said.
pub fn agents_running() -> Vec<Agent> {
    #[cfg(test)]
    {
        RUNNING_IN_TEST.with(|slot| slot.borrow().clone())
    }
    #[cfg(not(test))]
    {
        crate::control::connect_to(None, false).and_then(|mut line| crate::control::panes_of(&mut line)).map(|panes| running_in(&panes)).unwrap_or_default()
    }
}

/// How the agent's file is written, or why the library does not read or write it. A card that names a file and no shape (an agent whose file was seen and no reader of it was built) is
/// never taken for JSON under `mcpServers`: its file would be called unreadable, or worse, written again as JSON. A file of YAML (Hermes) is not the library's to write: Cursio's own entry in it is
/// `mcp_setup`'s, one block of lines, and the names in it are read by `customize`.
fn shape_of(spec: &VendorSpec) -> Result<McpConfigShape, String> {
    match spec.mcp_shape {
        Some(McpConfigShape::YamlMcpServers) => Err("keeps its servers in YAML, which the library does not read or write".to_string()),
        Some(shape) => Ok(shape),
        None => Err("has no file of servers that Cursio knows how to read".to_string()),
    }
}

/// What the agent is given for a server: the entry as that agent writes it. Claude Code and omp say `type`; Gemini
/// CLI calls the address of a server it reaches `httpUrl`; OpenCode puts the program and its args in one list and
/// calls the environment `environment`; Codex writes its list in TOML and calls the headers `http_headers`; Cursor
/// and pi take a `command` and `args`, or a `url`; Grok's TOML is Codex's with `headers` for the headers and an `enabled = true` in every entry.
pub fn entry_for(agent: Agent, server: &Server) -> Value {
    entry_of(agent.spec(), server)
}

/// `entry_for` for a card: what it writes depends on the card's facts only, so a card that is no `Agent` of the Library yet can be asked what it would be given.
fn entry_of(spec: &VendorSpec, server: &Server) -> Value {
    // The style of the entry alone: no file is read or written by this, and what may be (`shape_of`) is asked before one is.
    let shape = spec.mcp_shape.unwrap_or(McpConfigShape::StandardMcpServers { top_key: "mcpServers" });
    let strings = |map: &BTreeMap<String, String>| -> Value {
        Value::Object(map.iter().map(|(key, value)| (key.clone(), Value::String(value.clone()))).collect())
    };
    let mut entry = Map::new();
    if server.url.is_empty() {
        if shape == McpConfigShape::OpenCodeMcp {
            let mut command = vec![json!(server.command)];
            command.extend(server.args.iter().map(|arg| json!(arg)));
            entry.insert("type".into(), json!("local"));
            entry.insert("command".into(), Value::Array(command));
            entry.insert("enabled".into(), json!(true));
        } else {
            if spec.mcp_entry_has_type {
                entry.insert("type".into(), json!("stdio"));
            }
            entry.insert("command".into(), json!(server.command));
            entry.insert("args".into(), json!(server.args));
        }
        if !server.env.is_empty() {
            let key = if shape == McpConfigShape::OpenCodeMcp { "environment" } else { "env" };
            entry.insert(key.into(), strings(&server.env));
        }
    } else {
        if shape == McpConfigShape::OpenCodeMcp {
            entry.insert("type".into(), json!("remote"));
            entry.insert(spec.mcp_remote_url_key.into(), json!(server.url));
            entry.insert("enabled".into(), json!(true));
        } else {
            if spec.mcp_entry_has_type {
                entry.insert("type".into(), json!("http"));
            }
            entry.insert(spec.mcp_remote_url_key.into(), json!(server.url));
        }
        if !server.headers.is_empty() {
            entry.insert(spec.mcp_headers_key().into(), strings(&server.headers));
        }
    }
    // The card says whether a new entry carries `enabled = true` of its own (`grok mcp add` writes it), so a server the Library gives is switched on in the file as well as by default.
    if spec.mcp_entry_enabled() {
        entry.insert("enabled".into(), json!(true));
    }
    Value::Object(entry)
}

/// An entry with its empty lists and tables left out: `args = []` and no `args` are the same entry.
fn normal(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(_, inner)| !matches!(inner, Value::Array(items) if items.is_empty()))
                .filter(|(_, inner)| !matches!(inner, Value::Object(items) if items.is_empty()))
                .map(|(key, inner)| (key.clone(), normal(inner)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The same value written the same way whatever the order of its keys was.
fn canonical(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let inner: Vec<String> =
                keys.into_iter().map(|key| format!("{}:{}", Value::String(key.clone()), canonical(&map[key]))).collect();
            format!("{{{}}}", inner.join(","))
        }
        Value::Array(items) => format!("[{}]", items.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

/// A fingerprint of an entry: what the ledger keeps in the place of the entry, which may hold a token.
fn digest_of(entry: &Value) -> String {
    sha256::hex(canonical(&normal(entry)).as_bytes())
}

fn digest_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

/// An entry with what is secret in it taken out: the values of the environment and of the headers, and what stands in the arguments of the program (a flag's value, an address with a
/// login) and in the address, whatever the key of each is in the file of the agent (`command` is a list for one and a word for another).
pub fn masked_entry(entry: &Value) -> Value {
    match entry {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, inner)| match (key.as_str(), inner) {
                    ("env" | "environment" | "headers" | "http_headers", Value::Object(secret)) => {
                        (key.clone(), Value::Object(secret.keys().map(|name| (name.clone(), json!(MASK))).collect()))
                    }
                    (_, Value::Array(words)) if words.iter().all(Value::is_string) => {
                        let words: Vec<String> = words.iter().filter_map(|word| word.as_str().map(str::to_string)).collect();
                        (key.clone(), json!(crate::library::shown_args(&words)))
                    }
                    (_, Value::String(text)) => (key.clone(), json!(crate::report::redact(text))),
                    _ => (key.clone(), inner.clone()),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

// ---- reading and writing an agent's file -------------------------------------------------------

/// What an agent's file lists, as JSON, by name. Nothing for a file that is not there or is empty.
pub fn read_entries(agent: Agent, text: Option<&str>) -> Result<Vec<(String, Value)>, String> {
    read_entries_of(agent.spec(), text)
}

/// `read_entries` for a card: the switch of a server (`switch_server`) is for every agent whose file has a flag, and not only for the agents that the library gives things to.
fn read_entries_of(spec: &VendorSpec, text: Option<&str>) -> Result<Vec<(String, Value)>, String> {
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else { return Ok(Vec::new()) };
    let shape = shape_of(spec)?;
    let key = shape.top_key();
    if shape == McpConfigShape::CodexToml {
        let table: toml::Table = toml::from_str(text).map_err(|error| format!("is not valid TOML ({})", error.message()))?;
        return match table.get(key) {
            None => Ok(Vec::new()),
            Some(toml::Value::Table(servers)) => Ok(servers
                .iter()
                .map(|(name, entry)| (name.clone(), serde_json::to_value(entry).unwrap_or(Value::Null)))
                .collect()),
            Some(_) => Err(format!("has an `{key}` that is not a table")),
        };
    }
    let (root, _) = parse_lenient(text).map_err(|error| format!("is not valid JSON ({})", crate::io_words::json_place(&error)))?;
    let Some(object) = root.as_object() else { return Err("is not a JSON object".to_string()) };
    match object.get(key) {
        None => Ok(Vec::new()),
        Some(Value::Object(servers)) => Ok(servers.iter().map(|(name, entry)| (name.clone(), entry.clone())).collect()),
        Some(_) => Err(format!("has a `{key}` that is not an object")),
    }
}

/// One change to an agent's list.
enum Change {
    Put(String, Value),
    Take(String),
    /// The server `name` of the list, on or off, by the flag the agent's file has for it (`VendorSpec::mcp_switch`) and by nothing else in the entry.
    Flag(String, bool),
}

fn json_to_toml(value: &Value) -> toml_edit::Value {
    match value {
        Value::String(text) => toml_edit::Value::from(text.as_str()),
        Value::Bool(flag) => toml_edit::Value::from(*flag),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => toml_edit::Value::from(whole),
            None => toml_edit::Value::from(number.as_f64().unwrap_or(0.0)),
        },
        Value::Array(items) => {
            let mut array = toml_edit::Array::new();
            for item in items {
                array.push(json_to_toml(item));
            }
            toml_edit::Value::Array(array)
        }
        Value::Object(map) => {
            let mut table = toml_edit::InlineTable::new();
            for (key, inner) in map {
                table.insert(key, json_to_toml(inner));
            }
            toml_edit::Value::InlineTable(table)
        }
        Value::Null => toml_edit::Value::from(""),
    }
}

/// What the agent's file would say with the changes made. Everything of the file that is not in the list of
/// servers is kept as it was (Codex's file is edited in place, comments and all; JSON is written again whole, with
/// its keys in the order they had, which is why a file with comments in it is refused rather than spoiled).
fn edit_text(spec: &VendorSpec, before: Option<&str>, changes: &[Change]) -> Result<String, String> {
    let before = before.filter(|text| !text.trim().is_empty());
    let shape = shape_of(spec)?;
    let key = shape.top_key();
    if shape == McpConfigShape::CodexToml {
        // A file that was saved with CRLF at every line end has them still (`toml_edit` prints every line end as LF).
        let unlist = spec.mcp_entry_enabled();
        let switch = spec.mcp_switch();
        return match before {
            Some(text) => crate::atomic_file::edit_keeping_line_ends(text, |lf| codex_text(key, Some(lf), changes, unlist, switch)),
            None => codex_text(key, None, changes, unlist, switch),
        };
    }
    let mut root: Value = match before {
        None => json!({}),
        Some(text) => match parse_lenient(text) {
            Ok((root, false)) => root,
            Ok((_, true)) => {
                return Err("has comments in it, or a comma after its last item, which Cursio would lose by writing the file again: \
                     put the entry in by hand, or leave it out"
                    .to_string());
            }
            Err(error) => return Err(format!("is not valid JSON ({})", crate::io_words::json_place(&error))),
        },
    };
    let Some(object) = root.as_object_mut() else { return Err("is not a JSON object".to_string()) };
    for change in changes {
        match change {
            Change::Put(name, entry) => {
                let servers = object.entry(key).or_insert_with(|| json!({}));
                let Some(servers) = servers.as_object_mut() else { return Err(format!("has a `{key}` that is not an object")) };
                servers.insert(name.clone(), entry.clone());
            }
            Change::Take(name) => {
                if let Some(servers) = object.get_mut(key).and_then(Value::as_object_mut) {
                    servers.shift_remove(name);
                }
            }
            Change::Flag(name, on) => {
                let (flag, value) = match spec.mcp_switch() {
                    McpSwitch::None => return Err("has no flag for a server that Cursio writes".to_string()),
                    McpSwitch::Disabled => ("disabled", !*on),
                    McpSwitch::Enabled | McpSwitch::EnabledAndListed => ("enabled", *on),
                };
                let Some(entry) = object.get_mut(key).and_then(Value::as_object_mut).and_then(|servers| servers.get_mut(name.as_str())) else {
                    return Err(format!("has no server called \"{name}\" under `{key}`"));
                };
                let Some(entry) = entry.as_object_mut() else { return Err(format!("has a server \"{name}\" that is not an object")) };
                entry.insert(flag.to_string(), Value::Bool(value));
            }
        }
    }
    let mut text = serde_json::to_string_pretty(&root).map_err(|error| format!("cannot be written ({error})"))?;
    text.push('\n');
    Ok(text)
}

/// Codex's file with the changes made, in place: what is not in the list of servers, the person's comments with it, is as it was. With `unlist` (an agent that keeps a list of the servers it
/// leaves off, `off_list`) a server that is put is taken out of that list too: the entry says it is on, and the list is what the agent goes by.
fn codex_text(key: &str, before: Option<&str>, changes: &[Change], unlist: bool, switch: McpSwitch) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = match before {
        None => toml_edit::DocumentMut::new(),
        Some(text) => text.parse().map_err(|error: toml_edit::TomlError| format!("is not valid TOML ({})", error.message()))?,
    };
    for change in changes {
        match change {
            Change::Put(name, entry) => {
                let servers = doc.entry(key).or_insert_with(|| {
                    let mut table = toml_edit::Table::new();
                    table.set_implicit(true);
                    toml_edit::Item::Table(table)
                });
                let Some(servers) = servers.as_table_mut() else {
                    return Err(format!("has an `{key}` that is not a table"));
                };
                let mut table = toml_edit::Table::new();
                if let Some(map) = entry.as_object() {
                    for (k, inner) in map {
                        table.insert(k, toml_edit::Item::Value(json_to_toml(inner)));
                    }
                }
                servers.insert(name, toml_edit::Item::Table(table));
                if unlist && let Some(off) = doc.get_mut(OFF_LIST).and_then(|item| item.as_array_mut()) {
                    off.retain(|listed| listed.as_str() != Some(name.as_str()));
                }
            }
            Change::Take(name) => {
                if let Some(servers) = doc.get_mut(key).and_then(|item| item.as_table_mut()) {
                    servers.remove(name);
                }
            }
            Change::Flag(name, on) => {
                if switch == McpSwitch::None || switch == McpSwitch::Disabled {
                    return Err("has no flag for a server that Cursio writes".to_string());
                }
                let Some(entry) = doc.get_mut(key).and_then(|item| item.as_table_like_mut()).and_then(|servers| servers.get_mut(name.as_str())) else {
                    return Err(format!("has no server called \"{name}\" under `{key}`"));
                };
                let Some(entry) = entry.as_table_like_mut() else { return Err(format!("has a server \"{name}\" that is not a table")) };
                put_flag(entry, "enabled", *on);
                if switch == McpSwitch::EnabledAndListed {
                    list_flag(&mut doc, name, *on)?;
                }
            }
        }
    }
    Ok(doc.to_string())
}

/// `flag = on` in a table of the file: the value that is there is set in its place, so that the comment above the key and the one at the end of its line stay, and a key that is not there goes at the end of the table.
fn put_flag(table: &mut dyn toml_edit::TableLike, flag: &str, on: bool) {
    if let Some(old) = table.get_mut(flag).and_then(toml_edit::Item::as_value_mut) {
        let decor = old.decor().clone();
        *old = toml_edit::Value::from(on);
        *old.decor_mut() = decor;
        return;
    }
    table.insert(flag, toml_edit::value(on));
}

/// The name in the list at the top of Grok's file of the servers it leaves off (`OFF_LIST`): put there when the server goes off, taken out when it goes on. A file with no list gets one when it is needed.
fn list_flag(doc: &mut toml_edit::DocumentMut, name: &str, on: bool) -> Result<(), String> {
    if on {
        if let Some(listed) = doc.get_mut(OFF_LIST) {
            let Some(listed) = listed.as_array_mut() else { return Err(format!("has a `{OFF_LIST}` that is not a list")) };
            listed.retain(|one| one.as_str() != Some(name));
        }
        return Ok(());
    }
    if doc.get(OFF_LIST).is_none() {
        doc.insert(OFF_LIST, toml_edit::value(toml_edit::Array::new()));
    }
    let Some(listed) = doc.get_mut(OFF_LIST).and_then(|item| item.as_array_mut()) else { return Err(format!("has a `{OFF_LIST}` that is not a list")) };
    if !listed.iter().any(|one| one.as_str() == Some(name)) {
        listed.push(name);
    }
    Ok(())
}

/// How many more times a file that reads empty is looked at, and how long is waited before each look. An agent that writes its file in place (Claude Code's `~/.claude.json`) leaves it empty for a
/// moment between emptying it and writing the new text, and a file read in that moment is taken for none, so that the list of servers would be written over what the agent is about to put there.
const EMPTY_LOOKS: usize = 3;
const EMPTY_WAIT: std::time::Duration = std::time::Duration::from_millis(120);

/// What an agent's file says (nothing when there is none). An error goes on after the name of the file. A file that reads empty is read again a few times before it is believed to be empty.
fn read_agent_file(path: &Path) -> Result<Option<String>, String> {
    read_agent_file_pausing(path, &mut || std::thread::sleep(EMPTY_WAIT))
}

/// `read_agent_file`, with what is done between two looks at a file that reads empty handed in (the wait, and in a test the agent's write).
fn read_agent_file_pausing(path: &Path, pause: &mut dyn FnMut()) -> Result<Option<String>, String> {
    let mut looked_again = 0;
    loop {
        let text = read_agent_file_once(path)?;
        let empty = text.as_deref().is_some_and(|text| text.trim().is_empty());
        if !empty || looked_again == EMPTY_LOOKS {
            return Ok(text);
        }
        looked_again += 1;
        pause();
    }
}

fn read_agent_file_once(path: &Path) -> Result<Option<String>, String> {
    match std::fs::metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot be read ({})", crate::io_words::why_at(path, &error))),
        Ok(meta) if meta.len() > MOST => return Err(format!("is bigger than {} MB: left alone", MOST >> 20)),
        Ok(_) => {}
    }
    crate::os_fs::read_their_text(path).map(Some).map_err(|error| format!("cannot be read ({})", crate::io_words::why_at(path, &error)))
}

fn resolved(path: &Path) -> PathBuf {
    crate::os_fs::canonical(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Writes `bytes` over `target` whole or not at all, with `mode` from its first byte. `as_read` is asked once more, last, with the new file on the disk and before it takes the old one's place:
/// whether the file is still as it was read here. The agent that saves its own list while a big file is staged, and a copy and the ledger are written, is then not written over (nothing is
/// written, and the person says it again); what is between that look and the rename is no more than the two calls.
fn replace_file(target: &Path, bytes: &[u8], mode: u32, as_read: &dyn Fn() -> bool) -> Result<(), String> {
    let io = |error: std::io::Error| format!("cannot write {}: {}", shown(target), crate::io_words::why_at(target, &error));
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    // A name of its own for each write (`atomic_file::staging_beside`), as `install::rewrite_with` has: one name for every writer of a file lets
    // a writer that goes on with no turn take another's new file away or put it in place.
    crate::atomic_file::clean_after_crashes(target);
    let staging = crate::atomic_file::staging_beside(target);
    let _ = std::fs::remove_file(&staging);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&staging)
        .and_then(|mut file| file.write_all(bytes).and_then(|_| file.sync_all()))
        .and_then(|_| crate::os_fs::set_mode(&staging, mode));
    // A program that holds the new file (a virus scanner on Windows) keeps it from being taken away: `take_away` asks for it again at the next write.
    if let Err(error) = written {
        crate::atomic_file::take_away(&staging);
        return Err(io(error));
    }
    if !as_read() {
        crate::atomic_file::take_away(&staging);
        return Err(format!("{} changed while it was being written: nothing was written, try again", shown(target)));
    }
    if let Err(error) = crate::os_fs::rename_over(&staging, target) {
        crate::atomic_file::take_away(&staging);
        return Err(io(error));
    }
    Ok(())
}

// ---- the ledger ------------------------------------------------------------------------------

/// What Cursio has put into agents' files, and what those files were: the only thing that says what is its own.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Ledger {
    #[serde(default, rename = "file")]
    files: Vec<FileRec>,
    #[serde(default, rename = "entry")]
    entries: Vec<EntryRec>,
}

#[derive(Clone, Serialize, Deserialize)]
struct FileRec {
    path: String,
    /// Whether the file was there before Cursio first changed it.
    existed: bool,
    /// A fingerprint of the file as it was then (when it was there).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    original: String,
    /// Whether the copy beside it was made by Cursio for this (and so is Cursio's to take away).
    #[serde(default)]
    backup_ours: bool,
    /// A fingerprint of the file as Cursio last left it.
    wrote: String,
    /// Whether someone else changed the file after Cursio wrote it, and Cursio then wrote it again over that: the
    /// copy of the file as it was is then not the baseline any more, and it is never put back.
    #[serde(default)]
    diverged: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct EntryRec {
    file: String,
    server: String,
    /// A fingerprint of the entry as Cursio put it.
    digest: String,
}

impl Ledger {
    fn owned(&self, file: &str, server: &str) -> Option<&EntryRec> {
        self.entries.iter().find(|rec| rec.file == file && rec.server == server)
    }
}

fn load_ledger(library: &Library) -> Result<Ledger, String> {
    let path = library.ledger_file();
    match std::fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).map_err(|error| {
            format!(
                "{} is not valid ({}): Cursio will not guess what it put where, so nothing was changed",
                shown(&path),
                error.message()
            )
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Ledger::default()),
        Err(error) => Err(crate::io_words::cannot("read", shown(&path), &error)),
    }
}

fn save_ledger(library: &Library, ledger: &Ledger) -> Result<(), String> {
    let path = library.ledger_file();
    if ledger.files.is_empty() && ledger.entries.is_empty() {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(crate::io_words::cannot("take away", shown(&path), &error)),
        };
    }
    let text = toml::to_string(ledger).map_err(|error| format!("cannot write the ledger: {error}"))?;
    let text = format!("# What Cursio has put into the agents' own files, and fingerprints of it. Cursio's own: do not edit.\n{text}");
    write_atomic(&path, text.as_bytes(), true)
}

// ---- what would be done ------------------------------------------------------------------------

/// What would be done to one server in one agent's list.
pub enum Act {
    /// Put the entry in: new, or Cursio's own, brought up to what the library has now.
    Put { server: String, entry: Value, update: bool },
    /// Take Cursio's own entry out.
    Take { server: String },
    Keep { server: String, why: String },
    Refuse { server: String, why: String },
}

enum After {
    Nothing,
    /// The file as it would be written.
    Write(String),
    /// The file as it was before Cursio first changed it, put back.
    Restore,
}

/// What would be done for one agent. It holds the file as it was read, and a write is refused if the file has
/// changed since (a window that is open on a plan for a minute must not write over what someone did in the
/// meantime). It does not derive `Debug`: it holds the entries, secrets and all.
pub struct Plan {
    pub agent: Agent,
    pub file: PathBuf,
    pub acts: Vec<Act>,
    /// Why there is nothing to do for the agent: it is not here.
    pub note: Option<String>,
    /// Why it cannot be done: the file cannot be read, or cannot be written without spoiling it.
    pub problem: Option<String>,
    after: After,
    before: Option<String>,
    /// Whether this write is the first to a file that is there: the copy kept beside it is made now.
    first: bool,
    /// Whether the file is one that Cursio made, which a restore takes away.
    unmade: bool,
    key: String,
    backup: PathBuf,
    ledger: PathBuf,
}

impl Plan {
    /// Whether anything would change.
    pub fn changes(&self) -> bool {
        self.problem.is_none() && !matches!(self.after, After::Nothing)
    }

    /// The files a dry run says it would write, make or take away: the agent's file, the copy kept beside it the
    /// first time (and taken away when the file is put back from it), and the ledger.
    pub fn touches(&self) -> Vec<PathBuf> {
        if !self.changes() {
            return Vec::new();
        }
        let mut out = vec![self.file.clone()];
        if self.first || (matches!(self.after, After::Restore) && !self.unmade) {
            out.push(self.backup.clone());
        }
        out.push(self.ledger.clone());
        out
    }

    /// The dry run: what would be done, line by line, with nothing secret in it. `past` says it as done.
    pub fn text(&self, past: bool) -> Vec<Line> {
        let title = self.agent.title();
        if let Some(note) = &self.note {
            return vec![Line::said(format!("{title}: {note}"))];
        }
        let (put, took, restored) = if past {
            ("put", "took", "put back")
        } else {
            ("would put", "would take", "would put back")
        };
        let mut out = Vec::new();
        let file = shown(&self.file);
        let key = list_key(self.agent);
        if let Some(problem) = &self.problem {
            out.push(Line::failed(format!("{title}: {file} {problem}")));
            for act in &self.acts {
                if let Act::Put { server, entry, .. } = act {
                    out.push(Line::said(format!("{title}: the entry for \"{server}\", to put under `{key}` by hand: {}", masked_entry(entry))));
                }
            }
            return out;
        }
        for act in &self.acts {
            out.push(match act {
                Act::Put { server, entry, update } => Line::said(format!(
                    "{title}: {put} \"{server}\" {} {file} under `{key}`: {}",
                    if *update { "again in" } else { "in" },
                    masked_entry(entry)
                )),
                Act::Take { server } => Line::said(format!("{title}: {took} \"{server}\" out of {file}")),
                Act::Keep { server, why } => Line::said(format!("{title}: \"{server}\": {why}")),
                Act::Refuse { server, why } => Line::failed(format!("{title}: \"{server}\": {why}")),
            });
        }
        match &self.after {
            After::Write(_) if self.before.is_none() => {
                out.push(Line::said(format!("{title}: {file} {} a new file", if past { "is" } else { "would be" })))
            }
            After::Write(_) if self.first => out.push(Line::said(format!(
                "{title}: {file} as it {} is kept in {}",
                if past { "was" } else { "is now" },
                shown(&self.backup)
            ))),
            After::Restore if self.unmade => {
                out.push(Line::said(format!("{title}: {} {file}, which Cursio made", if past { "took away" } else { "would take away" })))
            }
            After::Restore => out.push(Line::said(format!("{title}: {restored} {file} as it was before Cursio changed it"))),
            _ => {}
        }
        out
    }
}

/// The agent's file as a plan reads it, and what the ledger says about it.
struct Reading {
    text: Option<String>,
    have: BTreeMap<String, Value>,
    /// The servers that the agent has been told to leave off (`off_list`).
    off: Vec<String>,
}

fn read_list(agent: Agent, file: &Path) -> Result<Reading, String> {
    let text = read_agent_file(file)?;
    let entries = read_entries(agent, text.as_deref())?;
    let off = off_list(agent, text.as_deref());
    Ok(Reading { text, have: entries.into_iter().collect(), off })
}

/// The list at the top of Grok's file that `grok mcp disable NAME` puts the name in (and `enabled = false` in the table of the server): the agent leaves a server whose name is in it off, whatever
/// the `enabled` of its table says, so a table that says `enabled = true` does not switch it on again (b4019).
const OFF_LIST: &str = "disabled_mcp_servers";

/// The names that the file lists among the servers the agent leaves off: only the file of an agent whose entries say `enabled` of their own (`VendorSpec::mcp_entry_enabled`) has such a list.
fn off_list(agent: Agent, text: Option<&str>) -> Vec<String> {
    let Some(text) = text.filter(|_| agent.spec().mcp_entry_enabled()) else { return Vec::new() };
    let Ok(table) = toml::from_str::<toml::Table>(text) else { return Vec::new() };
    table.get(OFF_LIST).and_then(toml::Value::as_array).map(|names| names.iter().filter_map(|name| name.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Whether the agent has the server `name` switched off, by the flag that its file has for it (`VendorSpec::mcp_switch`): `enabled = false` in its table, or `disabled = true`, or, where the agent keeps a list of the servers
/// it leaves off, its name in that list (`off_list`).
fn switched_off(agent: Agent, now: Option<&Value>, off: &[String], name: &str) -> bool {
    now.is_some_and(|now| ServerSwitch::of(agent.spec(), now, name, off) == ServerSwitch::Off)
}

/// The entry with `enabled = true` in it: what a server that was switched off was before it was.
fn switched_on(entry: &Value) -> Value {
    let mut entry = entry.clone();
    if let Some(map) = entry.as_object_mut() {
        map.insert("enabled".to_string(), Value::Bool(true));
    }
    entry
}

/// What would be done to give the servers `names` of the library to the agent, or (with `remove`) to take them out
/// of what it lists. An `Err` is a problem with the library or the ledger, which stops everything; one with the
/// agent's file is in the plan.
pub fn servers_plan(library: &Library, folders: &Folders, agent: Agent, names: &[String], remove: bool) -> Result<Plan, String> {
    let file = folders.mcp_file(agent);
    let key = file.display().to_string();
    let mut plan = Plan {
        agent,
        file: file.clone(),
        acts: Vec::new(),
        note: None,
        problem: None,
        after: After::Nothing,
        before: None,
        first: false,
        unmade: false,
        key: key.clone(),
        backup: backup_path(&resolved(&file)),
        ledger: library.ledger_file(),
    };
    if agent.spec().mcp_config_rel.is_none() {
        plan.note = Some("has no MCP server list that Cursio knows".to_string());
        return Ok(plan);
    }
    if !folders.here(agent) {
        plan.note = Some(format!("not here: it has no folder at {}", shown(folders.folder(agent))));
        return Ok(plan);
    }
    let ledger = load_ledger(library)?;
    let all = if remove { Vec::new() } else { library.servers()? };
    let reading = match read_list(agent, &file) {
        Ok(reading) => reading,
        Err(why) => {
            plan.problem = Some(why);
            return Ok(plan);
        }
    };
    plan.before = reading.text.clone();
    let mut seen: Vec<&String> = Vec::new();
    for name in names {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let server = name.clone();
        let current = reading.have.get(name.as_str());
        let owned = ledger.owned(&key, name);
        let act = if remove {
            match (current, owned) {
                (None, _) => Act::Keep { server, why: "is not there".to_string() },
                (Some(now), Some(rec)) if digest_of(now) == rec.digest => Act::Take { server },
                (Some(_), Some(_)) => Act::Refuse { server, why: "has been changed since Cursio put it there: left alone".to_string() },
                (Some(_), None) => Act::Refuse { server, why: "is not one that Cursio put there: left alone".to_string() },
            }
        } else {
            match all.iter().find(|candidate| candidate.name == *name) {
                None => Act::Refuse { server, why: "there is no server of that name in the library".to_string() },
                Some(found) if !found.enabled => Act::Refuse { server, why: "is off in the library, and so is given to no agent".to_string() },
                Some(found) => {
                    let wanted = entry_for(agent, found);
                    // A server of Cursio's that the agent was told to leave off (`grok mcp disable`) is Cursio's still, and giving it again is what switches it on: the entry is put back as the
                    // Library has it, and the name goes out of the agent's list of the servers it leaves off (`codex_text`).
                    let off = owned.is_some() && switched_off(agent, current, &reading.off, name);
                    match (current, owned) {
                        (None, _) => Act::Put { server, entry: wanted, update: false },
                        (Some(now), _) if !off && digest_of(now) == digest_of(&wanted) => Act::Keep { server, why: "is already there".to_string() },
                        (Some(now), Some(rec)) if digest_of(now) == rec.digest || (off && digest_of(&switched_on(now)) == rec.digest) => {
                            Act::Put { server, entry: wanted, update: true }
                        }
                        (Some(_), Some(_)) => {
                            Act::Refuse { server, why: "has been changed since Cursio put it there: left alone".to_string() }
                        }
                        (Some(_), None) => Act::Refuse { server, why: "the agent has a server of that name that is not the library's: left alone".to_string() },
                    }
                }
            }
        };
        plan.acts.push(act);
    }
    let changes: Vec<Change> = plan
        .acts
        .iter()
        .filter_map(|act| match act {
            Act::Put { server, entry, .. } => Some(Change::Put(server.clone(), entry.clone())),
            Act::Take { server } => Some(Change::Take(server.clone())),
            _ => None,
        })
        .collect();
    if changes.is_empty() {
        return Ok(plan);
    }
    let puts = changes.iter().any(|change| matches!(change, Change::Put(..)));
    let taking: Vec<&str> = changes.iter().filter_map(|change| if let Change::Take(name) = change { Some(name.as_str()) } else { None }).collect();
    let record = ledger.files.iter().find(|rec| rec.path == key);
    let ours_left = ledger.entries.iter().filter(|rec| rec.file == key && reading.have.contains_key(&rec.server) && !taking.contains(&rec.server.as_str())).count();
    // The file goes back to what it was only when nothing of Cursio's is left in it, and nothing but Cursio has
    // written it since Cursio first did.
    if !puts && ours_left == 0 {
        let untouched = |rec: &&FileRec| !rec.diverged && reading.text.as_deref().map(digest_text).as_deref() == Some(rec.wrote.as_str());
        if let Some(rec) = record.filter(untouched) {
            let copy_is_right = !rec.existed || std::fs::read(&plan.backup).is_ok_and(|bytes| sha256::hex(&bytes) == rec.original);
            if copy_is_right {
                plan.after = After::Restore;
                plan.unmade = !rec.existed;
                return Ok(plan);
            }
        }
    }
    plan.first = record.is_none() && reading.text.is_some() && !plan.backup.exists();
    match edit_text(agent.spec(), reading.text.as_deref(), &changes) {
        Ok(text) => plan.after = After::Write(text),
        Err(why) => plan.problem = Some(why),
    }
    Ok(plan)
}

/// Does what the plan says. The file is read again first: if it is not as the plan saw it, nothing is written.
pub fn apply(library: &Library, plan: &Plan) -> Vec<Line> {
    let title = plan.agent.title();
    if plan.note.is_some() || plan.problem.is_some() {
        return plan.text(false);
    }
    if matches!(plan.after, After::Nothing) {
        return plan.text(true);
    }
    match write_plan(library, plan) {
        Ok(()) => plan.text(true),
        Err(why) => vec![Line::failed(format!("{title}: {why}"))],
    }
}

fn write_plan(library: &Library, plan: &Plan) -> Result<(), String> {
    let target = resolved(&plan.file);
    // Two changes of one agent's file at the same moment take turns, as every other writer of an agent's file does (`install::hold`):
    // the turn is from the first read to the last write, so that the second finds the file as the first left it and says so below,
    // instead of writing over it, or meeting the staging file of the ledger or of the agent's file that the first is writing.
    let _held = crate::install::hold(&target);
    // The ledger is ONE file for the files of every agent, and the turn above is of the folder of one agent's file: changes of the
    // files of two agents at the same moment would each read the ledger as it was, and the one that wrote it second would take away
    // what the first put in it (an entry in an agent's file that Cursio never takes out again). Its read, its change and its write are a
    // turn of their own, taken after the agent file's and let go of before it, always in that order, so that none waits for another
    // that waits for it.
    let _ledger_turn = crate::install::hold(&library.ledger_file());
    let old = load_ledger(library)?;
    let mut ledger = old.clone();
    let now = read_agent_file(&target).map_err(|why| format!("{} {why}", shown(&plan.file)))?;
    let now_digest = now.as_deref().map(digest_text);
    if now_digest != plan.before.as_deref().map(digest_text) {
        return Err(format!("{} changed while it was being looked at: nothing was written, try again", shown(&plan.file)));
    }
    // What the file holds byte for byte is what the copy keeps and what the ledger fingerprints as "the file as it was", so that the file put back from it is all of it.
    let as_saved = now.as_deref().map(|text| bytes_as_saved(&target, text));
    let key = &plan.key;
    let record = old.files.iter().find(|rec| rec.path == *key).cloned();
    let touched: Vec<&str> = plan
        .acts
        .iter()
        .filter_map(|act| match act {
            Act::Put { server, .. } | Act::Take { server } => Some(server.as_str()),
            _ => None,
        })
        .collect();
    ledger.entries.retain(|rec| rec.file != *key || !touched.contains(&rec.server.as_str()));
    match &plan.after {
        After::Nothing => return Ok(()),
        After::Restore => {
            ledger.entries.retain(|rec| rec.file != *key);
            ledger.files.retain(|rec| rec.path != *key);
        }
        After::Write(text) => {
            for act in &plan.acts {
                if let Act::Put { server, entry, .. } = act {
                    ledger.entries.push(EntryRec { file: key.clone(), server: server.clone(), digest: digest_of(entry) });
                }
            }
            ledger.files.retain(|other| other.path != *key);
            // With none of Cursio's entries left in the file there is nothing to keep a record of.
            if ledger.entries.iter().any(|rec| rec.file == *key) {
                ledger.files.push(FileRec {
                    path: key.clone(),
                    existed: record.as_ref().map_or(plan.before.is_some(), |rec| rec.existed),
                    original: record
                        .as_ref()
                        .map_or_else(|| as_saved.as_deref().map(sha256::hex).unwrap_or_default(), |rec| rec.original.clone()),
                    backup_ours: record.as_ref().map_or(plan.first, |rec| rec.backup_ours),
                    wrote: digest_text(text),
                    diverged: record.as_ref().is_some_and(|rec| rec.diverged || now_digest.as_deref() != Some(rec.wrote.as_str())),
                });
            }
        }
    }
    // The ledger first: if the file then fails, the ledger is put back, and a crash in between only leaves a record
    // of something that is not there.
    save_ledger(library, &ledger)?;
    // The file as it was read above, asked again as the very last thing before the new one takes its place (`replace_file`).
    let as_read = || matches!(read_agent_file_once(&target), Ok(text) if text.as_deref() == now.as_deref());
    let done = match &plan.after {
        // Only the first change to a file that is there keeps a copy of it (`Plan::first`, which is what the dry run says): the text of a
        // file that Cursio made, or has changed before, is Cursio's own, and a copy of it is one that nothing names, reads or takes away.
        After::Write(text) => put_text(&target, text, &plan.backup, as_saved.as_deref().filter(|_| plan.first), &as_read),
        After::Restore => put_back(&target, &plan.backup, record.as_ref(), &as_read),
        After::Nothing => Ok(()),
    };
    if let Err(why) = done {
        let _ = save_ledger(library, &old);
        return Err(why);
    }
    Ok(())
}

/// The first change to a file keeps it beside itself; later ones leave that copy as it is. While a server of the library is in it,
/// the file may hold a token and is the person's alone. `before` is what the file holds now, byte for byte (`bytes_as_saved`), when this is the
/// first change to a file that is there (None when it is not there, or when Cursio made it or changed it before: that text is Cursio's own, and
/// there is no copy of it to keep), which `write_plan` has read under the turn and found as the plan saw it. The copy is made of those very bytes
/// (`atomic_file::keep_copy`: whole, with the mode of the file and on the disk before the file is replaced, because a copy that a
/// crash cut short would stand for the file for good, a copy that is there not being made again), which are the bytes that the ledger's
/// fingerprint of "the file as it was" was taken from, so that putting the file back from it finds the fingerprint right.
fn put_text(target: &Path, text: &str, backup: &Path, before: Option<&[u8]>, as_read: &dyn Fn() -> bool) -> Result<(), String> {
    let mut made_copy = false;
    if let Some(before) = before.filter(|_| !backup.exists()) {
        crate::atomic_file::keep_copy(target, backup, before)
            .map_err(|error| format!("cannot keep {} as it is: {}", shown(target), crate::io_words::why(&error)))?;
        made_copy = true;
    }
    let written = replace_file(target, text.as_bytes(), 0o600, as_read);
    // A file that is refused its new place (it is marked read only, or a program holds it, on Windows) is as it was and the change is not made: the copy that this call made
    // is the copy of a change that did not happen, and nothing names it, reads it or takes it away, so it is not left beside the file (a copy that was there is not touched).
    if written.is_err() && made_copy {
        let _ = std::fs::remove_file(backup);
    }
    written
}

/// The bytes of the file that `text` was read from (`read_agent_file`), as they are saved: the text with the byte-order mark that a Windows editor put in front
/// of it, where there is one, which `os_fs::read_text` takes off to read the file and which is the person's. A file that is not as `text` says (it changed
/// since) or that cannot be read again is given as the text has it.
fn bytes_as_saved(path: &Path, text: &str) -> Vec<u8> {
    match std::fs::read(path) {
        Ok(bytes) if bytes.strip_prefix(b"\xEF\xBB\xBF") == Some(text.as_bytes()) => bytes,
        _ => text.as_bytes().to_vec(),
    }
}

fn put_back(target: &Path, backup: &Path, record: Option<&FileRec>, as_read: &dyn Fn() -> bool) -> Result<(), String> {
    let Some(record) = record else { return Err("has no record of what the file was: left alone".to_string()) };
    if record.existed {
        let bytes = std::fs::read(backup).map_err(|error| crate::io_words::cannot("read", shown(backup), &error))?;
        if sha256::hex(&bytes) != record.original {
            return Err(format!("{} is not the file as it was: left alone", shown(backup)));
        }
        let mode = std::fs::metadata(backup).map(|meta| meta.permissions().mode() & 0o777).unwrap_or(0o600);
        replace_file(target, &bytes, mode, as_read)?;
        if record.backup_ours {
            let _ = std::fs::remove_file(backup);
        }
        Ok(())
    } else {
        std::fs::remove_file(target).map_err(|error| crate::io_words::cannot("take away", shown(target), &error))
    }
}

/// Gives the servers to the agent, or takes them out; with `dry`, says what it would do and does nothing.
#[cfg(test)]
pub fn change(library: &Library, folders: &Folders, agent: Agent, names: &[String], remove: bool, dry: bool) -> Vec<Line> {
    match servers_plan(library, folders, agent, names, remove) {
        Err(why) => vec![Line::failed(why)],
        Ok(plan) if dry => plan.text(false),
        Ok(plan) => apply(library, &plan),
    }
}

/// How each server of the library stands with the agent.
pub fn states(library: &Library, folders: &Folders, agent: Agent) -> Result<Vec<(String, State)>, String> {
    if agent.spec().mcp_config_rel.is_none() {
        return Ok(Vec::new());
    }
    let all = library.servers()?;
    if !folders.here(agent) {
        return Ok(all.into_iter().map(|server| (server.name, State::Not)).collect());
    }
    let file = folders.mcp_file(agent);
    let key = file.display().to_string();
    let reading = match read_list(agent, &file) {
        Ok(reading) => reading,
        Err(why) => {
            let why = format!("{} {why}", shown(&file));
            return Ok(all.into_iter().map(|server| (server.name, State::Different(why.clone()))).collect());
        }
    };
    let ledger = load_ledger(library)?;
    Ok(all
        .into_iter()
        .map(|server| {
            let wanted = entry_for(agent, &server);
            let (now, owned) = (reading.have.get(&server.name), ledger.owned(&key, &server.name));
            let off = owned.is_some() && switched_off(agent, now, &reading.off, &server.name);
            let state = match (now, owned) {
                (None, _) => State::Not,
                (Some(now), _) if !off && digest_of(now) == digest_of(&wanted) => State::Installed,
                (Some(now), Some(rec)) if off && (digest_of(now) == rec.digest || digest_of(&switched_on(now)) == rec.digest) => {
                    State::Different("the agent has it switched off: install it again".to_string())
                }
                (Some(now), Some(rec)) if digest_of(now) == rec.digest => {
                    State::Different("the library's server has changed since Cursio put it there: install it again".to_string())
                }
                (Some(_), Some(_)) => State::Different("Cursio put it there and it has been changed since".to_string()),
                (Some(_), None) => State::Different("the agent has a server of that name that is not the library's".to_string()),
            };
            (server.name, state)
        })
        .collect())
}

/// Whether the list that `plan` is about cannot be read, in an agent that Cursio put the server `name` in: what Cursio put there may be in it still, and a removal that says nothing of it leaves
/// the entry where nothing takes it out again. A list that cannot be read in an agent that never had the server from Cursio is the person's own, and not worth a line.
fn unreadable_where_given(library: &Library, plan: &Plan, name: &str) -> bool {
    plan.problem.is_some() && load_ledger(library).is_ok_and(|ledger| ledger.owned(&plan.key, name).is_some())
}

/// Adds the failure `why` once: a fault of the library or of the ledger is the same for every agent that is asked, and one line says it.
fn say_once(lines: &mut Vec<Line>, why: String) {
    if !lines.iter().any(|line| line.bad && line.text == why) {
        lines.push(Line::failed(why));
    }
}

/// Takes a server that is going out of the library out of every agent's list that Cursio put it in. What is not
/// Cursio's is not touched and not worth a line; a list that cannot be read where Cursio put the server is said.
pub fn forget(library: &Library, folders: &Folders, name: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for agent in Agent::all().iter().copied().filter(|agent| folders.here(*agent)) {
        match servers_plan(library, folders, agent, &[name.to_string()], true) {
            Ok(plan) if plan.changes() || unreadable_where_given(library, &plan, name) => out.extend(apply(library, &plan)),
            Ok(_) => {}
            Err(why) => say_once(&mut out, why),
        }
    }
    out
}

/// What `forget` would do, said and not done: the lines of what is taken out of each agent's list, with nothing secret in them, and the files that it touches.
pub fn would_forget(library: &Library, folders: &Folders, name: &str) -> (Vec<Line>, Vec<PathBuf>) {
    let mut lines = Vec::new();
    let mut files = Vec::new();
    for agent in Agent::all().iter().copied().filter(|agent| folders.here(*agent)) {
        match servers_plan(library, folders, agent, &[name.to_string()], true) {
            Ok(plan) if plan.changes() => {
                files.extend(plan.touches());
                lines.extend(plan.text(false));
            }
            Ok(plan) if unreadable_where_given(library, &plan, name) => lines.extend(plan.text(false)),
            Ok(_) => {}
            Err(why) => say_once(&mut lines, why),
        }
    }
    (lines, files)
}

mod switch;
pub use switch::{NoSwitch, ServerSwitch};
// The press of a switch is the window's; the server that a window on another computer talks to has no use for it.
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use switch::switch_server;
// A switch for each server of an agent's own list: the flag of its file, written in place.
#[cfg(test)]
mod switch_tests;

#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod ledger_tests;
#[cfg(test)]
mod first_copy_tests;
#[cfg(test)]
mod last_look_tests;
#[cfg(test)]
mod own_text_tests;
#[cfg(all(test, windows))]
mod windows_text_tests;
#[cfg(test)]
mod disk_failure_line_ends_tests;
#[cfg(test)]
mod toml_headers_tests;
// What the Library writes for Grok: its TOML, with each new server switched on (b3781).
#[cfg(test)]
mod grok_enabled_tests;
// A server that Grok's own `mcp disable` switched off is switched on again when the Library gives it (b4019).
#[cfg(test)]
mod grok_switched_off_tests;
// The quiet line that says a running agent reads its list when it starts, after servers were put in it (b4281).
#[cfg(test)]
mod running_line_tests;
#[cfg(test)]
mod empty_moment_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-library-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        // Spelled the way the files are found, so that paths can be compared (a temp folder is a link on a Mac).
        crate::os_fs::canonical(&path).unwrap()
    }

    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn an_agents_file_that_cannot_be_read_or_written_says_why_in_plain_words() {
        let dir = home("why");
        // A folder where the file should be.
        assert_eq!(read_agent_file(&dir), Err("cannot be read (it is a folder, not a file)".to_string()));
        // A file where a folder should be, for the writing.
        let file = dir.join("file");
        std::fs::write(&file, "x").unwrap();
        let inside = file.join("sub").join("mcp.json");
        let said = replace_file(&inside, b"{}", 0o600, &|| true).unwrap_err();
        assert_eq!(said, format!("cannot write {}: part of the path is not a folder", shown(&inside)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    const TOKEN: &str = "sk-live-0123456789abcdef";

    /// A throwaway home with fake trees for the agents and a library with a program and a server that is reached.
    fn fixture(name: &str) -> (PathBuf, Folders, Library) {
        let home = home(name);
        // Mended to the new fact (b2804): Gemini CLI's folder is its home only where it holds a file of its own (`home_marks`: `~/.gemini` also holds Antigravity's folder), so the
        // fixture has the folder that it saves its conversations in, as one that was run does, and not an empty `.gemini`.
        for folder in [".claude", ".codex", ".cursor", ".gemini/tmp", ".config/opencode"] {
            std::fs::create_dir_all(home.join(folder)).unwrap();
        }
        let library = Library::at(home.join("lib"));
        let mut docs = Server::stdio("docs", "npx", &["-y", "docs-server"]);
        docs.env.insert("DOCS_TOKEN".to_string(), TOKEN.to_string());
        library.add_server(docs, false).unwrap();
        let mut wiki = Server::remote("wiki", "https://wiki.example.com/mcp");
        wiki.headers.insert("Authorization".to_string(), format!("Bearer {TOKEN}"));
        library.add_server(wiki, false).unwrap();
        (home.clone(), Folders::under(&home), library)
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn all(lines: &[Line]) -> String {
        lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn each_agent_is_given_the_entry_in_the_shape_it_reads() {
        let docs = {
            let mut server = Server::stdio("docs", "npx", &["-y", "docs-server"]);
            server.env.insert("K".to_string(), "v".to_string());
            server
        };
        let wiki = {
            let mut server = Server::remote("wiki", "https://w.example/mcp");
            server.headers.insert("Authorization".to_string(), "t".to_string());
            server
        };
        let program = json!({ "command": "npx", "args": ["-y", "docs-server"], "env": { "K": "v" } });
        assert_eq!(entry_for(Agent::Cursor, &docs), program);
        assert_eq!(entry_for(Agent::Codex, &docs), program);
        assert_eq!(entry_for(Agent::Gemini, &docs), program);
        assert_eq!(entry_for(Agent::Pi, &docs), program);
        assert_eq!(
            entry_for(Agent::Claude, &docs),
            json!({ "type": "stdio", "command": "npx", "args": ["-y", "docs-server"], "env": { "K": "v" } })
        );
        assert_eq!(entry_for(Agent::Omp, &docs), entry_for(Agent::Claude, &docs));
        assert_eq!(
            entry_for(Agent::OpenCode, &docs),
            json!({ "type": "local", "command": ["npx", "-y", "docs-server"], "enabled": true, "environment": { "K": "v" } })
        );
        assert_eq!(entry_for(Agent::Cursor, &wiki), json!({ "url": "https://w.example/mcp", "headers": { "Authorization": "t" } }));
        assert_eq!(entry_for(Agent::Claude, &wiki), json!({ "type": "http", "url": "https://w.example/mcp", "headers": { "Authorization": "t" } }));
        assert_eq!(entry_for(Agent::Gemini, &wiki), json!({ "httpUrl": "https://w.example/mcp", "headers": { "Authorization": "t" } }));
        assert_eq!(entry_for(Agent::Codex, &wiki), json!({ "url": "https://w.example/mcp", "http_headers": { "Authorization": "t" } }));
        assert_eq!(
            entry_for(Agent::OpenCode, &wiki),
            json!({ "type": "remote", "url": "https://w.example/mcp", "enabled": true, "headers": { "Authorization": "t" } })
        );
        // A secret is never in what is shown.
        let shown = masked_entry(&entry_for(Agent::OpenCode, &docs)).to_string();
        assert!(shown.contains(MASK) && !shown.contains("\"v\""), "{shown}");
        // Empty lists and tables do not make entries differ.
        assert_eq!(digest_of(&json!({ "command": "x", "args": [] })), digest_of(&json!({ "command": "x" })));
        assert_ne!(digest_of(&json!({ "command": "x" })), digest_of(&json!({ "command": "y" })));
    }

    #[test]
    fn a_server_goes_into_the_file_of_an_agent_that_has_one_and_leaves_what_else_is_in_it() {
        let (home, folders, library) = fixture("put");
        let original = "{\n    \"theme\": \"dark\",\n    \"mcpServers\": {\n        \"mine\": { \"command\": \"mine\" }\n    }\n}";
        std::fs::write(folders.cursor.join("mcp.json"), original).unwrap();
        // The dry run says what would be written, with the secret masked, and writes nothing.
        let dry = change(&library, &folders, Agent::Cursor, &names(&["docs", "wiki"]), false, true);
        let text = all(&dry);
        assert!(text.contains("would put \"docs\"") && text.contains("would put \"wiki\"") && text.contains(".cursio-backup"), "{text}");
        assert!(!text.contains(TOKEN) && text.contains(MASK), "{text}");
        assert_eq!(read(&folders.cursor.join("mcp.json")), original);
        assert!(!library.ledger_file().exists());
        // The real thing.
        let done = change(&library, &folders, Agent::Cursor, &names(&["docs", "wiki"]), false, false);
        assert!(done.iter().all(|line| !line.bad), "{done:?}");
        assert!(!all(&done).contains(TOKEN), "a secret is never said");
        let now: Value = serde_json::from_str(&read(&folders.cursor.join("mcp.json"))).unwrap();
        assert_eq!(now["theme"], "dark");
        assert_eq!(now["mcpServers"]["mine"], json!({ "command": "mine" }), "what was there is as it was");
        assert_eq!(now["mcpServers"]["docs"]["env"]["DOCS_TOKEN"], TOKEN);
        assert_eq!(now["mcpServers"]["wiki"]["url"], "https://wiki.example.com/mcp");
        // The file as it was is kept beside it, and the ledger knows only fingerprints.
        assert_eq!(read(&folders.cursor.join("mcp.json.cursio-backup")), original);
        let ledger = read(&library.ledger_file());
        assert!(!ledger.contains(TOKEN) && ledger.contains("docs"), "{ledger}");
        // Chips.
        let chips = states_of(&library, &folders, Agent::Cursor);
        assert_eq!(chips, [("docs".to_string(), State::Installed), ("wiki".to_string(), State::Installed)]);
        // Again: nothing to do, and the file is not written.
        let again = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        assert!(!again.changes() && matches!(&again.acts[0], Act::Keep { why, .. } if why == "is already there"));
        // The ledger is private (a mode is a Unix's: a Windows has none to read back).
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(library.ledger_file()).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn taking_the_servers_out_puts_the_file_back_as_it_was_to_the_byte() {
        let (home, folders, library) = fixture("undo");
        let original = "{\"mcpServers\":{\"mine\":{\"command\":\"mine\"}},\n \"theme\" :   \"dark\"}"; // odd spacing, no newline at the end
        std::fs::write(folders.cursor.join("mcp.json"), original).unwrap();
        crate::os_fs::set_mode(&folders.cursor.join("mcp.json"), 0o644).unwrap();
        change(&library, &folders, Agent::Cursor, &names(&["docs"]), false, false);
        // The modes are a Unix's: a Windows has none to read back.
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(folders.cursor.join("mcp.json")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_ne!(read(&folders.cursor.join("mcp.json")), original);
        let out = change(&library, &folders, Agent::Cursor, &names(&["docs"]), true, false);
        assert!(out.iter().all(|line| !line.bad), "{out:?}");
        assert_eq!(read(&folders.cursor.join("mcp.json")), original, "to the byte");
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(folders.cursor.join("mcp.json")).unwrap().permissions().mode() & 0o777, 0o644);
        assert!(!folders.cursor.join("mcp.json.cursio-backup").exists(), "the copy Cursio made is gone");
        assert!(!library.ledger_file().exists(), "and the ledger has nothing left in it");
        // A file that was not there is not there again.
        change(&library, &folders, Agent::Gemini, &names(&["docs", "wiki"]), false, false);
        assert!(folders.gemini.join("settings.json").is_file());
        #[cfg(unix)]
        {
            let mode = std::fs::metadata(folders.gemini.join("settings.json")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "a file Cursio makes may hold a token and is the person's alone");
        }
        change(&library, &folders, Agent::Gemini, &names(&["docs", "wiki"]), true, false);
        assert!(!folders.gemini.join("settings.json").exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_someone_changed_in_the_meantime_is_kept_and_only_cursios_entries_are_taken_out() {
        let (home, folders, library) = fixture("meantime");
        let file = folders.claude_json.clone();
        std::fs::write(&file, "{\n  \"numStartups\": 3,\n  \"projects\": {}\n}\n").unwrap();
        change(&library, &folders, Agent::Claude, &names(&["docs"]), false, false);
        // The agent writes its file again, with a thing of its own added.
        let mut now: Value = serde_json::from_str(&read(&file)).unwrap();
        now["numStartups"] = json!(4);
        now["mcpServers"]["theirs"] = json!({ "command": "theirs" });
        std::fs::write(&file, serde_json::to_string_pretty(&now).unwrap()).unwrap();
        let out = change(&library, &folders, Agent::Claude, &names(&["docs"]), true, false);
        assert!(out.iter().all(|line| !line.bad), "{out:?}");
        let after: Value = serde_json::from_str(&read(&file)).unwrap();
        assert_eq!(after["numStartups"], 4);
        assert_eq!(after["mcpServers"], json!({ "theirs": { "command": "theirs" } }), "theirs stays, ours goes");
        assert!(!library.ledger_file().exists() || !read(&library.ledger_file()).contains("docs"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_new_file_that_another_writer_is_making_beside_the_agents_file_is_not_taken_away_or_written_into() {
        let (home, folders, library) = fixture("other-writer");
        let file = folders.cursor.join("mcp.json");
        std::fs::write(&file, "{\n  \"theme\": \"dark\"\n}\n").unwrap();
        // The hooks install (and a Cursio of an earlier build) makes its new file of this file at `mcp.json.cursio-new`. One that is there is
        // half written by a writer that is at work now: a writer that goes on with no turn must neither take it away nor put it in place.
        let theirs = folders.cursor.join("mcp.json.cursio-new");
        std::fs::write(&theirs, "{\"half\": ").unwrap();
        let done = change(&library, &folders, Agent::Cursor, &names(&["docs"]), false, false);
        assert!(done.iter().all(|line| !line.bad), "{done:?}");
        let now: Value = serde_json::from_str(&read(&file)).unwrap();
        assert_eq!(now["theme"], "dark");
        assert!(now["mcpServers"]["docs"].is_object(), "the server is in the file: {now}");
        assert_eq!(read(&theirs), "{\"half\": ", "the other writer's new file is as it left it");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_server_of_the_agent_with_the_same_name_is_never_overwritten_or_taken_out() {
        let (home, folders, library) = fixture("foreign");
        let original = "{\"mcpServers\":{\"docs\":{\"command\":\"their-docs\"}}}";
        std::fs::write(folders.cursor.join("mcp.json"), original).unwrap();
        let plan = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        assert!(!plan.changes() && matches!(&plan.acts[0], Act::Refuse { why, .. } if why.contains("not the library's")));
        let lines = apply(&library, &plan);
        assert!(lines[0].bad);
        assert_eq!(read(&folders.cursor.join("mcp.json")), original);
        let out = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), true).unwrap();
        assert!(matches!(&out.acts[0], Act::Refuse { why, .. } if why.contains("not one that Cursio put there")));
        let chips = states_of(&library, &folders, Agent::Cursor);
        assert!(matches!(&chips[0].1, State::Different(why) if why.contains("not the library's")), "{chips:?}");
        assert_eq!(chips[1].1, State::Not);
        // One that has been changed since Cursio put it there is not Cursio's any more either.
        std::fs::write(folders.cursor.join("mcp.json"), "{}").unwrap();
        change(&library, &folders, Agent::Cursor, &names(&["docs"]), false, false);
        let mut now: Value = serde_json::from_str(&read(&folders.cursor.join("mcp.json"))).unwrap();
        now["mcpServers"]["docs"]["command"] = json!("something-else");
        std::fs::write(folders.cursor.join("mcp.json"), now.to_string()).unwrap();
        let again = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        assert!(matches!(&again.acts[0], Act::Refuse { why, .. } if why.contains("changed since")));
        assert!(matches!(&states_of(&library, &folders, Agent::Cursor)[0].1, State::Different(why) if why.contains("changed since")));
        let _ = std::fs::remove_dir_all(&home);
    }

    fn states_of(library: &Library, folders: &Folders, agent: Agent) -> Vec<(String, State)> {
        states(library, folders, agent).unwrap()
    }

    #[test]
    fn a_library_server_that_was_edited_is_brought_up_to_date_where_it_is_cursios() {
        let (home, folders, library) = fixture("update");
        change(&library, &folders, Agent::Cursor, &names(&["docs"]), false, false);
        let mut docs = library.server("docs").unwrap();
        docs.args = vec!["-y".to_string(), "docs-server@2".to_string()];
        library.add_server(docs, true).unwrap();
        assert!(matches!(&states_of(&library, &folders, Agent::Cursor)[0].1, State::Different(why) if why.contains("install it again")));
        let plan = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        assert!(matches!(&plan.acts[0], Act::Put { update: true, .. }));
        assert!(plan.text(false)[0].text.contains("again in"));
        apply(&library, &plan);
        assert_eq!(states_of(&library, &folders, Agent::Cursor)[0].1, State::Installed);
        assert!(read(&folders.cursor.join("mcp.json")).contains("docs-server@2"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn codex_is_edited_in_place_in_its_own_format_and_comments_stay() {
        let (home, folders, library) = fixture("codex");
        let original = "# my codex\nmodel = \"o3\"\n\n[projects.\"/work\"]\ntrust_level = \"trusted\" # keep\n\n[mcp_servers.mine]\ncommand = \"mine\"\n";
        let file = folders.codex.join("config.toml");
        std::fs::write(&file, original).unwrap();
        let done = change(&library, &folders, Agent::Codex, &names(&["docs", "wiki"]), false, false);
        assert!(done.iter().all(|line| !line.bad), "{done:?}");
        let now = read(&file);
        assert!(now.starts_with(original.trim_end()), "everything that was there is as it was:\n{now}");
        let table: toml::Table = toml::from_str(&now).unwrap();
        let servers = table["mcp_servers"].as_table().unwrap();
        assert_eq!(servers["docs"]["command"].as_str(), Some("npx"));
        assert_eq!(servers["docs"]["env"]["DOCS_TOKEN"].as_str(), Some(TOKEN));
        assert_eq!(servers["wiki"]["url"].as_str(), Some("https://wiki.example.com/mcp"));
        assert_eq!(servers["wiki"]["http_headers"]["Authorization"].as_str(), Some(format!("Bearer {TOKEN}").as_str()));
        assert_eq!(servers["mine"]["command"].as_str(), Some("mine"));
        assert_eq!(states_of(&library, &folders, Agent::Codex), [("docs".to_string(), State::Installed), ("wiki".to_string(), State::Installed)]);
        // Taken out of a file that was changed since: only ours goes, the comments stay.
        std::fs::write(&file, format!("{now}\n# added later\n")).unwrap();
        change(&library, &folders, Agent::Codex, &names(&["docs"]), true, false);
        let later = read(&file);
        assert!(later.contains("# my codex") && later.contains("# keep") && later.contains("# added later"), "{later}");
        assert!(!later.contains("docs-server") && later.contains("wiki.example.com") && later.contains("[mcp_servers.mine]"), "{later}");
        // And then the rest of ours, with the file changed since: still not put back from the copy.
        change(&library, &folders, Agent::Codex, &names(&["wiki"]), true, false);
        assert!(read(&file).contains("# added later") && !read(&file).contains("wiki.example.com"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_file_that_cannot_be_written_without_losing_something_is_left_alone_and_the_entry_is_shown() {
        let (home, folders, library) = fixture("comments");
        let file = folders.opencode.join("opencode.jsonc");
        let original = "{\n  // my servers\n  \"mcp\": {}\n}\n";
        std::fs::write(&file, original).unwrap();
        let plan = servers_plan(&library, &folders, Agent::OpenCode, &names(&["docs"]), false).unwrap();
        assert!(!plan.changes() && plan.problem.as_deref().is_some_and(|why| why.contains("comments")));
        let text = all(&plan.text(false));
        assert!(text.contains("by hand") && text.contains("\"type\":\"local\"") && !text.contains(TOKEN), "{text}");
        let lines = apply(&library, &plan);
        assert!(lines[0].bad);
        assert_eq!(read(&file), original);
        assert!(!folders.opencode.join("opencode.jsonc.cursio-backup").exists() && !library.ledger_file().exists());
        // A file that is not JSON at all.
        std::fs::write(folders.cursor.join("mcp.json"), "{ nope").unwrap();
        let plan = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        assert!(plan.problem.as_deref().is_some_and(|why| why.contains("not valid JSON")));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_agent_that_is_not_here_is_said_not_to_be_and_nothing_is_made() {
        let (home, folders, library) = fixture("absent");
        let plan = servers_plan(&library, &folders, Agent::Omp, &names(&["docs"]), false).unwrap();
        assert!(plan.note.as_deref().is_some_and(|note| note.contains("not here")) && !plan.changes());
        assert!(!folders.omp.exists());
        assert_eq!(states_of(&library, &folders, Agent::Omp)[0].1, State::Not);
        // A server that is off, one that is not in the library, and one that was asked for twice.
        let mut off = library.server("wiki").unwrap();
        off.enabled = false;
        library.add_server(off, true).unwrap();
        let plan = servers_plan(&library, &folders, Agent::Cursor, &names(&["wiki", "nope", "docs", "docs"]), false).unwrap();
        assert_eq!(plan.acts.len(), 3);
        assert!(matches!(&plan.acts[0], Act::Refuse { why, .. } if why.contains("off")));
        assert!(matches!(&plan.acts[1], Act::Refuse { why, .. } if why.contains("no server")));
        assert!(matches!(&plan.acts[2], Act::Put { .. }));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_ledger_that_cannot_be_read_stops_everything_and_a_file_changed_after_the_plan_is_not_written() {
        let (home, folders, library) = fixture("guards");
        std::fs::write(folders.cursor.join("mcp.json"), "{}").unwrap();
        let plan = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        // The file is changed by someone else between the plan and the write.
        std::fs::write(folders.cursor.join("mcp.json"), "{\"theirs\": true}").unwrap();
        let lines = apply(&library, &plan);
        assert!(lines[0].bad && lines[0].text.contains("changed while"), "{lines:?}");
        assert_eq!(read(&folders.cursor.join("mcp.json")), "{\"theirs\": true}");
        assert!(!library.ledger_file().exists());
        // A ledger that is not valid is not guessed at.
        std::fs::write(library.ledger_file(), "this is = not [valid").unwrap();
        let lines = change(&library, &folders, Agent::Cursor, &names(&["docs"]), false, false);
        assert!(lines[0].bad && lines[0].text.contains("nothing was changed"), "{lines:?}");
        assert_eq!(read(&folders.cursor.join("mcp.json")), "{\"theirs\": true}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_server_going_out_of_the_library_is_taken_out_of_the_agents_it_was_put_in() {
        let (home, folders, library) = fixture("forget");
        change(&library, &folders, Agent::Cursor, &names(&["docs"]), false, false);
        change(&library, &folders, Agent::Codex, &names(&["docs"]), false, false);
        let lines = forget(&library, &folders, "docs");
        assert_eq!(all(&lines).matches("took \"docs\"").count(), 2, "{lines:?}");
        // Both files were made for the purpose: with nothing of Cursio's left in them they are gone again.
        assert!(!folders.cursor.join("mcp.json").exists() && !folders.codex.join("config.toml").exists());
        // What is the person's own with that name is not touched.
        std::fs::write(folders.gemini.join("settings.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"mine\"}}}").unwrap();
        assert!(forget(&library, &folders, "docs").is_empty());
        assert!(read(&folders.gemini.join("settings.json")).contains("\"mine\""));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_files_a_dry_run_names_are_the_ones_a_run_writes() {
        let (home, folders, library) = fixture("touches");
        std::fs::write(folders.cursor.join("mcp.json"), "{}").unwrap();
        let plan = servers_plan(&library, &folders, Agent::Cursor, &names(&["docs"]), false).unwrap();
        assert_eq!(plan.touches(), [folders.cursor.join("mcp.json"), folders.cursor.join("mcp.json.cursio-backup"), library.ledger_file()]);
        let fresh = servers_plan(&library, &folders, Agent::Gemini, &names(&["docs"]), false).unwrap();
        assert_eq!(fresh.touches(), [folders.gemini.join("settings.json"), library.ledger_file()], "no copy of a file that is not there");
        let nothing = servers_plan(&library, &folders, Agent::Cursor, &names(&["wiki"]), true).unwrap();
        assert!(nothing.touches().is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }
}
