use super::*;
use crate::escapes::{Inked, MOST_INKED, inked_lines};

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
/// The code of a request that this side does not take as it is made (JSON-RPC's "invalid request"): one that is made under an id that is the Thread's own.
pub(super) const INVALID_REQUEST: i64 = -32600;
/// The code of a failure that is this side's and not the agent's (JSON-RPC's "internal error"): a line that could not be
/// written, a sign-in that was given up on.
pub(super) const INTERNAL_ERROR: i64 = -32603;
/// The code of a request that was cancelled: what a side answers a request with when the other side took it back (`$/cancel_request`).
pub(super) const REQUEST_CANCELLED: i64 = -32800;

impl Failure {
    /// Whether the agent says it wants signing in: by the code ACP has for it, or in words, as some agents do under another
    /// code. It is a word of its own that says it ("authentication", "unauthorized", "OAuth"): the letters inside another
    /// ("author", "authority") are not a wish to be signed in.
    pub(super) fn wants_signing_in(&self) -> bool {
        const WORDS: [&str; 13] = [
            "auth", "oauth", "authenticate", "authenticating", "authenticated", "unauthenticated", "authentication", "authorize",
            "authorized", "unauthorized", "authorise", "authorised", "unauthorised",
        ];
        self.code == AUTH_REQUIRED
            || self.message.split(|ch: char| !ch.is_alphanumeric()).any(|word| WORDS.iter().any(|known| word.eq_ignore_ascii_case(known)))
    }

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

/// What an agent says as text that a terminal does nothing with: its escape sequences are left out whole (colours, moves, and the
/// commands that begin with `ESC ]`: OSC 52 sets the clipboard, OSC 7700 is what a window is told by) and so are the other control
/// characters, but for line breaks and tabs, and a carriage return that is part of one. What an agent says is put on a screen, and
/// a stranger's words that reach it with their escapes could fill the clipboard, say what a window is told, or draw over the
/// question that waits for an answer. The sequences are found by the grammar of `escapes`, which the other places that clean a stranger's
/// text read by too: a cut-off one ends where it is cut and never takes the words after it.
pub(super) fn inert(text: &str) -> std::borrow::Cow<'_, str> {
    let acts = |ch: char| ch.is_control() && ch != '\n' && ch != '\t';
    if !text.chars().any(acts) {
        return std::borrow::Cow::Borrowed(text);
    }
    let without = crate::escapes::without_escapes(text);
    let mut kept = String::with_capacity(without.len());
    let mut chars = without.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' if chars.peek() == Some(&'\n') => kept.push(ch),
            _ if acts(ch) => {}
            _ => kept.push(ch),
        }
    }
    std::borrow::Cow::Owned(kept)
}

/// Every string of what the agent said made inert.
fn inert_in(value: &mut Value) {
    match value {
        Value::String(text) => {
            if let std::borrow::Cow::Owned(clean) = inert(text) {
                *text = clean;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(inert_in),
        Value::Object(fields) => fields.values_mut().for_each(inert_in),
        _ => {}
    }
}

/// The key of an update under which the colours of the lines that it says are told. Nothing makes it but `parse`: one that the agent sent in its own words is taken away.
pub(super) const INK: &str = "cursio_ink";

/// The lines of an update's words that have colours in them (`escapes::inked_lines`), found in the words as they were said: no more than `MOST_INKED` of them. Only the
/// update of a session is read.
fn inks_of(object: &serde_json::Map<String, Value>) -> Vec<Inked> {
    let mut found = Vec::new();
    if let Some(update) = object.get("params").and_then(|params| params.get("update")) {
        inks_in(update, &mut found);
    }
    found
}

fn inks_in(value: &Value, into: &mut Vec<Inked>) {
    if into.len() >= MOST_INKED {
        return;
    }
    match value {
        Value::String(text) => {
            into.extend(inked_lines(text));
            into.truncate(MOST_INKED);
        }
        Value::Array(items) => items.iter().for_each(|item| inks_in(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| inks_in(field, into)),
        _ => {}
    }
}

/// Puts the table of colours in the update, beside its words. It holds the words of each line and numbers, and no escape: what a terminal would act on is still in none of
/// what an agent said.
fn put_inks(object: &mut serde_json::Map<String, Value>, inks: Vec<Inked>) {
    let Some(update) = object.get_mut("params").and_then(|params| params.get_mut("update")).and_then(Value::as_object_mut) else {
        return;
    };
    update.remove(INK);
    if !inks.is_empty()
        && let Ok(table) = serde_json::to_value(&inks)
    {
        update.insert(INK.to_string(), table);
    }
}

/// The most parts that one message of an agent may be made of: each `[`, `{` and `,` that is not in a text is one. A message that is read holds about thirty
/// bytes for each part (a hundred for each member of an object) and is copied once more for the engine, so a line of ten megabytes of `[0,0,0` is several hundred
/// megabytes of values, where the line has two bytes for each part. The line with the most parts among the recordings of the agents that this tree keeps
/// (`acp/tests/wires`, `vendors/traces`) has 44: a line past this number is not read as a message.
pub const MOST_PARTS: usize = 1 << 20;

/// Whether `line` has no more than `most` parts, counted in one pass that knows where a text begins and ends. A line cannot have more parts than bytes, so one
/// that is no longer than `most` is not looked at.
pub fn parts_within(line: &str, most: usize) -> bool {
    if line.len() <= most {
        return true;
    }
    let (mut parts, mut in_text, mut escaped) = (0_usize, false, false);
    for byte in line.bytes() {
        if in_text {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_text = false;
            }
            continue;
        }
        match byte {
            b'"' => in_text = true,
            b'[' | b'{' | b',' => {
                parts += 1;
                if parts > most {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// What a line from the agent is, if it is a message at all.
pub fn parse(line: &str) -> Option<Message> {
    if !parts_within(line, MOST_PARTS) {
        return None;
    }
    let mut value: Value = serde_json::from_str(line.trim()).ok()?;
    let object = value.as_object_mut()?;
    // What a command printed in colour is read before the words are made inert, and told beside them (`put_inks`).
    let inks = inks_of(object);
    // Its words are made inert; its id is answered as it said it.
    for (key, part) in object.iter_mut() {
        if key != "id" {
            inert_in(part);
        }
    }
    put_inks(object, inks);
    if let Some(method) = object.get("method").and_then(Value::as_str) {
        let method = method.to_string();
        let params = object.get("params").cloned().unwrap_or(Value::Null);
        return Some(match object.get("id") {
            Some(id) if !id.is_null() => Message::Request { id: id.clone(), method, params },
            _ => Message::Notice { method, params },
        });
    }
    let id = object.get("id")?.clone();
    // An agent that writes `"error": null` beside its `result` (the old JSON-RPC had both) means the result: the error says there was
    // none. An error that stands alone is a failure, null or not.
    let has_result = object.contains_key("result");
    let result = match object.get("error").filter(|error| !error.is_null() || !has_result) {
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
    #[cfg(any(test, feature = "offscreen"))]
    super::strict::on_request(method, &params);
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

pub(super) fn notice(method: &str, params: Value) -> String {
    #[cfg(any(test, feature = "offscreen"))]
    super::strict::on_notice(method, &params);
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

pub(super) fn reply(id: &Value, result: Value) -> String {
    #[cfg(any(test, feature = "offscreen"))]
    super::strict::on_reply(id, &result);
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

/// Where a file is, as an address: what is not a letter, a digit, or one of a few marks is written as its bytes. A path of Windows is
/// written as an address of a file is there (`file:///C:/work/a.png`: slashes for the backslashes, one more before the drive and the
/// colon of the drive as it is), because the reader of an address looks for that form and not for a drive written as bytes.
pub(crate) fn file_uri(path: &Path) -> String {
    let (drive, rest) = drive_and_rest(path);
    let mut uri = String::from("file://");
    uri.push_str(&drive);
    for byte in rest {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => uri.push(byte as char),
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri
}

/// The drive that an address says first (none on a Unix, where a path has none) and the bytes of the rest of the path.
#[cfg(not(windows))]
fn drive_and_rest(path: &Path) -> (String, Vec<u8>) {
    (String::new(), path.as_os_str().as_encoded_bytes().to_vec())
}

/// The drive that an address says first (`/C:`) and the bytes of the rest of the path, with a slash for each backslash. The `\\?\` that a
/// path has when its links were followed is left out, and a share of a network is the host of the address (`file://server/share/a.png`).
#[cfg(windows)]
fn drive_and_rest(path: &Path) -> (String, Vec<u8>) {
    let spelled = path.to_string_lossy().replace('\\', "/");
    let plain = match spelled.strip_prefix("//?/UNC/") {
        Some(share) => format!("//{share}"),
        None => spelled.strip_prefix("//?/").map(str::to_string).unwrap_or(spelled),
    };
    if let Some(share) = plain.strip_prefix("//") {
        return (String::new(), share.as_bytes().to_vec());
    }
    let bytes = plain.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return (format!("/{}:", bytes[0] as char), bytes[2..].to_vec());
    }
    (String::new(), bytes.to_vec())
}

pub(super) fn refuse(id: &Value, code: i64, message: &str) -> String {
    #[cfg(any(test, feature = "offscreen"))]
    super::strict::on_refuse(id, code, message);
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
        let clip = |words: &str, most: usize| -> String { crate::graphemes::head(&words.split_whitespace().collect::<Vec<_>>().join(" "), most).to_string() };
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

/// A currency as an agent named it, kept to eight letters where a whole cluster ends (the chip says it after the amount). One whose first
/// cluster is longer than that leaves nothing, and nothing is no currency: it reads as dollars where none is said (`rail::dollars_of`), so
/// the cost of such a currency is left out and never taken for dollars.
fn currency_kept(said: &str) -> Option<String> {
    Some(crate::graphemes::head(said, 8)).filter(|kept| !kept.is_empty()).map(str::to_string)
}

/// What a `usage_update` or `omp` usage report says: how many tokens the context holds and can hold, and what the session
/// cost so far. A standard `usage_update` requires both `used` and `size`, while an `omp` / TSP `UsageReport` (`totalTokens`,
/// `inputTokens`, `cost.total`, `costUsd`, `task_done`) also populates the session's token/cost counter.
pub(crate) fn usage_of(update: &Value) -> Option<chat::Event> {
    let count = |key: &str| {
        let said = update.get(key)?;
        said.as_u64().or_else(|| said.as_f64().filter(|count| count.is_finite() && *count >= 0.0).map(|count| count as u64))
    };
    let cost_of = |container: &Value| -> Option<chat::Cost> {
        if let Some(cost) = container.get("cost") {
            if let Some(amount_val) = cost.get("amount") {
                let amount = amount_val.as_f64().filter(|amount| amount.is_finite())?;
                let currency = text(cost, "currency")?.trim();
                return currency_kept(currency).map(|currency| chat::Cost { amount, currency });
            }
            if let Some(total) = cost.get("total").and_then(Value::as_f64).filter(|total| total.is_finite()) {
                let currency = text(cost, "currency").map(str::trim).filter(|c| !c.is_empty()).unwrap_or("USD");
                return currency_kept(currency).map(|currency| chat::Cost { amount: total, currency });
            }
            if let Some(amount) = cost.as_f64().filter(|amount| amount.is_finite()) {
                return Some(chat::Cost { amount, currency: "USD".to_string() });
            }
        }
        for key in ["cost_usd", "costUsd", "totalCost"] {
            if let Some(amount) = container.get(key).and_then(Value::as_f64).filter(|amount| amount.is_finite()) {
                return Some(chat::Cost { amount, currency: "USD".to_string() });
            }
        }
        None
    };
    let size = count("size").or_else(|| count("contextWindow")).or_else(|| count("context_window"));
    if let (Some(used), Some(size)) = (count("used"), size) {
        return Some(chat::Event::Usage { used, size, cost: cost_of(update) });
    }
    if let Ok(ev) = serde_json::from_value::<crate::tsp::SessionEvent>(update.clone())
        && let Some(usage @ chat::Event::Usage { .. }) = ev.to_chat_event()
    {
        return Some(usage);
    }
    let mut report = crate::tsp::UsageReport::of_value(update)?;
    if let Some(used) = count("used") {
        report.total_tokens = used;
    }
    if let Some(size) = size {
        report.context_window = size;
    }
    if report.cost_usd.is_none()
        && let Some(cost) = cost_of(update)
        && (cost.currency.trim().is_empty() || cost.currency.trim().eq_ignore_ascii_case("USD"))
    {
        report.cost_usd = Some(cost.amount);
    }
    report.to_chat_usage()
}

/// Which JSON-RPC method the agent advertises for forking a session: `"unstable_forkSession"` when `omp`'s
/// `unstable_forkSession` (or `forkSession`) capability is present, or `"session/fork"` when `sessionCapabilities.fork` is present.
pub(super) fn fork_method_of(capabilities: &Value) -> Option<&'static str> {
    let enabled = |v: &Value| !v.is_null() && v.as_bool() != Some(false);
    let sessions = capabilities.get("sessionCapabilities");
    for place in [sessions, Some(capabilities)].into_iter().flatten() {
        if place.get("unstable_forkSession").is_some_and(enabled) || place.get("forkSession").is_some_and(enabled) {
            return Some("unstable_forkSession");
        }
    }
    if let Some(fork) = sessions.and_then(|s| s.get("fork")).or_else(|| capabilities.get("fork")).filter(|v| enabled(v)) {
        if fork.get("unstable_forkSession").is_some_and(enabled) || text(fork, "method") == Some("unstable_forkSession") {
            return Some("unstable_forkSession");
        }
        return Some("session/fork");
    }
    None
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_terminal_acts_on_is_left_out_of_what_an_agent_says_and_the_rest_is_not_touched() {
        let said = |text: &str| inert(text).into_owned();
        // Colours and moves, whole; a string that ends at the bell or at ST; a device string.
        assert_eq!(said("a\u{1b}[1;31mb\u{1b}[0mc\u{1b}[2A\u{1b}[?25lD"), "abcD");
        assert_eq!(said("a\u{1b}]52;c;QUJD\u{7}b\u{1b}]0;title\u{1b}\\c\u{1b}P1$r\u{1b}\\d"), "abcd");
        // The two-character ones, and the C0 and C1 controls that are not breaks. (U+009B and U+009D begin a control sequence and a string, as
        // ESC [ and ESC ] do, so they are read with their sequences and not dropped alone: `a_sequence_of_an_agent_is_read_by_its_grammar_...`.)
        assert_eq!(said("a\u{1b}cb\u{1b}7c\u{1b}\\d\u{7}\u{0}\u{8}\u{7f}\u{85}\u{9c}e"), "abcde");
        // A string that never ends takes what is after it (a terminal would), and an escape that is cut short is only dropped.
        assert_eq!(said("a\u{1b}]52;c;QUJD never ends"), "a");
        assert_eq!(said("a\u{1b}"), "a");
        assert_eq!(said("a\u{1b}[31"), "a");
        // Line breaks and tabs stay, and a carriage return that is part of one; a lone one would write over the line.
        assert_eq!(said("a\tb\nc\r\nd\re\r"), "a\tb\nc\r\nde");
        // Words with none of it in them are not copied.
        assert!(matches!(inert("plain text, \u{fc}n\u{ef}code \u{2713}\n\t"), std::borrow::Cow::Borrowed(_)));
    }

    #[test]
    fn a_sequence_of_an_agent_is_read_by_its_grammar_and_the_words_after_it_stay() {
        let said = |text: &str| inert(text).into_owned();
        // A character set is an intermediate and a final: neither is a letter of the words.
        assert_eq!(said("\u{1b}(B\u{1b}[m"), "");
        assert_eq!(said("a\u{1b}(0b"), "ab");
        // A string with no end ends with its line, and what is after the break is words.
        assert_eq!(said("a\u{1b}]0;title\nb"), "a\nb");
        // A control sequence that has no final byte ends at the byte that is none, and the words after it stay whole.
        assert_eq!(said("\u{1b}[31\nhello"), "\nhello");
        // A device string goes with its body; a string that meets the start of another sequence ends there and that one is read.
        assert_eq!(said("\u{1b}Pq#0;2;0;0;0\u{1b}\\after"), "after");
        assert_eq!(said("\u{1b}]0;title\u{1b}[31mred"), "red");
        // The C1 forms of a control sequence and of a string.
        assert_eq!(said("\u{9b}31mred\u{9d}0;title\u{9c}!"), "red!");
    }

    #[test]
    fn a_file_is_addressed_in_the_form_its_system_has_and_what_is_not_plain_is_written_as_bytes() {
        if cfg!(windows) {
            assert_eq!(file_uri(Path::new(r"C:\work\my app\a.png")), "file:///C:/work/my%20app/a.png");
            assert_eq!(file_uri(Path::new("\\\\?\\C:\\work\\\u{43a}.png")), "file:///C:/work/%D0%BA.png", "the prefix of a followed path is left out");
            assert_eq!(file_uri(Path::new(r"\\server\share\a.png")), "file://server/share/a.png");
            assert_eq!(file_uri(Path::new(r"\\?\UNC\server\share\a.png")), "file://server/share/a.png");
        } else {
            assert_eq!(file_uri(Path::new("/work/my app/a.png")), "file:///work/my%20app/a.png");
            assert_eq!(file_uri(Path::new("/work/\u{43a}.png")), "file:///work/%D0%BA.png");
        }
    }

    #[test]
    fn a_message_has_its_words_inert_and_its_id_as_it_was_said() {
        let line = r#"{"jsonrpc":"2.0","id":"x\u001by","method":"m","params":{"t":["a\u001b]52;c;QQ==\u0007b",{"deep":"\u001b[31mc"}]}}"#;
        let Some(Message::Request { id, method, params }) = parse(line) else { panic!("a request") };
        assert_eq!((id, method.as_str()), (json!("x\u{1b}y"), "m"));
        assert_eq!(params, json!({"t": ["ab", {"deep": "c"}]}));
        let line = r#"{"jsonrpc":"2.0","id":3,"error":{"code":-1,"message":"no \u001b]52;c;QQ==\u0007token","data":"\u001b[1mwhy"}}"#;
        let Some(Message::Response { result: Err(failure), .. }) = parse(line) else { panic!("a failure") };
        assert_eq!((failure.message.as_str(), failure.said().as_str()), ("no token", "no token (why)"));
    }
}
