//! Cursio's own entry on the list of servers of an agent that keeps the list in YAML (Hermes: the `mcp_servers:` mapping of `config.yaml`).
//!
//! Hermes lists the servers it starts as a mapping, `NAME: {command, args, env}` for a program and `NAME: {url}` for a remote one (SEEN: the template that its first run writes, as comments).
//! There is no YAML reader in Cursio, so the entry is kept the way the hooks are (`yaml_block.rs`): the WHOLE key `mcp_servers:` between two marker lines, written only where the file has
//! no `mcp_servers:` of its own (a person's mapping is never added to, because that would move their lines: it is refused in words), read back by its lines, and taken out again
//! with the file as it was. A list of NAMES needs no more than lines, so that is read from any file, with a person's own mapping in it too.

use super::yaml_block::{self, Block};
use serde_json::Value;

const BLOCK: Block = Block::new("mcp_servers", "MCP servers");

/// What the opening mark says takes the block out again.
const UNINSTALL: &str = "cursio mcp uninstall hermes";

/// The names of the servers that the text lists under `mcp_servers:`, in the order they are written; none when it has no such key. An error in words when its lines cannot be read as names.
pub(crate) fn names(text: &str) -> Result<Vec<String>, String> {
    yaml_block::names_under(text, "mcp_servers").map(Option::unwrap_or_default)
}

/// The lines of the block for one program that is started: the name, its `command` and its `args`, each as a string in double quotes.
fn body_for(name: &str, entry: &Value) -> Result<Vec<String>, String> {
    let command = entry.get("command").and_then(Value::as_str).filter(|command| !command.is_empty()).ok_or("has no program for the entry to start")?;
    let args: Vec<String> = entry
        .get("args")
        .and_then(Value::as_array)
        .map(|args| args.iter().filter_map(Value::as_str).map(yaml_block::quoted).collect())
        .unwrap_or_default();
    Ok(vec![
        "mcp_servers:".to_string(),
        format!("  {name}:"),
        format!("    command: {}", yaml_block::quoted(command)),
        format!("    args: [{}]", args.join(", ")),
    ])
}

/// The text with the entry `name` in it (as `entry`, which is `{"command": ..., "args": [...]}`), or none when it has just that already. An error in words when the file has an
/// `mcp_servers:` of its own, or marks of Cursio's that are not in order, or is written as one mapping in braces: nothing is written then.
pub(crate) fn put_entry(text: Option<&str>, name: &str, entry: &Value) -> Result<Option<String>, String> {
    yaml_block::put(text, &BLOCK, &body_for(name, entry)?, UNINSTALL)
}

/// The text without Cursio's block, or none when it has none.
pub(crate) fn take_entry(text: Option<&str>) -> Result<Option<String>, String> {
    yaml_block::take(text, &BLOCK)
}

/// What the file says of the entry `name`: the program and its arguments, as `put_entry` wrote them. None when the file has no block of Cursio's. An error in words for a block that was
/// changed by hand so that it no longer reads as what Cursio wrote, and for an entry of that name in a mapping that is the person's own (it is theirs, and Cursio does not read what it starts).
pub(crate) fn read_entry(text: &str, name: &str) -> Result<Option<(String, Vec<String>)>, String> {
    let seen = yaml_block::seen(Some(text), &BLOCK)?;
    let Some(body) = seen.body else {
        return match names(text) {
            Ok(names) if names.iter().any(|each| each == name) => Err(format!("has a `{name}` of its own under `mcp_servers:`, which Cursio does not read")),
            _ => Ok(None),
        };
    };
    let changed = || "has Cursio's lines under `mcp_servers:` changed so that they cannot be read; `cursio mcp install hermes` writes them again".to_string();
    let (mut command, mut args) = (None, None);
    let mut inside = false;
    for line in &body {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "mcp_servers:" {
            continue;
        }
        if let Some(each) = trimmed.strip_suffix(':').filter(|_| !line.starts_with("    ")) {
            inside = each.trim_matches(['"', '\'']) == name;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(value) = trimmed.strip_prefix("command:") {
            command = Some(unquote(value.trim()).ok_or_else(changed)?);
        } else if let Some(value) = trimmed.strip_prefix("args:") {
            args = Some(flow_list(value).ok_or_else(changed)?);
        }
    }
    match command {
        Some(command) => Ok(Some((command, args.unwrap_or_default()))),
        None => Err(changed()),
    }
}

/// A string in double quotes as the text of a YAML scalar says it: the escapes of `yaml_block::quoted` and the one that JSON has for any other character.
fn unquote(text: &str) -> Option<String> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Where the double-quoted string at the start of `text` ends: the index after its closing quote.
fn quoted_end(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (at, ch) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(at + ch.len_utf8());
        }
    }
    None
}

/// A flow list of strings in double quotes (`["mcp", "--tools", "read"]`), or none for any other text.
fn flow_list(text: &str) -> Option<Vec<String>> {
    let inner = text.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut items = Vec::new();
    let mut rest = inner.trim();
    while !rest.is_empty() {
        let end = quoted_end(rest)?;
        items.push(unquote(&rest[..end])?);
        rest = rest[end..].trim_start();
        if let Some(after) = rest.strip_prefix(',') {
            rest = after.trim_start();
        } else if !rest.is_empty() {
            return None;
        }
    }
    Some(items)
}
