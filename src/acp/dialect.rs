//! Shape-based normalization of ACP tool calls, diffs, file ranges, todo lists, subagents, and attachments across agents.
//!
//! Single-agent quirks (Cursor `cursor/*` RPCs, Pi `pi-ui-*` asks and `_meta.piAcp.notify`, omp's `$ cmd` echo / wall-time
//! stripping, presets, roles, and sign-in errors, OpenCode's `task` subagent shape, and `dsh` local session history) live
//! in `src/vendors/<agent>.rs` via `VendorAcpQuirks`. What stays here are payload-shape normalizers shared by two or more
//! agents, keyed by the fields present in the update rather than by who sent it:
//!
//! | Shared shape / normalizer        | Agents using this shape                                         |
//! |----------------------------------|-----------------------------------------------------------------|
//! | Markdown fenced command output   | Claude Code (`claude-agent-acp`), Codex (`codex-acp`)           |
//! | Shared command output / exitCode | Codex, Cursor Agent, Pi (`stdout`, `stderr`, `exitCode`, ...)   |
//! | Metadata output / exit (`output`)| OpenCode (`metadata.exit`, `output`), omp (`details.exitCode`)  |
//! | Unified / `Begin Patch` diffs    | Codex (`apply_patch`), Pi (`details.diff`), OpenCode (`patch`)  |
//! | Old/new text & filediff edits    | Cursor Agent (`old_string`/`new_string`), OpenCode (`filediff`) |
//! | 1-indexed file line ranges       | Cursor Agent (`start_line_one_indexed`), OpenCode (`offset`), Pi (`path:a-b`), Claude/Codex (`locations`) |
//! | Todo / plan phases (`phases_of`) | omp (`phases`), Cursor/OpenCode/Pi (`todos`), Codex (`plan`), Claude/Codex (`markdown` plan) |
//! | Subagent roster (`subagents_of`) | omp (`details.progress`), Pi (`details.subagents`), Cursor/Codex (`subagent_progress`) |

use super::*;
use crate::figures::counted_en;

// ---- what a tool's result says of a command ---------------------------------------------------
//
// Agents do not agree on where a command's output and its exit code are. Most say the output in `content` and the code nowhere;
// OpenCode (`opencode acp`), Cursor Agent (`cursor-agent acp`), pi (`pi-acp`) and omp say both or their summaries in `rawOutput`, each
// in a shape of its own, and omp puts an echo of the command and notices of its own
// in `content` too, and Claude Code (`@agentclientprotocol/claude-agent-acp`) and Codex (`@agentclientprotocol/codex-acp`) put the
// output of a command in a markdown fence in `content` or stream it through `_meta.terminal_output` / `_meta.terminal_output_delta`
// with `_meta.terminal_exit`.
// Each shape is read here by what is in it and not by who sent it (a wrapper has another name), into what a row shows: the content to
// print, which is lines and has no fence marks, and the code the command ended with.

/// What a finished tool call shows of itself.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shown {
    /// What it printed and changed, as `details_of` reads it: its `content`, but for the echo and the notices that omp puts around
    /// a command's output, and with the output that OpenCode and the shared words give, where `content` has none.
    pub content: Vec<Value>,
    /// The code the command ended with, where the update says one. Zero is given where it is known; none where it is not.
    pub exit: Option<i32>,
}

/// The words of a block of `content` that says text.
fn words_of(block: &Value) -> Option<&str> {
    if text(block, "type") != Some("content") {
        return None;
    }
    let inner = block.get("content")?;
    if text(inner, "type") == Some("text") { text(inner, "text") } else { None }
}

fn text_block(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// Whether some of the blocks have anything to read in them.
fn has_words(content: &[Value]) -> bool {
    content.iter().any(|block| text(block, "type") == Some("content") && !block_text(block.get("content")).trim().is_empty())
}

/// What a fence is, as one line says it: the mark it is made of (a backtick or a tilde), how many there are, and the word after the
/// run (what the block is, when the line opens one). A line that is not one of these gives none. As in Markdown a fence is up to
/// three spaces in, is at least three marks, and a backtick fence has no backtick in its word.
fn fence_of(line: &str) -> Option<(char, usize, &str)> {
    let line = line.trim_end();
    let bare = line.trim_start_matches(' ');
    let mark = bare.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let count = bare.chars().take_while(|ch| *ch == mark).count();
    let word = bare[count..].trim();
    (line.len() - bare.len() <= 3 && count >= 3 && !(mark == '`' && word.contains('`'))).then_some((mark, count, word))
}

/// What a text holds, when all of it is one fenced block, which is how Claude Code and Codex say what a command printed (a line of three
/// backticks and the word `console`, the lines, and a line of three backticks): the lines between the fence that opens it and the one
/// that closes it. The closing fence is the last line, when it is one of the same mark that is not shorter than the opening one, so that
/// a fence among the lines that were printed stays among them. A fence that is never closed holds what follows it, as in Markdown. The
/// word after the opening fence says what is in the block and is not a line of it. Text that has anything else before the fence or after
/// the block is left to be read as it is.
fn unfenced(words: &str) -> Option<String> {
    let lines: Vec<&str> = words.trim_matches(['\r', '\n']).lines().collect();
    let (first, rest) = lines.split_first()?;
    let (mark, count, _) = fence_of(first)?;
    let closes = |line: &&str| fence_of(line).is_some_and(|(other, many, word)| other == mark && many >= count && word.is_empty());
    match rest.last() {
        Some(last) if closes(last) => Some(rest[..rest.len() - 1].join("\n")),
        _ if rest.iter().any(closes) => None,
        _ => Some(rest.join("\n")),
    }
}

/// `content`, with the blocks of text that are one fenced block (see `unfenced`) as what is in them, and gone where nothing is: a row
/// that lists the lines of an output would list the marks of the fence as lines of it, and say that there are two more. A fenced
/// `diff` or `patch` block whose body parses as a unified diff or Codex patch becomes canonical `diff` content blocks.
fn unwrapped(content: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for block in content {
        let Some(words) = words_of(block) else {
            out.push(block.clone());
            continue;
        };
        let is_diff_fence = words
            .lines()
            .next()
            .and_then(fence_of)
            .is_some_and(|(_, _, lang)| lang.eq_ignore_ascii_case("diff") || lang.eq_ignore_ascii_case("patch"));
        match unfenced(words) {
            Some(inside) if inside.trim().is_empty() => {}
            Some(inside) if is_diff_fence => {
                let diffs = parse_patch_diffs(&inside, None);
                if diffs.is_empty() {
                    out.push(text_block(&inside));
                } else {
                    out.extend(diffs);
                }
            }
            Some(inside) => out.push(text_block(&inside)),
            None => out.push(block.clone()),
        }
    }
    out
}

/// A whole number that an exit code can be: what is written `2.0` is 2. A program of Windows ends with 32 bits, which an agent written in JavaScript says as the
/// unsigned number they are (3221225477 for a crash, 0xC0000005) where a program of Rust says -1073741819: the same code, told as the signed number that the card shows.
pub(super) fn whole(value: &Value) -> Option<i32> {
    let number = value.as_i64().or_else(|| value.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64))?;
    i32::try_from(number).ok().or_else(|| u32::try_from(number).ok().map(|code| code as i32))
}

/// The code a command ended with, as any of the agents says it: `exitCode`, `exit_code`, or `returnCode`, OpenCode's
/// `metadata.exit` (null while it is not over), omp's `details.exitCode`.
pub(super) fn exit_of(raw: &Value) -> Option<i32> {
    ["exitCode", "exit_code", "returnCode"]
        .iter()
        .find_map(|key| raw.get(key).and_then(whole))
        .or_else(|| raw.get("metadata").and_then(|metadata| metadata.get("exit")).and_then(whole))
        .or_else(|| raw.get("details").and_then(|details| details.get("exitCode")).and_then(whole))
}

/// What a command printed, as the result says it where `content` does not: what the shared words call its two outputs, else what
/// they call its output for the prompt (`without_exit_line`), else OpenCode's `output`, or its `metadata.output`, or Codex/Claude structured tool outputs, or what Grok Build
/// lists of a folder.
fn output_of(raw: &Value) -> Option<String> {
    let written: Vec<&str> = ["stdout", "stderr"].iter().filter_map(|key| some(text(raw, key))).collect();
    if !written.is_empty() {
        return Some(written.join("\n"));
    }
    if let Some(items) = raw.get("contentItems").and_then(Value::as_array) {
        let texts: Vec<&str> = items.iter().filter_map(|item| some(text(item, "text"))).collect();
        if !texts.is_empty() {
            return Some(texts.join("\n"));
        }
    }
    if let (Some(pre), Some(post)) = (raw.get("preTokens").and_then(Value::as_u64), raw.get("postTokens").and_then(Value::as_u64)) {
        return Some(format!("Compacted {pre} \u{2192} {post} tokens"));
    }
    if let (Some(diags), Some(files)) = (raw.get("totalDiagnostics").and_then(Value::as_u64), raw.get("totalFiles").and_then(Value::as_u64)) {
        return Some(format!("{} in {}", counted_en(diags, "diagnostic", "diagnostics"), counted_en(files, "file", "files")));
    }
    if let Some(matches) = raw.get("totalMatches").and_then(Value::as_u64) {
        let trunc = if raw.get("truncated") == Some(&Value::Bool(true)) { " (truncated)" } else { "" };
        return Some(match raw.get("totalFiles").and_then(Value::as_u64) {
            Some(files) => format!("{} in {}{trunc}", counted_en(matches, "match", "matches"), counted_en(files, "file", "files")),
            None => format!("{}{trunc}", counted_en(matches, "match", "matches")),
        });
    }
    if let Some(files) = raw.get("totalFiles").and_then(Value::as_u64) {
        let trunc = if raw.get("truncated") == Some(&Value::Bool(true)) { " (truncated)" } else { "" };
        return Some(format!("{}{trunc}", counted_en(files, "file", "files")));
    }
    if let Some(refs) = raw.get("referenceCount").and_then(Value::as_u64) {
        return Some(counted_en(refs, "reference", "references"));
    }
    if let Some(results) = raw.get("resultCount").and_then(Value::as_u64) {
        return Some(counted_en(results, "result", "results"));
    }
    some(text(raw, "output_for_prompt").map(|words| without_exit_line(words, exit_of(raw))))
        .or_else(|| some(text(raw, "output")))
        .or_else(|| some(text(raw, "content")))
        // Grok Build's listing of a folder: the name of the variant opens an object of its own, `{"type":"ListDir","Content":{"content":"- /work/project/\n", ...}}` (SEEN on 1.0.89).
        .or_else(|| some(raw.get("Content").and_then(|listing| text(listing, "content"))))
        .or_else(|| some(text(raw, "review")))
        .or_else(|| some(text(raw, "rationale")))
        .or_else(|| some(text(raw, "error")))
        .or_else(|| some(raw.get("metadata").and_then(|metadata| text(metadata, "output"))))
        .or_else(|| some(raw.get("metadata").and_then(|metadata| text(metadata, "error"))))
        .map(str::to_string)
}

/// What a program says of a command's output for its model, without the first line that gives the code the command ended with (`exit: 0`): Grok Build heads its result with that line (SEEN on 1.0.89: `sleep 25`,
/// which printed nothing, has the words `exit: 0` and no output, and a command that printed lines has `exit: 0` and then the lines). The code is the row's own (`Shown::exit`) and no part of what the command printed, so a command that printed
/// nothing has nothing to show. Where the result gives no code, or another one than the line says (output that only looks like it), the words are left as they came.
pub(super) fn without_exit_line(words: &str, code: Option<i32>) -> &str {
    let Some(code) = code else { return words };
    let (first, rest) = words.split_once('\n').unwrap_or((words, ""));
    match first.strip_prefix("exit: ").and_then(|said| said.parse::<i32>().ok()) {
        Some(said) if said == code => rest,
        _ => words,
    }
}

/// Words that have something in them.
fn some(words: Option<&str>) -> Option<&str> {
    words.filter(|words| !words.trim().is_empty())
}

fn has_diff(content: &[Value]) -> bool {
    content.iter().any(|block| text(block, "type") == Some("diff"))
}

/// What a tool call shows of itself, when it is over: its `content` (that of the call, as far as it was told), `raw_output` and
/// `input` as the agent said them, and its `status`. A result that fits no shape is shown as its `content` says it, and has no code;
/// what `content` says in a fence is said without it (`unwrapped`). What omp prints, and what the shared words and OpenCode say apart
/// from `content`, is the program's own output and is not read for fences. Diffs reported in `rawOutput` or `rawInput` by Cursor Agent,
/// Codex, OpenCode, or Pi are normalized into canonical `diff` blocks when `content` has none.
pub(super) fn shown_of(content: &[Value], raw_output: Option<&Value>, input: Option<&Value>, status: &str) -> Shown {
    let raw = raw_output.filter(|raw| raw.is_object());
    if let Some(raw) = raw
        && let Some((content, exit)) = crate::vendors::normalize_shell_output(content, raw, input, status)
    {
        return Shown { content, exit };
    }
    let unwrapped_blocks: Vec<Value> = unwrapped(content)
        .into_iter()
        .filter(|block| words_of(block).is_none_or(|words| parse_echoed_command_input(words, input).is_none()))
        .collect();
    let mut shown = Shown { content: unwrapped_blocks, exit: raw.and_then(exit_of) };
    if !has_diff(&shown.content) {
        let diffs = diffs_of(raw, input, status);
        if !diffs.is_empty() {
            shown.content.extend(diffs);
        }
    }
    if !has_words(&shown.content)
        && !has_diff(&shown.content)
        && let Some(printed) = raw
            .and_then(output_of)
            .or_else(|| raw_output.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
            .filter(|printed| parse_echoed_command_input(printed, input).is_none())
    {
        shown.content.push(text_block(&printed));
    }
    shown
}

fn command_in_value(val: &Value) -> Option<&str> {
    some(text(val, "command"))
        .or_else(|| some(text(val, "cmd")))
        .or_else(|| some(text(val, "commandLine")))
}

/// When a vendor echoes a shell call's raw input JSON (`{"command": "..."}`) into `content` instead of (or alongside)
/// `rawInput`, extracts that JSON object so `normalize_title` can read the command and `shown_of` can omit the raw JSON.
pub(super) fn echoed_command_input_in_content(content: &[Value], input: Option<&Value>) -> Option<Value> {
    for block in content {
        let Some(words) = words_of(block) else {
            continue;
        };
        let candidate = unfenced(words).unwrap_or_else(|| words.to_string());
        if let Some(parsed) = parse_echoed_command_input(&candidate, input) {
            return Some(parsed);
        }
    }
    None
}

fn parse_echoed_command_input(words: &str, input: Option<&Value>) -> Option<Value> {
    let trimmed = words.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return None;
    }
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(trimmed) else {
        return None;
    };
    let val = Value::Object(map.clone());
    let cmd = command_in_value(&val)?;
    if let Some(inp) = input.filter(|v| v.as_object().is_some_and(|m| !m.is_empty())) {
        if &val == inp || command_in_value(inp) == Some(cmd) {
            return Some(val);
        }
        return None;
    }
    let only_input_keys = map.keys().all(|k| {
        matches!(
            k.as_str(),
            "command" | "cmd" | "commandLine" | "description" | "workdir" | "cwd" | "timeout" | "shell" | "login"
        )
    });
    only_input_keys.then_some(val)
}

// ---- dialect normalization across Cursor Agent, Codex, OpenCode, and Pi -----------------------

/// Normalized file path and optional 1-indexed inclusive line range `(start, end)` from a tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FileSpan {
    pub path: String,
    pub lines: Option<(u64, u64)>,
}

impl FileSpan {
    /// Canonical display string: `path`, `path:line`, or `path:start-end`.
    pub(super) fn shown(&self) -> String {
        match self.lines {
            Some((start, end)) if start > 0 && end > start => format!("{}:{start}-{end}", self.path),
            Some((start, end)) if start > 0 && end == start => format!("{}:{start}", self.path),
            _ => self.path.clone(),
        }
    }
}

/// The key of `_meta` that Devin names the tool of a call in, on every frame of it (`read`, `run_subagent`, `mcp_list_tools`).
const DEVIN_TOOL_KEY: &str = "cognition.ai/inferenceToolName";

/// Extracts the dialect tool name from `_meta` (`claudeCode`, `cursor`, `codex`, `opencode`, `pi`) or top-level tool fields, and, last of all, from
/// the input of the call: Cursor Agent names the tool only there (`rawInput._toolName`, `task` for a call that hands work to a helper, b821), with
/// no `_meta` at all; and from the one key of `_meta` that Devin names it in (`DEVIN_TOOL_KEY`), which none of the places before it has. Those are the last
/// places so that every name that was read before is read as it was.
pub(super) fn tool_name_of(update: &Value) -> Option<String> {
    let meta = update.get("_meta");
    let from_meta = meta.and_then(|meta| {
        for ns in ["claudeCode", "cursor", "codex", "opencode", "pi"] {
            if let Some(sub) = meta.get(ns) {
                for key in ["toolName", "tool", "name"] {
                    if let Some(found) = some(text(sub, key)) {
                        return Some(found);
                    }
                }
            }
        }
        some(text(meta, "toolName")).or_else(|| some(text(meta, "tool"))).or_else(|| some(text(meta, "name")))
    });
    from_meta
        .or_else(|| some(text(update, "toolName")))
        .or_else(|| some(text(update, "name")))
        .or_else(|| update.get("rawOutput").and_then(|raw| raw.get("metadata")).and_then(|meta| some(text(meta, "tool"))))
        .or_else(|| update.get("rawInput").and_then(|input| some(text(input, "_toolName"))))
        .or_else(|| meta.and_then(|meta| some(text(meta, DEVIN_TOOL_KEY))).map(str::trim))
        .map(str::to_string)
}

/// Maps a raw tool identifier from Cursor Agent (`cursor-agent acp`), Codex (`codex-acp`), OpenCode (`opencode acp`), or Pi (`pi`)
/// to Cursio's canonical tool name.
pub(super) fn canonical_tool_name(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "read" | "read_file" | "readfile" | "view" | "view_file" | "view_image" | "cat" | "open_file" | "read_many_files"
        | "memory_recall" => "Read",
        "edit" | "edit_file" | "str_replace" | "str_replace_editor" | "replace" | "apply_patch" | "patch" | "multiedit" | "multi_edit"
        | "notebook_edit" => "Edit",
        "write" | "write_file" | "create_file" | "delete_file" => "Write",
        "execute" | "bash" | "powershell" | "pwsh" | "sh" | "zsh" | "shell" | "shell_command" | "run_terminal_cmd" | "run_terminal_command"
        | "exec_command" | "run_command" | "write_stdin" | "terminal" | "command" | "run" | "running" | "ran" => "Bash",
        "search" | "grep" | "grep_files" | "search_query" | "find_in_files" | "ripgrep" | "rg" | "codebase_search" | "semantic_search"
        | "codesearch" => "Grep",
        "glob" | "find" | "find_by_name" | "file_search" | "list_dir" | "list_directory" | "ls" => "Glob",
        "fetch" | "webfetch" | "web_fetch" | "websearch" | "web_search" => "WebFetch",
        "task" | "subagent" | "sub_agent" | "agent" | "spawn_agent" | "spawnagent" | "delegate" | "spawn_subagent" | "run_subagent" | "invoke_subagent" | "invoke_agent" => "Task",
        "todowrite" | "todo_write" | "todoread" | "todo_read" | "update_todos" | "update_plan" | "todo" | "taskcreate" | "taskupdate"
        | "task_create" | "task_update" => "TodoWrite",
        "think" | "thinking" | "compact" => "Think",
        _ => "Other",
    }
}

fn kind_from_tool_token(token: &str) -> Option<&'static str> {
    match canonical_tool_name(token) {
        "Read" => Some("read"),
        "Edit" | "Write" => Some("edit"),
        "Bash" => Some("execute"),
        "Grep" | "Glob" => Some("search"),
        "WebFetch" => Some("fetch"),
        "Task" => Some("subagent"),
        "Think" => Some("think"),
        _ => None,
    }
}

/// Internal URI schemes routed by omp's `InternalUrlRouter` (`xd://`, `proc://`, `skill://`, `agent://`, `memory://`, etc.).
/// A `write` or `edit` to one of these is a device or host call, not a file edit.
const OMP_URI_SCHEMES: &[&str] = &[
    "xd",
    "proc",
    "agent",
    "skill",
    "rule",
    "memory",
    "history",
    "artifact",
    "local",
    "cfg",
    "ssh",
    "security",
    "vault",
    "issue",
    "pr",
    "mcp",
    "omp",
    "attachment",
    "conflict",
    // omp 19.1.0: a page of omp's own help (`help://bash/usage`), read as the docs of a tool.
    "help",
];

/// Splits an omp internal URI (`xd://agent_start`, `proc://job1/kill`, `skill://foo`) into `(scheme, rest)` when its scheme is
/// one of omp's internal URI schemes.
pub(crate) fn omp_uri_parts(raw: &str) -> Option<(&str, &str)> {
    let trimmed = raw.trim();
    let (scheme, rest) = trimmed.split_once("://")?;
    let is_known = OMP_URI_SCHEMES.iter().any(|candidate| scheme.eq_ignore_ascii_case(candidate));
    (is_known && !rest.is_empty()).then_some((scheme, rest))
}

/// True when `raw` is an omp internal URI (`xd://...`, `proc://...`, `skill://...`, etc.).
pub(crate) fn is_omp_uri(raw: &str) -> bool {
    omp_uri_parts(raw).is_some()
}

/// Extracts `(scheme, rest)` when a tool input object targets an omp internal URI in `path` / `file_path` / `file`.
pub(crate) fn omp_uri_in_args(args: &Value) -> Option<(&str, &str)> {
    raw_path_in(args).and_then(omp_uri_parts)
}

/// Formats the object of a device/URI write (`xd://agent_start` -> `"agent_start"`, `proc://job1/kill` -> `"job1/kill"`).
pub(crate) fn omp_device_call_title(scheme: &str, rest: &str) -> String {
    let clean = rest.trim().trim_matches('/');
    if clean.is_empty() {
        scheme.trim().to_ascii_lowercase()
    } else {
        clean.to_string()
    }
}

/// Formats the title of an omp internal URI read when no human intent was supplied
/// (`xd://agent_start` -> `"Read agent_start docs"`, `help://bash/usage` -> `"Read bash docs"`, `skill://foo` -> `"Read skill://foo"`).
pub(crate) fn omp_uri_read_title(scheme: &str, rest: &str) -> String {
    let clean = rest.trim().trim_matches('/');
    if scheme.eq_ignore_ascii_case("xd") {
        if clean.is_empty() {
            "Read xd:// docs".to_string()
        } else {
            format!("Read {clean} docs")
        }
    } else if scheme.eq_ignore_ascii_case("help") {
        // The first part of the path names what the page is about (`bash` of `bash/usage`), as the name of a device does for `xd`.
        match clean.split('/').next().filter(|topic| !topic.is_empty()) {
            Some(topic) => format!("Read {topic} docs"),
            None => "Read help:// docs".to_string(),
        }
    } else if clean.is_empty() {
        format!("Read {}://", scheme.to_ascii_lowercase())
    } else {
        format!("Read {}://{clean}", scheme.to_ascii_lowercase())
    }
}

/// Extracts the quiet intent description (`i` or `intent`) for an omp device/URI write call.
pub(crate) fn omp_device_intent_of(tool_name: Option<&str>, input: Option<&Value>) -> Option<String> {
    let input = input?;
    omp_uri_in_args(input)?;
    if tool_name.is_some_and(|name| name.eq_ignore_ascii_case("read")) {
        return None;
    }
    input
        .get("i")
        .or_else(|| input.get("intent"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The code that omp ran where its call is titled by something else than the code: the cell of `eval` (`code`), and the command of its shell where the title is what the call is for (the
/// `i` that omp traces, which the bridge keeps in the input of the call, so a call that has one is omp's and its command stands beside it and not in it). The card of a command holds that
/// line, so a person can read what ran. Nothing where the title is the command (no `i`) or the call has no code.
pub(super) fn omp_code_of<'a>(tool_name: Option<&str>, input: Option<&'a Value>) -> Option<&'a str> {
    let input = input?;
    let key = if tool_name.is_some_and(|name| name.eq_ignore_ascii_case("eval")) {
        "code"
    } else if input.get("i").or_else(|| input.get("intent")).and_then(Value::as_str).is_some_and(|words| !words.trim().is_empty()) {
        "command"
    } else {
        return None;
    };
    input.get(key).and_then(Value::as_str).map(str::trim).filter(|code| !code.is_empty())
}

/// The tools of Claude Code whose rows say more than their input could: the hand-over of a helper's report (the report ends the helper's card, `child::HANDBACK`) and the calls that the Thread words itself
/// (`chat_tools::NAMED_CALLS`: a listing of helpers, the resources of a server). Each is written without case, underscores and spaces, as the table reads a name.
const CLAUDE_TOOLS_WITH_ROWS_OF_THEIR_OWN: &[&str] = &["subagenthandback", "listmcpresourcestool", "readmcpresourcetool", "listagents"];

/// Whether a call of Claude Code is of a tool that its adapter has no words for. The adapter titles such a tool by its own name and by nothing else (`ToolSearch`, `Monitor`, `SendMessage`, `ScheduleWakeup`),
/// where it has words for the tools that it knows (`Load skill: commit`, the command of a `Bash`); a tool of a server and a name that Cursio knows (`canonical_tool_name`) have their rows already.
pub(super) fn is_unworded_claude_tool(title: &str, name: Option<&str>) -> bool {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty() && !name.starts_with("mcp__")) else { return false };
    let plain: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    title.trim() == name && canonical_tool_name(name) == "Other" && !CLAUDE_TOOLS_WITH_ROWS_OF_THEIR_OWN.contains(&plain.as_str())
}

/// True when a tool output line indicates the tool was never executed because the run was aborted.
pub(crate) fn is_never_ran_text(text: &str) -> bool {
    text.trim().starts_with("Tool was not executed because the run was aborted")
}

/// True when a tool output line indicates the tool call was aborted or cancelled by the user.
pub(crate) fn is_aborted_text(text: &str) -> bool {
    let trimmed = text.trim();
    is_never_ran_text(trimmed)
        || trimmed.starts_with("Aborted: Cancelled")
        || trimmed.eq_ignore_ascii_case("aborted: cancelled")
        || is_turned_down_text(trimmed)
        || is_interrupted_text(trimmed)
}

/// What Hermes Agent prints in the place of a command's output when the command was interrupted (2026-12-11, `captures/hermes-0.23.2-failed-commands.jsonl`): `[Command interrupted]`, after the lines that the
/// command printed before. It ends the call `failed` with exit 130, and a Thread that was there when the person pressed Stop tells the call as stopped; a Thread that loads the session afterwards has only these
/// words, and reads them the same way, so that the row says the same in both.
fn is_interrupted_text(text: &str) -> bool {
    text.ends_with("[Command interrupted]")
}

/// What three agents say of a call that the person said no to, in the words that they really sent on 2026-12-08 (`acp/tests/real_asks/`): Gemini CLI 0.72.1 `Tool "run_shell_command" was canceled by the user.`,
/// Grok 1.0.106 ``User rejected the execution for tool `run_terminal_command` `` and Droid 1.25.0 `Error: Tool execution cancelled by user`. Each ends the call `failed`. A Thread that was there when the person
/// answered knows the refusal (`Engine::turned_down`) and tells the call as stopped; a Thread that loads the session afterwards hears the same call again as history, with these words and nothing else, and reads
/// them the same way, so that the row says the same in both.
fn is_turned_down_text(text: &str) -> bool {
    (text.starts_with("Tool ") && text.ends_with(" was canceled by the user."))
        || text.starts_with("User rejected the execution for tool")
        || text.eq_ignore_ascii_case("Error: Tool execution cancelled by user")
}

/// True when a slice of tool `Detail`s contains a line saying the tool was never executed because the run was aborted.
pub(crate) fn is_never_ran_details(details: &[crate::chat::Detail]) -> bool {
    details.iter().any(|detail| matches!(detail, crate::chat::Detail::Output(text) if is_never_ran_text(text)))
}

/// True when a slice of tool `Detail`s contains a line saying the tool was aborted or never executed because the run was aborted, or says that a signal ended the command: the code of an interrupt (130) or of a
/// terminate (143), which is how Codex records a command that the person stopped (`captures/codex-2.13.0-command-stopped.jsonl`: `failed`, exit 143, and no other word). The code of a kill (137) is none of these:
/// it is as often the system's doing, and the row stays failed.
pub(crate) fn is_aborted_details(details: &[crate::chat::Detail]) -> bool {
    details.iter().any(|detail| match detail {
        crate::chat::Detail::Output(text) => is_aborted_text(text),
        crate::chat::Detail::Exit(code) => matches!(*code, 130 | 143),
        _ => false,
    })
}

/// Whether a call searches the web: the tool's own name says so (Claude Code `WebSearch`, Codex `web_search`, OpenCode `websearch`, Gemini
/// `google_web_search`), or the kind does, or the title is a bare name of that tool, or it words itself as a search of the web (`Searching the web`,
/// `Web search: ...`) under a kind that is none of a command, a read, an edit: the agents give a search of the web the kind `fetch` that a page
/// fetched has too, and Gemini the kind `search` of a search of files.
fn is_web_search(raw: &str, tool_name: Option<&str>, title: &str) -> bool {
    let named = |name: &str| matches!(name.trim().to_ascii_lowercase().as_str(), "websearch" | "web_search" | "web-search" | "google_web_search");
    if named(raw) || tool_name.is_some_and(named) || named(title) {
        return true;
    }
    if !matches!(raw, "" | "fetch" | "search" | "other") {
        return false;
    }
    let title = title.trim().to_ascii_lowercase();
    ["searching the web", "search the web", "searched the web", "web search"].iter().any(|head| title.starts_with(head))
}

/// Whether `kind` is one that nothing of the Thread has a word for: not a kind that the protocol names, not one that `canonical_kind` maps to one, and not one that the Thread makes of a call itself (a helper,
/// a search of the web, a slash command). The row of such a call is the row of a tool of a server where the call was given words (`chat_ui::rich::server_call`: the title, what it was given
/// and what came of it), and a plain row where it was given none (`chat_ui::rich::plain_row`); where the call printed no words it is shown by what the call gave back.
pub(crate) fn is_unheard_kind(kind: &str) -> bool {
    let kind = kind.trim();
    !kind.is_empty()
        && !matches!(
            kind,
            "read" | "edit" | "write" | "delete" | "move" | "search" | "execute" | "think" | "fetch" | "switch_mode" | "other" | crate::activity::SUBAGENT | crate::activity::WEB_SEARCH | crate::activity::SLASH
        )
}

/// What a value says, for a row that has no words of its own: the text itself, or the value as the agent wrote it; nothing for a value that holds nothing (none, an empty text, list or object).
pub(super) fn said_as_text(value: &Value) -> Option<String> {
    let words = match value {
        Value::Null => return None,
        Value::String(text) => text.clone(),
        Value::Object(fields) if fields.is_empty() => return None,
        Value::Array(items) if items.is_empty() => return None,
        other => other.to_string(),
    };
    (!words.trim().is_empty()).then_some(words)
}

/// Maps a tool call's raw `kind`, `_meta` tool name, `title`, and `rawInput` into Cursio's canonical `Tool` kind
/// (`"read"`, `"edit"`, `"execute"`, `"search"`, `"fetch"`, `"web_search"`, `"subagent"`, `"think"`, `"other"`).
pub(super) fn canonical_kind(raw_kind: Option<&str>, tool_name: Option<&str>, title: &str, input: Option<&Value>) -> String {
    let raw = raw_kind.map(str::trim).unwrap_or_default();
    if input.and_then(omp_uri_in_args).is_some()
        || title
            .split_whitespace()
            .any(|tok| is_omp_uri(tok.trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | '(' | ')' | ':' | ','))))
    {
        let is_read = raw.eq_ignore_ascii_case("read")
            || tool_name.and_then(kind_from_tool_token) == Some("read")
            || title.trim_start().to_ascii_lowercase().starts_with("read");
        return if is_read { "read".to_string() } else { "other".to_string() };
    }
    // A search of the web is no page fetched, whatever kind the agent gave it.
    if is_web_search(raw, tool_name, title) {
        return crate::activity::WEB_SEARCH.to_string();
    }
    match raw {
        "read" | "edit" | "execute" | "search" | "fetch" | "subagent" | "think" | "delete" => return raw.to_string(),
        "write" | "patch" | "apply_patch" | "file_edit" | "str_replace" | "multiedit" => return "edit".to_string(),
        "bash" | "sh" | "shell" | "command" | "terminal" | "exec" | "exec_command" | "run_terminal_cmd" | "run" => return "execute".to_string(),
        "grep" | "glob" | "find" | "ls" | "list_dir" | "codebase_search" => return "search".to_string(),
        "webfetch" | "web_fetch" => return "fetch".to_string(),
        "task" | "agent" | "spawn_agent" | "spawnagent" | "delegate" => return "subagent".to_string(),
        _ => {}
    }
    if let Some(name) = tool_name
        && let Some(kind) = kind_from_tool_token(name)
    {
        return kind.to_string();
    }
    let trimmed = title.trim();
    if child::stage_of(trimmed).is_some() {
        return child::KIND.to_string();
    }
    if !trimmed.contains(' ')
        && let Some(kind) = kind_from_tool_token(trimmed)
    {
        return kind.to_string();
    }
    if let Some(input) = input.filter(|value| value.is_object())
        && (input.get("patch").and_then(Value::as_str).is_some()
            || (input.get("old_string").is_some() && input.get("new_string").is_some())
            || (input.get("oldText").is_some() && input.get("newText").is_some())
            || (input.get("oldString").is_some() && input.get("newString").is_some()))
    {
        return "edit".to_string();
    }
    if raw.is_empty() { "other".to_string() } else { raw.to_string() }
}

/// Whether `text` begins with a drive of Windows (`C:`) that is the whole of it or is followed by a separator of a path.
fn begins_with_drive(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes.get(2).is_none_or(|next| matches!(next, b'/' | b'\\'))
}

/// `text` with each `%XX` of it read as the byte it says, as an address of a file writes the bytes that a path cannot hold. What does not read as text, a `%` that
/// is no escape and a character of control (a card is a line) leave `text` as it was.
fn unescaped(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let digits = (bytes[at] == b'%').then(|| bytes.get(at + 1..at + 3)).flatten().filter(|digits| digits.iter().all(u8::is_ascii_hexdigit));
        match digits.and_then(|digits| std::str::from_utf8(digits).ok()).and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok().filter(|decoded| !decoded.chars().any(char::is_control)).unwrap_or_else(|| text.to_string())
}

/// The path that what follows `file://` in an address names, as a card shows it. The address has its own slash before the path, which a path of Windows has not:
/// `file:///C:/x` is `C:/x`, and `file://C:/x`, which some programs write for it, is the same. The host of this computer (`localhost`, or none) is not a part of the
/// path; the host of another computer makes the share's (`file://host/share/x` is `//host/share/x`). A path of Unix is as it was (`file:///tmp/x` is `/tmp/x`).
/// The escapes of an address are read (`%20` is a space).
fn path_of_address(rest: &str) -> String {
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    if path.is_empty() || (begins_with_drive(rest) && host.len() == 2) {
        return unescaped(rest);
    }
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        let path = path.strip_prefix('/').filter(|after| begins_with_drive(after)).unwrap_or(path);
        return unescaped(path);
    }
    format!("//{}", unescaped(rest))
}

/// Normalizes a file path string and extracts any inline `:start-end`, `:line`, or `#Lstart-Lend` suffix.
pub(super) fn normalize_path(raw: &str) -> Option<FileSpan> {
    let mut trimmed = raw.trim();
    if trimmed.is_empty() || is_omp_uri(trimmed) {
        return None;
    }
    let of_address;
    if let Some(rest) = trimmed.strip_prefix("file://") {
        of_address = path_of_address(rest);
        trimmed = &of_address;
    }
    if trimmed.contains("://") {
        return None;
    }
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    if trimmed.is_empty() {
        return None;
    }
    // Check `#L10-L25` or `#L10` anchor suffix.
    if let Some((before, anchor)) = trimmed.rsplit_once("#L")
        && !before.is_empty()
        && let Some(lines) = parse_line_pair(anchor)
    {
        return Some(FileSpan { path: before.to_string(), lines: Some(lines) });
    }
    // Check `:10-25` or `:10:25` or `:10` suffix when the part before `:` has no spaces.
    if let Some((before, tail)) = trimmed.rsplit_once(':')
        && !before.is_empty()
        && !before.ends_with(':')
    {
        if let Some((first, second)) = before.rsplit_once(':')
            && !first.is_empty()
            && let (Ok(start), Ok(end)) = (second.parse::<u64>(), tail.parse::<u64>())
            && start > 0
            && end >= start
        {
            return Some(FileSpan { path: first.to_string(), lines: Some((start, end)) });
        }
        if let Some(lines) = parse_line_pair(tail) {
            return Some(FileSpan { path: before.to_string(), lines: Some(lines) });
        }
    }
    Some(FileSpan { path: trimmed.to_string(), lines: None })
}

fn parse_line_pair(raw: &str) -> Option<(u64, u64)> {
    let raw = raw.trim().trim_start_matches('L');
    if let Some((left, right)) = raw.split_once('-').or_else(|| raw.split_once(':')) {
        let start = left.trim().trim_start_matches('L').parse::<u64>().ok()?;
        let end = right.trim().trim_start_matches('L').parse::<u64>().ok()?;
        (start > 0 && end >= start).then_some((start, end))
    } else {
        let line = raw.parse::<u64>().ok()?;
        (line > 0).then_some((line, line))
    }
}

fn positive_u64(value: &Value, key: &str) -> Option<u64> {
    value
        .get(key)
        .and_then(|entry| entry.as_u64().or_else(|| entry.as_i64().and_then(|n| u64::try_from(n).ok())))
        .filter(|&n| n > 0)
}

fn non_negative_u64(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(|entry| entry.as_u64().or_else(|| entry.as_i64().and_then(|n| u64::try_from(n).ok())))
}

/// Extracts a 1-indexed inclusive `(start, end)` line range from tool input/output fields across Cursor Agent, Codex, OpenCode, and Pi.
pub(super) fn line_range_of(value: &Value) -> Option<(u64, u64)> {
    if !value.is_object() {
        return None;
    }
    for (start_key, end_key) in [
        ("start_line", "end_line"),
        ("startLine", "endLine"),
        ("start_line_one_indexed", "end_line_one_indexed_inclusive"),
        ("start_line_one_indexed", "end_line_one_indexed"),
        ("line_start", "line_end"),
        ("from_line", "to_line"),
        ("from", "to"),
    ] {
        if let (Some(start), Some(end)) = (positive_u64(value, start_key), positive_u64(value, end_key))
            && end >= start
        {
            return Some((start, end));
        }
    }
    for key in ["line_range", "lineRange", "range", "lines"] {
        if let Some(entry) = value.get(key) {
            if let Some(arr) = entry.as_array()
                && arr.len() == 2
                && let (Some(start), Some(end)) = (arr[0].as_u64(), arr[1].as_u64())
                && start > 0
                && end >= start
            {
                return Some((start, end));
            }
            if let Some(text) = entry.as_str()
                && let Some(pair) = parse_line_pair(text)
            {
                return Some(pair);
            }
            if let Some(pair) = line_range_of(entry) {
                return Some(pair);
            }
        }
    }
    let offset = non_negative_u64(value, "offset").or_else(|| positive_u64(value, "start_line")).or_else(|| positive_u64(value, "startLine"));
    let limit = positive_u64(value, "limit").or_else(|| positive_u64(value, "num_lines")).or_else(|| positive_u64(value, "max_lines"));
    match (offset, limit) {
        (Some(off), Some(lim)) => {
            let start = off.max(1);
            Some((start, start.saturating_add(lim).saturating_sub(1)))
        }
        (Some(off), None) if off > 0 => Some((off, off)),
        (None, Some(lim)) => Some((1, lim)),
        _ => positive_u64(value, "line").map(|line| (line, line)).or_else(|| {
            value
                .get("locations")
                .and_then(Value::as_array)
                .and_then(|locs| locs.iter().find_map(line_range_of))
        }),
    }
}

fn raw_path_in(value: &Value) -> Option<&str> {
    for key in ["file_path", "filePath", "target_file", "relative_workspace_path", "path", "file", "filename", "notebook_path"] {
        if let Some(found) = some(text(value, key)) {
            return Some(found);
        }
    }
    if let Some(locs) = value.get("locations").and_then(Value::as_array)
        && let Some(found) = locs.iter().find_map(raw_path_in)
    {
        return Some(found);
    }
    if let Some(meta) = value.get("metadata") {
        if let Some(filediff) = meta.get("filediff")
            && let Some(found) = raw_path_in(filediff)
        {
            return Some(found);
        }
        if let Some(found) = raw_path_in(meta) {
            return Some(found);
        }
    }
    if let Some(details) = value.get("details")
        && let Some(found) = raw_path_in(details)
    {
        return Some(found);
    }
    for patch_key in ["patch", "diff", "input"] {
        if let Some(patch) = some(text(value, patch_key))
            && let Some(first) = first_patch_path(patch)
        {
            return Some(first);
        }
    }
    None
}

fn first_patch_path(patch: &str) -> Option<&str> {
    for line in patch.lines() {
        for prefix in ["*** Update File: ", "*** Add File: ", "*** Delete File: "] {
            if let Some(rest) = line.strip_prefix(prefix).map(str::trim)
                && !rest.is_empty()
            {
                return Some(rest);
            }
        }
        if let Some(rest) = line.strip_prefix("+++ ").map(str::trim)
            && rest != "/dev/null"
        {
            let path = rest.split('\t').next().unwrap_or(rest).trim();
            let path = path.strip_prefix("b/").or_else(|| path.strip_prefix("a/")).unwrap_or(path);
            if !path.is_empty() {
                return Some(path);
            }
        }
    }
    None
}

/// Extracts a normalized `FileSpan` (path and optional 1-indexed line range) from tool `input` and `output`.
pub(super) fn file_span_of(input: Option<&Value>, output: Option<&Value>) -> Option<FileSpan> {
    let raw_path = input.and_then(raw_path_in).or_else(|| output.and_then(raw_path_in))?;
    let mut span = normalize_path(raw_path)?;
    if span.lines.is_none() {
        span.lines = input
            .and_then(line_range_of)
            .or_else(|| output.and_then(line_range_of))
            .or_else(|| output.and_then(|out| out.get("metadata")).and_then(line_range_of))
            .or_else(|| output.and_then(|out| out.get("details")).and_then(line_range_of));
    }
    Some(span)
}

pub(crate) fn is_bare_tool_title(title: &str, tool_name: Option<&str>) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("tool call")
        || trimmed.eq_ignore_ascii_case("a tool call")
    {
        return true;
    }
    if tool_name.is_some_and(|name| trimmed.eq_ignore_ascii_case(name)) {
        return true;
    }
    !trimmed.contains(' ') && canonical_tool_name(trimmed) != "Other"
}

/// Whether `new` is the title `kept` said again with ONLY a word in front of it that names no kind (`kindless`: the words that the agent's card says
/// so, `VendorAcpQuirks::kindless_title_words`, as `unspecified`): `unspecified: Count files in current folder` over `Task: Count files in current
/// folder`. Cursor Agent ends a sub-task's call with such a title, and the row that began as the better one took it (b782). The word stands in
/// FRONT of the words and before a colon (`Edit unspecified: a.rs` is a title), and the words after it are the kept title or what follows the
/// kept title's own kind (`Task:`); a word with nothing after it says nothing and is an echo of whatever the row has. A title that really changes
/// (`Edit a.rs` to `Edit b.rs`) is not an echo, and with no words in `kindless` nothing is.
pub(super) fn is_kindless_echo(kept: &str, new: &str, kindless: &[&str]) -> bool {
    let Some((word, said)) = new.trim().split_once(':') else {
        return false;
    };
    if !kindless.iter().any(|known| word.trim().eq_ignore_ascii_case(known)) {
        return false;
    }
    let (kept, said) = (kept.trim(), said.trim());
    if kept.is_empty() {
        return false;
    }
    said.is_empty() || kept == said || kept.split_once(':').is_some_and(|(_, own)| own.trim() == said)
}

/// The programmatic name of a tool of an MCP server (`mcp__github__create_issue`) when the title that the agent gave is just the same two names with a
/// colon between them (`github: create_issue`, as the newer adapter of Claude Code says it), and the title itself in every other case. The window reads
/// the server and the tool of a row from a title that is such a name (`chat_tools::server_of`), so a row keeps being a tool of its server and does not
/// become a line of words; a title that is not those two names (`bash: cargo test`, a phrase, another server) is kept, for a colon alone says nothing.
fn mcp_name_for_its_two_names<'a>(title: &'a str, tool_name: Option<&'a str>) -> &'a str {
    let Some(name) = tool_name else { return title };
    let said_as_two_names = name
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
        .filter(|(server, tool)| !server.is_empty() && !tool.is_empty())
        .is_some_and(|(server, tool)| {
            title.trim().strip_prefix(server).and_then(|rest| rest.strip_prefix(": ")).is_some_and(|said| said == tool)
        });
    if said_as_two_names { name } else { title }
}

/// Normalizes a tool call's human-readable `title`, enriching bare dialect tool names with normalized file paths, line ranges,
/// or command strings, and appending newly discovered line ranges when the title already names the file.
pub(super) fn normalize_title(
    title: &str,
    kind: &str,
    tool_name: Option<&str>,
    input: Option<&Value>,
    output: Option<&Value>,
) -> String {
    let title = mcp_name_for_its_two_names(title, tool_name);
    if let Some((scheme, rest)) = input.and_then(omp_uri_in_args).or_else(|| {
        title
            .split_whitespace()
            .find_map(|tok| omp_uri_parts(tok.trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | '(' | ')' | ':' | ','))))
    }) {
        if kind == "other" {
            return omp_device_call_title(scheme, rest);
        }
        if kind == "read" {
            if is_bare_tool_title(title, tool_name) || title.contains("://") {
                if let Some(intent) = input
                    .and_then(|inp| inp.get("i").or_else(|| inp.get("intent")))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return intent.to_string();
                }
                return omp_uri_read_title(scheme, rest);
            }
            return title.to_string();
        }
    }
    let span = file_span_of(input, output);
    if is_bare_tool_title(title, tool_name) {
        if let Some(token) = tool_name.or(Some(title.trim()))
            && canonical_tool_name(token) == "TodoWrite"
        {
            return crate::activity::TODO_UPDATE.to_string();
        }
        match kind {
            "read" => {
                if let Some(span) = &span {
                    return format!("Read {}", span.shown());
                }
            }
            "edit" => {
                if let Some(span) = &span {
                    let verb = if tool_name.or(Some(title.trim())).is_some_and(|t| canonical_tool_name(t) == "Write") {
                        "Write"
                    } else {
                        "Edit"
                    };
                    return format!("{verb} {}", span.shown());
                }
            }
            "execute" => {
                if let Some(cmd) = input
                    .and_then(command_in_value)
                    .or_else(|| output.and_then(command_in_value))
                    .and_then(|cmd| cmd.lines().map(str::trim).find(|line| !line.is_empty()))
                {
                    return cmd.to_string();
                }
            }
            crate::activity::WEB_SEARCH => {
                if let Some(query) = input.and_then(|inp| some(text(inp, "query"))) {
                    return format!("Web search: {query}");
                }
            }
            "search" => {
                if let Some(pattern) = input.and_then(|inp| some(text(inp, "pattern")).or_else(|| some(text(inp, "query")))) {
                    return match span {
                        Some(span) => format!("Search {pattern} in {}", span.shown()),
                        None => format!("Search {pattern}"),
                    };
                }
                if let Some(span) = &span {
                    return format!("Search {}", span.shown());
                }
            }
            _ => {}
        }
    }
    if let Some(span) = span
        && span.lines.is_some()
    {
        let shown = span.shown();
        if !title.contains(&shown) && title.ends_with(&span.path) {
            let prefix = &title[..title.len() - span.path.len()];
            return format!("{prefix}{shown}");
        }
    }
    title.to_string()
}

fn diff_block(path: Option<&str>, old_text: &str, new_text: &str) -> Value {
    match path.and_then(normalize_path) {
        Some(span) => json!({"type": "diff", "path": span.path, "oldText": old_text, "newText": new_text}),
        None => json!({"type": "diff", "oldText": old_text, "newText": new_text}),
    }
}

fn before_after_in(value: &Value) -> Option<(&str, &str)> {
    for (old_key, new_key) in [
        ("oldText", "newText"),
        ("old_string", "new_string"),
        ("old_str", "new_str"),
        ("oldString", "newString"),
        ("before", "after"),
        ("original", "modified"),
        ("old", "new"),
    ] {
        if let (Some(old), Some(new)) = (text(value, old_key), text(value, new_key))
            && (old != new || !old.is_empty())
        {
            return Some((old, new));
        }
    }
    None
}

/// Parses a unified diff (`--- a/...`, `+++ b/...`, `@@ ... @@`) or Codex `apply_patch` (`*** Begin Patch`, `*** Update File: ...`)
/// into canonical ACP `{"type": "diff", "path": ..., "oldText": ..., "newText": ...}` blocks.
pub(super) fn parse_patch_diffs(patch: &str, default_path: Option<&str>) -> Vec<Value> {
    let mut diffs = Vec::new();
    let mut current_path: Option<String> = None;
    let mut old_lines: Vec<&str> = Vec::new();
    let mut new_lines: Vec<&str> = Vec::new();
    let mut in_hunk = false;
    let mut moved = false;
    let mut mode: Option<&str> = None;

    // `moved` is set by `*** Move to:` and holds until the file's block is made: a file that is only moved has no hunk, and is still told, by its new name.
    let flush = |diffs: &mut Vec<Value>, path: &mut Option<String>, old_lines: &mut Vec<&str>, new_lines: &mut Vec<&str>, in_hunk: &mut bool, moved: &mut bool| {
        if *in_hunk && (!old_lines.is_empty() || !new_lines.is_empty() || *moved) {
            let file = path.as_deref().or(default_path);
            diffs.push(diff_block(file, &old_lines.join("\n"), &new_lines.join("\n")));
        }
        old_lines.clear();
        new_lines.clear();
        *in_hunk = false;
        *moved = false;
    };

    let mut lines = patch.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with("*** Begin Patch") || line.starts_with("*** End Patch") || line.starts_with("diff --git ") || line.starts_with("index ") {
            if line.starts_with("diff --git ") || line.starts_with("*** End Patch") {
                flush(&mut diffs, &mut current_path, &mut old_lines, &mut new_lines, &mut in_hunk, &mut moved);
                mode = None;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("*** Update File: ").or_else(|| line.strip_prefix("*** Add File: ")).or_else(|| line.strip_prefix("*** Delete File: ")) {
            flush(&mut diffs, &mut current_path, &mut old_lines, &mut new_lines, &mut in_hunk, &mut moved);
            current_path = Some(rest.trim().to_string());
            mode = Some(if line.starts_with("*** Add File:") { "add" } else if line.starts_with("*** Delete File:") { "delete" } else { "update" });
            in_hunk = true;
            continue;
        }
        // A file that the patch moves: the lines of the hunks that follow are its lines at the new name, which is where they are now.
        if let Some(rest) = line.strip_prefix("*** Move to: ") {
            current_path = Some(rest.trim().to_string());
            moved = true;
            continue;
        }
        if (!in_hunk
            || lines.peek().is_some_and(|next| {
                next.strip_prefix("+++ ").is_some_and(|p| p == "/dev/null" || p.starts_with("b/") || p.starts_with("a/"))
            }))
            && let Some(rest) = line.strip_prefix("--- ")
        {
            if !in_hunk || !old_lines.is_empty() || !new_lines.is_empty() {
                flush(&mut diffs, &mut current_path, &mut old_lines, &mut new_lines, &mut in_hunk, &mut moved);
            }
            let file = rest.split('\t').next().unwrap_or(rest).trim();
            if file != "/dev/null" {
                let clean = file.strip_prefix("a/").or_else(|| file.strip_prefix("b/")).unwrap_or(file);
                current_path = Some(clean.to_string());
            }
            continue;
        }
        if !in_hunk
            && let Some(rest) = line.strip_prefix("+++ ")
        {
            let file = rest.split('\t').next().unwrap_or(rest).trim();
            if file != "/dev/null" {
                let clean = file.strip_prefix("b/").or_else(|| file.strip_prefix("a/")).unwrap_or(file);
                current_path = Some(clean.to_string());
            }
            continue;
        }
        if line.starts_with("@@") {
            in_hunk = true;
            continue;
        }
        if !in_hunk {
            continue;
        }
        if line.starts_with("\\ No newline at end of file") {
            continue;
        }
        if let Some(added) = line.strip_prefix('+') {
            new_lines.push(added);
        } else if let Some(removed) = line.strip_prefix('-') {
            old_lines.push(removed);
        } else if let Some(same) = line.strip_prefix(' ') {
            old_lines.push(same);
            new_lines.push(same);
        } else if line.is_empty() {
            old_lines.push("");
            new_lines.push("");
        } else if mode == Some("add") {
            new_lines.push(line);
        } else if mode == Some("delete") {
            old_lines.push(line);
        }
    }
    flush(&mut diffs, &mut current_path, &mut old_lines, &mut new_lines, &mut in_hunk, &mut moved);
    diffs
}

/// A here-document that a line of a shell command opens (`<<'PATCH'`, `<<-EOF`): the word that closes it, whether tabs may stand before that word (`<<-`), and what the line says before the operator. A here-string
/// (`<<<`) opens none.
fn heredoc_opened_by(line: &str) -> Option<(&str, bool, &str)> {
    let at = line.find("<<").filter(|at| !line[*at..].starts_with("<<<"))?;
    let (before, rest) = (&line[..at], &line[at + 2..]);
    let (dashed, rest) = match rest.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|quote| matches!(quote, '\'' | '"'));
    let rest = if quote.is_some() { &rest[1..] } else { rest };
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
    let marker = &rest[..end];
    if marker.is_empty() || quote.is_some_and(|quote| !rest[end..].starts_with(quote)) {
        return None;
    }
    Some((marker, dashed, before))
}

/// Whether what a line says before a here-document is a call of `apply_patch`: the tool is the word that stands where a command does (the start of the line, or after `&&`, `||`, `;`, `|` or `(`), with the
/// path of the tool before it or without. The word among the arguments of another command (`grep apply_patch <<EOF`) hands a text to that command, and changes no file.
fn calls_apply_patch(before: &str) -> bool {
    let said = before.trim_end();
    let start = said.char_indices().rev().find(|(_, c)| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(')).map_or(0, |(at, c)| at + c.len_utf8());
    let (head, name) = (said[..start].trim_end(), &said[start..]);
    matches!(crate::os_paths::last_part(name), "apply_patch" | "applypatch") && (head.is_empty() || head.ends_with(['&', ';', '|', '(']))
}

/// The patches that a shell command hands to `apply_patch` in a here-document (`apply_patch <<'PATCH'` up to the line that holds `PATCH` alone), each as the lines between the two. It is how a model that has no tool of its
/// own for a patch makes one (SEEN on Codex: the call is a command, and what it printed is `Success. Updated the following files:`). The body of another command's here-document is no patch, whatever its words
/// are, and a document that is never closed is none: the shell does not run it.
pub(super) fn heredoc_patches(command: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut lines = command.lines();
    while let Some(line) = lines.next() {
        let Some((marker, dashed, before)) = heredoc_opened_by(line) else { continue };
        let is_patch = calls_apply_patch(before);
        let mut body: Vec<&str> = Vec::new();
        let mut closed = false;
        for next in lines.by_ref() {
            let said = if dashed { next.trim_start_matches('\t') } else { next };
            if said.trim_end_matches('\r') == marker {
                closed = true;
                break;
            }
            body.push(next);
        }
        if is_patch && closed {
            found.push(body.join("\n"));
        }
    }
    found
}

/// The patches in a call's input that hand it whole to `apply_patch`: the text under `patch` or `input` that is a patch of the envelope (`*** Begin Patch`), and what a shell command hands to the tool in a here-document.
fn patches_of(input: &Value) -> Vec<String> {
    let mut found: Vec<String> = ["patch", "input"].iter().filter_map(|key| some(text(input, key))).filter(|patch| patch.contains("*** Begin Patch")).map(str::to_string).collect();
    if let Some(command) = ["command", "cmd"].iter().find_map(|key| some(text(input, key))).filter(|command| command.contains("apply_patch") || command.contains("applypatch")) {
        found.extend(heredoc_patches(command));
    }
    found
}

/// The files that the patches of a call's input add and the files that they delete, as the patches name them (`*** Add File:` and `*** Delete File:`): what a patch says of them is not what they were, and the disk
/// is asked at the first telling of the call (`Tool::look_before_patch`).
pub(super) fn patch_adds_and_deletes(input: Option<&Value>) -> (Vec<String>, Vec<String>) {
    let (mut added, mut deleted) = (Vec::new(), Vec::new());
    for patch in input.map(patches_of).unwrap_or_default() {
        for line in patch.lines() {
            let (list, rest) = match (line.strip_prefix("*** Add File: "), line.strip_prefix("*** Delete File: ")) {
                (Some(rest), _) => (&mut added, rest),
                (_, Some(rest)) => (&mut deleted, rest),
                _ => continue,
            };
            if let Some(span) = normalize_path(rest) {
                list.push(span.path);
            }
        }
    }
    (added, deleted)
}

fn diffs_in_value(value: &Value, default_path: Option<&str>) -> Vec<Value> {
    if !value.is_object() {
        return Vec::new();
    }
    let path = raw_path_in(value).or(default_path);
    if let Some((old, new)) = before_after_in(value) {
        return vec![diff_block(path, old, new)];
    }
    if let Some(filediff) = value.get("filediff") {
        let found = diffs_in_value(filediff, path);
        if !found.is_empty() {
            return found;
        }
    }
    if let Some(edits) = value.get("edits").and_then(Value::as_array) {
        let mut old_parts = Vec::new();
        let mut new_parts = Vec::new();
        for edit in edits {
            if let Some((old, new)) = before_after_in(edit) {
                old_parts.push(old);
                new_parts.push(new);
            }
        }
        if !old_parts.is_empty() || !new_parts.is_empty() {
            return vec![diff_block(path, &old_parts.join("\n"), &new_parts.join("\n"))];
        }
    }
    if let Some(changes) = value.get("changes").and_then(Value::as_object) {
        let mut out = Vec::new();
        for (file, change) in changes {
            if let Some((old, new)) = before_after_in(change) {
                out.push(diff_block(Some(file.as_str()), old, new));
            } else if let Some(patch) = some(text(change, "diff")).or_else(|| some(text(change, "patch"))) {
                out.extend(parse_patch_diffs(patch, Some(file.as_str())));
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    // `perFileResults` is omp's list for an edit that changed several files: each entry has its own path and the text of its file before and after.
    if let Some(files) = ["files", "perFileResults"].iter().find_map(|key| value.get(*key).and_then(Value::as_array)) {
        let mut out = Vec::new();
        for file_entry in files {
            let entry_path = raw_path_in(file_entry).or(path);
            if let Some((old, new)) = before_after_in(file_entry) {
                out.push(diff_block(entry_path, old, new));
            } else if let Some(patch) = some(text(file_entry, "diff")).or_else(|| some(text(file_entry, "patch"))) {
                out.extend(parse_patch_diffs(patch, entry_path));
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    for key in ["diff", "patch"] {
        if let Some(patch) = some(text(value, key)) {
            let parsed = parse_patch_diffs(patch, path);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    for container in ["metadata", "details"] {
        if let Some(sub) = value.get(container) {
            let found = diffs_in_value(sub, path);
            if !found.is_empty() {
                return found;
            }
        }
    }
    Vec::new()
}

/// Extracts normalized `{"type": "diff", ...}` blocks from `raw_output` and (when completed) `input`.
pub(super) fn diffs_of(raw_output: Option<&Value>, input: Option<&Value>, status: &str) -> Vec<Value> {
    if input.and_then(omp_uri_in_args).is_some() {
        return Vec::new();
    }
    let default_path = file_span_of(input, raw_output).map(|span| span.path);
    if let Some(raw) = raw_output {
        let found = diffs_in_value(raw, default_path.as_deref());
        if !found.is_empty() {
            return found;
        }
    }
    if status == "completed"
        && let Some(inp) = input
    {
        let found = diffs_in_value(inp, default_path.as_deref());
        if !found.is_empty() {
            return found;
        }
        if let Some(patch) = some(text(inp, "input")) {
            let parsed = parse_patch_diffs(patch, default_path.as_deref());
            if !parsed.is_empty() {
                return parsed;
            }
        }
        // A command that hands its patch to `apply_patch` in a here-document changes the files that the patch names (SEEN on Codex): each of its patches is told, in the order that the command runs them.
        if let Some(command) = ["command", "cmd"].iter().find_map(|key| some(text(inp, key))).filter(|command| command.contains("apply_patch") || command.contains("applypatch")) {
            let parsed: Vec<Value> = heredoc_patches(command).iter().flat_map(|patch| parse_patch_diffs(patch, default_path.as_deref())).collect();
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    Vec::new()
}

fn todo_status_of(entry: &Value) -> plan::TodoStatus {
    if entry.get("done") == Some(&Value::Bool(true)) || entry.get("completed") == Some(&Value::Bool(true)) {
        return plan::TodoStatus::Completed;
    }
    match text(entry, "status").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "completed" | "done" | "complete" | "finished" => plan::TodoStatus::Completed,
        "in_progress" | "in-progress" | "doing" | "running" | "active" | "working" => plan::TodoStatus::InProgress,
        "cancelled" | "canceled" | "abandoned" | "skipped" => plan::TodoStatus::Abandoned,
        "blocked" => plan::TodoStatus::Blocked,
        _ => plan::TodoStatus::Pending,
    }
}

fn todo_text_of(entry: &Value) -> Option<String> {
    for key in ["content", "step", "title", "description", "text", "what", "name", "task"] {
        if let Some(found) = some(text(entry, key)) {
            return Some(found.trim().to_string());
        }
    }
    None
}

/// The to-dos of a list of items. An item with no words is left out and the others are shown: one empty row is no reason to hide a plan of nine. A list in which no item has words is no list.
fn todos_from_array(items: &[Value]) -> Option<Vec<plan::Todo>> {
    let mut tasks = Vec::new();
    for item in items {
        let Some(content) = todo_text_of(item) else {
            continue;
        };
        let notes = match item.get("notes") {
            Some(Value::Array(arr)) => arr.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_string()],
            _ => Vec::new(),
        };
        tasks.push(plan::Todo {
            content,
            status: todo_status_of(item),
            blocker: some(text(item, "blocker")).map(str::to_string),
            notes,
            details: some(text(item, "details")).map(str::to_string),
        });
    }
    (!tasks.is_empty()).then_some(tasks)
}

fn todos_from_markdown(md: &str) -> Option<Vec<plan::Todo>> {
    let mut list_items = Vec::new();
    let mut prose_lines = Vec::new();
    let mut fenced = false;
    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            let (status, item) = if let Some(after) = rest.strip_prefix("[x] ").or_else(|| rest.strip_prefix("[X] ")) {
                (plan::TodoStatus::Completed, after.trim())
            } else if let Some(after) = rest.strip_prefix("[-] ").or_else(|| rest.strip_prefix("[~] ")) {
                (plan::TodoStatus::InProgress, after.trim())
            } else if let Some(after) = rest.strip_prefix("[ ] ") {
                (plan::TodoStatus::Pending, after.trim())
            } else {
                (plan::TodoStatus::Pending, rest.trim())
            };
            if !item.is_empty() {
                list_items.push(plan::Todo {
                    content: item.to_string(),
                    status,
                    blocker: None,
                    notes: Vec::new(),
                    details: None,
                });
            }
            continue;
        }
        let digit_len = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        if digit_len > 0 {
            let after_digits = &trimmed[digit_len..];
            if let Some(rest) = after_digits.strip_prefix(". ").or_else(|| after_digits.strip_prefix(") ")) {
                let item = rest.trim();
                if !item.is_empty() {
                    list_items.push(plan::Todo {
                        content: item.to_string(),
                        status: plan::TodoStatus::Pending,
                        blocker: None,
                        notes: Vec::new(),
                        details: None,
                    });
                    continue;
                }
            }
        }
        let clean = trimmed.trim_start_matches('#').trim();
        if !clean.is_empty() {
            prose_lines.push(plan::Todo {
                content: clean.to_string(),
                status: plan::TodoStatus::Pending,
                blocker: None,
                notes: Vec::new(),
                details: None,
            });
        }
    }
    if !list_items.is_empty() {
        Some(list_items)
    } else if !prose_lines.is_empty() {
        Some(prose_lines)
    } else {
        None
    }
}

fn markdown_plan_in(value: &Value) -> Option<Vec<plan::Todo>> {
    let plan_val = value.get("plan")?;
    let md = match plan_val {
        Value::Object(_) => some(text(plan_val, "content"))
            .or_else(|| some(text(plan_val, "markdown")))
            .or_else(|| some(text(plan_val, "text")))?,
        Value::String(s) if text(value, "sessionUpdate") == Some("plan_update") => some(Some(s.as_str()))?,
        _ => return None,
    };
    todos_from_markdown(md)
}

fn phases_in_value(value: &Value) -> Option<Vec<plan::Phase>> {
    if !value.is_object() {
        return None;
    }
    if let Some(phases) = plan::phases_of_result(value) {
        return Some(phases);
    }
    if let Some(phases) = value.get("phases").and_then(plan::phases_of) {
        return Some(phases);
    }
    for key in ["todos", "plan", "steps", "entries"] {
        if let Some(items) = value.get(key).and_then(Value::as_array)
            && let Some(tasks) = todos_from_array(items)
        {
            return Some(vec![plan::Phase { name: String::new(), tasks }]);
        }
    }
    if let Some(tasks) = markdown_plan_in(value) {
        return Some(vec![plan::Phase { name: String::new(), tasks }]);
    }
    for container in ["metadata", "details"] {
        if let Some(sub) = value.get(container)
            && let Some(phases) = phases_in_value(sub)
        {
            return Some(phases);
        }
    }
    None
}

/// Normalizes todo / plan updates from Cursor Agent (`todo_write` / `todos`), Codex (`update_plan` / `plan`),
/// OpenCode (`todowrite` / `metadata.todos`), Pi (`todo` / `details.todos`), and omp (`phases`) into `Vec<plan::Phase>`.
pub(super) fn phases_of(update: &Value) -> Option<Vec<plan::Phase>> {
    if text(update, "status") == Some("failed") {
        return None;
    }
    if let Some(phases) = update.get("rawOutput").and_then(phases_in_value) {
        return Some(phases);
    }
    if let Some(phases) = update.get("rawInput").and_then(phases_in_value) {
        return Some(phases);
    }
    phases_in_value(update)
}

/// Normalizes todo / plan updates into transcript `Step` items.
pub(super) fn steps_of(update: &Value) -> Option<Vec<Step>> {
    let phases = phases_of(update)?;
    let steps: Vec<Step> = phases
        .into_iter()
        .flat_map(|phase| phase.tasks)
        .map(|todo| Step {
            what: todo.content,
            status: match todo.status {
                plan::TodoStatus::Completed | plan::TodoStatus::Abandoned => StepStatus::Done,
                plan::TodoStatus::InProgress => StepStatus::Doing,
                plan::TodoStatus::Pending | plan::TodoStatus::Blocked => StepStatus::Pending,
            },
        })
        .collect();
    (!steps.is_empty()).then_some(steps)
}

fn subagent_status_of(raw: Option<&str>) -> plan::AgentStatus {
    match raw.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "completed" | "done" | "complete" | "succeeded" | "success" => plan::AgentStatus::Completed,
        "running" | "in_progress" | "in-progress" | "working" | "active" | "started" => plan::AgentStatus::Running,
        "failed" | "error" => plan::AgentStatus::Failed,
        "aborted" | "cancelled" | "canceled" => plan::AgentStatus::Aborted,
        _ => plan::AgentStatus::Pending,
    }
}

fn subagent_from_entry(entry: &Value, index: usize) -> Option<plan::Subagent> {
    let agent = ["agent", "subagent_type", "subagentType", "name", "role"]
        .iter()
        .find_map(|key| some(text(entry, key)))
        .unwrap_or_default()
        .to_string();
    let id = ["id", "toolCallId", "callId", "name", "agent"]
        .iter()
        .find_map(|key| some(text(entry, key)))
        .or_else(|| (!agent.is_empty()).then_some(agent.as_str()))?
        .to_string();
    let agent = if agent.is_empty() { id.clone() } else { agent };
    let description = ["description", "task", "assignment", "prompt", "title"]
        .iter()
        .find_map(|key| some(text(entry, key)))
        .unwrap_or_default()
        .to_string();
    let task = ["task", "title"]
        .iter()
        .find_map(|key| some(text(entry, key)))
        .unwrap_or(description.as_str())
        .to_string();
    let assignment = ["assignment", "prompt"]
        .iter()
        .find_map(|key| some(text(entry, key)))
        .unwrap_or_default()
        .to_string();
    let status = subagent_status_of(text(entry, "status"));
    let tool = ["currentTool", "tool", "activeTool"]
        .iter()
        .find_map(|key| some(text(entry, key)).map(str::to_string))
        .or_else(|| {
            entry
                .get("recentTools")
                .and_then(Value::as_array)
                .and_then(|tools| tools.last())
                .and_then(|item| some(text(item, "tool")).or_else(|| item.as_str()).map(str::to_string))
        });
    let num = |keys: &[&str]| -> u64 {
        keys.iter()
            .find_map(|key| {
                let val = entry.get(*key)?;
                val.as_u64().or_else(|| val.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
            })
            .unwrap_or(0)
    };
    let tool_count = num(&["toolCount", "tool_count", "steps"]);
    let tokens = num(&["tokens", "tokenCount", "token_count", "total_tokens"]);
    let millis = num(&["durationMs", "duration_ms", "elapsedMs", "ms"]);
    let intent = ["lastIntent", "intent"]
        .iter()
        .find_map(|key| some(text(entry, key)).map(str::to_string));
    let glance = (tool_count > 0 || tokens > 0 || millis > 0 || tool.is_some() || intent.is_some())
        .then_some(plan::Glance {
            tool_count,
            tokens,
            millis,
            tool,
            intent,
            ..plan::Glance::default()
        })
        .or_else(|| {
            entry
                .get("progress")
                .and_then(plan::agents_of_progress)
                .and_then(|mut list| list.pop())
                .and_then(|sub| sub.glance)
        });
    Some(plan::Subagent {
        id,
        index: entry
            .get("index")
            .and_then(|v| v.as_u64().or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64)))
            .unwrap_or(index as u64),
        agent,
        source: ["agentSource", "source"]
            .iter()
            .find_map(|key| some(text(entry, key)))
            .unwrap_or_default()
            .to_string(),
        description,
        status,
        task,
        assignment,
        session_file: ["sessionFile", "session_file"]
            .iter()
            .find_map(|key| some(text(entry, key)).map(str::to_string)),
        parent_call: ["parentToolCallId", "parent_call"]
            .iter()
            .find_map(|key| some(text(entry, key)).map(str::to_string)),
        detached: entry.get("detached").and_then(Value::as_bool).unwrap_or(false),
        glance,
        // What these agents say of a helper has no `canStop` or `taskType`: those are the words of a background task's frame.
        can_stop: false,
        task_type: None,
        stopping: false,
        output_file: None,
        wakes_nobody: false,
    })
}

/// Normalizes subagent roster / progress payloads from Cursor Agent, Codex, OpenCode, Pi, and omp into `Vec<plan::Subagent>`.
pub(super) fn subagents_of(update: &Value) -> Option<Vec<plan::Subagent>> {
    if text(update, "status") == Some("failed") {
        return None;
    }
    let raw = update.get("rawOutput");
    if let Some(agents) = raw
        .and_then(|out| plan::agents_of_result(out).or_else(|| out.get("progress").and_then(plan::agents_of_progress)))
        .or_else(|| plan::agents_of_result(update))
        .or_else(|| update.get("progress").and_then(plan::agents_of_progress))
    {
        return Some(agents);
    }
    for container in [
        raw,
        raw.and_then(|r| r.get("details")),
        raw.and_then(|r| r.get("metadata")),
        Some(update),
        update.get("details"),
        update.get("metadata"),
    ] {
        let Some(obj) = container else { continue };
        for key in ["subagents", "agents", "progress"] {
            let Some(val) = obj.get(key) else { continue };
            if let Some(list) = val.as_array() {
                let items: Vec<plan::Subagent> = list
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, item)| subagent_from_entry(item, idx))
                    .collect();
                if !items.is_empty() {
                    return Some(items);
                }
            } else if let Some(item) = subagent_from_entry(val, 0) {
                return Some(vec![item]);
            }
        }
    }
    crate::vendors::extract_task_subagent(update, raw)
}

/// Parses a `usage_update`, `task_done`, or `_meta.usage` payload into `chat::Event::Usage`.
#[cfg(test)]
pub(super) fn usage_of(update: &Value) -> Option<chat::Event> {
    super::wire::usage_of(update)
}

#[cfg(test)]
fn signed_out(failure: &Failure) -> bool {
    crate::vendors::is_signed_out_error(failure.code, failure.data.as_ref())
}

/// Whether a prompt asks the agent to compact the session (`/compact` or `/compact ...`).
pub(super) fn is_compact_prompt(text: &str) -> bool {
    is_slash_command(text, "compact")
}

/// Whether a prompt is the slash command `word` as the person typed it: `/word`, or `/word` and a space and what follows. A longer word that begins with it (`/compactor`) is another command.
pub(super) fn is_slash_command(text: &str, word: &str) -> bool {
    text.trim().strip_prefix('/').and_then(|rest| rest.strip_prefix(word)).is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// Classifies a short single-line `/compact` status reply into a quiet `chat::Event::Note` `(text, bad)`.
pub(super) fn compaction_note(text: &str) -> Option<(String, bool)> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.contains('\n') {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("nothing to compact") {
        return Some(("Nothing to compact yet".to_string(), false));
    }
    if lower.contains("already compacted") {
        return Some(("Already compacted".to_string(), false));
    }
    if lower.starts_with("compaction failed") {
        return Some((trimmed.to_string(), true));
    }
    if matches!(lower.as_str(), "context compacted." | "context compacted" | "compacted." | "compacted")
        || lower.starts_with("compacted:")
    {
        return Some((trimmed.to_string(), false));
    }
    None
}

/// Whether a tool call or update names a todo / plan tool (`todo`, `todo_write`, `todowrite`, `update_todos`, `update_plan`).
pub(super) fn is_todo_call(title: &str, update: &Value) -> bool {
    if let Some(name) = tool_name_of(update)
        && matches!(
            name.trim().to_ascii_lowercase().as_str(),
            "todo" | "todo_write" | "todowrite" | "update_todos" | "update_plan"
        )
    {
        return true;
    }
    for key in ["toolName", "name"] {
        if let Some(name) = text(update, key).or_else(|| update.get("rawInput").and_then(|input| text(input, key))) {
            let bare = name.trim();
            if matches!(
                bare.to_ascii_lowercase().as_str(),
                "todo" | "todo_write" | "todowrite" | "update_todos" | "update_plan"
            ) {
                return true;
            }
        }
    }
    let trimmed = title.trim();
    for prefix in ["todo_write", "todowrite", "update_plan", "update_todos", "update todos", "todos", "todo"] {
        if trimmed.eq_ignore_ascii_case(prefix) {
            return true;
        }
        if let Some(rest) = trimmed.get(prefix.len()..)
            && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix)
            && rest.trim_start().starts_with(':')
        {
            return true;
        }
    }
    false
}

fn phases_from_container(container: &Value, allow_flat_todos: bool) -> Option<Vec<plan::Phase>> {
    if let Some(phases) = plan::phases_of_result(container)
        .or_else(|| container.get("phases").and_then(plan::phases_of))
        .or_else(|| container.get("todoPhases").and_then(plan::phases_of))
        .or_else(|| container.get("details").and_then(|details| details.get("todoPhases")).and_then(plan::phases_of))
    {
        return Some(phases);
    }
    if allow_flat_todos {
        let arr = container
            .get("details")
            .and_then(|details| details.get("todos").or_else(|| details.get("tasks")).or_else(|| details.get("plan")))
            .or_else(|| {
                container
                    .get("metadata")
                    .and_then(|meta| meta.get("todos").or_else(|| meta.get("tasks")).or_else(|| meta.get("plan")))
            })
            .or_else(|| container.get("todos"))
            .or_else(|| container.get("tasks"))
            .or_else(|| container.get("plan"))?;
        if let Some(items) = arr.as_array()
            && items.is_empty()
        {
            return Some(Vec::new());
        }
        let flat = plan::todos_of(arr)
            .or_else(|| arr.as_array().and_then(|items| todos_from_array(items)))
            .or_else(|| markdown_plan_in(container))?;
        return Some(if flat.is_empty() {
            Vec::new()
        } else {
            vec![plan::Phase { name: "Todos".to_string(), tasks: flat }]
        });
    }
    None
}

/// Extracts `omp` todo phases from a `todo` / `todo_write` tool call (`rawInput` or `rawOutput`) or a `todo_reminder` /
/// `todo_state` / `plan_update` session update, and an empty list from a `todo_auto_clear` one (the plan is cleared). Returns `None` when the
/// update is unrelated or failed.
pub(super) fn todo_phases_of(update: &Value, title: &str) -> Option<Vec<plan::Phase>> {
    if text(update, "status") == Some("failed") {
        return None;
    }
    match text(update, "sessionUpdate").or_else(|| text(update, "type")) {
        Some("todo_auto_clear") => return Some(Vec::new()),
        Some("todo_reminder" | "todo_state" | "plan_update") => return phases_from_container(update, true),
        _ => {}
    }
    let todo_call = is_todo_call(title, update);
    if let Some(output) = update.get("rawOutput")
        && let Some(phases) = phases_from_container(output, todo_call)
    {
        return Some(phases);
    }
    if let Some(input) = update.get("rawInput")
        && let Some(phases) = phases_from_container(input, todo_call)
    {
        return Some(phases);
    }
    phases_from_container(update, false)
}

fn format_duration_ms(millis: u64) -> String {
    // Seconds are told to a tenth, so a time that rounds up to sixty of them is the minute and not `60s`.
    let millis = if (59_950..60_000).contains(&millis) { 60_000 } else { millis };
    if millis < 1_000 {
        format!("{millis}ms")
    } else if millis < 60_000 {
        let tenths = (millis + 50) / 100;
        if tenths.is_multiple_of(10) {
            format!("{}s", tenths / 10)
        } else {
            format!("{}.{}s", tenths / 10, tenths % 10)
        }
    } else {
        let secs = millis / 1_000;
        let mins = secs / 60;
        let rem = secs % 60;
        if rem == 0 {
            format!("{mins}m")
        } else {
            format!("{mins}m {rem}s")
        }
    }
}

/// Formats the live progress of an omp subagent (`currentTool`, `toolCount`, `durationMs`, and `aborted`/`pending` status)
/// into the `Tool.args` summary shown on subagent cards.
pub fn subagent_args_of(sub: &plan::Subagent) -> Option<String> {
    let mut parts = Vec::new();
    match sub.status {
        plan::AgentStatus::Aborted => parts.push("aborted".to_string()),
        plan::AgentStatus::Pending => parts.push("pending".to_string()),
        _ => {}
    }
    if let Some(glance) = &sub.glance {
        if let Some(tool) = glance.tool.as_deref().filter(|tool| !tool.is_empty()) {
            parts.push(tool.to_string());
        }
        if glance.tool_count > 0 {
            parts.push(if glance.tool_count == 1 {
                "1 tool".to_string()
            } else {
                format!("{} tools", glance.tool_count)
            });
        }
        if glance.millis > 0 {
            parts.push(format_duration_ms(glance.millis));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// Extracts `(parent_call_id, Vec<plan::Subagent>)` from an `omp` `task` tool update (`rawOutput.details.progress`) or
/// a `subagent_progress` notification. Returns `None` when the update is failed or has no subagent progress records.
pub(super) fn task_agents_of(update: &Value, default_call: Option<&str>) -> Option<(String, Vec<plan::Subagent>)> {
    if text(update, "status") == Some("failed") {
        return None;
    }
    let call_hint = text(update, "toolCallId")
        .or_else(|| text(update, "parentToolCallId"))
        .or_else(|| update.get("progress").and_then(|progress| text(progress, "parentToolCallId")))
        .or(default_call);
    let mut agents = subagents_of(update)?;
    let parent_id = call_hint
        .or_else(|| agents.iter().find_map(|agent| agent.parent_call.as_deref()))?
        .to_string();
    for agent in &mut agents {
        if agent.parent_call.is_none() {
            agent.parent_call = Some(parent_id.clone());
        }
    }
    Some((parent_id, agents))
}

/// Identifies which `sessions::Product` an ACP adapter command or native TUI command belongs to.
pub fn product_of(command: &[String]) -> Option<crate::sessions::Product> {
    for word in command {
        let base = crate::os_paths::last_part(word).to_ascii_lowercase();
        let vendor_id = crate::vendors::by_binary(&base).or_else(|| {
            if base.contains("claude-agent-acp") {
                Some(crate::vendors::VendorId::Claude)
            } else if base.contains("codex-acp") {
                Some(crate::vendors::VendorId::Codex)
            } else {
                None
            }
        });
        if let Some(id) = vendor_id
            && let Ok(product) = crate::sessions::Product::try_from(id)
        {
            return Some(product);
        }
    }
    None
}

/// The most of text that goes in the message itself as an embedded resource: what an `@` mention read is that, up to this, for an
/// agent that says it takes it. A larger snapshot goes as a link, which the agent opens as it opens any file.
pub const MOST_EMBEDDED: u64 = 256 << 10;

/// The most pictures that go INSIDE one message (build154, B2: Tern gives each agent a count of them and a size). A message is one line of
/// JSON, and a picture in it is base64, a third more than its file. The services behind the agents refuse a request whole at about 32 MB and
/// at more than a hundred pictures, and what waits to be written to an agent is bounded (`cli::MOST_WAITING`, 16 MiB): 8 pictures and 8 MiB of
/// them (11 MB as base64) are far under the first two, leave the words, the earlier turns and the other files room, keep the largest prompt at
/// two thirds of the third (`cli::MOST_WAITING` is half as much again as it) so that a Stop that is said behind it is not refused, and are more
/// than a person attaches in one message. A picture past either goes as the link that a picture over `wire::MOST_IMAGE` goes as, which the agent
/// reads with its own tools: nothing is left out and nothing is said of it.
pub const MOST_PICTURES: usize = 8;
pub const MOST_PICTURE_BYTES: u64 = 8 << 20;

/// The most that a picture weighs, as a file, when it goes inside a message as it is: a picture over it goes as a smaller copy of itself (`smaller_picture`), in the request only, and the file and
/// what the window shows of it stay as they were. This is our own safe number and no provider's: the service behind an agent refuses a request whole when one picture in it is over a size of its
/// own, and what it refuses it refuses for the whole turn, so the person's words and every other picture fail with it. The sizes that the services say differ and change, the least that is known is
/// about 5 MB of base64 (a file of 3.75 MiB), and this is under that, with room for the words and for a service that counts the bytes another way. It is under `wire::MOST_IMAGE`, over which a picture
/// goes as a link and not inside the message.
pub const MOST_PICTURE_SENT: u64 = 3 << 20;

/// What the pictures of one message have taken so far of `MOST_PICTURES` and `MOST_PICTURE_BYTES`.
#[derive(Default)]
pub struct PictureBudget {
    count: usize,
    bytes: u64,
}

impl PictureBudget {
    /// Whether a picture of `size` bytes still goes inside the message; where it does, it is counted.
    pub fn take(&mut self, size: u64) -> bool {
        if self.count >= MOST_PICTURES || self.bytes.saturating_add(size) > MOST_PICTURE_BYTES {
            return false;
        }
        self.count += 1;
        self.bytes += size;
        true
    }
}

/// How much a PNG with no compression in it weighs, for a picture of `width` by `height` pixels of `channels` bytes each (`term_images::encode_uncompressed_png`): the signature, the
/// header and the end, the one byte before each row, the few bytes that each block of 65,535 of them has, and the two of the head of the stream and the four of its sum.
fn png_weight(width: usize, height: usize, channels: usize) -> usize {
    let raw = height.saturating_mul(width.saturating_mul(channels).saturating_add(1));
    raw.saturating_add(63).saturating_add(5 * raw.div_ceil(65_535).max(1))
}

/// What the head of a file says it is, among the kinds of picture that go inside a message (`wire::mime_of`: PNG, JPEG, GIF and WebP), as the mime type that names it; none for anything else, whatever
/// the file is called. The first four bytes of a PNG are enough: no text begins with them.
pub(super) fn picture_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else {
        None
    }
}

/// A smaller copy of a picture, to go in the request in the place of the picture itself (`file_block`): the same picture with its sides taken down by one factor, as a PNG that weighs no more than
/// `bound` bytes. Each pixel of the copy is the average of the pixels that it stands for, so that the letters of a screenshot are still letters, and what was clear stays clear. The copy is written with no
/// compression, which is why its weight is known before it is made (three bytes a pixel, four where something of the picture is not opaque); the picture itself is not touched. None where this
/// cannot read the picture (`transcript::decode_rgba`: a PNG of eight bits to a sample that is not interlaced and whose pixels are at most 64 MiB, and any other kind where the window reads one) or where
/// nothing of it would be left within `bound`: the picture then goes as it is.
pub(super) fn smaller_picture(bytes: &[u8], bound: u64) -> Option<Vec<u8>> {
    let (width, height, rgba) = super::transcript::decode_rgba(bytes)?;
    let (width, height) = (width as usize, height as usize);
    if width == 0 || height == 0 || rgba.len() != width.checked_mul(height)?.checked_mul(4)? {
        return None;
    }
    let bound = usize::try_from(bound).ok()?;
    let channels = if rgba.iter().skip(3).step_by(4).all(|alpha| *alpha == 255) { 3 } else { 4 };
    // The sides that fit: by the area that `bound` leaves at this many bytes a pixel, and a little less at a time where the head and the bytes before the rows take too much of it.
    let mut scale = (((bound / channels) as f64) / ((width * height) as f64)).sqrt().min(1.0);
    let (across, down) = loop {
        let across = (((width as f64) * scale) as usize).max(1);
        let down = (((height as f64) * scale) as usize).max(1);
        if png_weight(across, down, channels) <= bound {
            break (across, down);
        }
        if across == 1 && down == 1 {
            return None;
        }
        scale *= 0.95;
    };
    let mut pixels = Vec::with_capacity(across * down * channels);
    for row in 0..down {
        let (from_y, to_y) = (row * height / down, ((row + 1) * height / down).clamp(row * height / down + 1, height));
        for column in 0..across {
            let (from_x, to_x) = (column * width / across, ((column + 1) * width / across).clamp(column * width / across + 1, width));
            // The colours count by how much of them shows, and the clearness is the mean of the pixels'.
            let (mut red, mut green, mut blue, mut shown) = (0u64, 0u64, 0u64, 0u64);
            for y in from_y..to_y {
                for x in from_x..to_x {
                    let at = (y * width + x) * 4;
                    let alpha = u64::from(rgba[at + 3]);
                    red += u64::from(rgba[at]) * alpha;
                    green += u64::from(rgba[at + 1]) * alpha;
                    blue += u64::from(rgba[at + 2]) * alpha;
                    shown += alpha;
                }
            }
            let count = ((to_y - from_y) * (to_x - from_x)) as u64;
            let mean = |sum: u64| (sum + shown / 2).checked_div(shown).map_or(0, |mean| mean as u8);
            pixels.extend_from_slice(&[mean(red), mean(green), mean(blue)]);
            if channels == 4 {
                pixels.push(((shown + count / 2) / count) as u8);
            }
        }
    }
    let png = crate::term_images::encode_uncompressed_png(across as u32, down as u32, if channels == 3 { 2 } else { 6 }, &pixels)?;
    (png.len() <= bound).then_some(png)
}

/// What goes along with a message may be taken by the agent in four shapes, and which of them it takes is part of the agent: the two
/// things it says in `initialize` (`promptCapabilities`: `image`, `embeddedContext`) and the one thing it does not say, whether
/// a `resource_link` that it is given keeps its address (`link_keeps_address`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takes {
    pub image: bool,
    pub embedded: bool,
    pub link_keeps_address: bool,
}

/// How one file goes along with a message: see `shape_of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The picture itself, in the message (an `image` block).
    Image,
    /// What an `@` mention read, as text in the message (a `resource` block with the text in it).
    Embedded,
    /// A link to the file (a `resource_link` block): every agent takes it, and opens the file as it opens any file.
    Link,
    /// The file's path in words, for an agent whose link loses its address (see `link_keeps_address`).
    Path,
    /// Not sent: it is too large for any message, or it is a picture for an agent that takes none (the window says so before it comes
    /// to this: this is what keeps a message from carrying what the person was told would not go).
    Left,
}

/// How a file of this kind and size goes along with a message, for an agent that takes what `takes` says. `made_for_message` is a file
/// that the window wrote for an `@` mention (its text is Cursio's own and may be put in the message), not one of the person's.
pub fn shape_of(mime: Option<&str>, size: u64, made_for_message: bool, takes: Takes) -> Shape {
    let link = if takes.link_keeps_address { Shape::Link } else { Shape::Path };
    if size > crate::chat::MOST_FILE {
        return Shape::Left;
    }
    if mime.is_some_and(|mime| mime.starts_with("image/")) {
        return match (takes.image, size <= super::wire::MOST_IMAGE) {
            (false, _) => Shape::Left,
            (true, true) => Shape::Image,
            (true, false) => link,
        };
    }
    if made_for_message && takes.embedded && size <= MOST_EMBEDDED {
        return Shape::Embedded;
    }
    link
}

/// What the person is told of a file that was left out of a message (`Shape::Left`): which, and why.
pub fn left_words(name: &str, size: u64, who: &str) -> String {
    if size > crate::chat::MOST_FILE {
        format!("{name} was not sent: it is larger than {} MB", crate::chat::MOST_FILE >> 20)
    } else {
        format!("{name} was not sent: {who} takes no pictures")
    }
}

/// Whether the agent keeps the address of a `resource_link` that it is given. omp's handler of the block keeps its name and drops the
/// URI, so a file that went along as a link would reach the model as a bare name: for omp the path goes in words instead. The others
/// show the model the link (Claude Code and Codex as `[@name](uri)`).
pub fn link_keeps_address(command: &[String]) -> bool {
    product_of(command) != Some(crate::sessions::Product::Omp)
}

/// Whether the agent reads the words and the pictures of a prompt in the order that they were sent, so that a picture that stands between two paragraphs reaches the model between
/// them. Only the adapters that were read for it say yes: Claude Code's keeps the order of the blocks it is given, and so does Codex's (its prompt is turned into the model's input one
/// block after the other). omp joins the words of the blocks and collects the pictures apart, so the order is lost there; for an agent that was not read the answer is no, and its prompt is
/// the words with the label of each picture in them and the pictures after, in the order that the labels count.
pub fn interleaves_media(command: &[String]) -> bool {
    product_of(command).is_some_and(|product| product == crate::sessions::Product::Claude || product == crate::sessions::Product::Codex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_tool_summed_up_says_its_noun_by_the_count() {
        let said = |raw: Value| output_of(&raw).expect("a summary");
        // Counts that a rule for plurals gets wrong are each said once: one is the one form, and none and the others are the many.
        for (count, results) in [(0, "0 results"), (1, "1 result"), (2, "2 results"), (11, "11 results"), (21, "21 results")] {
            assert_eq!(said(serde_json::json!({ "resultCount": count })), results);
        }
        assert_eq!(said(serde_json::json!({ "referenceCount": 1 })), "1 reference");
        assert_eq!(said(serde_json::json!({ "totalFiles": 1, "truncated": true })), "1 file (truncated)");
        assert_eq!(said(serde_json::json!({ "totalMatches": 1 })), "1 match");
        assert_eq!(said(serde_json::json!({ "totalMatches": 1, "totalFiles": 1 })), "1 match in 1 file");
        assert_eq!(said(serde_json::json!({ "totalMatches": 12, "totalFiles": 2 })), "12 matches in 2 files");
        assert_eq!(said(serde_json::json!({ "totalDiagnostics": 1, "totalFiles": 3 })), "1 diagnostic in 3 files");
    }

    #[test]
    fn only_the_adapters_that_were_read_for_the_order_of_their_blocks_are_given_pictures_between_words() {
        let line = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        assert!(interleaves_media(&line(&["claude-agent-acp"])));
        assert!(interleaves_media(&line(&["npx", "-y", "@agentclientprotocol/codex-acp@2.13.0"])));
        assert!(!interleaves_media(&line(&["omp", "acp"])), "omp joins the words of the blocks and takes the pictures apart");
        assert!(!interleaves_media(&line(&["/opt/fake/agent", "--acp"])), "an agent that was not read is not guessed at");
        assert!(!interleaves_media(&[]));
    }

    #[test]
    fn a_file_goes_along_in_the_shape_that_the_agent_takes() {
        let takes = |image, embedded, link_keeps_address| Takes { image, embedded, link_keeps_address };
        let (png, md) = (Some("image/png"), Some("text/markdown"));
        // A picture: itself where it is taken; left out where it is not; a link when it is too large for a message that carries it.
        assert_eq!(shape_of(png, 1000, false, takes(true, true, true)), Shape::Image);
        assert_eq!(shape_of(png, 1000, false, takes(false, true, true)), Shape::Left);
        assert_eq!(shape_of(png, super::super::wire::MOST_IMAGE + 1, false, takes(true, true, true)), Shape::Link);
        assert_eq!(shape_of(png, super::super::wire::MOST_IMAGE + 1, false, takes(true, true, false)), Shape::Path);
        // What a mention read: text in the message where that is taken, up to the most of it.
        assert_eq!(shape_of(md, 1000, true, takes(false, true, true)), Shape::Embedded);
        assert_eq!(shape_of(md, 1000, true, takes(false, false, true)), Shape::Link);
        assert_eq!(shape_of(md, MOST_EMBEDDED + 1, true, takes(false, true, true)), Shape::Link);
        // A file of the person's own is never put in the message.
        assert_eq!(shape_of(md, 1000, false, takes(true, true, true)), Shape::Link);
        assert_eq!(shape_of(None, 1000, false, takes(true, true, false)), Shape::Path);
        // Over the most of any message, nothing goes.
        assert_eq!(shape_of(md, crate::chat::MOST_FILE + 1, true, takes(true, true, true)), Shape::Left);
        assert_eq!(shape_of(md, crate::chat::MOST_FILE, false, takes(true, true, true)), Shape::Link);
    }

    #[test]
    fn only_omp_loses_the_address_of_a_link() {
        let words = |text: &str| text.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert!(!link_keeps_address(&words("/usr/local/bin/omp acp")));
        for command in ["claude-agent-acp", "codex-acp", "cursor-agent acp", "opencode acp", "pi-acp", "/opt/fake/agent --acp"] {
            assert!(link_keeps_address(&words(command)), "{command}");
        }
    }

    #[test]
    fn what_is_left_out_is_named_with_its_reason() {
        assert_eq!(left_words("a.png", 10, "Pi"), "a.png was not sent: Pi takes no pictures");
        assert_eq!(left_words("big.zip", crate::chat::MOST_FILE + 1, "Pi"), "big.zip was not sent: it is larger than 50 MB");
    }

    fn block(words: &str) -> Value {
        text_block(words)
    }

    fn words(shown: &Shown) -> Vec<String> {
        shown.content.iter().filter_map(|block| words_of(block).map(str::to_string)).collect()
    }

    /// An omp command as it comes: the echo and the result in `content`, and the result with its details in `rawOutput`.
    fn omp_command(status: &str, text: &str, details: Value, input: Option<Value>) -> Shown {
        let content = [block("$ ./run"), block(text)];
        let raw = json!({"content": [{"type": "text", "text": text}], "details": details});
        shown_of(&content, Some(&raw), input.as_ref(), status)
    }

    #[test]
    fn a_result_of_no_known_shape_is_shown_as_its_content_says_it() {
        let content = [block("file body")];
        let unchanged = Shown { content: content.to_vec(), exit: None };
        assert_eq!(shown_of(&content, None, None, "completed"), unchanged);
        for raw in [json!("a string"), json!([1, 2]), json!(null), json!({"something": "else"}), json!({"content": [{"type": "text", "text": "file body"}], "details": {}})] {
            assert_eq!(shown_of(&content, Some(&raw), None, "completed"), unchanged, "{raw}");
        }
        // Where there is no content, the words that no agent said are not made up.
        assert_eq!(shown_of(&[], Some(&json!({"something": "else"})), None, "completed"), Shown::default());
    }

    #[test]
    fn omp_has_its_echo_and_its_notices_taken_away_and_its_code_read_from_the_details() {
        let shown = omp_command("failed", "hi\n\nCommand exited with code 3", json!({"exitCode": 3}), None);
        assert_eq!((words(&shown), shown.exit), (vec!["hi".to_string()], Some(3)));
        // How long it took is a notice too, in front of the code or behind it, and only where the update has its time.
        let both = omp_command("failed", "hi\n\nWall time: 0.4 seconds\n\nCommand exited with code 2", json!({"exitCode": 2, "wallTimeMs": 400}), None);
        assert_eq!((words(&both), both.exit), (vec!["hi".to_string()], Some(2)));
        let other = omp_command("failed", "hi\n\nCommand exited with code 2\n\nWall time: 12 seconds", json!({"exitCode": 2, "wallTimeMs": 12000}), None);
        assert_eq!(words(&other), ["hi"]);
        let untimed = omp_command("failed", "hi\n\nWall time: 0.4 seconds", json!({"exitCode": 2}), None);
        assert_eq!(words(&untimed), ["hi\n\nWall time: 0.4 seconds"]);
        // Several lines are kept as they are, and what else came in `content` besides the echo and the result stays.
        let raw = json!({"content": [{"type": "text", "text": "a\nb"}], "details": {"wallTimeMs": 5}});
        let diff = json!({"type": "diff", "path": "x.rs", "oldText": "a", "newText": "b"});
        let shown = shown_of(&[block("$ ls"), diff.clone(), block("a\nb")], Some(&raw), None, "completed");
        assert_eq!(shown.content, [diff, block("a\nb")]);
    }

    #[test]
    fn a_zero_is_given_for_a_command_that_ran_to_its_end_and_only_for_that() {
        for details in [json!({"wallTimeMs": 12}), json!({"wallTimeMs": 0, "signal": null})] {
            assert_eq!(omp_command("completed", "ok", details.clone(), None).exit, Some(0), "{details}");
        }
        // Not for one that is at it, timed out, was killed, runs in the background, or has no timing at all.
        let nothing = [
            omp_command("in_progress", "ok", json!({"wallTimeMs": 12}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12, "timedOut": true}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12, "signal": "SIGTERM"}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12, "async": {"jobId": "job-1"}}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12}), Some(json!({"command": "./run", "async": true}))),
            omp_command("completed", "ok", json!({}), None),
            omp_command("completed", "ok", json!({"signal": null}), None),
            omp_command("completed", "ok", json!(null), None),
        ];
        for shown in nothing {
            assert_eq!((words(&shown), shown.exit), (vec!["ok".to_string()], None));
        }
        // A service that was started is no process that ended, with a time or without.
        for timing in [json!({}), json!({"wallTimeMs": 12})] {
            let mut details = timing;
            details["service"] = json!({"name": "web", "state": "running", "ready": true, "pid": 123});
            let shown = omp_command("completed", "web: running pid=123 ready", details, None);
            assert_eq!((words(&shown), shown.exit), (vec!["web: running pid=123 ready".to_string()], None));
        }
    }

    #[test]
    fn a_notice_of_omp_that_its_details_do_not_confirm_is_output_like_any_other() {
        for code in [0, 3] {
            let output = format!("done\n\nCommand exited with code {code}");
            let shown = omp_command("completed", &output, json!({"wallTimeMs": 12}), None);
            assert_eq!((words(&shown), shown.exit), (vec![output.clone()], Some(0)), "{code}");
        }
        // A result that begins with "$ " itself has no echo before it.
        let content = [block("$ 5.00")];
        let raw = json!({"content": [{"type": "text", "text": "$ 5.00"}], "details": {}});
        assert_eq!(shown_of(&content, Some(&raw), None, "completed"), Shown { content: content.to_vec(), exit: None });
    }

    #[test]
    fn a_result_in_the_words_agents_share_is_left_as_it_is_and_its_code_is_read() {
        for (extra, exit) in [
            (json!({"exitCode": 3}), Some(3)),
            (json!({"exit_code": 4}), Some(4)),
            (json!({"stdout": "original"}), None),
            (json!({"stderr": "error"}), None),
            (json!({"output_for_prompt": "original"}), None),
            (json!({"signal": "SIGTERM"}), None),
            (json!({"timed_out": true}), None),
        ] {
            let mut raw = json!({"content": [{"type": "text", "text": "ok"}], "details": {"wallTimeMs": 12}});
            for (key, value) in extra.as_object().unwrap() {
                raw[key] = value.clone();
            }
            let content = [block("$ ./run"), block("ok")];
            let shown = shown_of(&content, Some(&raw), None, "completed");
            assert_eq!(shown, Shown { content: content.to_vec(), exit }, "{extra}");
        }
    }

    #[test]
    fn opencode_says_the_code_in_its_metadata_and_the_output_beside_it() {
        let raw = json!({"output": "boom", "metadata": {"exit": 1, "output": "boom (cut)"}});
        // With no output in `content`, what it printed is `output`.
        let shown = shown_of(&[], Some(&raw), None, "completed");
        assert_eq!((words(&shown), shown.exit), (vec!["boom".to_string()], Some(1)));
        // With some, it is not said twice.
        let content = [block("boom")];
        let shown = shown_of(&content, Some(&raw), None, "completed");
        assert_eq!(shown, Shown { content: content.to_vec(), exit: Some(1) });
        // Its `metadata.output` stands in for an `output` that is not there, and a code that is null is none.
        let raw = json!({"metadata": {"exit": null, "output": "still going"}});
        let shown = shown_of(&[], Some(&raw), None, "in_progress");
        assert_eq!((words(&shown), shown.exit), (vec!["still going".to_string()], None));
        // A code of 0 is known, and is not the same as none.
        assert_eq!(shown_of(&[], Some(&json!({"output": "fine", "metadata": {"exit": 0}})), None, "completed").exit, Some(0));
    }

    #[test]
    fn the_shared_words_give_the_output_and_the_code_where_content_says_none() {
        let raw = json!({"stdout": "out\n", "stderr": "err", "exit_code": 2});
        let shown = shown_of(&[], Some(&raw), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["out\n\nerr".to_string()], Some(2)));
        let raw = json!({"output_for_prompt": "for the model", "exitCode": 2.0});
        let shown = shown_of(&[], Some(&raw), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["for the model".to_string()], Some(2)));
        // The shared words come before OpenCode's, and what is not a whole number that fits is no code.
        assert_eq!(shown_of(&[], Some(&json!({"exitCode": 5, "metadata": {"exit": 1}})), None, "failed").exit, Some(5));
        for odd in [json!("2"), json!(2.5), json!(1e12), json!(true), json!(null)] {
            assert_eq!(shown_of(&[], Some(&json!({"exitCode": odd})), None, "failed").exit, None, "{odd}");
        }
    }

    #[test]
    fn the_line_of_the_code_that_heads_a_result_for_the_model_is_no_output_of_the_command() {
        // The real result of Grok Build 1.0.89 for `sleep 25`, which printed nothing: the words for the model are only the code, and the code is the row's own.
        let silent = json!({"type": "Bash", "output": [], "output_for_prompt": "exit: 0\n", "exit_code": 0, "command": "sleep 25", "truncated": false, "signal": null, "timed_out": false});
        let shown = shown_of(&[], Some(&silent), None, "completed");
        assert_eq!((words(&shown), shown.exit), (Vec::<String>::new(), Some(0)));
        // What a command printed that came in those words alone is what follows the line of the code, and a code that is not 0 is read as it was.
        let loud = json!({"output_for_prompt": "exit: 2\nboom\nbang\n", "exit_code": 2});
        let shown = shown_of(&[], Some(&loud), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["boom\nbang\n".to_string()], Some(2)));
        let negative = json!({"output_for_prompt": "exit: -1", "exitCode": -1});
        assert_eq!(shown_of(&[], Some(&negative), None, "failed"), Shown { content: Vec::new(), exit: Some(-1) });
        // A first line that gives another code than the result does, one with no code in the result to confirm it, and one that is not exactly that line are output like any other.
        for (said, code) in [("exit: 3\nboom\n", json!({"exit_code": 0})), ("exit: 0\nboom\n", json!({})), ("exit: 0 \nboom\n", json!({"exit_code": 0})), ("Exit: 0\nboom\n", json!({"exit_code": 0})), ("exit: zero\n", json!({"exit_code": 0})), ("done\nexit: 0\n", json!({"exit_code": 0}))] {
            let mut raw = json!({"output_for_prompt": said});
            for (key, value) in code.as_object().unwrap() {
                raw[key] = value.clone();
            }
            assert_eq!(words(&shown_of(&[], Some(&raw), None, "completed")), vec![said.to_string()], "{said:?}");
        }
        // Words in `content` are what the row says, whatever the words for the model are.
        let content = [block("done\n")];
        let shown = shown_of(&content, Some(&json!({"output_for_prompt": "exit: 0\ndone\n", "exit_code": 0})), None, "completed");
        assert_eq!(shown, Shown { content: content.to_vec(), exit: Some(0) });
    }

    /// What a result in `content` alone says, as the lines that a row shows.
    fn said(text: &str) -> Vec<String> {
        words(&shown_of(&[block(text)], None, None, "completed"))
    }

    #[test]
    fn what_a_command_printed_in_a_fence_is_shown_without_it_with_or_without_a_word_after_it() {
        assert_eq!(said("```console\nEFFORT=xhigh\n```"), ["EFFORT=xhigh"]);
        assert_eq!(said("```\nEFFORT=xhigh\n```"), ["EFFORT=xhigh"]);
        assert_eq!(said("```sh\na\nb\n```\n"), ["a\nb"]);
        assert_eq!(said("\n```bash\r\na\r\nb\r\n```\r\n"), ["a\nb"]);
        // Tildes are a fence too, and a block is closed by a fence of its own mark.
        assert_eq!(said("~~~\na\n~~~"), ["a"]);
        assert_eq!(said("~~~\na\n```\n~~~"), ["a\n```"]);
        // Up to three spaces in, as in Markdown; four is a line of code.
        assert_eq!(said("  ```\na\n  ```"), ["a"]);
        assert_eq!(said("    ```\na\n    ```"), ["    ```\na\n    ```"]);
    }

    #[test]
    fn a_fence_that_is_never_closed_holds_what_follows_it_and_one_that_holds_nothing_shows_nothing() {
        assert_eq!(said("```console\nEFFORT=xhigh"), ["EFFORT=xhigh"]);
        assert_eq!(said("```\na\nb"), ["a\nb"]);
        // An output that is only a fence has no line to show, and no block that says so.
        for only in ["```", "```console", "```\n```", "```console\n\n```", "~~~\n~~~", "````\n````\n"] {
            assert!(said(only).is_empty(), "{only:?}");
        }
        // A closing fence has no word after it, so one that has is a line of the output.
        assert_eq!(said("```a\nb\n```c"), ["b\n```c"]);
    }

    #[test]
    fn a_fence_among_the_lines_that_were_printed_stays_among_them() {
        // Not longer than the one that opens: the block is closed by the last line, and the others are what was printed (`cat README.md`).
        assert_eq!(said("```console\n# Title\n```rust\nfn main() {}\n```\n```"), ["# Title\n```rust\nfn main() {}\n```"]);
        assert_eq!(said("```\na\n```\nb\n```"), ["a\n```\nb"]);
        // An agent that knows it makes the one that opens longer.
        assert_eq!(said("````\n```\ninner\n```\n````"), ["```\ninner\n```"]);
        // A shorter fence does not close it.
        assert_eq!(said("````\na\n```"), ["a\n```"]);
    }

    #[test]
    fn text_that_is_more_than_a_fenced_block_is_shown_as_it_says_it() {
        for text in [
            "Output:\n```\nEFFORT=xhigh\n```",
            "```\na\n```\nand then some words",
            "a ```b``` c",
            "``\nnot a fence\n``",
            "```a`b\nc\n```",
            "plain words",
            "",
        ] {
            assert_eq!(said(text), [text], "{text:?}");
        }
        // Blocks that are not text are not looked into, and each block of text is read by itself.
        let diff = json!({"type": "diff", "path": "x.rs", "oldText": "```\na\n```", "newText": "b"});
        let shown = shown_of(&[diff.clone(), block("```\nb\n```"), block("c")], None, None, "completed");
        assert_eq!(shown.content, [diff, block("b"), block("c")]);
    }

    #[test]
    fn the_fence_is_taken_out_whatever_the_agent_says_besides_content_and_the_code_is_still_read() {
        // Claude Code: the output again as text in the raw output, which is no object, and no code.
        let content = [block("```console\nEFFORT=xhigh\n```")];
        for raw in [json!("EFFORT=xhigh"), json!([{"type": "text", "text": "EFFORT=xhigh"}])] {
            let shown = shown_of(&content, Some(&raw), None, "completed");
            assert_eq!((words(&shown), shown.exit), (vec!["EFFORT=xhigh".to_string()], None), "{raw}");
        }
        // Codex: the shared words say the code, and what is in `content` is as fenced as it is for the others.
        let raw = json!({"exit_code": 2, "stdout": "boom", "stderr": ""});
        let shown = shown_of(&[block("```sh\nboom\n```")], Some(&raw), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["boom".to_string()], Some(2)));
        // A fence with nothing in it does not stand for the output that the raw output has.
        let shown = shown_of(&[block("```\n```")], Some(&json!({"output": "from the raw", "metadata": {"exit": 0}})), None, "completed");
        assert_eq!((words(&shown), shown.exit), (vec!["from the raw".to_string()], Some(0)));
    }

    #[test]
    fn what_a_program_prints_itself_is_not_read_for_fences() {
        // OpenCode and the shared words: the output that is in the raw output is the program's, and a fence in it is its own.
        let shown = shown_of(&[], Some(&json!({"output": "```\nx\n```", "metadata": {"exit": 0}})), None, "completed");
        assert_eq!(words(&shown), ["```\nx\n```"]);
        let shown = shown_of(&[], Some(&json!({"stdout": "```\nx\n```", "exit_code": 0})), None, "completed");
        assert_eq!(words(&shown), ["```\nx\n```"]);
        // omp: what is printed after the echo stays as it was, with the code of the details.
        let shown = omp_command("completed", "```\nx\n```", json!({"wallTimeMs": 5}), None);
        assert_eq!((words(&shown), shown.exit), (vec!["```\nx\n```".to_string()], Some(0)));
    }

    #[test]
    fn a_command_that_claude_code_ran_has_one_line_of_output_and_not_three() {
        let mut transcript = Transcript::default();
        let call = json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "printf 'EFFORT=%s\\n' \"$CLAUDE_EFFORT\"", "kind": "execute", "status": "in_progress"});
        transcript.update(&call);
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "rawOutput": "EFFORT=xhigh",
            "content": [{"type": "content", "content": {"type": "text", "text": "```console\nEFFORT=xhigh\n```"}}]});
        let ended: Vec<Vec<Detail>> = transcript.update(&done).into_iter().filter_map(|draw| match draw {
            Draw::Ended { details, .. } => Some(details),
            _ => None,
        }).collect();
        assert_eq!(ended, [vec![Detail::Output("EFFORT=xhigh".to_string())]]);
    }

    #[test]
    fn nothing_is_signed_in_when_omp_says_so() {
        let failure = |code: i64, data: Option<Value>| Failure { code, message: "Internal error".into(), data };
        for details in ["No model selected.\n\nUse /login to sign in.", "No API key found for anthropic.\n\nUse /login or set a key."] {
            assert!(signed_out(&failure(INTERNAL_ERROR, Some(json!({"details": details})))), "{details}");
        }
        assert!(!signed_out(&failure(INTERNAL_ERROR, None)));
        assert!(!signed_out(&failure(INTERNAL_ERROR, Some(json!({"details": "the model is overloaded"})))));
        assert!(!signed_out(&failure(INTERNAL_ERROR, Some(json!("No API key found for x")))));
        assert!(!signed_out(&failure(-32000, Some(json!({"details": "No API key found for x"})))));
    }

    #[test]
    fn omp_todo_write_and_reminder_updates_become_plan_steps() {
        let mut transcript = Transcript::default();
        let input_call = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "todo-1",
            "title": "todo_write: 2 phases",
            "kind": "other",
            "status": "in_progress",
            "rawInput": {
                "phases": [
                    {"id": "p1", "name": "Phase 1", "tasks": [
                        {"id": "1", "content": "Inspect dialect", "status": "completed"},
                        {"id": "2", "content": "Wire transcript", "status": "in_progress"}
                    ]},
                    {"id": "p2", "name": "Phase 2", "tasks": [
                        {"id": "3", "content": "Run unit tests", "status": "pending"}
                    ]}
                ]
            }
        });
        let draws = transcript.update(&input_call);
        let plans: Vec<Vec<Step>> = draws
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Plan(steps) => Some(steps),
                _ => None,
            })
            .collect();
        assert_eq!(
            plans,
            vec![vec![
                Step { what: "Inspect dialect".into(), status: StepStatus::Done },
                Step { what: "Wire transcript".into(), status: StepStatus::Doing },
                Step { what: "Run unit tests".into(), status: StepStatus::Pending },
            ]]
        );

        let reminder = json!({
            "sessionUpdate": "todo_reminder",
            "todos": [
                {"id": "2", "content": "Wire transcript", "status": "completed"},
                {"id": "3", "content": "Run unit tests", "status": "in_progress"}
            ]
        });
        let draws = transcript.update(&reminder);
        assert_eq!(
            draws,
            vec![Draw::Plan(vec![
                Step { what: "Wire transcript".into(), status: StepStatus::Done },
                Step { what: "Run unit tests".into(), status: StepStatus::Doing },
            ])]
        );
    }

    #[test]
    fn cursor_codex_opencode_and_pi_normalize_tool_names_file_ranges_diffs_todos_and_subagents() {
        // 1. Cursor Agent (`cursor-agent acp`): read_file with 1-indexed line range, edit_file with old_string/new_string, todo_write, and subagent.
        let mut transcript = Transcript::default();
        let cursor_read = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "cur-r1",
            "title": "read_file",
            "kind": "other",
            "status": "in_progress",
            "_meta": {"cursor": {"toolName": "read_file"}},
            "rawInput": {"target_file": "./src/lib.rs", "start_line_one_indexed": 10, "end_line_one_indexed_inclusive": 25}
        });
        let draws = transcript.update(&cursor_read);
        assert_eq!(
            draws,
            vec![Draw::Began {
                id: "cur-r1".into(),
                title: "Read src/lib.rs:10-25".into(),
                kind: "read".into(),
                parent: None,
                agent: None,
                args: None,
            }]
        );

        let cursor_edit = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "cur-e1",
            "title": "edit_file",
            "kind": "other",
            "status": "completed",
            "_meta": {"cursor": {"toolName": "edit_file"}},
            "rawInput": {"target_file": "src/lib.rs", "old_string": "let a = 1;\nlet b = 2;", "new_string": "let a = 1;\nlet b = 3;"}
        });
        let draws = transcript.update(&cursor_edit);
        assert_eq!(
            draws,
            vec![
                Draw::Began {
                    id: "cur-e1".into(),
                    title: "Edit src/lib.rs".into(),
                    kind: "edit".into(),
                    parent: None,
                    agent: None,
                    args: None,
                },
                Draw::Ended {
                    id: "cur-e1".into(),
                    title: "Edit src/lib.rs".into(),
                    ok: true,
                    details: vec![
                        Detail::File("src/lib.rs".into()),
                        Detail::Same("let a = 1;".into()),
                        Detail::Removed("let b = 2;".into()),
                        Detail::Added("let b = 3;".into()),
                    ],
                    printed: None,
                },
            ]
        );

        let cursor_todo = json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "cur-t1",
            "status": "completed",
            "_meta": {"cursor": {"toolName": "todo_write"}},
            "rawInput": {"todos": [
                {"id": "1", "content": "Inspect dialect", "status": "completed"},
                {"id": "2", "content": "Normalize diffs", "status": "in_progress"},
                {"id": "3", "content": "Run tests", "status": "pending"}
            ]}
        });
        let phases = phases_of(&cursor_todo).expect("cursor todos");
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0].tasks.len(), 3);
        assert_eq!(phases[0].tasks[0].status, plan::TodoStatus::Completed);
        assert_eq!(phases[0].tasks[1].status, plan::TodoStatus::InProgress);
        assert_eq!(
            steps_of(&cursor_todo).unwrap(),
            vec![
                Step { what: "Inspect dialect".into(), status: StepStatus::Done },
                Step { what: "Normalize diffs".into(), status: StepStatus::Doing },
                Step { what: "Run tests".into(), status: StepStatus::Pending },
            ]
        );

        // 2. Codex (`codex-acp`): apply_patch with `*** Begin Patch`, exec_command, update_plan todos, and spawn_agent.
        let codex_patch = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "cdx-p1",
            "title": "apply_patch",
            "kind": "patch",
            "status": "completed",
            "_meta": {"codex": {"toolName": "apply_patch"}},
            "rawInput": {"patch": "*** Begin Patch\n*** Update File: src/main.rs\n@@\n fn main() {\n-    old();\n+    new();\n }\n*** End Patch"}
        });
        let draws = transcript.update(&codex_patch);
        assert_eq!(
            draws,
            vec![
                Draw::Began {
                    id: "cdx-p1".into(),
                    title: "Edit src/main.rs".into(),
                    kind: "edit".into(),
                    parent: None,
                    agent: None,
                    args: None,
                },
                Draw::Ended {
                    id: "cdx-p1".into(),
                    title: "Edit src/main.rs".into(),
                    ok: true,
                    details: vec![
                        Detail::File("src/main.rs".into()),
                        Detail::Same("fn main() {".into()),
                        Detail::Removed("    old();".into()),
                        Detail::Added("    new();".into()),
                        Detail::Same("}".into()),
                    ],
                    printed: None,
                },
            ]
        );

        let codex_plan = json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "cdx-plan",
            "status": "completed",
            "_meta": {"codex": {"toolName": "update_plan"}},
            "rawInput": {"plan": [
                {"step": "Parse patch header", "status": "completed"},
                {"step": "Emit canonical diff", "status": "in_progress"}
            ]}
        });
        let phases = phases_of(&codex_plan).expect("codex plan");
        assert_eq!(phases[0].tasks.len(), 2);
        assert_eq!(phases[0].tasks[0].content, "Parse patch header");
        assert_eq!(phases[0].tasks[0].status, plan::TodoStatus::Completed);
        assert_eq!(phases[0].tasks[1].status, plan::TodoStatus::InProgress);

        // 3. OpenCode (`opencode acp`): read with offset/limit, edit with metadata.filediff, todowrite with metadata.todos, and task subagent.
        let opencode_read = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "oc-r1",
            "title": "read",
            "kind": "other",
            "status": "in_progress",
            "_meta": {"opencode": {"tool": "read"}},
            "rawInput": {"filePath": "file:///work/src/acp.rs", "offset": 5, "limit": 10}
        });
        let draws = transcript.update(&opencode_read);
        assert_eq!(
            draws,
            vec![Draw::Began {
                id: "oc-r1".into(),
                title: "Read /work/src/acp.rs:5-14".into(),
                kind: "read".into(),
                parent: None,
                agent: None,
                args: None,
            }]
        );

        let opencode_edit = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "oc-e1",
            "title": "edit",
            "kind": "other",
            "status": "completed",
            "_meta": {"opencode": {"tool": "edit"}},
            "rawOutput": {
                "output": "Edited src/acp.rs",
                "metadata": {
                    "filediff": {
                        "file": "src/acp.rs",
                        "before": "pub mod wire;\npub mod ask;",
                        "after": "pub mod wire;\npub mod dialect;\npub mod ask;"
                    }
                }
            }
        });
        let draws = transcript.update(&opencode_edit);
        assert_eq!(
            draws,
            vec![
                Draw::Began {
                    id: "oc-e1".into(),
                    title: "Edit src/acp.rs".into(),
                    kind: "edit".into(),
                    parent: None,
                    agent: None,
                    args: None,
                },
                Draw::Ended {
                    id: "oc-e1".into(),
                    title: "Edit src/acp.rs".into(),
                    ok: true,
                    details: vec![
                        Detail::File("src/acp.rs".into()),
                        Detail::Same("pub mod wire;".into()),
                        Detail::Added("pub mod dialect;".into()),
                        Detail::Same("pub mod ask;".into()),
                    ],
                    printed: None,
                },
            ]
        );

        let opencode_todo = json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "oc-t1",
            "status": "completed",
            "_meta": {"opencode": {"tool": "todowrite"}},
            "rawOutput": {
                "metadata": {
                    "todos": [
                        {"id": "1", "content": "Wire opencode filediff", "status": "completed"},
                        {"id": "2", "content": "Wire opencode todos", "status": "cancelled"}
                    ]
                }
            }
        });
        let phases = phases_of(&opencode_todo).expect("opencode todos");
        assert_eq!(phases[0].tasks[0].status, plan::TodoStatus::Completed);
        assert_eq!(phases[0].tasks[1].status, plan::TodoStatus::Abandoned);

        // 4. Pi (`pi`): edit with unified diff in `rawOutput.details.diff`, todo list in `rawOutput.details.todos`, and subagents in `rawOutput.details.subagents`.
        let pi_edit = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "pi-e1",
            "title": "edit",
            "kind": "other",
            "status": "completed",
            "_meta": {"pi": {"tool": "edit"}},
            "rawInput": {"path": "src/catalogue.rs:40-48"},
            "rawOutput": {
                "details": {
                    "diff": "--- a/src/catalogue.rs\n+++ b/src/catalogue.rs\n@@ -40,2 +40,3 @@\n let a = 1;\n-let b = 2;\n+let b = 3;\n+let c = 4;"
                }
            }
        });
        let draws = transcript.update(&pi_edit);
        assert_eq!(
            draws,
            vec![
                Draw::Began {
                    id: "pi-e1".into(),
                    title: "Edit src/catalogue.rs:40-48".into(),
                    kind: "edit".into(),
                    parent: None,
                    agent: None,
                    args: None,
                },
                Draw::Ended {
                    id: "pi-e1".into(),
                    title: "Edit src/catalogue.rs:40-48".into(),
                    ok: true,
                    details: vec![
                        Detail::File("src/catalogue.rs".into()),
                        Detail::Same("let a = 1;".into()),
                        Detail::Removed("let b = 2;".into()),
                        Detail::Added("let b = 3;".into()),
                        Detail::Added("let c = 4;".into()),
                    ],
                    printed: None,
                },
            ]
        );

        let pi_subagent = json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "pi-s1",
            "status": "in_progress",
            "_meta": {"pi": {"tool": "subagent"}},
            "rawOutput": {
                "details": {
                    "subagents": [
                        {"id": "sub-1", "agent": "explore", "description": "Scan dialect", "status": "running", "currentTool": "read", "toolCount": 3, "tokens": 1200, "durationMs": 800}
                    ]
                }
            }
        });
        let agents = subagents_of(&pi_subagent).expect("pi subagents");
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].agent, "explore");
        assert_eq!(agents[0].status, plan::AgentStatus::Running);
        assert_eq!(agents[0].glance.as_ref().unwrap().tool.as_deref(), Some("read"));
        assert_eq!(agents[0].glance.as_ref().unwrap().tool_count, 3);
    }

    #[test]
    fn line_range_of_saturates_on_large_offset_and_limit() {
        let input = json!({"offset": u64::MAX, "limit": 100});
        assert_eq!(line_range_of(&input), Some((u64::MAX, u64::MAX - 1)));
    }

    #[test]
    fn parse_patch_diffs_preserves_double_dash_and_plus_comments_in_hunks() {
        let patch = "\
--- a/schema.sql
+++ b/schema.sql
@@ -1,4 +1,4 @@
 SELECT 1;
--- old comment
+++ new comment
 SELECT 2;";
        let diffs = parse_patch_diffs(patch, None);
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0]["path"], "schema.sql");
        assert_eq!(diffs[0]["oldText"], "SELECT 1;\n-- old comment\nSELECT 2;");
        assert_eq!(diffs[0]["newText"], "SELECT 1;\n++ new comment\nSELECT 2;");
    }

    #[test]
    fn subagents_of_preserves_metadata_and_handles_top_level_progress_without_raw_output() {
        let top_level = json!({
            "sessionUpdate": "subagent_progress",
            "toolCallId": "task-root",
            "progress": {
                "id": "sub-1",
                "index": 2,
                "agent": "explore",
                "agentSource": "project",
                "status": "started",
                "description": "Audit dialect",
                "task": "AuditTask",
                "assignment": "Check subagents_of",
                "sessionFile": "/tmp/sub-1.jsonl",
                "parentToolCallId": "task-root",
                "recentTools": [{"tool": "grep"}],
                "lastIntent": "Search subagents_of"
            }
        });
        let agents = subagents_of(&top_level).expect("top-level subagent_progress");
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].id, "sub-1");
        assert_eq!(agents[0].index, 2);
        assert_eq!(agents[0].agent, "explore");
        assert_eq!(agents[0].source, "project");
        assert_eq!(agents[0].status, plan::AgentStatus::Running);
        assert_eq!(agents[0].task, "AuditTask");
        assert_eq!(agents[0].assignment, "Check subagents_of");
        assert_eq!(agents[0].session_file.as_deref(), Some("/tmp/sub-1.jsonl"));
        assert_eq!(agents[0].parent_call.as_deref(), Some("task-root"));
        let glance = agents[0].glance.as_ref().expect("glance");
        assert_eq!(glance.tool.as_deref(), Some("grep"));
        assert_eq!(glance.intent.as_deref(), Some("Search subagents_of"));
    }

    #[test]
    fn usage_of_does_not_double_count_openai_cached_tokens_subset() {
        let codex_usage = json!({
            "sessionUpdate": "usage_update",
            "usage": {
                "input_tokens": 1000,
                "output_tokens": 200,
                "cached_tokens": 400,
                "context_window": 128_000
            }
        });
        assert_eq!(
            usage_of(&codex_usage),
            Some(chat::Event::Usage { used: 1200, size: 128_000, cost: None })
        );

        let openai_prompt_usage = json!({
            "sessionUpdate": "usage_update",
            "usage": {
                "prompt_tokens": 1000,
                "completion_tokens": 200,
                "cachedTokens": 400,
                "contextWindow": 128_000
            }
        });
        assert_eq!(
            usage_of(&openai_prompt_usage),
            Some(chat::Event::Usage { used: 1200, size: 128_000, cost: None })
        );

        let anthropic_usage = json!({
            "sessionUpdate": "usage_update",
            "usage": {
                "input": 1000,
                "output": 200,
                "cacheRead": 400,
                "contextWindow": 200_000
            }
        });
        assert_eq!(
            usage_of(&anthropic_usage),
            Some(chat::Event::Usage { used: 1600, size: 200_000, cost: None })
        );
    }

    #[test]
    fn claude_code_and_codex_markdown_plan_locations_subagent_and_output_shapes_are_parsed() {
        let md_plan = json!({
            "sessionUpdate": "plan_update",
            "plan": {
                "type": "markdown",
                "planId": "p-1",
                "content": "## Phase 1\n- [x] Read code\n- [ ] Write patch\n"
            }
        });
        assert_eq!(
            steps_of(&md_plan),
            Some(vec![
                Step { what: "Read code".into(), status: StepStatus::Done },
                Step { what: "Write patch".into(), status: StepStatus::Pending },
            ])
        );
        let phases = phases_of(&md_plan).expect("markdown plan");
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0].tasks.len(), 2);

        let mut transcript = Transcript::default();
        let loc_update = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "loc-1",
            "title": "Read",
            "kind": "read",
            "status": "in_progress",
            "locations": [{"path": "/work/src/main.rs", "line": 42}]
        });
        assert_eq!(
            transcript.update(&loc_update),
            vec![Draw::Began {
                id: "loc-1".into(),
                title: "Read /work/src/main.rs:42".into(),
                kind: "read".into(),
                parent: None,
                agent: None,
                args: None,
            }]
        );
        assert_eq!(line_range_of(&loc_update), Some((42, 42)));

        let spawn_agent = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "sa-1",
            "title": "Start subagent Explore",
            "kind": "other",
            "status": "in_progress",
            "_meta": {"claudeCode": {"toolName": "spawnAgent"}}
        });
        assert_eq!(
            transcript.update(&spawn_agent),
            vec![Draw::Began {
                id: "sa-1".into(),
                title: "Start subagent Explore".into(),
                kind: "subagent".into(),
                parent: None,
                agent: Some("Explore".into()),
                args: None,
            }]
        );

        let compact = shown_of(
            &[],
            Some(&json!({"trigger": "auto", "preTokens": 120_000, "postTokens": 24_000})),
            None,
            "completed",
        );
        assert_eq!(words(&compact), vec!["Compacted 120000 \u{2192} 24000 tokens".to_string()]);

        let collab = shown_of(
            &[],
            Some(&json!({
                "returnCode": 2,
                "contentItems": [{"type": "inputText", "text": "Agent finished"}]
            })),
            None,
            "failed",
        );
        assert_eq!(collab.exit, Some(2));
        assert_eq!(words(&collab), vec!["Agent finished".to_string()]);
    }
}
