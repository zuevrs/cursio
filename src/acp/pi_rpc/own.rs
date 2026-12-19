//! The slash commands of the adapter `pi-acp` that pi's own list does not have: `/name`, `/export`, `/session` and `/autocompact`. The Thread lists them beside pi's, and a line typed with one is
//! answered here with the commands of pi's RPC that do the work (`set_session_name`, `export_html`, `get_session_stats`, `set_auto_compaction`) and the adapter's own words, as the agent's own
//! message, so that nothing is lost by taking this road instead of the adapter. The adapter's `/steering`, `/follow-up` and `/changelog` are not here.
//!
//! The line is a turn of the engine, like any prompt: it ends `end_turn` when the last command of pi's has been answered, well or not, and a Stop ends it `cancelled` at once (these commands take
//! a moment and there is no run to abort).

use super::*;

/// The commands for the Thread's list, in the adapter's words: the name, what it does and the hint for what is typed after it.
pub(super) const LISTED: [(&str, &str, Option<&str>); 4] = [
    ("autocompact", "Toggle automatic context compaction", Some("on|off|toggle")),
    ("export", "Export session to an HTML file in the session cwd", None),
    ("session", "Show session stats (messages, tokens, cost, session file)", None),
    ("name", "Set session display name", Some("<name>")),
];

/// What the usage lines say.
const NAME_USAGE: &str = "Usage: /name <name>";
const AUTOCOMPACT_USAGE: &str = "Usage: /autocompact on|off|toggle";
const NOTHING_TO_EXPORT: &str = "Nothing to export yet (no session messages). Send a prompt first.";
const NO_EXPORT_WHEN_READING: &str = "This session only reads, so it writes no file.";

/// What a typed line asks of these commands.
#[derive(Debug, PartialEq)]
pub(super) enum Own {
    /// `/name TEXT`: the name, on one line (empty where none was typed).
    Name(String),
    /// `/export`.
    Export,
    /// `/session`.
    Session,
    /// `/autocompact on|off|toggle`: what was asked; none turns it the other way.
    AutoCompact(Option<bool>),
    /// `/autocompact` with a word that is none of those.
    AutoCompactUsage,
}

/// What each command that one of these sent is for, and what it goes on with.
#[derive(Debug)]
pub(super) enum OwnStep {
    /// `set_session_name`: the name that was asked.
    Name(String),
    /// `get_session_stats`.
    Stats,
    /// `get_state`, for `/export`: whether the session holds messages.
    ExportState,
    /// `export_html`: the name of the file that was asked for.
    Export { name: String },
    /// `get_state`, for `/autocompact` with no word: what pi has now, to turn it the other way.
    AutoState,
    /// `set_auto_compaction`: what was asked.
    Auto(bool),
}

/// Whether a message is one of these commands, and which. A command that pi's own list names is pi's and goes to pi as it was typed, and so does a word that only begins like one
/// (`/names`, `/exporter`). The words after `/session` and `/export` are not read, as the adapter does not read them.
pub(super) fn own_command(text: &str, listed: &[Value]) -> Option<Own> {
    let line = text.trim().strip_prefix('/')?;
    let (name, rest) = match line.split_once(char::is_whitespace) {
        Some((name, rest)) => (name, rest.trim()),
        None => (line, ""),
    };
    if listed.iter().any(|command| word(command, "name").is_some_and(|listed| listed.trim_start_matches('/') == name)) {
        return None;
    }
    Some(match name {
        "name" => Own::Name(typed_name(rest)),
        "export" => Own::Export,
        "session" => Own::Session,
        "autocompact" => match rest.split_whitespace().next().map(|first| first.trim_matches(['"', '\'']).to_lowercase()).as_deref() {
            None | Some("" | "toggle") => Own::AutoCompact(None),
            Some("on" | "true" | "enable" | "enabled") => Own::AutoCompact(Some(true)),
            Some("off" | "false" | "disable" | "disabled") => Own::AutoCompact(Some(false)),
            Some(_) => Own::AutoCompactUsage,
        },
        _ => return None,
    })
}

/// The name that `/name` was typed with: on one line, with a run of blanks as one, and without the quotes that wrap the whole of it.
fn typed_name(rest: &str) -> String {
    let line = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    for quote in ['"', '\''] {
        if let Some(inner) = line.strip_prefix(quote).and_then(|inner| inner.strip_suffix(quote)) {
            return inner.trim().to_string();
        }
    }
    line
}

/// pi's words for what went wrong, as they stand after a colon: on one line, with no full stop and a small first letter where pi wrote a sentence (a name or an acronym keeps its capital).
fn after_colon(why: &str) -> String {
    let line = why.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = line.trim_end_matches('.');
    let mut letters = line.chars();
    match (letters.next(), letters.next()) {
        (Some(first), Some(second)) if first.is_uppercase() && !second.is_uppercase() => first.to_lowercase().chain(line.chars().skip(1)).collect(),
        _ => line.to_string(),
    }
}

/// A number of pi's as it is written (`0.0123`, `7`), none where the member is no number.
fn number(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

/// The lines that `/session` says, from pi's stats: only those that pi gave, in the adapter's words.
fn session_lines(stats: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(id) = word(stats, "sessionId") {
        lines.push(format!("Session: {id}"));
    }
    if let Some(file) = word(stats, "sessionFile") {
        lines.push(format!("Session file: {file}"));
    }
    if let Some(total) = number(stats.get("totalMessages")) {
        lines.push(format!("Messages: {total}"));
    }
    if let Some(cost) = number(stats.get("cost")) {
        lines.push(format!("Cost: {cost}"));
    }
    if let Some(tokens) = stats.get("tokens").filter(|tokens| tokens.is_object()) {
        let parts: Vec<String> = [("input", "in"), ("output", "out"), ("cacheRead", "cache read"), ("cacheWrite", "cache write"), ("total", "total")]
            .iter()
            .filter_map(|(key, label)| number(tokens.get(*key)).map(|count| format!("{label} {count}")))
            .collect();
        if !parts.is_empty() {
            lines.push(format!("Tokens: {}", parts.join(", ")));
        }
    }
    lines
}

/// The name of the file that `/export` asks for: the session's id with every character that is not a letter, a digit, `-` or `_` written as `_`.
fn export_name(session: &str) -> String {
    let safe: String = session.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' }).collect();
    format!("pi-session-{safe}.html")
}

fn words(text: impl Into<String>) -> Value {
    json!({"type": "text", "text": text.into()})
}

impl PiRpcBridge {
    /// A line of the engine that is one of these commands: the turn begins, and what pi must be asked goes out. A line that has nothing to ask (a usage) is answered at once.
    pub(super) fn own_begin(&mut self, id: Value, own: Own, to: &mut Outs) {
        self.turn = Some(Turn { id: id.clone(), compact: false, own: true, aborted: false, error: None, stop: None });
        let (step, command) = match own {
            Own::Name(name) if name.is_empty() => return self.own_ends(vec![words(NAME_USAGE)], to),
            Own::AutoCompactUsage => return self.own_ends(vec![words(AUTOCOMPACT_USAGE)], to),
            Own::Export if self.reads_only => return self.own_ends(vec![words(NO_EXPORT_WHEN_READING)], to),
            Own::Name(name) => (OwnStep::Name(name.clone()), json!({"type": "set_session_name", "name": name})),
            Own::Session => (OwnStep::Stats, json!({"type": "get_session_stats"})),
            Own::Export => (OwnStep::ExportState, json!({"type": "get_state"})),
            Own::AutoCompact(Some(on)) => (OwnStep::Auto(on), json!({"type": "set_auto_compaction", "enabled": on})),
            Own::AutoCompact(None) => (OwnStep::AutoState, json!({"type": "get_state"})),
        };
        self.ask(Asked::Own { turn: id, step }, command, to);
    }

    /// The words of the command are the agent's own message, and the turn ends well, as the adapter ends it: a command that failed says so in words and is no failure of the turn.
    fn own_ends(&mut self, blocks: Vec<Value>, to: &mut Outs) {
        let session = self.session_id();
        for content in blocks {
            to.update(&session, json!({"sessionUpdate": "agent_message_chunk", "content": content}));
        }
        if let Some(turn) = self.turn.take_if(|turn| turn.own) {
            to.answer(turn.id, json!({"stopReason": "end_turn"}));
        }
    }

    /// What pi answered to a command of one of these. The answer of a turn that was stopped, or that something else ended, is dropped: it says nothing to a person who has gone on.
    pub(super) fn own_answered(&mut self, turn: &Value, step: OwnStep, ok: bool, data: &Value, why: &str, to: &mut Outs) {
        if !self.turn.as_ref().is_some_and(|open| open.own && &open.id == turn) {
            return;
        }
        let session = self.session_id();
        let turn = turn.clone();
        let fails = |what: &str| vec![words(format!("{what}: {}", after_colon(why)))];
        match step {
            OwnStep::Name(name) => {
                if ok {
                    to.update(&session, json!({"sessionUpdate": "session_info_update", "title": name}));
                    self.own_ends(vec![words(format!("Session name set: {name}"))], to);
                } else {
                    // An older pi has no such command, and the adapter says what to do about it.
                    let hint = if why.to_lowercase().contains("set_session_name") { " This requires a newer pi version that supports `set_session_name` in RPC mode." } else { "" };
                    self.own_ends(vec![words(format!("Failed to set session name: {}{hint}", after_colon(why)))], to);
                }
            }
            OwnStep::Stats => {
                if !ok {
                    self.own_ends(fails("Failed to read session stats"), to);
                    return;
                }
                let lines = session_lines(data);
                let text = if lines.is_empty() { "pi gave no stats for this session.".to_string() } else { lines.join("\n") };
                self.own_ends(vec![words(text)], to);
            }
            OwnStep::ExportState => {
                if !ok {
                    self.own_ends(fails("Export failed"), to);
                    return;
                }
                // Only a session that pi says holds nothing is left alone: a state with no count is asked to export, and pi says why where it cannot.
                if data.get("messageCount").and_then(Value::as_u64) == Some(0) {
                    self.own_ends(vec![words(NOTHING_TO_EXPORT)], to);
                    return;
                }
                let name = export_name(&word(data, "sessionId").map(str::to_string).unwrap_or_else(|| self.session_id()));
                let mut command = json!({"type": "export_html"});
                if !self.cwd.is_empty() {
                    command["outputPath"] = json!(Path::new(&self.cwd).join(&name).to_string_lossy());
                }
                self.ask(Asked::Own { turn, step: OwnStep::Export { name } }, command, to);
            }
            OwnStep::Export { name } => {
                if !ok {
                    self.own_ends(fails("Export failed"), to);
                    return;
                }
                let Some(path) = word(data, "path") else {
                    self.own_ends(vec![words("Export failed: no output path returned by pi.")], to);
                    return;
                };
                let file = Path::new(path).file_name().and_then(|file| file.to_str()).unwrap_or(&name);
                // A path that no address tells (a volume that has no letter) is told as it is, in words, and not as the address of a computer that is not there.
                let link = match crate::acp::wire::escaped_file_uri(Path::new(path)) {
                    Some(uri) => json!({"type": "resource_link", "name": file, "uri": uri, "mimeType": "text/html", "title": "Session exported"}),
                    None => words(path),
                };
                self.own_ends(vec![words("Session exported: "), link], to);
            }
            OwnStep::AutoState => {
                if !ok {
                    self.own_ends(fails("Failed to set auto-compaction"), to);
                    return;
                }
                let on = !data.get("autoCompactionEnabled").and_then(Value::as_bool).unwrap_or(false);
                self.ask(Asked::Own { turn, step: OwnStep::Auto(on) }, json!({"type": "set_auto_compaction", "enabled": on}), to);
            }
            OwnStep::Auto(on) => {
                if ok {
                    self.own_ends(vec![words(format!("Auto-compaction {}.", if on { "enabled" } else { "disabled" }))], to);
                } else {
                    self.own_ends(fails("Failed to set auto-compaction"), to);
                }
            }
        }
    }

    /// A Stop while one of these commands waits for pi: the turn ends as stopped at once, and there is no run for an `abort` to reach.
    pub(super) fn own_stopped(&mut self, to: &mut Outs) -> bool {
        match self.turn.take_if(|turn| turn.own) {
            Some(turn) => {
                to.answer(turn.id, json!({"stopReason": "cancelled"}));
                true
            }
            None => false,
        }
    }
}
