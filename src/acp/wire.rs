use super::*;

// ---- the messages ---------------------------------------------------------------

/// JSON-RPC: a request to answer, a notice, or an answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Request { id: Value, method: String, params: Value },
    Notice { method: String, params: Value },
    Response { id: Value, result: Result<Value, Failure> },
}

/// An agent's refusal, or its failing.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

/// The code of "authentication is required".
pub(super) const AUTH_REQUIRED: i64 = -32000;
/// The code of "there is no such method".
pub(super) const NO_SUCH_METHOD: i64 = -32601;

impl Failure {
    /// What went wrong, in words: the message, and what the agent adds to it.
    pub fn said(&self) -> String {
        let more = self.data.as_ref().and_then(|data| match data {
            Value::String(text) => Some(text.clone()),
            other => other
                .get("details")
                .or_else(|| other.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string),
        });
        match more {
            Some(more) if !more.is_empty() && !self.message.contains(&more) => {
                format!("{} ({more})", self.message)
            }
            _ => self.message.clone(),
        }
    }
}

/// What a line from the agent is, if it is a message at all.
pub fn parse(line: &str) -> Option<Message> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let object = value.as_object()?;
    if let Some(method) = object.get("method").and_then(Value::as_str) {
        let method = method.to_string();
        let params = object.get("params").cloned().unwrap_or(Value::Null);
        return Some(match object.get("id") {
            Some(id) if !id.is_null() => Message::Request { id: id.clone(), method, params },
            _ => Message::Notice { method, params },
        });
    }
    let id = object.get("id")?.clone();
    let result = match object.get("error") {
        Some(error) => Err(Failure {
            code: error.get("code").and_then(Value::as_i64).unwrap_or(0),
            message: error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("it failed")
                .to_string(),
            data: error.get("data").cloned(),
        }),
        None => Ok(object.get("result").cloned().unwrap_or(Value::Null)),
    };
    Some(Message::Response { id, result })
}

pub(super) fn request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

pub(super) fn notice(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

pub(super) fn reply(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// A picture that is sent in itself is at most so large.
pub(super) const MOST_IMAGE: u64 = 6 << 20;

/// What a file is called, without where it is.
fn file_name_of(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned())
}

pub(super) fn file_names(paths: &[String]) -> String {
    paths.iter().map(|path| file_name_of(path)).collect::<Vec<_>>().join(", ")
}

/// What kind of file a name says, for the few kinds an agent is told of.
pub(super) fn mime_of(name: &str) -> Option<&'static str> {
    let extension = Path::new(name).extension()?.to_string_lossy().to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "md" | "markdown" => "text/markdown",
        "txt" | "log" | "rs" | "toml" | "py" | "js" | "ts" | "tsx" | "swift" | "go" | "c" | "h" | "cpp" | "sh" | "yaml" | "yml" | "html" | "css" => "text/plain",
        _ => return None,
    })
}

/// Where a file is, as an address: what is not a letter, a digit, or one of a few marks is written as its bytes.
pub(super) fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_encoded_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => uri.push(*byte as char),
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri
}

pub(super) fn refuse(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

/// The commands in an `available_commands_update`: a name without its `/`, what it does, and what it takes after it. A
/// name that is not a word, and a list that is too long, are not taken.
pub(super) fn commands_of(update: &Value) -> Vec<chat::Command> {
    let Some(list) = update.get("availableCommands").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut items: Vec<chat::Command> = Vec::new();
    for command in list {
        let Some(name) = text(command, "name").map(|name| name.trim().trim_start_matches('/')) else {
            continue;
        };
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
            continue;
        }
        if items.iter().any(|known| known.name == name) {
            continue;
        }
        let clip = |words: &str, most: usize| -> String { words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect() };
        items.push(chat::Command {
            name: name.to_string(),
            about: text(command, "description").map(|words| clip(words, 240)).unwrap_or_default(),
            hint: command
                .get("input")
                .and_then(|input| text(input, "hint"))
                .map(|words| clip(words, 120))
                .filter(|words| !words.is_empty()),
        });
        if items.len() >= 200 {
            break;
        }
    }
    items
}

/// What a `usage_update` says: how many tokens the context holds and can hold, and what the session cost so far. An update
/// that does not say both counts is not taken, and a cost that has no amount or no currency is left out of it.
pub(super) fn usage_of(update: &Value) -> Option<chat::Event> {
    let count = |key: &str| {
        let said = update.get(key)?;
        said.as_u64().or_else(|| said.as_f64().filter(|count| count.is_finite() && *count >= 0.0).map(|count| count as u64))
    };
    let cost = update.get("cost").and_then(|cost| {
        let amount = cost.get("amount")?.as_f64().filter(|amount| amount.is_finite())?;
        let currency = text(cost, "currency")?.trim();
        (!currency.is_empty()).then(|| chat::Cost { amount, currency: currency.chars().take(8).collect() })
    });
    Some(chat::Event::Usage { used: count("used")?, size: count("size")?, cost })
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}
