//! pi's own protocol, `pi --mode rpc`, as the road of a Thread of pi in place of the adapter `pi-acp`: the commands that Cursio writes on pi's input, the records that pi writes on its output,
//! pure translators between them and the engine's messages, and a stateful stdio bridge (`PiRpcBridge`) that `cursio acp` puts between the engine and the program when the start
//! line is `pi --mode rpc` (`vendors::pi::is_rpc_line`). It is chosen by `vendors::pi::Route`: it is the default, and `route = "acp"` of `[agent_start.pi]` or `CURSIO_PI_ROUTE=acp` puts a Thread
//! on the adapter instead, which then runs as it always did.
//!
//! What a record is, in one table. The facts are those of pi's RPC mode as its own adapter `pi-acp`, a client of `pi --mode rpc`, uses it; no test runs a real pi, so a field that only a
//! real run can confirm is read loosely (a field that is missing is taken for the plain case):
//!
//! | pi writes                                   | the engine hears                                                                               |
//! |---------------------------------------------|------------------------------------------------------------------------------------------------|
//! | `response` of a command we asked            | the answer of the request that asked (`initialize`, `session/new`, `set_config_option`, ...)   |
//! | `message_update` `text_delta`               | `agent_message_chunk` (the first words after a thought wait `ANSWER_HOLD` for more thought)    |
//! | `message_update` `thinking_delta`           | `agent_thought_chunk`                                                                          |
//! | `message_end` of a shown extension message | `tool_call` and `tool_call_update` named by the extension, with its words (`extension_message_rows`) |
//! | `tool_execution_start` / `_update` / `_end` | `tool_call` / `tool_call_update` (in progress) / `tool_call_update` (completed or failed); pending while a question of leave is open |
//! | `queue_update`                              | nothing: it is read (a Stop empties the queue), and the Thread's own queue is never named by it  |
//! | `compaction_start` / `_end` (`auto_` too)   | `compaction_update` (in progress, completed, failed, cancelled)                                |
//! | `auto_retry_start` / `_end`                 | a `notice` (the tries), and the failure of the turn where the last try failed                  |
//! | `extension_error`                           | a `notice` of level error                                                                      |
//! | `extension_ui_request` dialog               | `elicitation/create` (the Thread's question card), answered by `extension_ui_response`         |
//! | `extension_ui_request` input `cursio:door`  | nothing: the address of the Thread's tools and its key are the answer, at once (`keep_door`)   |
//! | `extension_ui_request` notify / title       | a `notice` / `session_info_update`                                                             |
//! | `agent_end`, then `agent_settled`           | the answer of the turn's `session/prompt` (`end_turn`, `cancelled` or a failure), at the settle |
//! | any other kind, and any line that is no record | nothing (a line that is no record is noise, which the caller shows as a diagnostic)         |
//!
//! And the other way, what the engine says and the command that goes to pi: `session/prompt` is `prompt` (always with `streamingBehavior: "followUp"`, so that a prompt that finds pi at work
//! is queued and never refused), `/compact words` is `compact`, `/name`, `/export`, `/session` and `/autocompact` (the adapter's own commands, `own.rs`) are `set_session_name`,
//! `export_html`, `get_session_stats` and `set_auto_compaction`, `_session/steering` (Send now) is `steer`, a Stop is `abort` once (after a `clear_queue` where pi holds a queue, and with
//! `abort_retry` in a wait for a retry), `session/new` is `get_state`, `get_available_models`, `get_available_thinking_levels` and `get_commands` (and `new_session` where a session was open
//! already), `session/load` is `switch_session` where the session is another and `get_messages` for what was said in it, `session/fork` is `clone` of the session pi is in (after a `switch_session` where it is another),
//! or, where the request names the answer that the fork is made at (`_meta.jetbrains.air.fork`), `get_messages` and `get_fork_messages` and then `fork` at the message of the person
//! that follows that answer, `session/set_config_option` is `set_model` or `set_thinking_level`,
//! and the answer to a dialog is `extension_ui_response`.

use super::omp_rpc::{self, ExtensionUiRequest};
use super::*;
use crate::vendors::pi_rpc::STEER_METHOD;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod own;
use self::own::OwnStep;

#[cfg(any(test, test_support))]
mod stand_in;
#[cfg(test)]
mod compaction_tests;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod edits_told_tests;
// What an extension's own message, which pi draws in a box, is in the Thread.
#[cfg(test)]
mod extension_message_tests;
#[cfg(test)]
mod fork_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod own_tests;
#[cfg(test)]
mod records_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod side_tests;
#[cfg(test)]
mod door_tests;
// What a row says of a command of pi's: what it printed and its code, and none of pi's own words round them.
#[cfg(test)]
mod command_words_tests;
// A fork at the answer that the Thread names: pi's `get_fork_messages` and `fork`.
#[cfg(test)]
mod fork_at_tests;
// The call of a tool that nothing here has heard of: its own name, its arguments and its words.
#[cfg(test)]
mod unseen_tool_tests;
// A command that the person ran on pi's own screen, in a session that is loaded again.
#[cfg(test)]
mod person_command_tests;
// What the model thought, in a session that is loaded again.
#[cfg(test)]
mod thought_replay_tests;
// A compaction that pi made earlier, in a session that is loaded again.
#[cfg(test)]
mod compaction_replay_tests;
// A session that is loaded again draws what its turn drew.
#[cfg(test)]
mod reopen_tests;

#[cfg(test)]
mod leave_tests;

#[cfg(test)]
mod held_words_tests;

#[cfg(test)]
mod changes_together_tests;

/// The words of the refusal that asks a person to sign in: the adapter's own (`pi-acp`), so that the Thread says the same on both roads.
const SIGN_IN_WORDS: &str = "Authentication required: Configure an API key or log in with an OAuth provider.";

/// What a Thread is told when it is asked to go to a session by its id that no file of pi's names: pi opens a session in a running program by its file.
pub const NO_SUCH_SESSION: &str = "pi has no session by that name in its folder of sessions";

/// What a Thread is told when it asks to fork a session at an answer that the session does not hold, or at one that pi has no message of the person to fork before: nothing is forked, and the
/// Thread stays where it was.
const NO_SUCH_MESSAGE: &str = "pi has no message like that one in this session to fork at";

/// What a Thread is told when the request names the answer to fork at in words that cannot be read: it is no fork of the whole session, which would keep what the person cut away.
const UNREADABLE_POINT: &str = "the message to fork at is not named in words that pi's bridge can read";

/// The most commands that are waited for at once: a pi that answers none cannot make the table grow without end.
const MOST_ASKED: usize = 512;

/// The most dialogs that wait for an answer at once.
const MOST_DIALOGS: usize = 32;

/// The most calls of tools that are kept as not yet heard of again (`PiRpcBridge::quiet_calls`): a pi that never ends its calls cannot make the list grow without end.
const MOST_QUIET_CALLS: usize = 64;

/// How long the first words of an answer that comes after a thought wait for more thought to come. A provider that sends a little reasoning after its answer began would be shown as thought,
/// answer, thought, answer; with the words held the thought comes first and the answer after it. Nothing is cut: the words are told in their place when the time is up, when the
/// thought ends, or when the message does.
const ANSWER_HOLD: Duration = Duration::from_millis(200);

/// The most that is held of an answer: more than this is told at once, whatever the time.
const MOST_HELD_BYTES: usize = 4096;

/// The levels of thinking that `set_thinking_level` takes (`pi --help`: `--thinking <level>`): what the slider offers where pi does not say its own list (`get_available_thinking_levels`).
const LEVELS: [&str; 6] = ["off", "minimal", "low", "medium", "high", "xhigh"];

/// The most messages of a session that are told to the Thread when it goes back to it: the latest ones, so that a very long session cannot flood the Thread.
const MOST_REPLAYED: usize = 4000;

/// The longest line of a message that pi dropped that a notice repeats.
const MOST_DROPPED_WORDS: usize = 200;

/// What each command that is waited for is for, by the number in its id.
#[derive(Debug)]
enum Asked {
    /// `get_state`, and what is done with its answer.
    State(StateFor),
    /// `get_available_models`.
    Models,
    /// `get_available_thinking_levels`: the levels that the model on takes.
    Levels,
    /// `get_messages`: what was said in the session that a load goes back to.
    Messages,
    /// `get_commands`.
    Commands,
    /// The `prompt` of the turn that the engine began.
    Prompt,
    /// The `steer` of a request of the engine's (`_session/steering`), whose answer says what became of the message.
    Steer { id: Value },
    /// `abort`.
    Abort,
    /// `clear_queue` of a Stop: what pi had not taken in is told to the person, so that a line that was steered and never arrived is not lost without a word.
    ClearQueue,
    /// `set_model`, for the request that asked it.
    SetModel { id: Value },
    /// `set_thinking_level`, for the request that asked it, and the level that was asked.
    SetThinking { id: Value, level: String },
    /// `compact`, whose answer ends the turn that began it.
    Compact,
    /// `new_session` or `switch_session`: the session open that waits goes on with its answer.
    Switch,
    /// `get_session_stats`: the figures for the ring of the context and the cost.
    Stats,
    /// A command of one of the adapter's own slash commands, for the turn (the engine's request) that typed it: what it was for, and what is done with the answer (`own.rs`).
    Own { turn: Value, step: OwnStep },
    /// A command whose answer nobody waits for (`clear_queue`, `abort_compaction`, a reply to a dialog): its failure is no fault of the Thread's.
    Quiet,
    /// `clone`: pi makes a session of the one it is in, the whole branch it is on, and goes to it (`session/fork`): the session open that waits goes on with its answer.
    Fork,
    /// `get_messages`, asked to place a fork at an answer (`Cut`): what was said on the branch, not the replay of a load.
    CutSaid,
    /// `get_fork_messages`, asked to place a fork at an answer: the messages of the person on the branch, each with the `entryId` that `fork` takes.
    CutPeople,
    /// `fork` before a message of the person: pi makes a session of what came before that message and goes to it, as `clone` does of the whole branch.
    ForkCut,
}

/// Why `get_state` was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StateFor {
    /// The session that the engine asked to begin or to go back to.
    Open,
    /// What changed in a setting (the model that was set, the level that was set), so that the chips say what pi has now.
    Refresh,
    /// Whether the run that was said to end, or that was asked to stop, is over.
    Probe,
}

/// A request to begin or to go back to a session that waits for what pi answers.
#[derive(Debug)]
struct Opening {
    id: Value,
    state_in: bool,
    models_in: bool,
    levels_in: bool,
    /// The request is `session/load`, which tells what was said in the session (`get_messages`); `session/resume` and `session/new` tell none.
    wants_messages: bool,
    messages_in: bool,
    messages: Vec<Value>,
    /// Why it cannot go on, in pi's words, where `get_state` failed.
    failed: Option<String>,
    /// The request is `session/fork`: pi makes a session of one (`clone`) before it is read, and the session that is answered is the one it made.
    forking: bool,
    /// The `clone` of a fork was asked; a fork of a session that is not the one pi is in goes to that session first (`switch_session`).
    cloned: bool,
    /// The answer that the fork is made at, where the request names one: pi forks before a message of the person, so the message that follows the answer is looked for first.
    cut: Option<Cut>,
}

/// The answer of the agent that `session/fork` names to fork at (`_meta.jetbrains.air.fork`, `acp::ForkPoint`): the fingerprint of its words, which of the answers with those very words it
/// is, and what pi has said of the branch the session is on so far, from which the fork is placed.
#[derive(Debug)]
struct Cut {
    fingerprint: String,
    occurrence: usize,
    /// `get_messages`: what was said on the branch, in order.
    said: Option<Vec<Value>>,
    /// `get_fork_messages`: the messages of the person on the branch, in order, each with the `entryId` that `fork` takes and its exact words.
    people: Option<Vec<Value>>,
}

/// What pi is asked to do for a fork at an answer.
#[derive(Debug, PartialEq, Eq)]
enum Placed {
    /// `fork` before the message of the person that follows the answer, which this `entryId` names: pi keeps everything that came before it, the answer and what the agent did after it in
    /// the same turn.
    Before(String),
    /// No message of the person follows the answer: the branch ends there, and the whole of it is the fork (`clone`).
    Whole,
    /// The answer is not on the branch, or the message that follows it is not one that pi lists: nothing is forked.
    Nowhere,
}

/// The turn that the engine began and waits to have answered.
#[derive(Debug)]
struct Turn {
    id: Value,
    /// It is `/compact`: pi's `compact` answers it, and no run follows.
    compact: bool,
    /// It is one of the adapter's own commands (`/name`, `/export`, `/session`, `/autocompact`): pi's answers to what they ask end it, and no run follows (`own.rs`).
    own: bool,
    /// It was stopped (by a Stop, or pi ended its run as aborted).
    aborted: bool,
    /// What the model's last call said went wrong, in its words; none where the last call went well.
    error: Option<String>,
    /// How the model's last call ended (`stop`, `length`, `toolUse`, `aborted`, `error`).
    stop: Option<String>,
}

/// What a call of the bridge says: the lines for pi and the messages for the engine.
#[derive(Default)]
struct Outs {
    pi: Vec<String>,
    engine: Vec<Message>,
}

impl Outs {
    fn done(self) -> (Vec<String>, Vec<Message>) {
        (self.pi, self.engine)
    }

    /// A line of JSON-RPC that the engine reads as it reads an agent's: through `wire::parse`, which makes the words inert, reads the colours of a command's output and keeps the
    /// returns of a line that a command drew over, so that pi's words are treated as those of any agent.
    fn wire(&mut self, value: Value) {
        if let Some(message) = parse(&value.to_string()) {
            self.engine.push(message);
        }
    }

    fn update(&mut self, session: &str, update: Value) {
        self.wire(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
    }

    fn notice(&mut self, session: &str, level: &str, words: &str) {
        self.update(session, json!({"sessionUpdate": "notice", "level": level, "message": words}));
    }

    fn answer(&mut self, id: Value, result: Value) {
        self.wire(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    fn refuse(&mut self, id: Value, failure: Failure) {
        let mut error = json!({"code": failure.code, "message": failure.message});
        if let Some(data) = failure.data {
            error["data"] = data;
        }
        self.wire(json!({"jsonrpc": "2.0", "id": id, "error": error}));
    }
}

/// What of a message of the model was told last (`PiRpcBridge::last_told`): the first words of an answer that comes after a thought are held for a little (`ANSWER_HOLD`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum LastTold {
    Nothing,
    Thought,
    Answer,
}

/// Whether a request of an extension asks the person for leave: a choice or a yes or no. A text that it asks for is no leave.
fn asks_leave(request: &ExtensionUiRequest) -> bool {
    matches!(request, ExtensionUiRequest::Select { .. } | ExtensionUiRequest::Confirm { .. })
}

/// A failure of the engine's request, in words.
fn failed(code: i64, message: impl Into<String>) -> Failure {
    Failure { code, message: message.into(), data: None }
}

/// The way to sign in that pi offers: its own program, at the terminal, where `/login` lists every provider. It says no `type` and names the program in `_meta["terminal-auth"]`, which
/// the engine reads as a way that runs the program the Thread was started with (`auth::own_program`): `pi`, and not `pi --mode rpc`, which is no screen for a person.
fn door() -> Value {
    json!({
        "id": "pi_terminal_login",
        "name": "Launch pi in the terminal",
        "description": "Start pi in an interactive terminal to configure API keys or login",
        "_meta": {"terminal-auth": {"command": "pi", "args": [], "label": "Launch pi"}},
    })
}

/// What pi says when it has no sign-in for the model it was asked to use, as the words of the failure of a prompt: `No API key found for anthropic`, `No model selected. Use /login`,
/// the provider's own `401`, `invalid x-api-key`.
fn says_signed_out(words: &str) -> bool {
    let lower = words.to_lowercase();
    ["no api key", "api key found", "no model selected", "not logged in", "log in", "/login", "x-api-key", "invalid api key", "unauthorized", "authentication"]
        .iter()
        .any(|phrase| lower.contains(phrase))
        || lower.split(|ch: char| !ch.is_alphanumeric()).any(|word| word == "401")
}

/// The failure of a prompt or a compaction, with pi's words, and the code that makes the Thread ask for a sign-in where pi says it has none.
fn failure_of(words: &str) -> Failure {
    let words = words.trim();
    let words = if words.is_empty() { "pi failed and did not say why" } else { words };
    if says_signed_out(words) {
        Failure { code: AUTH_REQUIRED, message: words.to_string(), data: Some(json!({"authMethods": [door()]})) }
    } else {
        failed(INTERNAL_ERROR, words)
    }
}

/// The text of a JSON string member, trimmed, and none for an empty one.
fn word<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty())
}

/// `provider/id` of a model of pi's, the word that the model chip takes: an id that has a slash of its own (a router's `vendor/model`) is the provider's and keeps it.
fn model_value(model: &Value) -> Option<String> {
    let id = word(model, "id").or_else(|| word(model, "modelId"))?;
    Some(match word(model, "provider") {
        Some(provider) => format!("{provider}/{id}"),
        None => id.to_string(),
    })
}

/// Whether `/compact` and its words are what a message says, and the words that follow it.
fn compact_words(text: &str) -> Option<&str> {
    let rest = text.trim().strip_prefix("/compact")?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

/// What a compaction that failed is told as: pi's own words, with `Compaction failed` in front once. pi writes the prefix itself in most of its errors, so it is put in front only where the words
/// do not open with it, in any letter case, and where they do it is written the way the Thread knows it by (the Thread tells a failure once when the note opens with exactly these words, and again
/// when it does not).
fn compaction_failure_words(why: &str) -> String {
    let prefix = omp_rpc::COMPACTION_FAILED;
    let opens_with_it = why.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix));
    // The prefix ends at the end of a word: `Compaction failedover` is not it.
    let rest = why.get(prefix.len()..).filter(|rest| opens_with_it && !rest.starts_with(char::is_alphanumeric));
    match rest {
        Some(rest) if rest.trim_matches([':', ' ']).is_empty() => prefix.to_string(),
        Some(rest) => format!("{prefix}{rest}"),
        None => format!("{prefix}: {why}"),
    }
}

/// The words of a message and the pictures that go with it, from the blocks of a prompt: text goes as it is, a picture as pi's `images`, a file that is a link as a line that names its
/// path (pi reads the file itself, as it reads any file that a message names: the line is the one that the engine writes for an agent whose links lose their address), and a file that
/// was read for the message as the text of it under its path.
fn words_and_images(prompt: Option<&Value>) -> (String, Vec<Value>) {
    let (mut words, mut images) = (Vec::new(), Vec::new());
    for block in prompt.and_then(Value::as_array).into_iter().flatten() {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => words.push(block.get("text").and_then(Value::as_str).unwrap_or_default().to_string()),
            Some("image") => {
                if let Some(data) = word(block, "data") {
                    images.push(json!({"type": "image", "data": data, "mimeType": word(block, "mimeType").unwrap_or("image/png")}));
                }
            }
            Some("resource_link") => {
                if let Some(uri) = word(block, "uri") {
                    words.push(format!("Attached file: {}", path_of(uri)));
                }
            }
            Some("resource") => {
                let resource = block.get("resource").unwrap_or(&Value::Null);
                let place = word(resource, "uri").map(path_of);
                match (resource.get("text").and_then(Value::as_str), word(resource, "blob"), word(resource, "mimeType")) {
                    (Some(body), _, _) => words.push(match place {
                        Some(place) => format!("Attached file {place}:\n{body}"),
                        None => body.to_string(),
                    }),
                    (None, Some(blob), Some(mime)) if mime.starts_with("image/") => images.push(json!({"type": "image", "data": blob, "mimeType": mime})),
                    _ => {
                        if let Some(place) = place {
                            words.push(format!("Attached file: {place}"));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (words.join("\n"), images)
}

/// The path that an address of a file names, and any other address as it is.
fn path_of(uri: &str) -> String {
    super::dialect::normalize_path(uri).map(|span| span.path).unwrap_or_else(|| uri.to_string())
}

/// The file of a session of pi's by its id: `home/sessions/<folder>/<time>_<id>.jsonl`, as `omp_session_exists` looks for it. A name that is a path (or ends in `.jsonl`) is the file.
fn session_file_in(home: &Path, target: &str) -> Option<PathBuf> {
    if target.contains('/') || target.contains('\\') || target.ends_with(".jsonl") {
        return Some(PathBuf::from(target));
    }
    if target.len() < 8 || !target.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
        return None;
    }
    for folder in std::fs::read_dir(home.join("sessions")).ok()?.flatten() {
        for file in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let path = file.path();
            let named = path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with(".jsonl") && name.contains(target));
            if named {
                return Some(path);
            }
        }
    }
    None
}

/// The tools of pi's that only look: they read a file, search in files, list the files that a name matches and list a folder.
const READING_TOOLS: [&str; 4] = ["read", "grep", "find", "ls"];

/// The words that the one mode says of itself, which the card of pi says too (`vendors::pi`, `SideWay::words`).
const READS_ONLY_WORDS: &str = "Read-only: pi has only the tools that read (read, grep, find, ls), so it answers and changes nothing";

/// Whether a program that is started with `command` can only look: every list of tools that the line gives (`--tools a,b`, `--tools=a,b`) names tools that read, and at least one list is given. pi takes
/// the allowlist as the tools there are; a start with no list has all of pi's own, and so has one with a tool that writes, runs a program or one that is no tool of pi's at all.
fn reads_only(command: &[String]) -> bool {
    let mut lists = Vec::new();
    let mut words = command.iter();
    while let Some(word) = words.next() {
        if word == "--tools" {
            lists.push(words.next().map(String::as_str).unwrap_or_default());
        } else if let Some(list) = word.strip_prefix("--tools=") {
            lists.push(list);
        }
    }
    !lists.is_empty()
        && lists.iter().all(|list| {
            let list = list.trim_matches(['"', '\'']);
            list.split(',').all(|tool| READING_TOOLS.contains(&tool.trim()))
        })
}

/// What the bridge says of a session that was started with only the tools that read, as `session/new` answers it: the table of the cards reads the one mode from it (`chat_options::fixtures::pi_reading`),
/// since pi's own start lists no mode.
#[cfg(any(test, test_support))]
pub fn reading_session() -> Value {
    let command: Vec<String> = ["pi", "--mode", "rpc", "--tools", "read,grep,find,ls"].iter().map(|word| word.to_string()).collect();
    json!({"sessionId": "pi-s1", "configOptions": PiRpcBridge::for_command(&command).config_options()})
}

/// The file that a session named by the engine is in: by its id in pi's own folder of sessions, or the path that it is.
fn file_of(target: &str) -> Option<PathBuf> {
    let home = crate::sessions::Homes::here().map(|homes| homes.pi);
    home.as_deref().and_then(|home| session_file_in(home, target)).or_else(|| session_file_in(Path::new(""), target).filter(|_| target.contains('/')))
}

/// What a tool of pi's is, for the Thread's row: pi's tools are `read`, `write`, `edit`, `bash`, `grep`, `find` and `ls`, and an extension's are its own.
fn tool_kind(name: &str) -> &'static str {
    match name {
        "read" => "read",
        "write" | "edit" => "edit",
        "bash" => "execute",
        "grep" | "find" | "ls" => "search",
        _ => "other",
    }
}

/// The slash commands that the Thread lists, from pi's `get_commands` (extension commands, prompt templates and skills) and the ones that the bridge answers itself.
fn available_commands(commands: &[Value]) -> Vec<Value> {
    let mut list: Vec<Value> = commands
        .iter()
        .filter_map(|command| {
            let name = word(command, "name")?.trim_start_matches('/');
            if name.is_empty() {
                return None;
            }
            let about = word(command, "description").map(str::to_string).unwrap_or_else(|| {
                match word(command, "source") {
                    Some("extension") => "Extension command",
                    Some("prompt") => "Prompt template",
                    Some("skill") => "Skill",
                    _ => "Command",
                }
                .to_string()
            });
            Some(json!({"name": name, "description": about}))
        })
        .collect();
    if !list.iter().any(|command| command["name"] == "compact") {
        list.push(json!({"name": "compact", "description": "Compact the conversation to free context", "input": {"hint": "[instructions]"}}));
    }
    // The adapter's own commands (`own.rs`), each unless pi lists one of the same name: pi's keeps its words, and a line typed with it goes to pi.
    for (name, about, hint) in own::LISTED {
        if !list.iter().any(|command| command["name"] == name) {
            let mut entry = json!({"name": name, "description": about});
            if let Some(hint) = hint {
                entry["input"] = json!({"hint": hint});
            }
            list.push(entry);
        }
    }
    list
}

/// The row that a call of one of pi's tools begins in the Thread, in the shape that the adapter's rows have (`_meta.pi.tool` names the tool, and the arguments stand as they came), so
/// that the Thread reads a call of either road alike. The places that the arguments name are the row's `locations`.
fn tool_call_row(id: &str, name: &str, args: &Value) -> Value {
    let mut update = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "title": name,
        "kind": tool_kind(name),
        "status": "in_progress",
        "rawInput": args,
        "_meta": {"pi": {"tool": name}},
    });
    let places = omp_rpc::tool_locations(args, None);
    if !places.is_empty() {
        update["locations"] = json!(places);
    }
    update
}

/// The line that pi's `bash` writes where a command printed nothing. It is no output of the command, and the row has none.
const NO_OUTPUT: &str = "(no output)";

/// The words that begin the last line of a command that ended with a code, which pi's `bash` writes behind an empty line (`Command exited with code 2`) and fails the call with.
const EXIT_LINE: &str = "Command exited with code ";

/// The words of a block of a row's content, where the block says words.
fn block_words(block: &Value) -> Option<&str> {
    let inner = block.get("content")?;
    if inner.get("type").and_then(Value::as_str) == Some("text") { inner.get("text").and_then(Value::as_str) } else { None }
}

/// What came before pi's last line `Command exited with code N`, and N. The line is the last paragraph of the words, and something that is no number is no code.
fn code_behind(words: &str) -> Option<(&str, i64)> {
    let (printed, last) = words.rsplit_once("\n\n").unwrap_or(("", words));
    let code = last.strip_prefix(EXIT_LINE)?.parse().ok()?;
    Some((printed, code))
}

/// The words of a command of pi's as the row has them: what the command printed, and not pi's line for no output nor its last line for a code. That line is read only in a call that pi failed (it fails a command
/// that ends with a code, and a command that went well may print such a line itself), and the code goes where the code of every agent's command goes. The code that was read is given back.
fn command_said(content: &mut Vec<Value>, failed: bool) -> Option<i64> {
    let at = content.iter().rposition(|block| block_words(block).is_some())?;
    let words = block_words(&content[at])?.to_string();
    let (printed, code) = match failed.then(|| code_behind(&words)).flatten() {
        Some((printed, code)) => (printed, Some(code)),
        None => (words.as_str(), None),
    };
    if printed.is_empty() || printed == NO_OUTPUT {
        content.remove(at);
    } else if printed.len() != words.len() {
        content[at] = json!({"type": "content", "content": {"type": "text", "text": printed}});
    }
    code
}

/// What a call of a tool came to: completed or failed, what the tool returned as it came, and the words and the diff of it as the row's content.
fn tool_result_row(id: &str, name: &str, result: &Value, failed: bool) -> Value {
    let mut content = omp_rpc::tool_content(result);
    let mut raw = result.clone();
    if name == "bash"
        && let Some(code) = command_said(&mut content, failed)
        && let Some(fields) = raw.as_object_mut()
    {
        fields.insert("exitCode".to_string(), json!(code));
    }
    let mut update = json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": id,
        "status": if failed { "failed" } else { "completed" },
        "rawOutput": raw,
        "_meta": {"pi": {"tool": name}},
    });
    if !content.is_empty() {
        update["content"] = json!(content);
    }
    update
}

/// The rows of a message that an extension of pi sent to be shown (`role` `custom`, `display` true): pi draws it in a box of its own that the extension names, and it is no word of the model's, so the
/// Thread has it as a call of that name that printed it and not as a paragraph of the answer (a fork at an answer, and a copy of one, would take it for the model's). The id is made of the message
/// itself, so that the message told live and the same one told again from `get_messages` are one row's worth in the same place. None for a message that is not shown or has nothing to show.
fn extension_message_rows(message: &Value) -> Option<(Value, Value)> {
    if message.get("role").and_then(Value::as_str) != Some("custom") || message.get("display").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let content = match message.get("content")? {
        Value::String(text) => json!([{"type": "text", "text": text}]),
        blocks => blocks.clone(),
    };
    let has_words = said_in(message.get("content")).is_some();
    let has_picture = content.as_array().is_some_and(|blocks| blocks.iter().any(|block| block.get("type").and_then(Value::as_str) == Some("image") && block.get("data").is_some_and(Value::is_string)));
    if !has_words && !has_picture {
        return None;
    }
    let result = json!({"content": content});
    let name = word(message, "customType").unwrap_or("extension");
    let made = format!("{name}\n{}\n{content}", message.get("timestamp").map(Value::to_string).unwrap_or_default());
    let id = format!("extension-{}", &crate::chat_restart::fork_at::fingerprint(&made)[..12]);
    let mut call = tool_call_row(&id, name, &Value::Null);
    call["kind"] = json!("other");
    Some((call, tool_result_row(&id, name, &result, false)))
}

/// The rows of a command that the person ran themselves on pi's screen (`!line`, and `!!line`, which pi keeps from the model): pi has the line, what it printed and the code it ended with as a message of
/// its own (`bashExecution`) and draws it in a box. The Thread has it as the call of pi's `bash` and its end, so that a session that is loaded again shows what pi's screen shows; the Thread
/// itself never makes such a message (a line typed in it is asked of the agent in words). A command that was cancelled, or that ended with a code, has failed. The id is made of the message itself,
/// as an extension's is. None for a message that has no line.
fn person_command_rows(message: &Value) -> Option<(Value, Value)> {
    let line = word(message, "command")?;
    let printed = message.get("output").and_then(Value::as_str).unwrap_or_default();
    let code = message.get("exitCode").and_then(Value::as_i64);
    let cancelled = message.get("cancelled").and_then(Value::as_bool).unwrap_or(false);
    let mut result = json!({"content": [{"type": "text", "text": printed}]});
    if let Some(code) = code {
        result["exitCode"] = json!(code);
    }
    let made = format!("{line}\n{}\n{printed}", message.get("timestamp").map(Value::to_string).unwrap_or_default());
    let id = format!("command-{}", &crate::chat_restart::fork_at::fingerprint(&made)[..12]);
    let failed = cancelled || code.is_some_and(|code| code != 0);
    Some((tool_call_row(&id, "bash", &json!({"command": line})), tool_result_row(&id, "bash", &result, failed)))
}

/// The words of a message's content: a text as it is, or the text blocks of a list joined; none where there are none.
fn said_in(content: Option<&Value>) -> Option<String> {
    let text = match content? {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(""),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

/// What was said in a session, as the updates that a load tells before it is answered: the person's words, pi's thoughts and answers, and the row of each tool call with what it came to, in the order
/// they stand in `get_messages` (the adapter tells the same, from the same answer), what an extension showed as a row of its own (`extension_message_rows`) and a command that the person ran on pi's
/// screen (`person_command_rows`), and the note of a compaction that pi made. A message of another kind (the summary of a branch) is not told, and of a very long session only the latest `MOST_REPLAYED`
/// messages are.
fn replay(messages: &[Value], session: &str, to: &mut Outs) {
    // The arguments of a call, kept from the message that made it until the message that holds its result.
    let mut calls: HashMap<String, (String, Value)> = HashMap::new();
    for message in &messages[messages.len().saturating_sub(MOST_REPLAYED)..] {
        match message.get("role").and_then(Value::as_str).unwrap_or_default() {
            "user" => {
                if let Some(text) = said_in(message.get("content")) {
                    to.update(session, json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": text}}));
                }
            }
            "assistant" => {
                // What the model thought, as the live turn told it (`thinking_delta`): before its words, and nothing of a block that pi redacted or that has no words.
                let thoughts = message.get("content").and_then(Value::as_array).into_iter().flatten().filter(|block| {
                    block.get("type").and_then(Value::as_str) == Some("thinking") && block.get("redacted").and_then(Value::as_bool) != Some(true)
                });
                for thought in thoughts.filter_map(|block| word(block, "thinking")) {
                    to.update(session, json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": thought}}));
                }
                if let Some(text) = said_in(message.get("content")) {
                    to.update(session, json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}));
                }
                for block in message.get("content").and_then(Value::as_array).into_iter().flatten() {
                    if let (Some("toolCall"), Some(id)) = (block.get("type").and_then(Value::as_str), word(block, "id"))
                        && calls.len() < MOST_REPLAYED
                    {
                        calls.insert(id.to_string(), (word(block, "name").unwrap_or("tool").to_string(), block.get("arguments").cloned().unwrap_or(Value::Null)));
                    }
                }
            }
            // What an extension showed in the session: a row of its own, where pi draws a box.
            "custom" => {
                if let Some((call, result)) = extension_message_rows(message) {
                    to.update(session, call);
                    to.update(session, result);
                }
            }
            // A compaction that pi made earlier in the session: the note that a compaction ends with while the Thread watches one, where pi draws its summary in a box. The summary is not told: it is
            // a page of the model's own, and a note that held all of it would bury the words that follow.
            "compactionSummary" => {
                let mut update = json!({"sessionUpdate": "compaction_update", "status": "completed"});
                if let Some(before) = message.get("tokensBefore").and_then(Value::as_u64) {
                    update["tokensBefore"] = json!(before);
                }
                to.update(session, update);
            }
            // A command that the person ran on pi's screen: the row of a command, where pi draws a box.
            "bashExecution" => {
                if let Some((call, result)) = person_command_rows(message) {
                    to.update(session, call);
                    to.update(session, result);
                }
            }
            "toolResult" => {
                let Some(id) = word(message, "toolCallId") else { continue };
                let (called, args) = calls.remove(id).unwrap_or_else(|| ("tool".to_string(), Value::Null));
                let name = word(message, "toolName").unwrap_or(&called);
                let failed = message.get("isError").and_then(Value::as_bool).unwrap_or(false);
                to.update(session, tool_call_row(id, name, &args));
                to.update(session, tool_result_row(id, name, message, failed));
            }
            _ => {}
        }
    }
}

/// The words of a message of the person in what pi says of a branch (`get_messages`), as `get_fork_messages` gives them: the text blocks of its content, none where it has no words.
fn people_words(message: &Value) -> Option<String> {
    if message.get("role").and_then(Value::as_str) != Some("user") {
        return None;
    }
    said_in(message.get("content"))
}

/// Where a fork at an answer is made, from what pi says of the branch: `said` is `get_messages` and `people` is `get_fork_messages`. The answer is told by the SHA-256 of its words and by which of the
/// answers with those very words it is, from the first, as the Thread counts them. pi forks BEFORE a message of the person, and the answer that the Thread names is the last that the fork keeps, so the
/// fork is made before the first message of the person that follows that answer; where none follows, the answer ends the branch and the whole of it is kept. The answers are told as `replay` tells them to
/// the Thread (the text blocks of one message of the agent make one answer). The message of the person is found in pi's list by its words and by how many messages with the same words come after it, so that a
/// branch that pi compacted, whose `get_messages` holds fewer messages than the list to fork at, is read right too; an answer that is not on the branch, or a message that the list has not, is no place to fork.
fn place(said: &[Value], people: &[Value], fingerprint: &str, occurrence: usize) -> Placed {
    let answers: Vec<usize> = said
        .iter()
        .enumerate()
        .filter(|(_, message)| message.get("role").and_then(Value::as_str) == Some("assistant"))
        .filter(|(_, message)| said_in(message.get("content")).is_some_and(|words| crate::chat_restart::fork_at::fingerprint(&words) == fingerprint))
        .map(|(at, _)| at)
        .collect();
    let Some(&answer) = occurrence.checked_sub(1).and_then(|nth| answers.get(nth)) else { return Placed::Nowhere };
    let Some((next, words)) = said.iter().enumerate().skip(answer + 1).find_map(|(at, message)| people_words(message).map(|words| (at, words))) else { return Placed::Whole };
    let words = words.trim();
    // The messages of the person with these very words that come after this one, and those in pi's list that have them: the message is as far from the end of the one as of the other.
    let later = said.iter().skip(next + 1).filter_map(people_words).filter(|other| other.trim() == words).count();
    let same: Vec<&Value> = people.iter().filter(|entry| word(entry, "text") == Some(words)).collect();
    match same.len().checked_sub(later + 1).and_then(|at| same.get(at)).and_then(|entry| word(entry, "entryId")) {
        Some(entry) => Placed::Before(entry.to_string()),
        None => Placed::Nowhere,
    }
}

/// The answer that a `session/fork` names to fork at (`_meta.jetbrains.air.fork`): the SHA-256 of its words (`sha256:` and 64 hex digits) and which of the answers with those words it is. None where the
/// request names none, which is a fork of the whole session; an error where it names one in words that cannot be read, for a fork of the whole session is what a person who cut the Thread at an
/// answer must never be given.
fn cut_of(params: &Value) -> Result<Option<Cut>, &'static str> {
    let Some(point) = params.pointer("/_meta/jetbrains/air/fork").filter(|point| !point.is_null()) else { return Ok(None) };
    let fingerprint = word(point, "messageFingerprint").map(|text| text.strip_prefix("sha256:").unwrap_or(text).to_ascii_lowercase());
    let occurrence = point.get("messageOccurrence").and_then(Value::as_u64).filter(|nth| *nth > 0).and_then(|nth| usize::try_from(nth).ok());
    match (fingerprint, occurrence) {
        (Some(fingerprint), Some(occurrence)) if fingerprint.len() == 64 && fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            Ok(Some(Cut { fingerprint, occurrence, said: None, people: None }))
        }
        _ => Err(UNREADABLE_POINT),
    }
}

/// The bridge between the engine of a Thread and `pi --mode rpc`: the engine speaks JSON-RPC (ACP) to it, and it speaks pi's records. It holds what a turn needs to be ended once and
/// at the right time: whether pi is at work, whether it stops, retries or compacts, and what became of the model's last call.
pub struct PiRpcBridge {
    /// The number of the last command that was sent: its id is `c<number>`.
    seq: u64,
    asked: BTreeMap<u64, Asked>,
    /// The id that pi gives the session, and the one the program was started in (`--session`), none where it was not.
    session: String,
    started_in: Option<String>,
    /// The folder that the engine said the session works in: where `/export` puts its file. Empty where it said none.
    cwd: String,
    /// A session was opened in this program already: the next one is pi's `new_session`.
    opened: bool,
    opening: Option<Opening>,
    /// What `get_state` said last.
    state: Option<Value>,
    models: Vec<Value>,
    /// Whether the list of models was read: a list that is read and is empty means that pi has no sign-in.
    models_listed: bool,
    thinking: String,
    /// The levels of thinking that pi says the model on takes; none where it did not say (the slider then offers the six that `--thinking` names).
    levels: Option<Vec<String>>,
    commands: Vec<Value>,
    commands_in: bool,
    turn: Option<Turn>,
    /// pi is in a run that has not settled (`agent_start` was said, and nothing has said that it will not go on).
    streaming: bool,
    /// `agent_end` was said and the settle is waited for.
    ended: bool,
    /// pi tries the model's call again after a failure, or compacts, or will go on after a compaction: the run is not over.
    retrying: bool,
    compacting: bool,
    /// A compaction was told (started or ended) since the manual one was asked: a pi that says it need not be told again from the answer of `compact`.
    compaction_told: bool,
    expect_more: bool,
    /// pi has said `agent_settled` at least once: from then on a run is over when it says so, and the state is not asked.
    settled_seen: bool,
    /// An `abort` was sent and the run is not seen to be over: a second Stop sends nothing.
    aborting: bool,
    /// A Stop came before pi said `agent_start`: pi was still taking the prompt in, so the `abort` reached no run, and it is sent again when the run begins.
    abort_at_start: bool,
    /// What pi's own queue held when it last said.
    pi_queued: bool,
    /// The tokens of the context as the model's last call used it, for the ring.
    last_context: u64,
    dialogs: HashMap<u64, ExtensionUiRequest>,
    next_dialog: u64,
    /// The calls of tools that pi began (`tool_execution_start`) and has said nothing of since: an extension that asks for leave before a tool runs asks it in this time, and the question is about them.
    quiet_calls: Vec<String>,
    /// The calls among them that were told as not begun (`pending`) while such a question was open, and are told as at work when it is answered.
    held_calls: Vec<String>,
    /// What of the model's message in hand was told last: a thought or its answer.
    last_told: LastTold,
    /// The first words of an answer that came after a thought, and when they began to wait for more thought (`ANSWER_HOLD`).
    held_words: Option<(String, Instant)>,
    /// How long they wait: `ANSWER_HOLD`.
    hold: Duration,
    /// The program was started with only the tools that read (`reads_only`): what a side is asked to be.
    reads_only: bool,
    /// Where the tools of the Thread are, as the engine named them in the request that began or went back to a session (`keep_door`): the address and its key as one line of JSON, which only the extension of pi is told, by the
    /// answer to its one dialog (`vendors::pi_rpc::DOOR_DIALOG`). It is in no update, notice or question, and in no file.
    door: Option<String>,
}

impl Default for PiRpcBridge {
    fn default() -> Self {
        PiRpcBridge::new()
    }
}

// `from_engine` and `from_pi` take `&mut self` and say whose line they read, as the bridge of omp's `from_engine` does.
#[allow(clippy::wrong_self_convention)]
impl PiRpcBridge {
    pub fn new() -> PiRpcBridge {
        PiRpcBridge {
            seq: 0,
            asked: BTreeMap::new(),
            session: String::new(),
            started_in: None,
            cwd: String::new(),
            opened: false,
            opening: None,
            state: None,
            models: Vec::new(),
            models_listed: false,
            thinking: String::new(),
            levels: None,
            commands: Vec::new(),
            commands_in: false,
            turn: None,
            streaming: false,
            ended: false,
            retrying: false,
            compacting: false,
            compaction_told: false,
            expect_more: false,
            settled_seen: false,
            aborting: false,
            abort_at_start: false,
            pi_queued: false,
            last_context: 0,
            dialogs: HashMap::new(),
            next_dialog: 0,
            quiet_calls: Vec::new(),
            held_calls: Vec::new(),
            last_told: LastTold::Nothing,
            held_words: None,
            hold: ANSWER_HOLD,
            reads_only: false,
            door: None,
        }
    }

    /// The bridge of a program that is started with `command`: where the line says `--session ID`, the program opens in that session, and a request to go to it is answered at once.
    pub fn for_command(command: &[String]) -> PiRpcBridge {
        let mut bridge = PiRpcBridge::new();
        bridge.started_in = command
            .windows(2)
            .find(|pair| pair[0] == "--session")
            .map(|pair| pair[1].clone())
            .or_else(|| command.iter().find_map(|word| word.strip_prefix("--session=").map(str::to_string)))
            .filter(|id| !id.is_empty());
        bridge.reads_only = reads_only(command);
        bridge
    }

    /// What a command of pi's is: a line of JSON with a `type` and no `jsonrpc`. The reader of pi's output writes its replies (to a dialog) on the same channel as the engine's lines, and
    /// they pass here on their way to pi, as they are.
    fn is_command_line(line: &str) -> bool {
        serde_json::from_str::<Value>(line.trim()).is_ok_and(|value| value.get("type").and_then(Value::as_str).is_some() && value.get("jsonrpc").is_none())
    }

    /// The session's id for the updates that are told: the one pi gave, and the one that the program started in until pi has said it.
    fn session_id(&self) -> String {
        if self.session.is_empty() { self.started_in.clone().unwrap_or_default() } else { self.session.clone() }
    }

    /// The folder that a request to begin or go back to a session names, kept for the file that `/export` writes.
    fn keep_cwd(&mut self, params: &Value) {
        if let Some(cwd) = word(params, "cwd") {
            self.cwd = cwd.to_string();
        }
    }

    /// The address of Cursio's tools that a request to begin or go back to a session names (the entry of the Thread's door: its url and the Authorization header that carries its key), kept to be told to the extension of pi
    /// that asks for it. A request that names none leaves the address that was named: it is the Thread's for as long as the program lives.
    fn keep_door(&mut self, params: &Value) {
        let own = params.get("mcpServers").and_then(Value::as_array).and_then(|servers| {
            servers.iter().find(|server| word(server, "type") == Some("http") && word(server, "name") == Some(crate::mcp_setup::NAME))
        });
        let Some(own) = own else { return };
        let authorization = own
            .get("headers")
            .and_then(Value::as_array)
            .and_then(|headers| headers.iter().find(|header| word(header, "name").is_some_and(|name| name.eq_ignore_ascii_case("authorization"))))
            .and_then(|header| word(header, "value"));
        if let (Some(url), Some(authorization)) = (word(own, "url"), authorization) {
            self.door = Some(json!({"url": url, "authorization": authorization}).to_string());
        }
    }

    /// Sends a command to pi under an id of its own, remembering what the answer is for.
    fn ask(&mut self, what: Asked, mut command: Value, to: &mut Outs) {
        self.seq += 1;
        command["id"] = json!(format!("c{}", self.seq));
        self.asked.insert(self.seq, what);
        while self.asked.len() > MOST_ASKED {
            self.asked.pop_first();
        }
        to.pi.push(command.to_string());
    }

    // ---- from the engine ------------------------------------------------------------------------------------------------------------------------------

    /// A line that the engine wrote: the lines that go to pi, and the messages that go back to the engine at once.
    pub fn from_engine(&mut self, line: &str) -> (Vec<String>, Vec<Message>) {
        let mut to = Outs::default();
        if Self::is_command_line(line) {
            to.pi.push(line.trim().to_string());
            return to.done();
        }
        let Some(message) = parse(line) else { return to.done() };
        match message {
            Message::Request { id, method, params } => self.engine_asks(id, &method, &params, &mut to),
            Message::Notice { method, params } => self.engine_says(&method, &params, &mut to),
            Message::Response { id, result } => self.engine_answers(&id, result, &mut to),
        }
        to.done()
    }

    fn engine_asks(&mut self, id: Value, method: &str, params: &Value, to: &mut Outs) {
        match method {
            "initialize" => to.answer(
                id,
                json!({
                    "protocolVersion": PROTOCOL,
                    "agentInfo": {"name": "pi", "title": "Pi", "version": "rpc"},
                    // A session can be made of another (`session/fork`: pi's `clone`), which is what a Thread's Fork and a side begin with.
                    // The Thread's tools are given at an address (`mcpCapabilities.http`): the extension of pi is told where it is, and puts the tool that asks the person among pi's own (`keep_door`). No tool server is started here.
                    "agentCapabilities": {"loadSession": true, "sessionCapabilities": {"fork": {}}, "mcpCapabilities": {"http": true}, "promptCapabilities": {"image": true, "embeddedContext": true}},
                    "authMethods": [door()],
                    // The request that takes a message into the turn that runs (`vendors::pi_rpc::STEER_METHOD`): the engine asks it of an agent that says so here, and only of that one.
                    "_meta": {"steering": {"supported": true}},
                }),
            ),
            "session/new" => {
                self.keep_cwd(params);
                self.keep_door(params);
                self.open(id, None, false, to)
            }
            "session/load" | "session/resume" => {
                self.keep_cwd(params);
                self.keep_door(params);
                let target = word(params, "sessionId").unwrap_or_default().to_string();
                // A load tells what was said in the session; a resume only goes on from it.
                self.open(id, Some(target), method == "session/load", to);
            }
            "session/fork" => {
                self.keep_cwd(params);
                self.keep_door(params);
                let source = word(params, "sessionId").unwrap_or_default().to_string();
                match cut_of(params) {
                    Ok(cut) => self.fork(id, source, cut, to),
                    Err(words) => to.refuse(id, failed(-32602, words)),
                }
            }
            "session/prompt" => self.prompt(id, params, to),
            STEER_METHOD => self.steer(id, params, to),
            "session/set_config_option" => self.set_option(id, params, to),
            "session/set_model" => {
                let value = word(params, "modelId").unwrap_or_default().to_string();
                self.set_model(id, &value, to);
            }
            "session/cancel" => {
                self.stop(to);
                to.answer(id, json!({}));
            }
            other => to.refuse(id, failed(NO_SUCH_METHOD, format!("pi has no {other}"))),
        }
    }

    fn engine_says(&mut self, method: &str, _params: &Value, to: &mut Outs) {
        if method == "session/cancel" {
            self.stop(to);
        }
    }

    /// The engine's answer to a dialog that pi asked (`elicitation/create`): what the person chose, as pi takes it.
    fn engine_answers(&mut self, id: &Value, result: Result<Value, Failure>, to: &mut Outs) {
        let Some(number) = id.as_u64() else { return };
        let Some(request) = self.dialogs.remove(&number) else { return };
        let reply = match result {
            Ok(value) => omp_rpc::elicitation_reply_to_extension_ui(request.id(), &request, &value),
            Err(_) => omp_rpc::ExtensionUiResponse::cancelled(request.id()),
        };
        to.pi.push(reply.to_json_line());
        // The leave was given or refused: the calls that waited for it are at work, or pi ends them, which it says by itself.
        if asks_leave(&request) {
            let session = self.session_id();
            self.release_calls(&session, to);
        }
    }

    /// A session to begin (`session/new`) or to go back to (`session/load`). The first of a program is the one that pi started in: it is asked what it is. A later one is pi's own
    /// `new_session`, and one that is another than the session pi is in goes there by its file (`switch_session`).
    fn open(&mut self, id: Value, go_to: Option<String>, replay: bool, to: &mut Outs) {
        if let Some(old) = self.opening.take() {
            to.refuse(old.id, failed(INTERNAL_ERROR, "another session was asked for before this one was ready"));
        }
        self.opening = Some(Opening {
            id,
            state_in: false,
            models_in: false,
            levels_in: false,
            wants_messages: replay,
            messages_in: !replay,
            messages: Vec::new(),
            failed: None,
            forking: false,
            cloned: false,
            cut: None,
        });
        match go_to.filter(|target| !target.is_empty()) {
            Some(target) if target != self.session && Some(&target) != self.started_in.as_ref() => {
                match file_of(&target) {
                    Some(file) => {
                        self.session.clear();
                        self.ask(Asked::Switch, json!({"type": "switch_session", "sessionPath": file.to_string_lossy()}), to);
                    }
                    None => {
                        if let Some(opening) = self.opening.take() {
                            to.refuse(opening.id, failed(-32602, NO_SUCH_SESSION));
                        }
                    }
                }
            }
            Some(_) => self.read_session(to),
            None if self.opened => {
                self.session.clear();
                self.ask(Asked::Switch, json!({"type": "new_session"}), to);
            }
            None => self.read_session(to),
        }
    }

    /// A session to make of another (`session/fork`): pi's `clone` makes one of the session that it is in and goes to it, so a session that is another is gone to first. What the engine is
    /// answered is what a session that begins is (its id, and the options for the model and the level), because the session that was made is the one that the Thread goes on in; a Thread that
    /// is a fork goes back to it for what was said in it (`session/load`), and a side does not. The session that was forked is left as it was: pi writes the new one in a file of its own. Where the request
    /// names the answer to fork at (`cut`), pi's `fork` makes the session in place of `clone`, from what came before the message of the person that follows that answer (`fork_now`).
    fn fork(&mut self, id: Value, source: String, cut: Option<Cut>, to: &mut Outs) {
        if let Some(old) = self.opening.take() {
            to.refuse(old.id, failed(INTERNAL_ERROR, "another session was asked for before this one was ready"));
        }
        self.opening = Some(Opening {
            id,
            state_in: false,
            models_in: false,
            levels_in: false,
            wants_messages: false,
            messages_in: true,
            messages: Vec::new(),
            failed: None,
            forking: true,
            cloned: false,
            cut,
        });
        let here = source.is_empty() || source == self.session || Some(&source) == self.started_in.as_ref();
        if here {
            self.fork_now(to);
            return;
        }
        match file_of(&source) {
            Some(file) => {
                self.session.clear();
                self.ask(Asked::Switch, json!({"type": "switch_session", "sessionPath": file.to_string_lossy()}), to);
            }
            None => {
                if let Some(opening) = self.opening.take() {
                    to.refuse(opening.id, failed(-32602, NO_SUCH_SESSION));
                }
            }
        }
    }

    /// pi is in the session that is forked: it is asked to make one of it, the whole branch (`clone`), or, where the answer to fork at is named, it is asked what was said on the branch and which messages of the
    /// person it lists, and the fork is placed when both are in (`place_cut`).
    fn fork_now(&mut self, to: &mut Outs) {
        let mut cutting = false;
        if let Some(opening) = self.opening.as_mut() {
            opening.cloned = true;
            cutting = opening.cut.is_some();
        }
        if cutting {
            self.ask(Asked::CutSaid, json!({"type": "get_messages"}), to);
            self.ask(Asked::CutPeople, json!({"type": "get_fork_messages"}), to);
        } else {
            self.ask(Asked::Fork, json!({"type": "clone"}), to);
        }
    }

    /// What pi said of the branch is in, both of the two things: the fork is made before the message of the person that follows the answer, or of the whole branch where none follows, or it is refused
    /// where the answer is not on the branch.
    fn place_cut(&mut self, to: &mut Outs) {
        let placed = match self.opening.as_ref().and_then(|opening| opening.cut.as_ref()) {
            Some(Cut { said: Some(said), people: Some(people), fingerprint, occurrence }) => place(said, people, fingerprint, *occurrence),
            _ => return,
        };
        match placed {
            Placed::Before(entry) => self.ask(Asked::ForkCut, json!({"type": "fork", "entryId": entry}), to),
            Placed::Whole => self.ask(Asked::Fork, json!({"type": "clone"}), to),
            Placed::Nowhere => self.refuse_opening(failed(-32602, NO_SUCH_MESSAGE), to),
        }
    }

    /// The session that waits to be opened is refused, and the Thread stays where it was.
    fn refuse_opening(&mut self, failure: Failure, to: &mut Outs) {
        if let Some(opening) = self.opening.take() {
            to.refuse(opening.id, failure);
        }
    }

    /// What pi answered to the `clone` or the `fork` that makes the session of a fork: it is refused in pi's own words where pi refused, and in `refusal` where an extension cancelled it, and the Thread
    /// stays where it was; else pi is in the session that it made, and its id is what `get_state` says now.
    fn fork_answered(&mut self, ok: bool, data: &Value, why: String, refusal: &str, to: &mut Outs) {
        let cancelled = data.get("cancelled").and_then(Value::as_bool).unwrap_or(false);
        if !ok || cancelled {
            self.refuse_opening(failed(INTERNAL_ERROR, if ok { refusal.to_string() } else { why }), to);
            return;
        }
        self.session.clear();
        self.read_session(to);
    }

    /// What pi said of the branch to place a fork at an answer: `said` is `get_messages`, and else `get_fork_messages`. The fork is placed when both are in, and refused in pi's own words where pi refused.
    fn cut_told(&mut self, ok: bool, why: String, data: &Value, said: bool, to: &mut Outs) {
        if !ok {
            self.refuse_opening(failed(INTERNAL_ERROR, why), to);
            return;
        }
        let messages = data.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
        if let Some(cut) = self.opening.as_mut().and_then(|opening| opening.cut.as_mut()) {
            if said {
                cut.said = Some(messages);
            } else {
                cut.people = Some(messages);
            }
        }
        self.place_cut(to);
    }

    /// What the engine needs to open a session: pi's state (the session's id, the model, the level), the models it can use and the levels the model takes, its commands, and for a load
    /// what was said in the session.
    fn read_session(&mut self, to: &mut Outs) {
        self.models_listed = false;
        self.commands_in = false;
        self.levels = None;
        self.ask(Asked::State(StateFor::Open), json!({"type": "get_state"}), to);
        self.ask(Asked::Models, json!({"type": "get_available_models"}), to);
        self.ask(Asked::Levels, json!({"type": "get_available_thinking_levels"}), to);
        self.ask(Asked::Commands, json!({"type": "get_commands"}), to);
        if self.opening.as_ref().is_some_and(|opening| opening.wants_messages) {
            self.ask(Asked::Messages, json!({"type": "get_messages"}), to);
        }
    }

    /// The turn that the engine begins: a prompt, or `/compact`. A second one while a turn waits is refused and never sent: the engine has one prompt open at a time.
    fn prompt(&mut self, id: Value, params: &Value, to: &mut Outs) {
        if self.turn.is_some() {
            to.refuse(id, failed(INTERNAL_ERROR, "pi has not ended the turn that it is at work on"));
            return;
        }
        let (text, images) = words_and_images(params.get("prompt"));
        if text.trim().is_empty() && images.is_empty() {
            to.answer(id, json!({"stopReason": "end_turn"}));
            return;
        }
        self.aborting = false;
        if let Some(instructions) = compact_words(&text) {
            self.turn = Some(Turn { id, compact: true, own: false, aborted: false, error: None, stop: None });
            self.compaction_told = false;
            let mut command = json!({"type": "compact"});
            if !instructions.is_empty() {
                command["customInstructions"] = json!(instructions);
            }
            self.ask(Asked::Compact, command, to);
            return;
        }
        // The adapter's own commands: answered with commands of pi's and the adapter's words (`own.rs`). A line with a picture is a prompt, as it is for the adapter.
        if images.is_empty()
            && let Some(own) = own::own_command(&text, &self.commands)
        {
            self.own_begin(id, own, to);
            return;
        }
        self.turn = Some(Turn { id, compact: false, own: false, aborted: false, error: None, stop: None });
        // A prompt that finds pi at work (a run that the Thread did not begin) is queued behind it and not refused: pi says `queued`, and the turn is answered when pi settles.
        let mut command = json!({"type": "prompt", "message": text, "streamingBehavior": "followUp"});
        if !images.is_empty() {
            command["images"] = json!(images);
        }
        self.ask(Asked::Prompt, command, to);
    }

    /// A message that is sent now, into the turn that runs. Where nothing is at work the message is the next prompt (`promptRequired`: no fault and no note), and where pi is it goes in
    /// as `steer`, which pi delivers after the tool that is at work and before the next call of the model; pi's answer says what became of it.
    fn steer(&mut self, id: Value, params: &Value, to: &mut Outs) {
        let (text, images) = words_and_images(params.get("prompt"));
        if !self.streaming || self.aborting || (text.trim().is_empty() && images.is_empty()) {
            to.answer(id, json!({"outcome": "promptRequired"}));
            return;
        }
        let mut command = json!({"type": "steer", "message": text});
        if !images.is_empty() {
            command["images"] = json!(images);
        }
        self.ask(Asked::Steer { id }, command, to);
    }

    /// A Stop. Once: what pi holds in its own queue is emptied first (`abort` leaves it, and a message that was steered would begin the next run the moment this one ends), then pi is asked
    /// to abort, and to stop a wait for a retry or a compaction where one is on. A second Stop while the first is not seen to have worked sends nothing; nothing at work, nothing to stop.
    fn stop(&mut self, to: &mut Outs) {
        // One of the adapter's own commands is waiting for pi's answer: there is no run to abort, and the turn is stopped at once.
        if self.own_stopped(to) {
            return;
        }
        if self.aborting || (!self.streaming && self.turn.is_none() && !self.compacting) {
            return;
        }
        self.aborting = true;
        let compact = self.turn.as_ref().is_some_and(|turn| turn.compact);
        if let Some(turn) = self.turn.as_mut() {
            turn.aborted = true;
        }
        // A prompt that pi is still taking in (no `agent_start` yet) has no run for an `abort` to reach, and the run would begin all the same: the abort is sent again when it does.
        if !self.streaming && self.turn.is_some() && !compact {
            self.abort_at_start = true;
        }
        if self.pi_queued {
            self.ask(Asked::ClearQueue, json!({"type": "clear_queue"}), to);
        }
        self.ask(Asked::Abort, json!({"type": "abort"}), to);
        if self.retrying {
            self.ask(Asked::Quiet, json!({"type": "abort_retry"}), to);
        }
        if self.compacting || compact {
            self.ask(Asked::Quiet, json!({"type": "abort_compaction"}), to);
        }
    }

    fn set_option(&mut self, id: Value, params: &Value, to: &mut Outs) {
        let config = word(params, "configId").or_else(|| word(params, "id")).unwrap_or_default();
        let value = word(params, "value").unwrap_or_default();
        match config {
            "model" => self.set_model(id, value, to),
            "thinking" | "thought_level" => {
                // The levels that pi said the model takes, or the six that its flag names where it did not say.
                let takes = match &self.levels {
                    Some(levels) => levels.iter().any(|level| level == value),
                    None => LEVELS.contains(&value),
                };
                if !takes {
                    to.refuse(id, failed(-32602, format!("pi has no thinking level {value}")));
                    return;
                }
                self.ask(Asked::SetThinking { id, level: value.to_string() }, json!({"type": "set_thinking_level", "level": value}), to);
            }
            // The one value there is, taken where it is the mode already (a side that is held to it asks nothing of pi).
            "mode" if self.reads_only && value == "plan" => to.answer(id, json!({"configOptions": self.config_options()})),
            other => to.refuse(id, failed(-32602, format!("pi has no setting {other}"))),
        }
    }

    fn set_model(&mut self, id: Value, value: &str, to: &mut Outs) {
        let Some((provider, model)) = self.model_named(value) else {
            to.refuse(id, failed(-32602, format!("pi names a model as provider/model, not {value}")));
            return;
        };
        let mut command = json!({"type": "set_model", "modelId": model});
        if let Some(provider) = provider {
            command["provider"] = json!(provider);
        }
        self.ask(Asked::SetModel { id }, command, to);
    }

    /// The provider and the id that pi knows the model `value` by (`model_value` made `value` of them), where it is a model that pi listed: the entry of the list says each, and the place of
    /// a slash in `value` says neither, for a provider may be named by an address (`a/b`) and a model may be listed with no provider at all, which pi then matches by its id alone. A value that
    /// the list does not have (it is older than pi's own settings) is cut at its first slash as before, and pi says whether it has such a model; one with no slash to cut at is none.
    fn model_named(&self, value: &str) -> Option<(Option<String>, String)> {
        if let Some(model) = self.models.iter().find(|model| model_value(model).as_deref() == Some(value)) {
            let id = word(model, "id").or_else(|| word(model, "modelId"))?;
            return Some((word(model, "provider").map(str::to_string), id.to_string()));
        }
        let (provider, model) = value.split_once('/').filter(|(provider, model)| !provider.is_empty() && !model.is_empty())?;
        Some((Some(provider.to_string()), model.to_string()))
    }

    // ---- from pi --------------------------------------------------------------------------------------------------------------------------------------

    /// A line that pi wrote: none where it is no record (a line of JSON with a `type`), which the caller shows as the diagnostic it is; else the lines for pi (what it must be answered)
    /// and the messages for the engine.
    pub fn from_pi(&mut self, line: &str) -> Option<(Vec<String>, Vec<Message>)> {
        // A string that pi cut between the halves of a letter is read with the replacement character in its place (`lone_halves`).
        let record: Value = crate::lone_halves::value_of(line.trim())?;
        let kind = record.get("type").and_then(Value::as_str)?.to_string();
        let mut to = Outs::default();
        // Words of an answer that wait are told before anything that is no part of the message goes on: its end, a call, a question, an answer to a command.
        if kind != "message_update" {
            self.release_words(&mut to);
        }
        match kind.as_str() {
            "response" => self.answered(&record, &mut to),
            "extension_ui_request" => self.dialog(&record, &mut to),
            other => self.event(other, &record, &mut to),
        }
        Some(to.done())
    }

    /// What pi answered to a command.
    fn answered(&mut self, record: &Value, to: &mut Outs) {
        let command = record.get("command").and_then(Value::as_str).unwrap_or_default();
        let ok = record.get("success").and_then(Value::as_bool).unwrap_or(false);
        let data = record.get("data").cloned().unwrap_or(Value::Null);
        let why = word(record, "error").unwrap_or("pi gave no reason").to_string();
        let session = self.session_id();
        let number = record.get("id").and_then(Value::as_str).and_then(|id| id.strip_prefix('c')).and_then(|n| n.parse::<u64>().ok());
        let Some(what) = number.and_then(|number| self.asked.remove(&number)) else {
            // A line of ours that pi could not read is no answer to any command: the prompt is the one whose loss would hold a turn for good, so it is the one that is given up.
            // A prompt that failed after pi had said that it took it (an older pi says so first and the error after) fails the turn too.
            let lost = (command == "parse" || command == "prompt") && !ok;
            if lost {
                to.notice(&session, "error", &format!("pi said: {why}"));
                if self.turn.as_ref().is_some_and(|turn| !turn.compact) {
                    self.fail_turn(&why, to);
                }
            }
            return;
        };
        match what {
            Asked::State(purpose) => {
                if !ok {
                    if purpose == StateFor::Open
                        && let Some(opening) = self.opening.as_mut()
                    {
                        opening.failed = Some(why);
                        opening.state_in = true;
                        self.try_to_open(to);
                    }
                    return;
                }
                self.learn_state(&data);
                match purpose {
                    StateFor::Open => {
                        if let Some(opening) = self.opening.as_mut() {
                            opening.state_in = true;
                        }
                        self.try_to_open(to);
                    }
                    StateFor::Refresh => to.update(&self.session_id(), json!({"sessionUpdate": "config_option_update", "configOptions": self.config_options()})),
                    StateFor::Probe => {
                        // A Stop that came before the run began waits for the run: pi is idle now, and is about to begin the one that must be aborted.
                        if (self.ended || self.aborting) && !self.abort_at_start && self.run_is_over(&data) {
                            self.finish_run(to);
                        }
                    }
                }
            }
            Asked::Models => {
                self.models_listed = ok;
                if ok {
                    self.models = data.get("models").and_then(Value::as_array).cloned().unwrap_or_default();
                }
                if let Some(opening) = self.opening.as_mut() {
                    opening.models_in = true;
                    self.try_to_open(to);
                }
            }
            Asked::Levels => {
                // The levels of this model, in pi's own words; a pi that does not say them leaves the slider with the six that `--thinking` names.
                let said: Vec<String> = data
                    .get("levels")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|level| level.as_str().map(str::trim).filter(|level| !level.is_empty()).map(str::to_string))
                    .collect();
                self.levels = (ok && !said.is_empty()).then_some(said);
                match self.opening.as_mut() {
                    Some(opening) => {
                        opening.levels_in = true;
                        self.try_to_open(to);
                    }
                    None if self.opened => to.update(&session, json!({"sessionUpdate": "config_option_update", "configOptions": self.config_options()})),
                    None => {}
                }
            }
            Asked::Messages => {
                if let Some(opening) = self.opening.as_mut() {
                    opening.messages_in = true;
                    if ok {
                        opening.messages = data.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
                    }
                    self.try_to_open(to);
                }
            }
            Asked::Commands => {
                if ok {
                    self.commands = data.get("commands").and_then(Value::as_array).cloned().unwrap_or_default();
                }
                self.commands_in = true;
                if self.opening.is_none() && self.opened {
                    to.update(&session, json!({"sessionUpdate": "available_commands_update", "availableCommands": available_commands(&self.commands)}));
                }
            }
            Asked::Prompt => {
                if !ok {
                    self.fail_turn(&why, to);
                } else if data.get("disposition").and_then(Value::as_str) == Some("handled") {
                    // An extension's command ran and no run began: there is nothing to wait for, and the turn is over.
                    self.answer_turn(to);
                }
            }
            Asked::Steer { id } => {
                if ok {
                    // pi holds the message until the tool that is at work ends: a Stop in that time empties pi's queue (a `queue_update` takes this back when it says the queue is empty).
                    self.pi_queued = true;
                    to.answer(id, json!({"outcome": "injected"}));
                } else {
                    to.refuse(id, failed(INTERNAL_ERROR, why));
                }
            }
            Asked::ClearQueue => {
                // pi says what it dropped: the person is told of a line that was steered or queued and never taken in, and can say it again.
                self.pi_queued = false;
                if ok {
                    for key in ["steering", "followUp"] {
                        for line in data.get(key).and_then(Value::as_array).into_iter().flatten() {
                            let words = line.as_str().or_else(|| line.get("text").and_then(Value::as_str)).map(str::trim).filter(|words| !words.is_empty());
                            if let Some(words) = words {
                                to.notice(&session, "info", &format!("pi had not taken this message in when the run was stopped: {}", crate::graphemes::head(words, MOST_DROPPED_WORDS)));
                            }
                        }
                    }
                }
            }
            Asked::Abort => {
                if ok {
                    // Whether anything was left to end is asked: a run that had already ended says nothing more, and the turn would wait for ever.
                    self.ask(Asked::State(StateFor::Probe), json!({"type": "get_state"}), to);
                } else {
                    self.aborting = false;
                    to.notice(&session, "error", &format!("pi did not stop: {why}"));
                }
            }
            Asked::SetModel { id } => {
                if !ok {
                    to.refuse(id, failed(INTERNAL_ERROR, why));
                    return;
                }
                if data.get("id").is_some() {
                    self.state.get_or_insert_with(|| json!({}))["model"] = data.clone();
                }
                // The levels that pi said were the old model's.
                self.levels = None;
                to.answer(id, json!({"configOptions": self.config_options()}));
                // pi brings the level to what the model can do, and the chips say what it has now (and which levels the new model takes).
                self.ask(Asked::State(StateFor::Refresh), json!({"type": "get_state"}), to);
                self.ask(Asked::Levels, json!({"type": "get_available_thinking_levels"}), to);
            }
            Asked::SetThinking { id, level } => {
                if !ok {
                    to.refuse(id, failed(INTERNAL_ERROR, why));
                    return;
                }
                self.thinking = level;
                to.answer(id, json!({"configOptions": self.config_options()}));
                self.ask(Asked::State(StateFor::Refresh), json!({"type": "get_state"}), to);
            }
            Asked::Compact => {
                let Some(turn) = self.turn.take_if(|turn| turn.compact) else { return };
                if !ok && !turn.aborted {
                    to.refuse(turn.id, failure_of(&why));
                    return;
                }
                if ok && !self.compaction_told {
                    // An older pi says nothing of a manual compaction but this answer.
                    let mut update = json!({"sessionUpdate": "compaction_update", "status": "completed"});
                    for (key, from) in [("tokensBefore", "tokensBefore"), ("summary", "summary")] {
                        if let Some(value) = data.get(from).filter(|value| !value.is_null()) {
                            update[key] = value.clone();
                        }
                    }
                    to.update(&session, update);
                }
                let stop = if turn.aborted { "cancelled" } else { "end_turn" };
                to.answer(turn.id, json!({"stopReason": stop}));
                // No run follows a manual compaction, so nothing else says that it is over.
                self.aborting = false;
                self.compacting = false;
                self.ask(Asked::Stats, json!({"type": "get_session_stats"}), to);
            }
            Asked::Switch => {
                let cancelled = data.get("cancelled").and_then(Value::as_bool).unwrap_or(false);
                if !ok || cancelled {
                    if let Some(opening) = self.opening.take() {
                        let words = if ok { "pi did not go to that session".to_string() } else { why };
                        to.refuse(opening.id, failed(INTERNAL_ERROR, words));
                    }
                    return;
                }
                // A fork goes on from the session it went to: pi makes one of it.
                if self.opening.as_ref().is_some_and(|opening| opening.forking && !opening.cloned) {
                    self.fork_now(to);
                    return;
                }
                self.read_session(to);
            }
            Asked::Fork => self.fork_answered(ok, &data, why, "pi did not make a session of that one", to),
            Asked::CutSaid => self.cut_told(ok, why, &data, true, to),
            Asked::CutPeople => self.cut_told(ok, why, &data, false, to),
            Asked::ForkCut => self.fork_answered(ok, &data, why, "pi did not fork at that message", to),
            Asked::Stats => {
                if ok && let Some(update) = self.usage_update(&data) {
                    to.update(&session, update);
                }
            }
            Asked::Own { turn, step } => self.own_answered(&turn, step, ok, &data, &why, to),
            Asked::Quiet => {}
        }
    }

    /// What `get_state` says, kept: the session's id, the model and the level. An answer that is no object (a word, a list, a number) says none of them and leaves what was kept as it was:
    /// the kept state is an object or nothing, which is what the model that is set later is written into (`Asked::SetModel`).
    fn learn_state(&mut self, state: &Value) {
        if let Some(id) = word(state, "sessionId") {
            self.session = id.to_string();
        }
        if let Some(level) = word(state, "thinkingLevel") {
            self.thinking = level.to_string();
        }
        if state.is_object() {
            self.state = Some(state.clone());
        }
    }

    /// The session is open when its state, its models, the levels of its model and, for a load, what was said in it are in: what was said is told first (a load tells it before it is answered),
    /// then the session is answered with the options for the model and the level, or refused with the words that ask for a sign-in where pi lists no model that it has a key for.
    fn try_to_open(&mut self, to: &mut Outs) {
        if !self.opening.as_ref().is_some_and(|opening| opening.state_in && opening.models_in && opening.levels_in && opening.messages_in) {
            return;
        }
        let Some(opening) = self.opening.take() else { return };
        if let Some(why) = opening.failed {
            to.refuse(opening.id, failed(INTERNAL_ERROR, why));
            return;
        }
        if self.models_listed && self.models.is_empty() {
            to.refuse(opening.id, Failure { code: AUTH_REQUIRED, message: SIGN_IN_WORDS.to_string(), data: Some(json!({"authMethods": [door()]})) });
            return;
        }
        self.opened = true;
        let session = self.session_id();
        replay(&opening.messages, &session, to);
        to.answer(opening.id, json!({"sessionId": session, "configOptions": self.config_options()}));
        if self.commands_in {
            to.update(&session, json!({"sessionUpdate": "available_commands_update", "availableCommands": available_commands(&self.commands)}));
        }
        if let Some(title) = self.state.as_ref().and_then(|state| word(state, "sessionName")) {
            to.update(&session, json!({"sessionUpdate": "session_info_update", "title": title}));
        }
        self.ask(Asked::Stats, json!({"type": "get_session_stats"}), to);
    }

    /// The model that pi has on, as the chip says it.
    fn current_model(&self) -> String {
        self.state.as_ref().and_then(|state| state.get("model")).and_then(model_value).unwrap_or_default()
    }

    /// The model and the thinking level as options of the session, in the shape that the adapter's are (the ids `model` and `thought_level`, a model's value `provider/id` and its name
    /// `provider/name`, so that the chip says the same on both roads): the model with the models that pi lists, and the level with the levels that pi says the model takes (a model that does
    /// not reason has `off` only, where pi did not say).
    fn config_options(&self) -> Vec<Value> {
        let current = self.current_model();
        let mut choices: Vec<Value> = self
            .models
            .iter()
            .filter_map(|model| {
                let value = model_value(model)?;
                let name = word(model, "name").or_else(|| word(model, "id")).or_else(|| word(model, "modelId")).unwrap_or(&value);
                let shown = match word(model, "provider") {
                    Some(provider) => format!("{provider}/{name}"),
                    None => name.to_string(),
                };
                Some(json!({"value": value, "name": shown}))
            })
            .collect();
        if choices.is_empty() && !current.is_empty() {
            choices.push(json!({"value": current, "name": current}));
        }
        let mut options = Vec::new();
        if !choices.is_empty() {
            let shown = if current.is_empty() { choices[0]["value"].as_str().unwrap_or_default().to_string() } else { current.clone() };
            options.push(json!({"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": shown, "options": choices}));
        }
        let on = self.models.iter().find(|model| model_value(model).as_deref() == Some(current.as_str())).or_else(|| self.state.as_ref().and_then(|state| state.get("model")));
        let reasons = on.and_then(|model| model.get("reasoning")).and_then(Value::as_bool).unwrap_or(true);
        let levels: Vec<String> = match &self.levels {
            Some(said) => said.clone(),
            None => (if reasons { &LEVELS[..] } else { &LEVELS[..1] }).iter().map(|level| level.to_string()).collect(),
        };
        let level = if levels.contains(&self.thinking) { self.thinking.clone() } else { levels[0].clone() };
        // The name of a level is the word with a capital; pi's own word may begin with any letter, so the first character is the one that is raised, never a byte.
        let named: Vec<Value> = levels
            .iter()
            .map(|level| {
                let mut letters = level.chars();
                let name = letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default();
                json!({"value": level, "name": name})
            })
            .collect();
        options.push(json!({"id": "thought_level", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": level, "options": named}));
        if self.reads_only {
            // The one start that is told to the engine as a mode that only reads: a program that has only the tools that look answers and changes nothing, which is what a side asks of its agent
            // (`Options::side`). The mode is no switch: it is the only value there is.
            options.push(json!({
                "id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "plan",
                "options": [{"value": "plan", "name": "Read only", "description": READS_ONLY_WORDS}],
            }));
        }
        options
    }

    /// Whether the run that was said to end (or that was asked to stop) is over, by what `get_state` says: pi is not at work and holds nothing in its queue, and nothing says that it will
    /// go on by itself (a retry, a compaction, the run that a compaction brings back).
    fn run_is_over(&self, state: &Value) -> bool {
        let flag = |key: &str| state.get(key).and_then(Value::as_bool).unwrap_or(false);
        !flag("isStreaming")
            && !flag("isCompacting")
            && state.get("pendingMessageCount").and_then(Value::as_u64).unwrap_or(0) == 0
            && !self.retrying
            && !self.compacting
            && !self.expect_more
    }

    /// The figures of the ring of the context and the cost, from `get_session_stats` and what the model's last call used.
    fn usage_update(&self, stats: &Value) -> Option<Value> {
        let used = stats.pointer("/contextUsage/tokens").and_then(Value::as_u64).filter(|tokens| *tokens > 0).unwrap_or(self.last_context);
        let size = stats
            .pointer("/contextUsage/contextWindow")
            .and_then(Value::as_u64)
            .or_else(|| self.state.as_ref().and_then(|state| state.pointer("/model/contextWindow")).and_then(Value::as_u64))
            .unwrap_or(0);
        let cost = stats.get("cost").and_then(Value::as_f64).filter(|cost| cost.is_finite() && *cost > 0.0);
        if used == 0 && cost.is_none() {
            return None;
        }
        let mut update = json!({"sessionUpdate": "usage_update", "used": used});
        if size > 0 {
            update["size"] = json!(size);
        }
        if let Some(cost) = cost {
            update["cost"] = json!({"amount": cost, "currency": "USD"});
        }
        Some(update)
    }

    /// The turn ends with a failure, in pi's words. What pi was at work on, if it was at work, is not touched: a prompt that pi refused began no run.
    fn fail_turn(&mut self, why: &str, to: &mut Outs) {
        self.release_words(to);
        if let Some(turn) = self.turn.take() {
            to.refuse(turn.id, failure_of(why));
        }
        self.aborting = false;
        self.abort_at_start = false;
    }

    /// The turn ends as the run did: stopped, failed in the model's last call, or well.
    fn answer_turn(&mut self, to: &mut Outs) {
        self.release_words(to);
        let Some(turn) = self.turn.take() else { return };
        if turn.aborted {
            to.answer(turn.id, json!({"stopReason": "cancelled"}));
        } else if let Some(error) = turn.error {
            to.refuse(turn.id, failure_of(&error));
        } else {
            let reason = if turn.stop.as_deref() == Some("length") { "max_tokens" } else { "end_turn" };
            to.answer(turn.id, json!({"stopReason": reason}));
        }
        self.aborting = false;
        self.abort_at_start = false;
    }

    /// What is true when no run is at work.
    fn run_ends(&mut self) {
        self.streaming = false;
        self.ended = false;
        self.retrying = false;
        self.compacting = false;
        self.expect_more = false;
        self.aborting = false;
        self.abort_at_start = false;
        self.quiet_calls.clear();
        self.held_calls.clear();
        self.last_told = LastTold::Nothing;
    }

    /// The run is over, and pi will not go on by itself: the turn is answered, what waited for answers that will not come is taken back, and the figures are asked for.
    fn finish_run(&mut self, to: &mut Outs) {
        let session = self.session_id();
        self.answer_turn(to);
        self.run_ends();
        self.pi_queued = false;
        for (number, _) in std::mem::take(&mut self.dialogs) {
            to.engine.push(Message::Notice { method: "$/cancel_request".to_string(), params: json!({"requestId": number}) });
        }
        if !session.is_empty() {
            self.ask(Asked::Stats, json!({"type": "get_session_stats"}), to);
        }
    }

    /// A pi that says no `agent_settled` is asked whether its run is over when what held the run open ends: its one answer at `agent_end` may have said that it was compacting or waiting to try again, and no
    /// later word of its ends the turn, which would then wait for a Stop.
    fn ask_if_over(&mut self, to: &mut Outs) {
        if self.ended && !self.settled_seen {
            self.ask(Asked::State(StateFor::Probe), json!({"type": "get_state"}), to);
        }
    }

    /// Whether a question of an extension that asks for leave (a choice, or a yes or no) is open.
    fn leave_asked(&self) -> bool {
        self.dialogs.values().any(asks_leave)
    }

    /// A call of a tool begins. Where a question about leave is open it has not run, and its row is begun as not begun (`pending`).
    fn call_begins(&mut self, id: &str, row: &mut Value) {
        if self.quiet_calls.iter().any(|call| call == id) {
            return;
        }
        if self.quiet_calls.len() >= MOST_QUIET_CALLS {
            let gone = self.quiet_calls.remove(0);
            self.held_calls.retain(|call| *call != gone);
        }
        self.quiet_calls.push(id.to_string());
        if self.leave_asked() {
            row["status"] = json!("pending");
            self.held_calls.push(id.to_string());
        }
    }

    /// pi said something more of a call (what it printed, or its end): it has run, whatever a question about leave says.
    fn call_spoke(&mut self, id: &str) {
        self.quiet_calls.retain(|call| call != id);
        self.held_calls.retain(|call| call != id);
    }

    /// A question about leave was put to the person: the calls that pi began and has said nothing of since wait for the answer, and are told as not begun (`pending`).
    fn hold_calls(&mut self, session: &str, to: &mut Outs) {
        for id in self.quiet_calls.clone() {
            if !self.held_calls.contains(&id) {
                to.update(session, json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "pending"}));
                self.held_calls.push(id);
            }
        }
    }

    /// A question about leave was answered, or taken back. Where no other is open the calls that waited for it are told as at work (`in_progress`).
    fn release_calls(&mut self, session: &str, to: &mut Outs) {
        if self.leave_asked() {
            return;
        }
        for id in std::mem::take(&mut self.held_calls) {
            if self.quiet_calls.contains(&id) {
                to.update(session, json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "in_progress"}));
            }
        }
    }

    /// Words of the model's answer, told as they come. The first words of an answer that comes after a thought wait a little (`ANSWER_HOLD`) in case the thought goes on, and are told in their
    /// place behind it.
    fn answer_words(&mut self, words: &str, to: &mut Outs) {
        if let Some((held, _)) = self.held_words.as_mut() {
            held.push_str(words);
            if held.len() >= MOST_HELD_BYTES {
                self.release_words(to);
            }
        } else if self.last_told == LastTold::Thought && !self.hold.is_zero() && words.len() < MOST_HELD_BYTES {
            self.held_words = Some((words.to_string(), Instant::now()));
        } else {
            to.update(&self.session_id(), json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}}));
            self.last_told = LastTold::Answer;
        }
    }

    /// A thought of the model, told as it comes: in front of the words of an answer that wait.
    fn thought_words(&mut self, words: &str, to: &mut Outs) {
        to.update(&self.session_id(), json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": words}}));
        self.last_told = LastTold::Thought;
    }

    /// The words of an answer that wait are told now, behind what was thought while they waited.
    fn release_words(&mut self, to: &mut Outs) {
        if let Some((words, _)) = self.held_words.take() {
            to.update(&self.session_id(), json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}}));
            self.last_told = LastTold::Answer;
        }
    }

    /// The words that wait are told when their time is up. The bridge has no clock of its own, and the time is seen at the next record of the message.
    fn release_if_due(&mut self, to: &mut Outs) {
        if self.held_words.as_ref().is_some_and(|(_, since)| since.elapsed() >= self.hold) {
            self.release_words(to);
        }
    }

    /// What pi says as it goes.
    fn event(&mut self, kind: &str, record: &Value, to: &mut Outs) {
        let session = self.session_id();
        match kind {
            "agent_start" => {
                self.streaming = true;
                self.ended = false;
                self.expect_more = false;
                self.last_told = LastTold::Nothing;
                // The Stop that came while pi was still taking the prompt in: the run exists now, so the abort has something to reach.
                if std::mem::take(&mut self.abort_at_start) {
                    self.aborting = true;
                    if self.pi_queued {
                        self.ask(Asked::ClearQueue, json!({"type": "clear_queue"}), to);
                    }
                    self.ask(Asked::Abort, json!({"type": "abort"}), to);
                }
            }
            "agent_end" => {
                self.ended = true;
                if let Some(last) = record.get("messages").and_then(Value::as_array).and_then(|messages| messages.iter().rev().find(|message| message["role"] == "assistant")) {
                    self.last_call(last);
                }
                // A pi that does not say `agent_settled` is asked: its state says whether it is over.
                if !self.settled_seen {
                    self.ask(Asked::State(StateFor::Probe), json!({"type": "get_state"}), to);
                }
            }
            "agent_settled" => {
                self.settled_seen = true;
                self.finish_run(to);
            }
            "turn_end" => {
                if let Some(message) = record.get("message") {
                    self.last_call(message);
                }
            }
            "message_start" => self.last_told = LastTold::Nothing,
            "message_update" => {
                self.release_if_due(to);
                let event = record.get("assistantMessageEvent").unwrap_or(&Value::Null);
                let delta = event.get("delta").and_then(Value::as_str).filter(|delta| !delta.is_empty());
                match (event.get("type").and_then(Value::as_str), delta) {
                    (Some("text_delta"), Some(delta)) => self.answer_words(delta, to),
                    (Some("thinking_delta"), Some(delta)) => self.thought_words(delta, to),
                    // The thought is over, or the message is: there is no more of it for the words to wait for.
                    (Some("thinking_end" | "done" | "error"), _) => self.release_words(to),
                    _ => {}
                }
            }
            "message_end" => {
                self.last_told = LastTold::Nothing;
                if let Some(message) = record.get("message") {
                    if message["role"] == "assistant" {
                        self.last_call(message);
                    } else if self.turn.is_some()
                        && let Some((call, result)) = extension_message_rows(message)
                    {
                        // A message that an extension shows while a prompt is open (the output of its command, or of its hook in a run) is a row of that turn; one that comes with no prompt open has no turn to be in.
                        to.update(&session, call);
                        to.update(&session, result);
                    }
                }
            }
            "tool_execution_start" => {
                let Some(id) = word(record, "toolCallId") else { return };
                let name = word(record, "toolName").unwrap_or("tool");
                let mut row = tool_call_row(id, name, record.get("args").unwrap_or(&Value::Null));
                self.call_begins(id, &mut row);
                to.update(&session, row);
            }
            "tool_execution_update" => {
                let Some(id) = word(record, "toolCallId") else { return };
                self.call_spoke(id);
                let mut content = record.get("partialResult").map(omp_rpc::tool_content).unwrap_or_default();
                // Where a command has printed nothing yet pi's update says its line for no output, which the command did not print.
                if word(record, "toolName") == Some("bash") {
                    content.retain(|block| block_words(block) != Some(NO_OUTPUT));
                }
                if !content.is_empty() {
                    to.update(&session, json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "in_progress", "content": content}));
                }
            }
            "tool_execution_end" => {
                let Some(id) = word(record, "toolCallId") else { return };
                self.call_spoke(id);
                let name = word(record, "toolName").unwrap_or("tool");
                let failed = record.get("isError").and_then(Value::as_bool).unwrap_or(false);
                to.update(&session, tool_result_row(id, name, record.get("result").unwrap_or(&Value::Null), failed));
            }
            "queue_update" => {
                // What pi holds is read and not told: the engine takes a line of its own queue that such a list does not name for one that pi has begun, and drops it from the Thread's strip, and
                // the Thread's queue is the engine's (a line that waits there goes as the next prompt). A line that was steered is shown as sent; what is left in pi's queue is emptied by a Stop.
                let held = |key: &str| record.get(key).and_then(Value::as_array).is_some_and(|lines| !lines.is_empty());
                self.pi_queued = held("steering") || held("followUp");
            }
            "compaction_start" | "auto_compaction_start" => {
                self.compacting = true;
                self.compaction_told = true;
                let reason = word(record, "reason").unwrap_or("threshold");
                to.update(&session, json!({"sessionUpdate": "compaction_update", "status": "in_progress", "reason": reason}));
            }
            "compaction_end" | "auto_compaction_end" => self.compaction_ended(record, &session, to),
            "auto_retry_start" => {
                self.retrying = true;
                let (attempt, most) = (record.get("attempt").and_then(Value::as_u64), record.get("maxAttempts").and_then(Value::as_u64));
                let wait = record.get("delayMs").and_then(Value::as_u64).map(|ms| ms.div_ceil(1000));
                let words = match (attempt, most, wait) {
                    (Some(attempt), Some(most), Some(wait)) => format!("Retrying (attempt {attempt}/{most}, waiting {wait}s)..."),
                    _ => "Retrying...".to_string(),
                };
                to.notice(&session, "info", &words);
            }
            "auto_retry_end" => {
                self.retrying = false;
                if record.get("success").and_then(Value::as_bool).unwrap_or(false) {
                    to.notice(&session, "info", "Retry finished, resuming.");
                } else if let Some(turn) = self.turn.as_mut() {
                    // The last try failed: the turn says why when pi settles. No run follows a try that was given up, so a pi that says no `agent_settled` is asked now; after a try that went well
                    // the run is yet to begin (it says `agent_start` after this), and a state that says idle then is no end.
                    turn.error = Some(word(record, "finalError").unwrap_or("the model's call failed").to_string());
                    self.ask_if_over(to);
                }
            }
            "extension_error" => {
                let which = word(record, "extensionPath").map(|path| crate::os_paths::last_part(path).to_string()).unwrap_or_else(|| "an extension".to_string());
                let said = word(record, "error").unwrap_or("it failed");
                to.notice(&session, "error", &format!("{which} failed: {said}"));
            }
            _ => {}
        }
    }

    /// What the model's last call said of how it ended (`message_end` of the assistant, a `turn_end`, the last message of an `agent_end`): a call that failed fails the turn when pi
    /// settles, one that was aborted is a stop, and a later call that went well takes back what an earlier one failed (pi tried again).
    fn last_call(&mut self, message: &Value) {
        if let Some(total) = message.pointer("/usage/totalTokens").and_then(Value::as_u64).filter(|total| *total > 0) {
            self.last_context = total;
        }
        let Some(stop) = word(message, "stopReason") else { return };
        let Some(turn) = self.turn.as_mut() else { return };
        turn.stop = Some(stop.to_string());
        match stop {
            "error" => turn.error = Some(word(message, "errorMessage").unwrap_or("the model's call failed").to_string()),
            "aborted" => turn.aborted = true,
            _ => turn.error = None,
        }
    }

    /// pi finished compacting: what it did, as the Thread's compaction says it. A compaction that pi goes on from (`willRetry`: the run that overflowed is tried again) is not the end of the run.
    /// A compaction that the person asked for with `/compact` is a turn of its own, and the end of that turn says what became of it, so two things are left to it: a pi that has nothing to
    /// compact is no failure and the refusal of `compact` is the one calm note (a red one before it was a second word for the same thing), and a stop is not told as the end of the compaction
    /// (the live line would go back to "Compacting context..." for the moment before the turn is over).
    fn compaction_ended(&mut self, record: &Value, session: &str, to: &mut Outs) {
        let manual = self.turn.as_ref().is_some_and(|turn| turn.compact);
        self.compacting = false;
        self.compaction_told = true;
        if record.get("willRetry").and_then(Value::as_bool).unwrap_or(false) {
            self.expect_more = true;
        }
        let result = record.get("result").cloned().unwrap_or(Value::Null);
        if let Some(why) = word(record, "errorMessage") {
            // One line, as the Thread's notes are.
            let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
            // The Thread reads the words of a refused `/compact` by `compaction_note`, so the same function says here whether they are the quiet kind: a pi with nothing to compact is not failing.
            match super::dialect::compaction_note(&why) {
                Some((calm, false)) => {
                    if !manual {
                        to.notice(session, "info", &calm);
                        to.update(session, json!({"sessionUpdate": "compaction_update", "status": "skipped"}));
                    }
                }
                _ => {
                    to.notice(session, "error", &compaction_failure_words(&why));
                    to.update(session, json!({"sessionUpdate": "compaction_update", "status": "failed"}));
                }
            }
        } else if record.get("aborted").and_then(Value::as_bool).unwrap_or(false) {
            to.notice(session, "info", "Compaction aborted");
            if !manual {
                to.update(session, json!({"sessionUpdate": "compaction_update", "status": "cancelled"}));
            }
        } else {
            let mut update = json!({"sessionUpdate": "compaction_update", "status": "completed"});
            if let Some(before) = result.get("tokensBefore").and_then(Value::as_u64) {
                update["tokensBefore"] = json!(before);
            }
            if let Some(summary) = word(&result, "summary") {
                update["summary"] = json!(summary);
            }
            to.update(session, update);
        }
        self.ask_if_over(to);
    }

    /// A request of pi's extension to the person: a dialog is a question (or a choice, a confirmation, a text) of the Thread, which is answered with `extension_ui_response`; the rest
    /// (a notification, a title) is told, and what only a screen can show (a status, a widget) is not.
    fn dialog(&mut self, record: &Value, to: &mut Outs) {
        let session = self.session_id();
        let id = word(record, "id").unwrap_or_default().to_string();
        // What pi waits for must be answered, or its run holds: a dialog that cannot be read, or shown (too many, or one with nothing to choose), is answered as given up.
        let waits = matches!(word(record, "method"), Some("select" | "confirm" | "input" | "editor"));
        // A Stop is on. pi's `abort` does not end an extension's command that asks one question after another: it goes on to the next question the moment the one that was open is
        // answered as given up. A card for that question would open on a turn that was stopped and its answer would only bring the next one, so it is given up the same way, with no card
        // and nothing told to the engine, and the command runs out of questions. What is only told (a notice, a title) is told as before, and a question that comes after the run has
        // settled (`aborting` is off again) is a card as it always was. A question with no id cannot be answered and is not shown either.
        if waits && self.aborting {
            if !id.is_empty() {
                to.pi.push(omp_rpc::ExtensionUiResponse::cancelled(id).to_json_line());
            }
            return;
        }
        let Ok(request) = serde_json::from_value::<ExtensionUiRequest>(record.clone()) else {
            if waits && !id.is_empty() {
                to.pi.push(omp_rpc::ExtensionUiResponse::cancelled(id).to_json_line());
            }
            return;
        };
        match request {
            ExtensionUiRequest::Notify { message, notify_type, .. } => {
                let level = notify_type.as_deref().filter(|level| !level.is_empty()).unwrap_or("info");
                to.notice(&session, level, &message);
            }
            ExtensionUiRequest::SetTitle { title, .. } => to.update(&session, json!({"sessionUpdate": "session_info_update", "title": title})),
            ExtensionUiRequest::SetEditorText { text, .. } => to.update(&session, json!({"sessionUpdate": "set_editor_text", "text": text})),
            ExtensionUiRequest::SetStatus { .. } | ExtensionUiRequest::SetWidget { .. } | ExtensionUiRequest::Cancel { .. } => {}
            // The extension of Cursio asks where the tools of the Thread are: told at once, and shown to no one. Where no address was named it is given up, and the tool says that there is no one to ask.
            ExtensionUiRequest::Input { id, title, .. } if title.as_str() == crate::vendors::pi_rpc::DOOR_DIALOG => {
                let reply = match &self.door {
                    Some(door) => omp_rpc::ExtensionUiResponse::value(id, door.clone()),
                    None => omp_rpc::ExtensionUiResponse::cancelled(id),
                };
                to.pi.push(reply.to_json_line());
            }
            request => {
                let shown = if request.is_dialog() && self.dialogs.len() < MOST_DIALOGS {
                    self.next_dialog += 1;
                    omp_rpc::extension_ui_to_elicitation(&session, Value::from(self.next_dialog), &request)
                } else {
                    None
                };
                match shown {
                    Some(message) => {
                        let asks = asks_leave(&request);
                        self.dialogs.insert(self.next_dialog, request);
                        // An extension asks for leave before a tool runs, after pi began its call: the tools that have said nothing since wait for the answer, and their rows say so before the question is shown.
                        if asks {
                            self.hold_calls(&session, to);
                        }
                        to.engine.push(message);
                    }
                    None if waits && !id.is_empty() => to.pi.push(omp_rpc::ExtensionUiResponse::cancelled(id).to_json_line()),
                    None => {}
                }
            }
        }
    }
}
