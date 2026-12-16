//! Vendor specification for Antigravity, Google's coding agent (its terminal program is `agy`).
//!
//! Two kinds of fact stand here, and a line says which one it is.
//! SEEN: read off a real `agy` 1.5.11 on 2026-11-21, run for Cursio with a model that needed no sign-in (no account, key or keyring of anyone's was used): its `--version` and
//! `--help`, its answers over ACP to `initialize`, `session/new` and `session/list`, the six hook events of one `agy acp` turn with their payloads, the files the program wrote
//! (its settings, its MCP file and its hooks file) and the first screens of its terminal program. The same program, after it had replaced itself with 1.5.14 in the home it lives in,
//! was then run beside a Cursio window: a Thread of it, its own screen, and the way back. PAGES: read in its own pages (CLI commands, Headless mode) on 2026-11-18. A fact
//! that neither says is left out and said so beside its line, never guessed.
//!
//! SEEN on 1.5.11, in short (each is told again where its field is):
//! - Its hooks (`HOOKS`): six events, a file of NAMED hooks, and a file of the wrong shape is skipped. They were seen with `agy acp` first, and the stdin of a hook of a run in a pane (the
//!   screen) was seen after it: the same words (the first of the two lines at the end of this list).
//! - Two roots under `~/.gemini/`: `config/` (what a person customizes) and `antigravity-cli/` (its state); `HOME` moves both and no variable of its own does.
//! - `agy --version` prints `1.5.11`, and `1.5.14` once the program had replaced itself; `agy version` is an error.
//! - Its newest version is told by one JSON file for each kind of computer (`update_feed`: `manifests/darwin_arm64.json`, `darwin_amd64.json` and `linux_amd64.json` each answered `"version": "1.5.14"`
//!   on 2026-11-21, while 1.5.11 ran), and its `--help` lists `update` ("Update CLI"): `agy update` is the card's line.
//! - Its servers (`agy mcp ...`) are in `config/mcp_config.json`, and its flags (`--help`) are the ones that the card's launch and power words use.
//! - Over ACP its modes are `default`, `accept-edits` and `plan`, and a listed session carries the id that its hook payloads call `conversationId`.
//! - In a window (1.5.14): a Thread of it answered a real turn and was ready 1.2 s after it was opened; the first switch to its own screen asks `Do you trust the contents of this project?`
//!   (the window shows `Needs approval`), and then the screen runs `agy --conversation <the id of the Thread's session>` and shows the SAME turn, and the way back shows the same two lines.
//! - The hooks of a SCREEN run (1.5.14 and 1.5.17, 2026-11-26): they fired inside the process tree of `agy` itself, with the same payload words as the ACP run, and INHERITED `CURSIO_PANE` and
//!   `CURSIO_SOCK` (set in 12 of 12 events), so a hook can tell its pane by the environment; `SessionStart` came when the first message was typed, not when the program opened.
//! - A server given in `session/new` (the same two versions, over `agy acp`): a stdio entry was TAKEN although its `initialize` has no `mcpCapabilities`, and a turn that used its tool showed a row
//!   named `mcp_<server>_<tool>` of kind `other` with no result text on the wire, and one permission ask with the options `allow` and `deny`. That the tool's answer reaches the MODEL was not proved:
//!   the route of that run lost the results of every tool, the program's own as well.
//!
//! OWED to one more real run, each left `Unknown` or off until it is seen: `agy plugin install` and where a plugin is kept; the commands of the Customize view; which route its sign-in takes and
//! whether that sign-in writes `modelProvider` into its settings (it keeps the route in the system keyring, which is never read here). A Thread that comes back after it was let go of while quiet
//! was owed too and was seen on 2026-12-09 (`wake`: `session/load` of an earlier process's session told the old answer again and the next answer held the word only the first turn had been given).

use super::reword::{Earlier, HelperFrame};
use super::{CallWords, Reworded, SaidFailure, VendorAcpQuirks, VendorHooks, VendorId, VendorSpec};

use super::draft_frame::{DraftFrame, Edge};
use super::effort_look::DEFAULT_EFFORT_LOOK;
use super::settings_sheet::{Counted, FileFormat, KeyKind, Rule, SettingKey, SettingsFile, SettingsSheet, project_file, word};
use crate::hooks::{Told, Verdict, other_step, run_for, text};
use crate::install::{Hooked, is_ours, json_command, parse_json, pretty, read_for_status, shown, status_json};
use crate::wire::AgentState;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// What the page of Antigravity says of the account, as one quiet line of the frame `Cursio in Antigravity`: how Cursio reaches the program, and that it reads no sign-in of the person's. It is kept true by
/// `outbound_tests::vendor_accounts` (the name `cursio`, no call of Google's own service, no keyring, no sign-in file opened).
pub const ACCOUNT_WORDS: &str = tr_const!("Cursio talks to Antigravity only through its own program, agy, over ACP and as itself. It never reads your sign-in.");

pub struct AntigravityHooks;
pub static HOOKS: AntigravityHooks = AntigravityHooks;

/// How Antigravity words a call that the Thread says in its own shape: a tool of Cursio's own server. SEEN on 1.5.14 (the real call of `pane_list`): the title is `Run mcp_cursio_pane_list`, a verb and a machine name
/// where the person knows the server and the tool, and the call's `rawInput` is `{"toolSummary": "..."}`, a line that the agent wrote about the call and not what the tool was given.
///
/// And a call that hands work to a helper. SEEN on 1.5.14 (the real call that handed a read to a helper): the call is named `invoke_subagent` (a top-level `name`), titled `Run invoke_subagent` with the kind `other`, and its `rawInput`
/// is `{Prompt, Role, TypeName, Workspace}`: what the helper is sent to do, the name it is given (`README Reader`), the kind of helper (`research`) and where it works (`inherit`, or `branch`). An update that completes the call follows
/// at once with the same input and no output, and nothing later says how the helper went: the helper's own calls are calls of the Thread's own, with no word of whose they are.
pub struct AntigravityQuirks;

pub static ACP_QUIRKS: AntigravityQuirks = AntigravityQuirks;

/// The longest word of where a helper works that the card says (`inherit` and `branch` are what the agent says).
const MOST_WORKSPACE: usize = 40;

impl VendorAcpQuirks for AntigravityQuirks {
    /// A read, a write of a file, and a call of a tool of Cursio's own server, said as every agent's are (`Read` and the file's path, `Edit` and the file's path, `Ran pane_list in cursio`). The server and the tool are joined by a single underscore in the agent's name, so they can be told
    /// apart only where the server is known: Cursio's is, and a title that names another server is left as it was said. What the agent put in `rawInput` is its own summary of the call, so no words of what the tool was given follow.
    /// A call that hands work to a helper is said by the `Role` that it gave the helper (`README Reader`), in every frame of it, where the title is `Run invoke_subagent`; an input with no `Role` leaves the title the call has.
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        if let Some(input) = call.input
            && text(input, "Prompt").is_some()
            && let Some(role) = text(input, "Role").map(str::trim)
            && !role.contains(char::is_control)
        {
            return Some(Reworded::titled(role));
        }
        if call.kind == "read"
            && let Some(name) = call.title.trim().strip_prefix("File ")
        {
            // A read is titled `File notes.txt` (SEEN on 1.5.14): the word `File` and the name, which a row said as `Read File notes.txt` in plain words, no path. It is said as `Read` and the path that the
            // call named (`locations`, `rawInput.Path`), and as `Read` and the name where it named none.
            return Reworded::read(call.file().unwrap_or(name));
        }
        if call.kind == "edit"
            && let Some(name) = call.title.trim().strip_prefix("File ")
        {
            // A write is titled the same way (SEEN on 1.5.14, `captures/antigravity-2026-12-11-edit`: kind `edit`, `File big.txt`, the whole path in `locations`), and its row said the path and then the title again,
            // `Edited /tmp/work/big.txt File big.txt`. It is said as `Edit` and the path that the call named, and as the name where it named none. A file of the agent's own folder (the plan that it writes there, which
            // `plan_in_file` finds by this very title where no place is named) is left as it came.
            let path = call.file().unwrap_or(name).trim();
            if path.is_empty() || path.contains(char::is_control) || is_in_own_folder(path) {
                return None;
            }
            return Some(Reworded::titled(format!("Edit {path}")));
        }
        let tool = call.title.trim().strip_prefix("Run mcp_")?.strip_prefix(crate::mcp_setup::NAME)?.strip_prefix('_')?;
        Reworded::mcp(crate::mcp_setup::NAME, tool).map(|said| said.with_given(json!({})))
    }

    /// Where the helper works, as one quiet fact on the card of the call that hands work to it (`workspace: inherit`): the `Workspace` of its input, which stands beside a `Prompt` in that call and in no other. The
    /// frame is told as it came; only the fact is the card's. A frame whose input has no `Prompt` and a `Workspace`, or a `Workspace` that is empty or has a control character in it, says nothing. The update that completes the
    /// call is read as the launch of a helper that goes on, in place of that (`launched`).
    fn helper_frame(&self, update: &Value, _earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        let input = update.get("rawInput")?;
        let prompt = text(input, "Prompt")?;
        // The update that completes the call is the launch of a helper that goes on (`launched`).
        if let Some(frame) = launched(update, input, prompt) {
            return Some(frame);
        }
        let place = text(input, "Workspace")?.trim();
        if place.contains(char::is_control) {
            return None;
        }
        let place = crate::graphemes::head(place, MOST_WORKSPACE);
        Some(HelperFrame::Said { update: update.clone(), fact: Some(format!("workspace: {place}")) })
    }

    /// SEEN on the real wire of 2026-12-06 (`vendors/traces/antigravity/antigravity_helper`): Antigravity answers the prompt with `end_turn` while the helper that it started goes on, and the model's words after the helper's
    /// report come with NO `session/prompt` open. Taken for nothing, they were words that no turn held: no Working, no Stop and no end. Taken for a turn of the agent's own, the part after the helper is Working with
    /// its Stop and ends with its answer, as the first part did.
    fn starts_own_turns(&self, _initialize: &Value) -> bool {
        true
    }

    /// SEEN on the same real wire (`antigravity_helper`, two helpers) and in the real checks of 2026-12-09 (a helper that ran `sleep 40`): the call that starts a helper is completed at once, its row ended 13 to 17 seconds in
    /// with the helper at work, and no frame after it names the helper or says that it ended; its report came as the words of the agent's own turn (`starts_own_turns`) in one run and in none, within the wait, in the other.
    /// So the roster keeps the helper at work through the turn that launched it and the turn after it, and closes it at the end of that one, as stopped (`launched`). Not seen: whether a Stop ends such a helper; the card
    /// says that it does, as it does for an agent that was not seen to leave them.
    fn holds_helpers_by_turn(&self) -> bool {
        true
    }

    /// SEEN on Antigravity (the real run of 2026-12-09, ten turns and then `/compact`, its own command): the turn took 13 seconds and the agent sent no frame, no status and not one word of it, and the next turn went
    /// on with the context as it was told. The Thread puts the live line for that time and says the end as one note.
    fn compaction_without_frames(&self) -> Option<&'static str> {
        Some("compact")
    }

    /// The plan that it writes as a file in its `plan` mode (see `plan_in_file`): the words of the plan, for a write that the agent itself marks as wanting feedback and no other.
    fn plan_in_file(&self, call: &CallWords<'_>, name: Option<&str>) -> Option<String> {
        plan_in_file(call, name)
    }

    /// When the service behind it refuses a request, the agent says so as its whole answer, in one line, and ends the turn well (a Thread of the program showed
    /// `⚠ FAILED_PRECONDITION (code 400): User location is not supported for the API use.` as a message under a turn that had no failure in it). The line is the failure,
    /// so the turn fails with it and the window words its cause as it words any refusal of a service. Only a whole answer of that one shape is read: the same words
    /// among others are an answer. NOT SEEN on the wire (no real run of it was made for this): the shape is the one that the picture shows.
    fn failure_in_answer(&self, answer: &str) -> Option<SaidFailure> {
        service_refusal(answer).map(|said| SaidFailure { cause: None, said })
    }

    /// SEEN on a real run of 2026-12-12 (Antigravity ACP Server 1.5.14, `echo one` and `echo two`, live and in a session that was loaded again, `captures/antigravity-2026-12-12-commands`) and in every command of its
    /// real runs since 2026-12-06: what it says of a command is a header that it writes for its model, then what the command printed. The row said the header as if the command had printed it. The words are cut
    /// off by `command_printed`, and the code is the one in `exit_code`.
    fn normalize_shell_output(&self, content: &[Value], raw: &Value, _input: Option<&Value>, _status: &str) -> Option<(Vec<Value>, Option<i32>)> {
        command_printed(content, raw)
    }
}

/// The header that Antigravity puts before what a command printed, in the order it says it: when the command was made, when it ended, how it ended, and the line that opens the output.
const COMMAND_HEADER: [&str; 3] = ["Created At: ", "Completed At: ", "Command exited with code "];

/// The words that open the output behind the code of the header: `Command exited with code 0.`, an empty line, `Command output:` and the end of that line.
const OUTPUT_OPENS: &str = ".\n\nCommand output:";

/// What a command printed and the code it ended with, from the words of its result that begin with the header of `COMMAND_HEADER`. The header is read whole or not at all: the two times and the code on
/// lines of their own, the empty line and `Command output:`, and then the end of that line or nothing. Words that only begin like it (a command that printed the same lines) are no header, since the
/// result's own words always begin with it.
fn printed_after_header(words: &str) -> Option<(&str, i32)> {
    let mut rest = words;
    for (at, lead) in COMMAND_HEADER.iter().enumerate() {
        rest = rest.strip_prefix(*lead)?;
        if at + 1 < COMMAND_HEADER.len() {
            let (time, after) = rest.split_once('\n')?;
            if time.is_empty() || time.contains(char::is_control) {
                return None;
            }
            rest = after;
        }
    }
    let (code, after) = rest.split_once(OUTPUT_OPENS)?;
    let code = code.parse::<i32>().ok()?;
    // The output opens on the next line; a command that printed nothing leaves the line of `Command output:` as the last.
    let printed = if after.is_empty() { after } else { after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n'))? };
    Some((printed, code))
}

/// The row of a command of Antigravity, without the header that it writes for its model: what the command printed as the one block of words (none where it printed nothing), and the code that it ended
/// with (the `exit_code` of the result, else the one the header says). `None` for anything that is not the shape SEEN: a result whose keys are others than `output` and `exit_code`, one whose content is
/// not the same words as `output`, and words that do not open with the whole header; the result of a command that was ended before it said anything (`{"output": ""}`) is left as it is.
fn command_printed(content: &[Value], raw: &Value) -> Option<(Vec<Value>, Option<i32>)> {
    let keys = raw.as_object()?;
    if keys.is_empty() || !keys.keys().all(|key| matches!(key.as_str(), "output" | "exit_code")) {
        return None;
    }
    let output = text(raw, "output")?;
    let (printed, said) = printed_after_header(output)?;
    // What the call's content says is the same words, in one block of text; a content that says anything else is not read.
    let same = |block: &Value| match text(block, "type") {
        Some("content") => block.get("content").and_then(|inner| text(inner, "text")) == Some(output),
        Some("text") => text(block, "text") == Some(output),
        _ => false,
    };
    if !content.iter().all(same) {
        return None;
    }
    let code = raw.get("exit_code").and_then(Value::as_i64).and_then(|code| i32::try_from(code).ok()).unwrap_or(said);
    let kept = if printed.trim().is_empty() { Vec::new() } else { vec![json!({"type": "content", "content": {"type": "text", "text": printed}})] };
    Some((kept, Some(code)))
}

/// The update that completes a call that hands work to a helper, read as the helper at work (`HelperFrame::Launched`): the call is completed at once and the helper goes on after it, so the card of the call stays at work
/// for as long as the helper does and the roster has it running apart from the turn. The call's own input says that it asked for a helper (a `Prompt`, the work it is sent to do); the call's id is the helper's, for the wire
/// names no other; its `TypeName` is the kind of helper (`research`) and its `Role` the name it is given (`README Reader`), where it says them. Nothing is made up of its life: the wire says no state and no end. A call
/// that failed, and every other frame, are left as they came (the fact of where the helper works stays on the call's first frame).
fn launched(update: &Value, input: &Value, prompt: &str) -> Option<HelperFrame> {
    if text(update, "sessionUpdate")? != "tool_call_update" || text(update, "status")? != "completed" {
        return None;
    }
    let call = text(update, "toolCallId")?;
    let said = |key: &str| text(input, key).map(str::trim).filter(|words| !words.is_empty() && !words.contains(char::is_control)).map(str::to_string);
    let mut frame = update.as_object()?.clone();
    frame.insert("status".into(), json!("in_progress"));
    Some(HelperFrame::Launched { update: Value::Object(frame), helper: call.to_string(), kind: said("TypeName"), title: said("Role"), task: Some(prompt.trim().to_string()).filter(|task| !task.is_empty()) })
}

/// The tool that Antigravity writes a file with, as it names it in its own frames (SEEN: `read_file` is its read; the plan of its `plan` mode is a call of this one).
const WRITE_TOOL: &str = "write_file";

/// The plan that a call of Antigravity writes for the person to answer, in the words of the plan. SEEN on real turns in `plan` mode: the agent sends NO plan update and NO permission request. The plan is a
/// `tool_call` of `write_file` into the agent's own folder (`~/.gemini/antigravity-cli/brain/ID/`), whose `rawInput` has `Path`, `ArtifactMetadata` (`RequestFeedback`, `UserFacing`, `Summary`) and `Content`, the plan in
/// Markdown; its words then say that the person can hit Proceed on the plan, and the turn ends. What makes the file a plan is the flag that the agent itself puts on it, `RequestFeedback`, and not its name: the same
/// request for a plan was saved as `plan-hello-txt.md` twice and as `create-hello-plan.md` once (the IDE names its own `implementation_plan.md`), while the walkthrough that the agent writes after the work has the same
/// metadata with the flag false. A call is that plan when ALL of it is so: the tool is `write_file`, the file is under a folder named `brain`, `RequestFeedback` is true, and `Content` is words. Any other write
/// (another path, another key, a feedback that is false or is not said) is an ordinary file row.
fn plan_in_file(call: &CallWords<'_>, name: Option<&str>) -> Option<String> {
    if name? != WRITE_TOOL {
        return None;
    }
    let input = call.input?;
    if input.get("ArtifactMetadata")?.get("RequestFeedback")?.as_bool() != Some(true) {
        return None;
    }
    // The place is named in `locations` or in the input, and a frame that has neither says it in its title (`File ../home/brain/ID/NAME.md`).
    let path = call.file().or_else(|| call.title.trim().strip_prefix("File "))?;
    if !is_in_own_folder(path) {
        return None;
    }
    let words = input.get("Content")?.as_str()?.trim();
    (!words.is_empty()).then(|| words.to_string())
}

/// The one line that the agent says when the service behind it refuses a request (`failure_in_answer`): the service's status name in capitals, its code in brackets and its message, which
/// the agent may put behind a warning sign. The line is given back without the sign, and only when it is the whole answer: a status name of capitals and underscores, a code of three digits
/// that is a 4xx or a 5xx, and words after the colon.
fn service_refusal(answer: &str) -> Option<String> {
    let line = answer.trim();
    let line = line.strip_prefix('\u{26a0}').map_or(line, |rest| rest.trim_start_matches('\u{fe0f}').trim_start());
    if line.is_empty() || line.contains('\n') {
        return None;
    }
    let (status, rest) = line.split_once(" (code ")?;
    let (code, message) = rest.split_once("): ")?;
    let is_name = status.len() >= 3 && status.starts_with(|ch: char| ch.is_ascii_uppercase()) && status.chars().all(|ch| ch.is_ascii_uppercase() || ch == '_');
    let is_status = code.len() == 3 && code.starts_with(['4', '5']) && code.chars().all(|ch| ch.is_ascii_digit());
    (is_name && is_status && !message.trim().is_empty()).then(|| line.to_string())
}

/// Whether a path is a file of the folder that Antigravity keeps what it writes for the person in: a folder called `brain` somewhere above it (`~/.gemini/antigravity-cli/brain/ID/NAME.md`), whatever the file is
/// called and whatever its ending. A folder that only starts with the word (`brainy`) is not it, and neither is a file that is itself called `brain`. Either slash divides it.
fn is_in_own_folder(path: &str) -> bool {
    let parts: Vec<&str> = path.trim().split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    match parts.split_last() {
        Some((_file, folders)) => folders.contains(&"brain"),
        None => false,
    }
}

/// The name of Cursio's own hook in the file. The file is an object whose top-level keys are hook NAMES (SEEN: `{"cursio": {"SessionStart": [...], "PreToolUse": [...]}}`), so what is
/// Cursio's is one key, the person's other hooks stay beside it, and an uninstall takes this name out and no other.
pub const HOOK_NAME: &str = "cursio";

/// How the list of one event is laid out. SEEN on 1.5.11: a file with the wrong layout for an event is SKIPPED with one line in its log (`invalid hook "orb": command hook must
/// specify 'command'`), so the exact layout of each event is written and pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A list of handlers: `[ { "type": "command", "command": "..." } ]` (`SessionStart`, `PreInvocation`, `PostInvocation`, `Stop`).
    Flat,
    /// A list of groups that each hold handlers: `[ { "matcher": "<regex>", "hooks": [ { "type": "command", "command": "..." } ] } ]` (`PreToolUse`, `PostToolUse`).
    Grouped,
}

/// The six events that were SEEN to run, each with its layout.
pub const EVENT_LAYOUTS: [(&str, Layout); 6] = [
    ("SessionStart", Layout::Flat),
    ("PreInvocation", Layout::Flat),
    ("PreToolUse", Layout::Grouped),
    ("PostToolUse", Layout::Grouped),
    ("PostInvocation", Layout::Flat),
    ("Stop", Layout::Flat),
];

/// The events that Cursio's hook is set on: the start of a session (the pane's agent is cleared), the start of an invocation (the first one of a turn carries the person's words and
/// says it works), the two that bracket a tool (a tool that ended says what it did) and `Stop` (it is done, or it failed). `PostInvocation` was seen and is not set: it says nothing
/// that these do not, and each event is one more program run for every step of a turn.
pub const ANTIGRAVITY_EVENTS: [&str; 5] = ["SessionStart", "PreInvocation", "PreToolUse", "PostToolUse", "Stop"];

/// What matches every tool in a grouped event: its own guide (embedded in the program, SEEN) says that `"*"` or an empty text takes all tools and that any other matcher is a regex over a tool's
/// name (`run_command`, `view_file`, `browser_.*`).
const EVERY_TOOL: &str = "*";

fn layout_of(event: &str) -> Layout {
    EVENT_LAYOUTS.iter().find(|(name, _)| *name == event).map_or(Layout::Flat, |(_, layout)| *layout)
}

/// The handler of Cursio's hook. No `timeout`: its guide says it is in seconds and defaults to 30, which is long enough for a program that only reports, so the default is left to stand and a
/// `timeout` that a person put on a handler of their own is never touched.
fn handler() -> Value {
    json!({ "type": "command", "command": run_for("antigravity") })
}

/// What one event holds when Cursio sets it, in the layout that event takes.
fn entry_for(layout: Layout) -> Value {
    match layout {
        Layout::Flat => handler(),
        Layout::Grouped => json!({ "matcher": EVERY_TOOL, "hooks": [handler()] }),
    }
}

fn handlers_of(entry: &Value) -> &[Value] {
    entry.get("hooks").and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Whether an entry of an event's list has a handler of Cursio's in it, in either layout: a handler of its own, or a group that holds one.
fn holds_ours(entry: &Value) -> bool {
    is_ours(entry, "antigravity") || handlers_of(entry).iter().any(|each| is_ours(each, "antigravity"))
}

/// The entry without Cursio's handlers: none when it was nothing but Cursio's, and a group that holds the person's handlers beside ours keeps those.
fn without_ours(mut entry: Value) -> Option<Value> {
    if is_ours(&entry, "antigravity") {
        return None;
    }
    if let Some(inner) = entry.get_mut("hooks").and_then(Value::as_array_mut) {
        let was = inner.len();
        inner.retain(|each| !is_ours(each, "antigravity"));
        if inner.is_empty() && was > 0 {
            return None;
        }
    }
    Some(entry)
}

/// Whether a handler is Cursio's and on (`"enabled": false` on a handler turns it off).
fn live(handler: &Value) -> bool {
    is_ours(handler, "antigravity") && handler.get("enabled").and_then(Value::as_bool) != Some(false)
}

/// Whether an entry of an event's list is Cursio's and on, in the layout that event takes: the other layout is skipped by the agent and so is not counted.
fn is_ours_in(entry: &Value, layout: Layout) -> bool {
    match layout {
        Layout::Flat => live(entry),
        Layout::Grouped => handlers_of(entry).iter().any(live),
    }
}

/// The number of the first invocation of a turn: SEEN, a turn that used two tools had three `PreInvocation`s that counted 0, 1 and 2 (`initialNumSteps` 1, 3 and 5).
const FIRST_INVOCATION: u64 = 0;

/// What Antigravity is told on `cursio hook antigravity`: its payload names the event in `hookEventName`, and every payload has `conversationId`, `cwd`, `lastUserInput` and the
/// rest (SEEN, over ACP). The first invocation of a turn carries the person's words, and `lastUserInput` was the same in every payload of the turn, so the task is told at that one only: a task
/// told again at each later invocation would begin the turn over at every step and wipe the steps it had taken. Whether `invocationNum` begins at 0 again in the next turn of a conversation
/// was not seen (owed; if it does not, the task of a later turn is not told). `Stop` carries `terminationReason` (`NO_TOOL_CALL` was seen; its guide names `ERROR` and `USER_CANCELED` among
/// the others), `fullyIdle` (its guide: true when all background tasks are done) and `continuationActive`: the turn is over, and it went wrong when there is an `error` or the reason is `ERROR`;
/// a later `PreInvocation` says it works again.
pub fn antigravity(report: &Value) -> Verdict {
    let Some(event) = text(report, "hookEventName") else {
        return Verdict::Nothing;
    };
    match event {
        "SessionStart" => Verdict::Clear,
        "PreInvocation" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "lastUserInput").filter(|_| report.get("invocationNum").and_then(Value::as_u64) == Some(FIRST_INVOCATION)).map(str::to_string),
            ..Told::default()
        }),
        // A tool that ended is a step it took, unless it ended in an error.
        "PreToolUse" | "PostToolUse" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            activity: (event == "PostToolUse" && failure(report).is_none()).then(|| step_of(report)).flatten(),
            ..Told::default()
        }),
        "Stop" => match failure(report).or_else(|| (text(report, "terminationReason") == Some("ERROR")).then(|| "Stopped on an error".to_string())) {
            Some(why) => Verdict::state(AgentState::Error, Some(why)),
            None => Verdict::state(AgentState::Done, None),
        },
        // `PostInvocation` says nothing that the others do not; an event that no run showed is not guessed at.
        _ => Verdict::Nothing,
    }
}

/// The beginning of the line that its screen printed when a turn was refused on the person's account, SEEN on 1.5.18 on 2026-11-27, in full: `Eligibility check failed: Your current account is not
/// eligible for Antigravity, because it is not currently available in your location.` The beginning is the program's own and the rest is the account's and the place's, so only the beginning
/// is asked for. It came on the screen of a turn that the program had begun (its `PreInvocation` had said that it works); that its hooks said `Stop` after it was not seen, and where they
/// do not, the hooks leave the pane at Work until the screen has been quiet for a while (`STALE_WORK` of the window).
pub const REFUSED_ON_SCREEN: &str = "Eligibility check failed";

/// Whether `screen` (the rows of the program's screen as text) carries the line that the program prints when it refuses a turn. A line that is longer than the pane is wide goes on in the
/// row below, where a row ends in a line break, so the words are met without the white space between them: a narrow pane splits them as a wide one does not.
pub fn refused_on_screen(screen: &str) -> bool {
    let squeezed = |text: &str| text.chars().filter(|letter| !letter.is_whitespace()).collect::<String>();
    squeezed(screen).contains(&squeezed(REFUSED_ON_SCREEN))
}

/// What a payload says went wrong: its `error` as one line of the words it gave, or that it stopped on an error when it gave none that can be read.
fn failure(report: &Value) -> Option<String> {
    let first_line = |said: &str| said.lines().next().unwrap_or("").trim().to_string();
    match report.get("error")? {
        Value::String(said) => Some(first_line(said)).filter(|said| !said.is_empty()),
        Value::Object(fields) if !fields.is_empty() => {
            Some(fields.get("message").and_then(Value::as_str).map(first_line).filter(|said| !said.is_empty()).unwrap_or_else(|| "Stopped on an error".to_string()))
        }
        _ => None,
    }
}

/// A tool call of the payload as one of the steps that the rail knows (`Read notes.txt`, `Ran cargo test`). The arguments are named with a capital (`Path` on `read_file`, `CommandLine` on
/// `run_command`, both SEEN), which is put in the lower case that the common words look for; its command tool is `run_command`, which the common words do not know by that name.
fn step_of(report: &Value) -> Option<String> {
    let call = report.get("toolCall")?;
    let name = text(call, "name")?;
    let mut input: Map<String, Value> = call.get("args").and_then(Value::as_object).into_iter().flatten().map(|(key, value)| (snake(key), value.clone())).collect();
    if name == "run_command" {
        if let Some(line) = input.get("command_line").cloned() {
            input.insert("command".to_string(), line);
        }
        return other_step("shell", &Value::Object(input));
    }
    other_step(name, &Value::Object(input))
}

/// `Path` as `path`, `AbsolutePath` as `absolute_path`.
fn snake(key: &str) -> String {
    let mut out = String::new();
    let mut after_lower = false;
    for ch in key.chars() {
        if ch.is_uppercase() {
            if after_lower {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
            after_lower = false;
        } else {
            out.push(ch);
            after_lower = ch.is_lowercase() || ch.is_ascii_digit();
        }
    }
    out
}

/// Where its hooks file is: in the CUSTOMIZATION root `config/`, which sits beside the state root (`default_home_rel`) that is the agent's folder here. SEEN: `~/.gemini/config/hooks.json`
/// for a person's own and `<project>/.agents/hooks.json` for a project's; Cursio sets the person's.
fn hooks_path_in(folder: &Path) -> PathBuf {
    folder.parent().unwrap_or(folder).join("config").join("hooks.json")
}

fn antigravity_folder() -> PathBuf {
    SPEC.default_home_in(&crate::procinfo::home().unwrap_or_default())
}

/// Cursio's hook put into the file's text: the hook named `cursio` with the five events, each in the layout it takes. A hook of the person's is never touched. A copy of Cursio's that
/// stands in the wrong layout for its event (which the agent skips) is taken out and the right one put in its place, a handler that was turned off (`"enabled": false`) is made new, and
/// a second copy goes. None when the text already says it all.
pub fn antigravity_add(text: Option<&str>) -> Result<Option<String>, String> {
    let mut hooks = parse_json(text)?;
    let before = hooks.clone();
    let named = hooks.entry(HOOK_NAME).or_insert_with(|| Value::Object(Map::new())).as_object_mut().ok_or_else(|| format!("has a hook named \"{HOOK_NAME}\" that is not an object"))?;
    // A hook that the person turned off as a whole is asked for again, so it is on.
    if named.get("enabled").and_then(Value::as_bool) == Some(false) {
        named.shift_remove("enabled");
    }
    for event in ANTIGRAVITY_EVENTS {
        let want = entry_for(layout_of(event));
        let list = named.entry(event).or_insert_with(|| Value::Array(Vec::new())).as_array_mut().ok_or_else(|| format!("has hooks for {event} that are not a list"))?;
        let mut kept: Vec<Value> = Vec::new();
        let mut placed = false;
        for entry in std::mem::take(list) {
            if !holds_ours(&entry) {
                kept.push(entry);
                continue;
            }
            // Ours goes back where the first of it stood.
            if !placed {
                kept.push(want.clone());
                placed = true;
            }
            kept.extend(without_ours(entry));
        }
        if !placed {
            kept.push(want);
        }
        *list = kept;
    }
    Ok((hooks != before).then(|| pretty(hooks)))
}

/// Cursio's hook taken out of the file's text, and nothing else: every handler of Cursio's in the hook named `cursio`, in every event it has (an older Cursio may have set more), the
/// person's handlers in it stay, an event that Cursio emptied goes, and so does the name when nothing else is left under it. None when there was none.
pub fn antigravity_remove(text: Option<&str>) -> Result<Option<String>, String> {
    let mut hooks = parse_json(text)?;
    let Some(named) = hooks.get_mut(HOOK_NAME).and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut emptied: Vec<String> = Vec::new();
    let mut removed = false;
    for (event, list) in named.iter_mut() {
        let Some(list) = list.as_array_mut() else { continue };
        if !list.iter().any(holds_ours) {
            continue;
        }
        removed = true;
        *list = std::mem::take(list).into_iter().filter_map(|entry| if holds_ours(&entry) { without_ours(entry) } else { Some(entry) }).collect();
        if list.is_empty() {
            emptied.push(event.clone());
        }
    }
    if !removed {
        return Ok(None);
    }
    for event in &emptied {
        named.shift_remove(event);
    }
    if named.keys().all(|key| key == "enabled") {
        hooks.shift_remove(HOOK_NAME);
    }
    Ok(Some(pretty(hooks)))
}

/// Which of the five events have a handler of Cursio's that is on, in the layout the event takes. A hook turned off as a whole has none.
pub fn antigravity_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    let hooks = parse_json(text)?;
    let Some(named) = hooks.get(HOOK_NAME) else { return Ok(Vec::new()) };
    let named = named.as_object().ok_or_else(|| format!("has a hook named \"{HOOK_NAME}\" that is not an object"))?;
    if named.get("enabled").and_then(Value::as_bool) == Some(false) {
        return Ok(Vec::new());
    }
    Ok(ANTIGRAVITY_EVENTS
        .into_iter()
        .filter(|event| named.get(*event).and_then(Value::as_array).is_some_and(|list| list.iter().any(|entry| is_ours_in(entry, layout_of(event)))))
        .collect())
}

pub(crate) fn antigravity_command_at(path: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    json_command(path, verb, dry, |path| status_json(path, "antigravity", &ANTIGRAVITY_EVENTS.len(), antigravity_has), antigravity_add, antigravity_remove)
}

impl VendorHooks for AntigravityHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        antigravity(report)
    }

    /// The state root, which is where its settings page reads `settings.json`; the hooks file is in the root beside it (`hooks_path_in`).
    fn folder(&self) -> PathBuf {
        antigravity_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let path = hooks_path_in(folder);
        let place = shown(&path);
        // It is here where either of its two roots is: the state root is made by its first run, and the root of what a person customizes is the one where Cursio's hook is put, so a person who has
        // only had its hook set up has the second and not the first.
        if !folder.exists() && !path.parent().is_some_and(Path::exists) {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match antigravity_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == ANTIGRAVITY_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), ANTIGRAVITY_EVENTS.len()),
        };
        (state, place)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        antigravity_command_at(&hooks_path_in(folder), verb, dry)
    }
}

/// What Antigravity keeps of the seven kinds of the Customize view, and where. SEEN on 1.5.11 (its own guide): a project's customization is in `.agents/` (or `.agent/`, `_agents/`,
/// `_agent/`) and a person's in `~/.gemini/config/` (`HOME` moves it): skills as `skills/<name>/SKILL.md`, rules as `GEMINI.md`, `AGENTS.md` and `rules/*.md` in a project, plugins as
/// `plugins/<name>/plugin.json`, hooks in `hooks.json` and servers in `mcp_config.json`. Read here: skills, rules, subagents, servers and hooks. Servers and hooks are read through the card's own
/// facts (`mcp_*` and `HOOKS`); the person's own hooks in `hooks.json` are NOT listed (the top level of that file is hook NAMES, which neither `HookShape` reads: a reader of that shape is
/// owed), only how Cursio's own stand. Plugins stay `Unknown`: the place is known, but no `Shape` reads a folder that holds a `plugin.json`. Commands stay `Unknown`: nothing seen names a place for
/// them. Subagents are the `.md` files that lie directly in `.agents/agents` of a project (the study of the agents' folders, 2026-12-05, a page's word: no real `agy` was asked for one); no folder of a
/// person's own is named for them, and the other spellings of the project's folder (`.agent`, `_agents`, `_agent`) are not named for them either, so only the one is read. Where a PERSON's own rules are
/// kept is not named by anything seen, so none is read. Its skills are in the `config/` root, not under the folder of the card (`default_home_rel`), so they are places counted from the home and the card
/// has no `skills_subdir`.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, MD, Place, Shape, Spot};
    Customize {
        skills: Cell::Has(Place::of(&[
            Spot::new(Base::Home, ".gemini/config/skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".agents/skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".agent/skills", Shape::SkillDirs),
            Spot::new(Base::Project, "_agents/skills", Shape::SkillDirs),
            Spot::new(Base::Project, "_agent/skills", Shape::SkillDirs),
        ])),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(Place::of(&[
            Spot::new(Base::Project, "GEMINI.md", Shape::File),
            Spot::new(Base::Project, "AGENTS.md", Shape::File),
            Spot::new(Base::Project, ".agents/rules", MD),
            Spot::new(Base::Project, ".agent/rules", MD),
            Spot::new(Base::Project, "_agents/rules", MD),
            Spot::new(Base::Project, "_agent/rules", MD),
        ])),
        commands: Cell::Unknown,
        hooks: Cell::Has(Place::FROM_CARD),
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Project, ".agents/agents", MD)])),
        plugins: Cell::Unknown,
        unread: &[],
    }
};

/// What kind each of Antigravity's modes is (`mode_look`). SEEN in the `session/new` of 1.5.11 (2026-11-21): the modes `default`, `accept-edits` and `plan`; `auto` is not among them
/// (its `--mode` flag takes it, and the ACP list did not name it), so its row stays to READ a start line or a settings file that names it. The kinds are the words of its CLI commands
/// page (read on 2026-11-18): the standard mode asks, `accept-edits` "auto-approve[s] workspace file edits", `auto` has the agent check what needs to run outside the sandbox (a judge of
/// its own, as Claude Code's `auto` is) and `plan` does "research and outline steps before writing code". A mode id that the table does not name is drawn as a quiet dot, which claims nothing.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("default", AsksFirst), ("accept-edits", EditsOnly), ("auto", Auto), ("plan", Plan)], others: &[] }
};

/// What the words of an `agy` start line mean for its power (`power`), and what each of its modes lets it do, from the two tables of its CLI commands page (the flags and the settings,
/// read on 2026-11-18) and the real `--help` of 1.5.11 (seen 2026-11-21), which lists `--dangerously-skip-permissions`, `--mode accept-edits|auto|plan` and `--sandbox`: every flag of
/// a row is there, and `--mode` takes no `default` (a start that names no mode is the default one). `auto` is here to READ a line that names it: no line that Cursio makes names it
/// (`antigravity_slices_tests.rs` looks), because it needs the terminal sandbox and is not for business accounts. A start that names no mode is read at the level of `auto` (`bare`): the
/// settings table says `agentMode` is `auto` where it is available, so a plain `agy` may change files without asking, and the reading errs on the side of what it may do; whether
/// `agy acp` begins there too was not seen, which the words of `bare` say.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--dangerously-skip-permissions"],
            value: None,
            level: super::power::Level::Full,
            why: "listed by the real `--help` of 1.5.11 (seen 2026-11-21); the flags table of its CLI commands page (read on 2026-11-18) words it \"Auto-approve all tool permission requests without prompting\"",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("accept-edits"),
            level: super::power::Level::Edits,
            why: "listed by the real `--help` of 1.5.11 (seen 2026-11-21) among the values of --mode; the flags table of its CLI commands page (read on 2026-11-18) lists it the same, and the settings table words the mode \"auto-approve workspace file edits\"",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("auto"),
            level: super::power::Level::Edits,
            why: "listed by the real `--help` of 1.5.11 (seen 2026-11-21) among the values of --mode; the flags table of its CLI commands page (read on 2026-11-18) lists it the same (v1.3.5+ on macOS and Linux, v1.4.4+ on Windows, with the terminal sandbox): files change without asking, commands run in the sandbox, and what must run outside it is checked by the agent, so it is the step below Full (the row `auto` of `mode_power`)",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: listed by the real `--help` of 1.5.11 (seen 2026-11-21) among the values of --mode, and the settings table of its CLI commands page (read on 2026-11-18) words the mode \"research and outline steps before writing code\"",
        },
        super::power::PowerWord {
            flags: &["--sandbox"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: listed by the real `--help` of 1.5.11 (seen 2026-11-21); the flags table of its CLI commands page (read on 2026-11-18) words it \"Run in a terminal sandbox with OS containment restrictions enabled\", which narrows what a command reaches and asks nothing of a cap",
        },
    ],
    mode_power: &[
        super::power::ModePower {
            id: "default",
            name: "default",
            level: super::power::Level::Safe,
            why: "SEEN in the `session/new` of 1.5.11 (2026-11-21); the settings table of its CLI commands page (read on 2026-11-18) calls it the standard mode, and its `toolPermission` begins at \"request-review\", which \"prompts for write, bash, web, and MCP tools\"",
        },
        super::power::ModePower {
            id: "accept-edits",
            name: "accept edits",
            level: super::power::Level::Edits,
            why: "SEEN in the `session/new` of 1.5.11 (2026-11-21); the settings table of its CLI commands page (read on 2026-11-18) words it \"auto-approve workspace file edits\": files change without asking, commands still ask",
        },
        super::power::ModePower {
            id: "auto",
            name: "auto",
            level: super::power::Level::Edits,
            why: "not among the modes of the `session/new` of 1.5.11 (2026-11-21), which named default, accept-edits and plan; its `--mode` flag takes it (the real `--help`), and the settings table of its CLI commands page (read on 2026-11-18) words it \"auto-approves edits, runs commands in the terminal sandbox by default, and automatically checks any command that needs to run outside the sandbox\", and \"irreversible actions still prompt\"; it needs v1.3.5+ on macOS and Linux and v1.4.4+ on Windows: the ladder has no step between Edits and Full, and the sandbox is on, so it is the step below Full, as Claude Code's `auto` is",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "SEEN in the `session/new` of 1.5.11 (2026-11-21); the settings table of its CLI commands page (read on 2026-11-18) words it \"research and outline steps before writing code\"",
        },
    ],
    bare: Some(super::power::Bare {
        mode: "auto",
        level: super::power::Level::Edits,
        mode_flags: &["--mode", "--dangerously-skip-permissions"],
        way_out: "a start that names no mode may begin in auto, which changes files without asking: name the mode (`--mode plan`)",
        why: "the settings table of its CLI commands page (read on 2026-11-18) says `agentMode` is \"auto\" where it is available (v1.5.7+), and the row `auto` of `mode_power` is Edits; whether `agy acp` begins there too is not known: its `session/new` of 1.5.11 (2026-11-21) lists no `auto` among its modes",
    }),
    // `auto` is the mode of its `--mode` flag and of its settings file, and its Thread does not list it (the row `auto` of `mode_power`): the page keeps it in the menu and says it is for the terminal.
    terminal_only: &["auto"],
};

/// What the settings sheet says of Antigravity (`agent_sheet`): the keys of its settings table that say how a session begins, read from the `settings.json` in its STATE root
/// (`default_home_rel`) and never written. The table was read on its CLI commands page on 2026-11-18; a real file of 1.5.11 (2026-11-21) was seen to hold two keys, `trustedWorkspaces`
/// (which the trust question of its first screen writes) and, when one is set, `modelProvider` (`gemini` worked, and a screen with none opened on its sign-in menu), and no other: the rest of the keys are the table's, a word that a file
/// holds and the card does not name is shown as the file spells it, and the folders it trusts are counted and never listed. Its rules and its project's servers are read in the places
/// that its guide names (`.agents/` and its three older spellings in a project).
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Antigravity settings"),
    file: Some(SettingsFile { names: &["settings.json"], format: FileFormat::Json }),
    keys: &[
        SettingKey {
            id: "agentMode",
            label: "Mode",
            about: "The mode a session begins in",
            paths: &[&["agentMode"]],
            kind: KeyKind::Choice(&[word("", "Default"), word("accept-edits", "Accept edits"), word("auto", "Auto"), word("plan", "Plan")]),
        },
        SettingKey {
            id: "toolPermission",
            label: "Tool permission",
            about: "How far its tools may go without asking",
            paths: &[&["toolPermission"]],
            kind: KeyKind::Choice(&[
                word("request-review", "Request review"),
                word("proceed-in-sandbox", "Proceed in the sandbox"),
                word("always-proceed", "Always proceed"),
                word("strict", "Strict"),
            ]),
        },
        SettingKey { id: "enableTerminalSandbox", label: "Terminal sandbox", about: "Whether its commands run in the sandbox", paths: &[&["enableTerminalSandbox"]], kind: KeyKind::Switch },
        SettingKey { id: "model", label: "Model", about: "The model chosen with /model", paths: &[&["model"]], kind: KeyKind::Text },
        SettingKey { id: "modelProvider", label: "Model provider", about: "Where its model comes from", paths: &[&["modelProvider"]], kind: KeyKind::Text },
        SettingKey { id: "permissions", label: "Permissions", about: "Rules that allow, ask about and deny its tools", paths: &[&["permissions"]], kind: KeyKind::PermissionRules },
    ],
    counted: &[Counted { path: &["trustedWorkspaces"], one: tr_const!("trusted folder"), many: tr_const!("trusted folders") }],
    rules: &[project_file("GEMINI.md"), project_file("AGENTS.md"), Rule::Folder { dir: ".agents/rules" }],
    project_servers: &[".agents/mcp_config.json", ".agent/mcp_config.json", "_agents/mcp_config.json", "_agent/mcp_config.json"],
};

/// How Antigravity lists its sessions: the list reads no file of its (the `.db` of each conversation is never read; the one file that is read is the END of the log that the program writes for each conversation, for
/// the preview that a Thread that goes back to it shows before the program is up, `antigravity_tail`), and it says what it has when it is asked (ACP `session/list`, which its
/// real `initialize` of 1.5.11 lists among its session capabilities and which answered six sessions as `{sessions: [{sessionId, cwd, title, updatedAt}]}`, SEEN on 2026-11-21, and whose answer `asked` keeps).
pub struct AntigravityAsked;

pub static ASKED: AntigravityAsked = AntigravityAsked;

impl super::VendorAskedStore for AntigravityAsked {
    fn sessions(&self, roots: &[std::path::PathBuf], dir: &std::path::Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Antigravity, dir, roots, reach)
    }

    fn has_content(&self, dir: &std::path::Path, who: &str, cwd: &std::path::Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    fn reads_tail(&self) -> bool {
        super::antigravity_tail::can_read()
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        super::antigravity_tail::tail_rows(id, exchanges)
    }
}

/// What Antigravity's own screen takes where Settings reaches it too (`own_screen`): its screen has `/logout`, `/mcp`, `/plugin`, `/hooks` and `/permissions`.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Screen("/logout"),
    servers: super::own_screen::Way::Screen("/mcp"),
    plugins: super::own_screen::Way::Screen("/plugin"),
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Screen("/hooks"),
    allowed: super::own_screen::Way::Screen("/permissions"),
    tasks: super::own_screen::Way::Screen("/tasks"),
};

/// The box of Antigravity CLI 1.5.14, between two rules (`Edge::Spanning`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns): `>` and a space at the left edge between a rule as wide
/// as the screen and another, and under them one row with `? for shortcuts` at the left and the model at the right. An empty box is the bare `>`: it has no placeholder. A message that was sent stays above
/// the box as `> words` under a shorter rule, which is not the box's, so the two rules that are as wide as each other are the box. The captures show no sign of a turn at work on the screen, so nothing keeps
/// the box from being read then. The cursor stands where the words end, so the card is not `ghost`. The question of a new folder (`Do you trust the contents of this project?` over `> Yes, I trust this folder`)
/// has no rules round it, so its `>` is not a box.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Spanning,
    marks: &[">"],
    indent: 2,
    foot: &[],
    status_row: false,
    foot_rows: 1,
    ghost: false,
    placeholders: &[],
    stands_for: &[],
    elsewhere: &["to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Antigravity,
    key: "antigravity",
    display_name: "Antigravity",
    chip_label: "Antigravity",
    tui_binary: "agy",
    // The public registry (antigravity-acp 1.5.0) starts `./agy_acp_server.par` with NO argument on a Mac (`--uid=` on Linux, `agy_acp_server.exe` on Windows) out of the zip that it downloads. That it is the
    // program that `agy acp` runs was believed and NOT seen: no run put the two side by side, so the three names stay here and `agy acp` is what a Thread starts, the one form that was SEEN to answer
    // `initialize` and `session/new` (1.5.11 and 1.5.14). The check that is owed starts both and keeps the one that answers; this line changes only then.
    binaries: &["agy", "agy_acp_server", "agy_acp_server.par"],
    aliases: &["antigravity-cli", "antigravity cli", "google antigravity"],
    // Answered `initialize` in a real run of 1.5.11 (protocol 1, `loadSession`, `list`, `resume`, `close`); no page of the agent names ACP.
    default_acp_command: Some("agy acp"),
    starts_as_thread: false,
    // `agy acp` is a subcommand of the program itself, not an adapter that wraps another program.
    requires_base_binary_on_path: false,
    // `-i, --prompt-interactive`: "run an initial prompt interactively and continue the session" (SEEN in the real `--help` of 1.5.11, which has `-p, --print` for the headless one).
    initial_prompt_flag: Some("-i "),
    // SEEN on 1.5.11: only `HOME` moves either root, and no variable of its own does (`--settings JSON|FILE` is for one session and moves nothing).
    config_env_var: None,
    config_env_vars: &[],
    // The STATE root: `~/.gemini/antigravity-cli/` holds `settings.json` (SEEN: `trustedWorkspaces` and, when one is set, `modelProvider`), `cache/`, one `.db` for each conversation under
    // `conversations/` and `cli.log`. What a person customizes is in the ROOT BESIDE it, `~/.gemini/config/` (`config.json`, `mcp_config.json`, `hooks.json`, `projects/default-cli-project.json`),
    // named by `own_places` below; `HOME` moves both.
    default_home_rel: ".gemini/antigravity-cli",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-antigravity.svg",
    // Its servers are in the CUSTOMIZATION root, `~/.gemini/config/mcp_config.json` (SEEN: `agy mcp add [--env K=v] [--header "K: V"] [--type stdio|http] NAME COMMAND_OR_URL [ARGS]`, flags before the
    // name, no `--env` for http; `agy mcp enable|disable NAME` flips `disabled`; `agy mcp list` prints `NAME TYPE STATUS COMMAND/URL`), counted from the home folder because that root is
    // not under the folder of the card. The file is ZERO bytes in a fresh home and `{"mcpServers": {}}` after a remove, so an empty file is a valid list. A server is
    // `{"command", "args", "env", "disabled": false}` (stdio) or `{"serverUrl", "headers", "disabled": false}` (http), keys sorted, NO `type` key. Its guide documents the address key as `url` and
    // `serverUrl` as legacy but accepted, while the command writes `serverUrl`: Cursio writes `url` and reads both. Its `initialize` has no `mcpCapabilities`.
    // The two commands of `mcp_cli_setup` below were RUN (SEEN, 2026-11-22, A1061b item 2, a private home, the program a stand-in that exits 0, the argument `mcp`): `agy mcp add cursio -- PROGRAM mcp` ended 0 in
    // 0.1 s (its help text is on STDERR) and wrote `{"mcpServers":{"cursio":{"command":...,"args":["mcp"],"disabled":false}}}` (no `env`, no `type`), `agy mcp list` printed `cursio stdio enabled PROGRAM mcp` (0.1 s,
    // no connection: so an entry of only those keys is taken), and `agy mcp remove cursio` left `mcpServers` empty. The words of a level after `mcp` were not run behind the `--`.
    mcp_config_rel: Some(".gemini/config/mcp_config.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: true,
    mcp_shape: Some(super::McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    // Flags go BEFORE the name and `--` ends them before a command that begins with `-` (SEEN, above): the line that ran is `agy mcp add cursio -- PROGRAM mcp`.
    mcp_cli_setup: Some(super::McpCliSetup { add_prefix: &["mcp", "add", "cursio", "--"], remove_args: &["mcp", "remove", "cursio"], deferred_description: false }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    // It has skills, in `config/skills/<name>/SKILL.md` of the person's and `.agents/skills/` of a project (the Customize cell), which is not a folder under the card's own folder, so the card has
    // no `skills_subdir` and no reason: Cursio gives it no skills of its own, and a card with either is one of the library's agents, which this one is not.
    skills_subdir: None,
    no_skills_reason: None,
    // Its folder sits inside `~/.gemini`, which is Gemini CLI's own: the parent says nothing of this agent.
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // Its hooks are Cursio's own named hook in `~/.gemini/config/hooks.json` (`HOOKS`): six events were SEEN over ACP, and Cursio sets five of them.
    hooks: Some(&HOOKS),
    // Where its sessions are kept and how they are read: a `.db` for each conversation (SEEN), which nothing here reads, so it has no reader of its own sessions.
    sessions: None,
    // The words of its ACP tool results are the common ones, as far as one recorded turn says (`antigravity_seen_tests.rs` reads that turn's shape): a `read` came as a `tool_call` of kind `read`
    // titled `File notes.txt`, then an `execute` tool asked for a permission, and the answer came as 93 `agent_message_chunk`. One thing is said in its own words (`AntigravityQuirks`, b5380): a call of a tool
    // of Cursio's own server, titled `Run mcp_cursio_pane_list`, is said as every agent's is.
    acp_quirks: &ACP_QUIRKS,
    // Its sessions are the ones it says it has when it is asked (`ASKED` above; `session/list` answered six sessions on 1.5.11, SEEN 2026-11-21): the Sessions panel lists them and a row goes back to one by `session.resume_words`.
    asked_sessions: Some(&ASKED),
    // The mark of Google's Antigravity CLI (`assets/logos/antigravity.svg`): `antigravity.svg` of Lobe Icons (MIT) at commit 9752d967494e48d8f83f2808feb2b0207bf70997, its one path kept
    // as it is (`assets/logos/NOTICE`). The file is in one ink and has no hue of its own, so the card writes no colour for it.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Lobe Icons' antigravity.svg at commit 9752d967494e48d8f83f2808feb2b0207bf70997 (MIT), its one path kept as it is; it has no hue of its own, so none is written",
    },
    // The page of settings that reads `settings.json` in its folder (`SHEET` above); read only.
    settings_sheet: Some(&SHEET),
    // No page lists the efforts of its models, and the real `--effort` takes `low` to `max` (SEEN in `--help`): the look is the default one. Its `session/new` of 1.5.11 lists the effort in
    // a model's id (`gemini-4-carbon-high|medium|low`, `gemini-4-hydrogen-high|xhigh`) and as a `thought_level` option that stood at `low`; which model takes which is not a table here.
    effort_look: DEFAULT_EFFORT_LOOK,
    power: POWER,
    // One JSON file for each kind of computer (SEEN, 2026-11-21, while 1.5.11 ran): `manifests/darwin_arm64.json`, `darwin_amd64.json` and `linux_amd64.json` of the address below each answered 200 with
    // `"version": "1.5.14"`. The word that stands for the computer is the one that its own installer builds (`${os}_${arch}`, and `linux_${arch}_musl` on musl): `update_feed::platform_word` is the one place that
    // tells it, and a computer that it has no word for is not asked and never guessed at.
    update_feed: super::update_feed::Feed::Manifest("https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/{platform}.json"),
    // Its own `--help` names `update` ("Update CLI", SEEN, 2026-11-21: the help text only, nothing was run): the notices' `Update` types it into a new tab, and Return is the person's. The program also replaces
    // itself in the home it lives in (a private home went from 1.5.11 to 1.5.14 between two checks), which is why a person may find it newer than the row said.
    update_line: Some("agy update"),
    update_major: None,
    // SEEN on 1.5.14, 2026-12-08: no fork (`sessionCapabilities` are `resume`, `close`, `load`, `list` and `additionalDirectories`, and `session/fork` answered `-32601 Method not found`), and its modes are `default`
    // (`Ask before edits and commands, per your permission settings.`), `accept-edits` and `plan` (`Plan carefully before executing a task.`): none is worded as one that only reads, and a run of 2026-12-06 saw its plan
    // written as a file in a folder of its own. So there is no way to read only to hold a side to, and no fork to make one in.
    side: super::side::NO_SIDE,
    // Its `initialize` says that it can load and resume a session, and a real run of 2026-12-09 (1.5.14) went back to the session of an earlier process by ACP's `session/load`: the old answer was told again and the next
    // answer held the word that only the first turn had been given (`traces/antigravity/antigravity_resume.jsonl`, read by `wake_traces_tests`). A Thread of it also came back from its own screen with the same turn.
    wake: super::wake::Wake::Load,
    // Its real `initialize` of 1.5.11 has no `mcpCapabilities` (that field names only http and sse), and a stdio entry is the protocol's baseline that every agent has to take, so the door
    // stays `Stdio`. SEEN on 1.5.14 and 1.5.17 (2026-11-26, over `agy acp`): a `session/new` with one stdio entry was taken, the program started that server and a turn called its tool (the row
    // `mcp_<server>_<tool>`, kind `other`, no result text, one ask with `allow` and `deny`). That the answer of the tool reaches the model was not proved (the route of that run lost the results
    // of every tool).
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    // The installer that the real program was put on a Mac with, into `~/.local/bin` (no other way is on a page that was read): shown, copied or typed, never run by
    // Cursio. It is a line for a Unix shell, so a PC is told where its installer is in its place (`windows` below).
    install: &[super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://antigravity.google/cli/install.sh | bash", note: "" }],
    // Its first screen asks for the account when nobody is signed in ("Authenticate once with an interactive `agy` session first").
    sign_in: "agy",
    // Before 1.5.1: another app's change (T3 Code, pull request 43087, merged 2026-11-26) says that 1.5.0 offers Claude and GPT models only to editors that Google has allowed. READ, not run, and not
    // Google's own word: Google's changelog for 1.5.1 and its page on ACP do not agree with it, so the words say "may" and say whose they are; no source names a version before 1.5.0, so "may" covers
    // those too. The Update of the page types this card's own line (`agy update`)
    // for the person to press Return on. The version is the one that `--version` says (`version_args`), asked as the update check already asks it and kept for the file it was (`catalogue::known_bad_with`).
    known_bad: &[super::first_hour::KnownBad {
        from: "0.0.0",
        before: "1.5.1",
        words: tr_const!("Antigravity before 1.5.1 may offer Claude and GPT models only to editors on Google's list: another app wrote so, and Google's own notes do not agree. Update to 1.5.1 or newer."),
        fix_line: "agy update",
    }],
    // Its hooks tell Cursio when it works, when it is done and when a turn failed, and none of the six events SEEN says that it asks for a permission (the first ask of the run came from an
    // `execute` tool over ACP, as a request of the protocol): so in a pane Cursio reads a question off its screen, as it does for Cursor Agent, and in a Thread it asks exactly. Setting
    // it up is putting the hook in, which is a button and a pill (`first_screen.gives`). Its first screens, SEEN on 1.5.11: a theme choice, a Terms toggle (left off) and a question whether
    // to trust the folder (the answer is a `trustedWorkspaces` entry of its settings), then a title `Antigravity CLI 1.5.11`, a line that names the way it is signed in (`Gemini API
    // key`) and one for the model (`Gemini 3.1 Pro (Low)`), a `>` prompt and the footer `? for shortcuts`. SEEN again in a window (1.5.14): with no `modelProvider` in its settings the screen
    // opens on `Welcome to the Antigravity CLI. You are currently not signed in.` and `Select login method:` (`1. Google OAuth`, `2. Use a Google Cloud project`), which is the person's own
    // account and nothing here answers; and the first switch from a Thread asks `Do you trust the contents of this project?` (`> Yes, I trust this folder`, `No, exit`), which the head of the
    // pane showed as `Needs approval`, so a question of its screen is read off the screen as this card says, and no setup can answer it for the person.
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works and when it is done. When it asks you, Cursio reads that off its screen; as a Thread it asks exactly",
        tells_when_it_asks: false,
        ..super::first_hour::FirstScreen::STANDARD
    },
    // `--model` (SEEN in the real `--help` of 1.5.11, with `--mode` and `--effort`: only the model is carried to the screen, `terminal_picks` below is none).
    terminal_model_flag: Some("--model"),
    // `agy --conversation <id>` resumes a conversation by its id in its own screen, and `-c`/`--continue` goes to the last one (SEEN in the real `--help` of 1.5.11, and in its CLI commands page).
    // The id that a Thread's `session/new` gives IS the id that `--conversation` takes. By the signs of the first run: a listed session's `sessionId` (`session/list` answered for six sessions,
    // each with `sessionId`, `cwd`, `title` and `updatedAt`) is the `conversationId` of the hook payload of the run that made it and the name of its `conversations/<id>.db`. And SEEN on a screen,
    // in a window (1.5.14, 2026-11-21): after the first switch from a Thread the line typed into the pane was `agy --conversation <the id of the Thread's own session>` and the screen showed the SAME
    // turn, and the way back to the Thread showed the same two lines with nothing added to the person's bubble. No words fork a conversation in its screen: no page names any, and its real
    // `initialize` lists `additionalDirectories`, `close`, `list`, `load` and `resume`, and no `fork`.
    session: super::session_facts::SessionFacts {
        resume_words: &["agy", "--conversation"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "antigravity",
        in_a_thread: super::session_facts::InAThread::Never,
        in_another_folder: super::session_facts::InAnotherFolder::Unchecked,
        fork_at_a_message: false,
    },
    // True (SEEN, 2026-11-22, A1061b item 2): Cursio's tools are put on its list by its own command, `agy mcp add cursio -- PROGRAM mcp`, which wrote the entry and which `agy mcp list` then showed as `enabled`, and
    // taken off by `agy mcp remove cursio`; the entry is read back from the file that `mcp_config_rel` names. It was off while the only way in was Cursio's own writer, whose `{"command","args"}` no run had shown to be
    // taken (the agent writes `disabled` too): with the agent's command writing the entry there is nothing of Cursio's to be taken.
    mcp_install: true,
    extension: None,
    // `cursio hook antigravity` is run by the hook's command; its payload says the event in `hookEventName`, which the start of a session's hint never reads (that reads `hook_event_name`),
    // so no hint rides on its `SessionStart` and the card names no start word. Nothing is printed on standard output: SEEN, a probe hook that printed nothing and exited 0 let a turn go on,
    // tools included, though its guide says a hook "must output" a JSON object, so no object is asked for.
    hook_words: super::hook_words::HookWords { runs_hook_command: true, ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    // The second root of the SEEN pair (`default_home_rel` above is the first): what it writes there (its MCP file, its hooks, its config) is not the person's work.
    own_places: &[".gemini/config"],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // False in every card until one real turn has been looked at for it: what `agy acp` does with the client's `terminal/*` methods was not seen (its first permission ask came from an
    // `execute` tool, which does not say it).
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // SEEN: `agy --version` prints `1.5.11` (`1.5.14` after the program replaced itself), one line; `agy version` is an ERROR (`unexpected argument "version"`), so the flag is the way.
    version_args: Some(&["--version"]),
    // The default stays: one real run of 1.5.11 answered `initialize` in 0.1 s and `session/new` in 0.0 s, the first answer (`PONG`) came after 5.9 s and a turn that read a file after 30 s, and in a
    // window (1.5.14) a Thread of it was ready 1.2 s after it was opened, on one machine's one route to the model, which is no table of starts; `antigravity_card_tests.rs` pins the default.
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // A program of its own on Windows: the registry of agents (read on 2026-11-18) lists a build of its server for `windows-x86_64` and `windows-aarch64`
    // (`agy_acp_server.exe`), so it needs no WSL. No page that was read says how it is put on a PC, where its program goes or whether its folder sits at the
    // same place under the profile, so no folder is written and no need is named, and the card says where its installer is in the place of a line (its line above is for
    // a Unix shell). SEEN 2026-11-21: that installer is the file at `https://antigravity.google/cli/install.ps1`; the form that runs it is on no page that was read, so none is written.
    // `--mode auto` needs v1.4.4 there against v1.3.5 elsewhere (`POWER` says it).
    windows: super::windows::OnWindows {
        install_words: Some("Its installer for Windows is the script at https://antigravity.google/cli/install.ps1."),
        ..super::windows::OnWindows::NATIVE
    },
    // Its record of a conversation is protobuf in BLOBs (SEEN on 1.5.14, 2026-12-04) and Cursio decodes none of it, so no reader is built: the pane's held picks stand.
    session_picks: super::session_picks::NO_PICKS,
    // No reader: where it keeps what runs is not known.
    running: None,
    mode_look: MODE_LOOK,
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Antigravity on it" },
    air: &[],
    model_list: super::model_list::ModelList::None {
        why: "its `models` command prints a table of slugs and labels that no reader here takes yet, and no recorded session of it shows a one-shot way that leaves nothing behind",
    },
    // The commands of Antigravity's own screen, from its page of CLI commands (a copy saved on 2026-11-18: the names of its table, the aliases that sit beside them and the names that its
    // text gives under them, in the page's order), but the ones that the window answers first (`/btw`, `/clear`, `/new`, `/diff`, `/effort`, `/fork`, `/model`, `/plan`, `/undo`) and the names of
    // the common list (`chat_offer::TERMINAL_ONLY`: `/settings`, `/hooks`, `/mcp`, `/resume`, ...). Its screen draws each of these and a Thread has none, so a word that is not here went to the model
    // as a prompt that is billed. The page is a saved copy and not a run of the program: a name that the agent says it has stays the agent's all the same (`Talk::has`), and
    // `chat_offer::four_pages_tests` walks the page word by word. The four at the end of the list (`automation`, `generative_ui`, `mcp-app-development`, `off`) are names of its screen that the saved
    // page does not carry: they are on no list of the window and not among what the program advertises over its protocol, so a typed one was words for the model and billed as a turn
    // (`run-workflow` is another name of its screen, but the program advertises it, so it stays the agent's and is not here). `chat_offer::grok_antigravity_screen_tests` has each.
    screen_only: &[
        "add-dir", "agents", "agy-customizations", "antigravity-guide", "artifact", "boost", "browser", "changelog", "codesearch", "cs", "search", "context", "copy",
        "credits", "exit", "quit", "feedback", "goal", "grill-me", "help", "keybindings", "learn", "open", "plugin", "rename", "remote-control", "switch", "conversation",
        "rewind", "schedule", "skills", "statusline", "swarm", "teamwork", "title", "usage", "quota", "record", "automation", "generative_ui", "mcp-app-development", "off",
    ],
    // Google's page ends in a code to paste (the owner's words, 2026-11-21): `Sign in` with `oauth-personal` opens Antigravity's own first screen at the terminal of the pane, where the code goes in.
    // The other three ways (`oauth-business`, `agent-platform` and the key) were not seen to open a page that ends in a code, so they stay with the agent, and the Thread offers the terminal while
    // one of them waits.
    sign_in_route: super::SignInRoute::AtTerminal(&["oauth-personal"]),
    // A start that is slow when it is slow, and quick otherwise. Seven recorded starts of `agy acp` on a quiet Mac answered `initialize` in 0.1 to 1.2 s (0.1, 0.21, 0.36, 0.52, 0.53, 1.0 and 1.2 s) and a Thread was ready 2.0 to 3.8 s after it was opened;
    // one start of a signed-out `agy` took 12.2 s; and three of six starts on a Mac at a load of 36 to 50 said nothing for the 30 s that every program on the disk is given (the `initialize` went out at 0.3 s and no word came, and the router
    // answered in 0.2 s a minute later), and were told as "does it speak the protocol?". So the card says that a start may be slow, which gives it the wait of a slow start and its words (`Engine::start_window`, `slow_start_words`), and the number is
    // 60 s: twice those 30 s, the first that a card's number can be past the 30 it is held to, and the load's own factor multiplies it. No start was timed past 30 s, so this is no table of starts, and `typical_start_secs` stays the default above.
    // What the Thread shows of its start is as it was: the count begins at six seconds and no word says that the start takes a minute, since a start of 1 to 4 s is the common one (`chat_ui::cards::names_a_long_start` asks a typical start that is long too).
    initialize_within_secs: Some(60),
    own_screen: OWN_SCREEN,
    // Antigravity's page of commands lists `/exit` and `/quit`, two names of the command that ends the program (`chat_offer::four_pages_tests` walks the page word by word); the card types the first.
    exit_line: Some("/exit"),
    delivery: super::delivery::Delivery::first_turn_and_nothing(
        "no start event of its hooks has been seen to take a note, and its skills are not in a folder under its own that Cursio may link into",
    ),
    // Real screens and wires of Antigravity 1.5.14 (2026-12-04) and real runs of the Thread's cells on it (2026-12-09). It replaces itself in the home it lives in, so a person often has a newer one.
    tested_versions: Some(super::tested_versions::TestedVersions::between("1.5.14", "1.5.14")),
    profile_forms: None,
    restart_words: super::restart_words::ANTIGRAVITY,
};
