//! Vendor specification for Grok Build (`grok`; a Thread runs `grok --no-auto-update agent --no-leader stdio`).
//!
//! SEEN AND PAGE. Grok Build 1.0.89 was run for real once (a check of 2026-11-21: a private home, a placeholder key and a local bridge in place of xAI's API, so the models are the router's; the records are outside the repository, in
//! `agents_here/grok/` of the run folders: `FACTS.md`, `help.txt`, `hooks_seen/`, `hooks_seen_acp/`, `acp_*_full.json`, `acp_hooks.json`, the screens, and the program's own 28-page guide in `docs/user-guide/`).
//! A comment below that says SEEN holds a fact that was read off one of those records and is pinned by a test that carries it (`grok_real_hooks_tests.rs`, `grok_real_card_tests.rs`,
//! `grok_trust_screen_tests.rs`, `grok_customize_tests.rs`, `acp/tests/grok_real_wire.rs`); a comment that says "the guide" holds what the guide says and was not tried; what is neither stays
//! `Unknown`, `None` or `false`, and its comment says what is owed.
//!
//! HOOKS, SEEN. A file of the card's own shape (`~/.grok/hooks/orb.json` in that run, on fifteen events of the guide's page; Cursio's own is `hooks/cursio.json`) fired on the screen AND over ACP for `SessionStart` (`source: "new"`: the guide adds `load`, for a saved session that is opened again, and says
//! that Claude Code's `startup`, `resume`, `clear` and `compact` never match, and that compaction fires no `SessionStart`), `UserPromptSubmit`, `PreToolUse`, `PostToolUse` and `Stop` (`reason: "end_turn"`
//! with `lastAssistantMessage`, and once more as the session ends with `reason: "shutdown"`, which is no turn); over ACP `SessionEnd` (`reason: "shutdown"`) fired too. `FACTS.md` says that `SessionStart` did not fire over ACP: it did not in the first ACP probe (`hooks_seen_acp/`), and it did in the session that
//! `acp_list_full.json` made (`hooks_seen/event_14.json`, the same id) and in the engine's run through `grok agent stdio` (`hooks_seen/_engine_runs_1343/`); the fixture's `acp_session_start` is the first. Every payload carries both
//! spellings (`hook_event_name: "Stop"` and `hookEventName: "stop"`, `sessionId` and `session_id`). `Notification`, `StopFailure`, `StopCancelled`, `SubagentStart`, `SubagentStop` and the compaction hooks did
//! not fire in that run: what `grok()` does with them is the guide's. The payloads are `fixtures/grok_hooks_1_0_89.json`; `grok_real_hooks_tests.rs` gives each to `grok()` and says its verdict.
//!
//! FOLDER TRUST, what it means for a pane. A hook file of the USER (`~/.grok/hooks/*.json`, where Cursio's `hooks/cursio.json` is) is read only AFTER the folder is trusted: `grok inspect --json` in a
//! folder that was not yet trusted said `projectTrusted: false` and `hooks: []` with `orb.json` in place (SEEN; the guide's table of hook locations says the same). The first run of a folder asks, on the
//! SCREEN, `Do you trust the contents of this directory?` with `Yes, proceed  y` and `No, quit  n`, and the default is quit (SEEN with `orb.json` in place; a first run with no hook file was not seen; Return ended
//! the program, `y` went on, the question came AFTER the sign-in on a first run, and the run over ACP asked nothing). So until a person has answered it, a pane of a new folder runs no hook of
//! Cursio's: no `Working`, no `Done`, only what the process alone says, and the answer is the person's to give, for Cursio sends no key for it (`first_screen` below, `grok_trust_screen_tests.rs`).
//! A Thread (`agent stdio`) is not asked. Whether the folder of a fresh Worktree asks again is owed.

use super::draft_frame::{DraftFrame, Edge};
use super::reword::{Earlier, HelperFrame};
use super::settings_sheet::{Counted, FileFormat, Rule, SettingsFile, project_file};
use super::{CallWords, Reworded, SettingsSheet, StoppedCall, VendorAcpQuirks, VendorHooks, VendorId, VendorRpcAction, VendorSpec};
use crate::elicit::Outcome;
use crate::hooks::{Told, Verdict, first_text, other_step, pretty_json, run_for, text};
use crate::install::{
    Hooked, agent_folder, hooks_add, hooks_has, hooks_remove, json_command, parse_json, read_for_status, shown,
    status_json,
};
use crate::wire::{AgentState, SubagentNote};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub struct GrokHooks;
pub static HOOKS: GrokHooks = GrokHooks;

/// How Grok words what the Thread says in its own shape: a tool of an MCP server and what a read gave back. SEEN on 1.0.89 (the real call of Cursio's `pane_list`): Grok calls such a tool through its own tool
/// `use_tool`, which is given `{"tool_name": "SERVER__TOOL", "tool_input": {...}}`, so the row is titled `use_tool` where the person knows a tool of a server. SEEN on 1.0.89 (the real read of `notes.txt`): the text
/// of the result has the number of the first line and an arrow before it (`1→alpha line`), see `without_arrows`, and its title has the file in code marks (``Read `notes.txt` ``), see `read_without_marks`.
pub struct GrokQuirks;

pub static ACP_QUIRKS: GrokQuirks = GrokQuirks;

impl VendorAcpQuirks for GrokQuirks {
    /// A command that Grok ran in the background ends its call `completed` with a `rawOutput` of the type `BackgroundTaskStarted` and the task's id (SEEN on 1.0.89, the real run of a command in the background); the
    /// task goes on after a Stop, and Grok says its end in a notice (`handle_custom_rpc`, `_x.ai/task_completed`).
    fn background_command(&self, call: &StoppedCall<'_>, update: &Value) -> Option<super::background::BackgroundCommand> {
        super::background::grok(call, update)
    }

    /// A call of a tool of a server through `use_tool`, said as every agent's tool of a server is (`Ran pane_list in cursio`), with the words of `tool_input` for what it was given and not the wrapper
    /// around them. Grok refuses a name that is not `server__tool` (SEEN: `'pane_list' is not a valid MCP tool name`), and such a call is no call of a tool of a server: it keeps the words it had.
    /// A read that Grok titles with the file in code marks is said without them (`read_without_marks`).
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        if let Some(read) = read_without_marks(call) {
            return Some(read);
        }
        if let Some(asked) = question_called(call) {
            return Some(asked);
        }
        let input = call.input?;
        let (server, tool) = input.get("tool_name")?.as_str()?.split_once("__")?;
        let given = input.get("tool_input")?;
        Reworded::mcp(server, tool).map(|said| said.with_given(given.clone()))
    }

    /// The answer of a read without the number and the arrow that Grok puts before the first line of the file (b5361), or `None` where it has none (see `without_arrows`).
    fn read_result_without_numbers(&self, text: &str) -> Option<String> {
        without_arrows(text)
    }

    /// Grok's question tool: a REQUEST of the agent (`_x.ai/ask_user_question`, or that name without the underscore) that carries questions with options. It is read as a form with a field for
    /// each question (`question_form`), so that it is put to the person as every form is, with the words that go with each option and a line for words of their own, and what the person
    /// answers goes back in the shape that Grok reads (`form_reply`). A notice of that name has nobody to answer. The one other name that is read is the NOTICE of a fire of its schedule
    /// (`_x.ai/scheduled_task_fired`, see `scheduled::fired`), which only tells the engine on which session a fire came: the helper that the fire spawns is then the loop's own turn (`is_scheduled_turn`).
    fn handle_custom_rpc(&self, method: &str, id: Option<&Value>, params: &Value) -> Option<VendorRpcAction> {
        if let Some(fire) = super::scheduled::fired(method, id, params) {
            return Some(fire);
        }
        // The end of a turn that Grok began by itself (a fire of its loop, the words after a helper's end) is told in a notice (`scheduled::turn_over`).
        if let Some(over) = super::scheduled::turn_over(method, id, params) {
            return Some(over);
        }
        // A command that Grok put in the background, and its end, are notices (`background_task`).
        if id.is_none() && let Some(&(_, over)) = TASK_METHODS.iter().find(|(name, _)| *name == method) {
            return background_task(params, over);
        }
        if id.is_none() || !QUESTION_METHODS.contains(&method) {
            return None;
        }
        Some(VendorRpcAction::Form { card: VendorId::Grok, form: question_form(params), request: params.clone() })
    }

    /// The answer to Grok's question tool in the shape that its program reads (`question_reply`): tagged by `outcome`, which the protocol's `action` is not.
    fn form_reply(&self, request: &Value, outcome: Outcome<'_>) -> Value {
        question_reply(request, outcome)
    }

    /// Grok tells its OWN prompts as the person's message (`user_message_chunk` with no `messageId`, SEEN in a live run of 2026-12-06): the plan writer of `/goal` (a prompt of 15,070 characters that begins `You are the
    /// Goal Plan Writer for the xAI Grok Build harness` and says the user never sees it), each fire of a task that `/loop` made (it arrives with no `session/prompt` open) and the prompt of a helper. What the person sent
    /// is what this window sent; every other chunk in a live session is Grok's own. The thoughts and the closing `Done` of the plan writer come in the same session with no id that tells them from the turn's own, and are left
    /// as they are.
    fn live_user_words_are_ours_only(&self) -> bool {
        true
    }

    /// The fire of a scheduled task, as `/loop` makes it: the words begin with `<system-reminder>` and its first line names the task and how often it runs, and the note says that it ran (`scheduled::note`,
    /// the one reading that Cursor Agent's card shares, since its updated program is this one).
    fn scheduled_task_note(&self, text: &str) -> Option<String> {
        super::scheduled::note(text)
    }

    /// The end of a helper's call without the line of bookkeeping that Grok puts under the helper's words (see `without_meta_line`), or `None` where there is none.
    fn helper_frame(&self, update: &Value, _earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        without_meta_line(update).map(|update| HelperFrame::Said { update, fact: None })
    }

    /// SEEN on 1.0.89 (T26, `/loop 1m say ok`, the real wire): Grok's `/loop` is its own tool `scheduler_create`, and each fire after it comes with NO `session/prompt` open: a `user_message_chunk` that begins
    /// `<system-reminder>`, thoughts and the model's words, once a minute for as long as the process lives. Taken for a turn of the agent's own, a fire is Working with its Stop; taken for nothing, it was words with
    /// no row of work and no Stop.
    fn starts_own_turns(&self, _initialize: &serde_json::Value) -> bool {
        true
    }

    /// SEEN on 1.0.89 (the real call of Cursio's `pane_list`): the update that ends a call of a tool of a server has NO `content`, and says the result in `rawOutput` as `{"type": "MCP", "tool_name": "pane_list",
    /// "server_name": "cursio", "output": {"OkayOutput": "[]"}}`, where `output` is an object that holds the words under `OkayOutput`, and the engine reads `rawOutput.output` as words only where it is text. The
    /// update with those words as a block of its content, where every agent says them: the row of the call says `[]` and not nothing. `None` where `output` is text (read as it always was), has no `OkayOutput`, or has
    /// one that is not text or is empty, and where the update has words in its content already (they are what the row says). What Grok says of a call that failed is said without the line that its `use_tool`
    /// puts before the message, in the one shape that was seen (`failure_words`); any other failed call is left as it came.
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        if let Some(words) = failure_words(update) {
            let mut said = update.clone();
            *block_words_mut(said.get_mut("content")?.get_mut(0)?)? = json!(words);
            return Some(said);
        }
        let words = okay_output(update)?;
        let mut blocks = match update.get("content") {
            Some(Value::Array(blocks)) => blocks.clone(),
            Some(Value::Null) | None => Vec::new(),
            Some(block) => vec![block.clone()],
        };
        blocks.push(json!({"type": "content", "content": {"type": "text", "text": words}}));
        let mut said = update.clone();
        said["content"] = Value::Array(blocks);
        Some(said)
    }

    /// SEEN on 1.0.89 (the real wire of `/loop 1m say ok`): each fire of the schedule runs in a helper of its own, told by `subagent_spawned` right after the fire with a `description` that begins `loop: `. That
    /// helper is the loop's turn and no work of the person's, so the Thread draws no helper for it (`scheduled::is_turn`, shared with Cursor Agent's card).
    fn is_scheduled_turn(&self, description: &str) -> bool {
        super::scheduled::is_turn(description)
    }

    /// SEEN on the program that is Grok's and Cursor Agent's both (the real run of 2026-12-11, `/compact` sent as a prompt over ACP): 20 seconds, then done, with a `checkpoint` and no word and no figure of what it
    /// did; the next prompt went on. It advertises the command (`compact`), so the card does not list it as a command of the screen alone. The Thread puts the live line for that time and says the end as one note,
    /// with no amount: the program says none.
    fn compaction_without_frames(&self) -> Option<&'static str> {
        Some("compact")
    }

    /// `--no-leader` joined the Thread's line with the help of 1.0.106 (`Start a new agent even when config enables leader mode`): it keeps the Thread's own agent apart from a process that the person's screen
    /// shares, and asks for nothing the Thread needs. A Grok that is older and kept so (`--no-auto-update` leaves a person on the version they have) ends the start with `unexpected argument`, and the Thread
    /// starts it once more without the flag; an older program has no leader mode that a flag would be needed against.
    fn flags_an_older_program_lacks(&self) -> &'static [&'static str] {
        &["--no-leader"]
    }
}

/// A read whose title is `Read ` and the file in code marks, said as `Read` and the file. SEEN on 1.0.89 (the real read of `notes.txt`): the first mention of the call names it `read_file` and the row begins as
/// `Read notes.txt`, and the update that follows it titles the same call ``Read `notes.txt` ``, Markdown of Grok's own screen, which stood in the end of the row (`ToolEnded`) where it began without the marks.
/// Only that shape is mended: a call of the kind `read` whose title is exactly `Read ` and the first place that the call named between two backticks. Any other title is the agent's own words and is let be.
fn read_without_marks(call: &CallWords<'_>) -> Option<Reworded> {
    if call.kind != "read" {
        return None;
    }
    let place = call.first_place()?;
    if call.title != format!("Read `{place}`") {
        return None;
    }
    Reworded::read(place)
}

/// The message of a call of `use_tool` that failed, without the line that Grok puts before it. SEEN on 1.0.89 (the real call that Grok refused for a name that is not `server__tool`): the update that ends the
/// call says `status` `failed`, has `rawOutput` `{"error": "tool_execution_failed", "message": M}`, and its content is ONE block whose text is ``Tool `NAME` failed via `use_tool`: M``, which names the tool a second
/// time (the title has it) and is the program's bookkeeping, no word of the message. Only that shape is read: a failed update with no `error` word or no message in `rawOutput`, with more or less than one block,
/// or whose text is not that line and the message word for word, is left as it came. The message is trimmed.
fn failure_words(update: &Value) -> Option<&str> {
    if update.get("status").and_then(Value::as_str) != Some("failed") {
        return None;
    }
    update.pointer("/rawOutput/error").and_then(Value::as_str)?;
    let message = update.pointer("/rawOutput/message")?.as_str()?.trim();
    if message.is_empty() {
        return None;
    }
    let [block] = update.get("content")?.as_array()?.as_slice() else {
        return None;
    };
    let (_, tail) = block_words(block)?.strip_prefix("Tool `")?.split_once("` failed via `use_tool`: ")?;
    (tail.trim() == message).then_some(message)
}

/// The words of a result that Grok says in `rawOutput.output.OkayOutput` and not in the content of the update: none where `output` is not an object that has them as text, or they are empty, or the
/// update has words in its content already.
fn okay_output(update: &Value) -> Option<&str> {
    let words = update.pointer("/rawOutput/output/OkayOutput")?.as_str().filter(|words| !words.trim().is_empty())?;
    let said = match update.get("content") {
        Some(Value::Array(blocks)) => blocks.iter().any(|block| block_words(block).is_some_and(|words| !words.trim().is_empty())),
        Some(block) => block_words(block).is_some_and(|words| !words.trim().is_empty()),
        None => false,
    };
    (!said).then_some(words)
}

/// The names under which Grok puts a question of its own to the client: the one in its own namespace, as a real Grok sent it, and the same name without the underscore. A request of any other name is
/// not its question tool.
const QUESTION_METHODS: [&str; 2] = ["_x.ai/ask_user_question", "x.ai/ask_user_question"];

/// Grok's question tool as its first frame calls it (SEEN on 1.0.89, the real run of a question with four options): the title is the name of the tool, `ask_user_question`, and the call carries the
/// `questions` it was given. The frame that gives the call its better title (`Ask:` and the question) comes after, and a row is told once, as the call was first said, so the row said the name of the tool, with
/// its underscores, for as long as the person was being asked. It is said in words instead, the ones that the live line already turns into `Asking questions` (`chat_tools::step_words`), and the question
/// itself is what the card under the row asks.
fn question_called(call: &CallWords<'_>) -> Option<Reworded> {
    if !call.title.trim().eq_ignore_ascii_case("ask_user_question") || !call.input?.get("questions")?.is_array() {
        return None;
    }
    Some(Reworded::titled("Ask User Question"))
}

/// The names under which Grok tells that a command it put in the background began (`false`) or ended (`true`): NOTICES, in its own namespace and in the same words without the underscore, which the programs that
/// already read them take both ways. `_x.ai/task_backgrounded` was SEEN on 1.0.89 (the real run of a command in the background, `background_reason: requested`); `task_completed` was not on that wire (the command
/// ran on past its end) and is read as the programs that already read it do.
const TASK_METHODS: [(&str, bool); 4] = [("_x.ai/task_backgrounded", false), ("x.ai/task_backgrounded", false), ("_x.ai/task_completed", true), ("x.ai/task_completed", true)];

/// A command in the background as a notice of Grok's says it: the id of the task, the command where the notice has it (`command`, or in the snapshot of the task), and how it ended where the notice is the end. `None` where the notice carries no
/// update or names no task by any of the three places that a task is named in (`background::grok_task_of`): a notice of any other shape is not guessed at.
fn background_task(params: &Value, over: bool) -> Option<VendorRpcAction> {
    let update = params.get("update")?;
    let id = super::background::grok_task_of(update)?;
    let command = update
        .get("command")
        .or_else(|| update.pointer("/task_snapshot/command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|command| !command.is_empty())
        .map(str::to_string);
    Some(VendorRpcAction::BackgroundTask { id, command, ended: over.then(|| ending_of(update)) })
}

/// How a command in the background ended, by what the notice of its end says of the task. The names `exit_code`, `signal` and `explicitly_killed` are the fields of the program's `TaskSnapshot` (read in the strings of the
/// installed program, 1.0.106; the values of a real end were not seen, and the recorded shape of another client has `exit_code: 0` only). A command that was killed on purpose is stopped, one that a signal ended or that
/// left with a code that is not 0 failed, and an end that says none of it is a command that completed, as every end was read before: what a notice does not say is not guessed at.
fn ending_of(update: &Value) -> crate::acp::plan::AgentStatus {
    use crate::acp::plan::AgentStatus;
    let task = update.get("task_snapshot").filter(|task| task.is_object()).unwrap_or(update);
    let said = |key: &str| task.get(key).or_else(|| update.get(key));
    let killed = said("explicitly_killed").and_then(Value::as_bool) == Some(true);
    let signalled = said("signal").is_some_and(|signal| match signal {
        Value::Number(number) => number.as_f64().is_some_and(|signal| signal != 0.0),
        Value::String(name) => !name.trim().is_empty(),
        _ => false,
    });
    let left_badly = said("exit_code").and_then(Value::as_i64).is_some_and(|code| code != 0);
    if killed {
        AgentStatus::Aborted
    } else if signalled || left_badly {
        AgentStatus::Failed
    } else {
        AgentStatus::Completed
    }
}

/// What Grok's question tool has for words of the person's own: the label `Other` in the place of an option, with the words themselves in the notes of the question.
const OTHER_LABEL: &str = "Other";

/// One question of a request of Grok's question tool as it is read: what it asks, whether it takes several answers, and each option as its label, the words that go with it and the preview that it may carry.
struct Question<'a> {
    asks: &'a str,
    several: bool,
    options: Vec<(&'a str, Option<&'a str>, Option<&'a str>)>,
}

/// The questions of a request that can be asked, in the order that Grok gave them: a question with no words of its own is left out, and so is an option with no label. `multiSelect` that is
/// `null`, or is not there, is a choice of one.
fn questions_of(request: &Value) -> Vec<Question<'_>> {
    let Some(list) = request.get("questions").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let asks = text(entry, "question")?;
            let options = entry
                .get("options")
                .and_then(Value::as_array)
                .map(|options| options.iter().filter_map(|option| Some((text(option, "label")?, text(option, "description"), text(option, "preview")))).collect())
                .unwrap_or_default();
            Some(Question { asks, several: entry.get("multiSelect").and_then(Value::as_bool) == Some(true), options })
        })
        .collect()
}

/// The form that a request of Grok's question tool is read as: a field `q0`, `q1` and so on for each question, a choice of one (a choice of several where the question says `multiSelect`) whose options
/// carry the words that Grok gave them, and beside it the line for words of the person's own (`q0_note`, which the reader of forms takes as the row `Other`, taking away an option that Grok made
/// for the same purpose). A question with no options is a line of text.
fn question_form(request: &Value) -> Value {
    let mut properties = Map::new();
    for (at, question) in questions_of(request).iter().enumerate() {
        let key = format!("q{at}");
        let options: Vec<Value> = question
            .options
            .iter()
            .map(|(label, words, _)| {
                let mut option = json!({"const": label, "title": label});
                if let Some(words) = words {
                    option["description"] = json!(words);
                }
                option
            })
            .collect();
        if options.is_empty() {
            properties.insert(key, json!({"type": "string", "title": question.asks}));
            continue;
        }
        let field = if question.several {
            json!({"type": "array", "title": question.asks, "items": {"anyOf": options}})
        } else {
            json!({"type": "string", "title": question.asks, "oneOf": options})
        };
        properties.insert(format!("{key}_note"), json!({"type": "string", "title": OTHER_LABEL}));
        properties.insert(key, field);
    }
    json!({"mode": "form", "requestedSchema": {"type": "object", "properties": properties}})
}

/// What goes back to Grok for a request of its question tool (`question_form`), in the shape that its program reads, which is tagged by `outcome`: `accepted`, with `answers` (the label that was chosen
/// for each question, by the words of the question, or the list of labels for a question of several) and `annotations` (the words of the person's own, and the preview of the option that was chosen
/// where it has one), or `cancelled` where the person let the questions go or nobody could be asked. Words of the person's own are the label `Other` with the words in the notes of their question, and a
/// question that was not answered is not in the answer.
fn question_reply(request: &Value, outcome: Outcome<'_>) -> Value {
    let Outcome::Filled(content) = outcome else {
        return json!({"outcome": "cancelled"});
    };
    let (mut answers, mut annotations) = (Map::new(), Map::new());
    for (at, question) in questions_of(request).iter().enumerate() {
        let given = content.get(&format!("q{at}"));
        let own = content.get(&format!("q{at}_note")).and_then(Value::as_str).map(str::trim).filter(|words| !words.is_empty());
        let mut note = Map::new();
        if question.options.is_empty() {
            // A question with no options was a line of text: the words are the whole answer, and Grok has them as the notes of `Other`.
            let Some(words) = given.and_then(Value::as_str).map(str::trim).filter(|words| !words.is_empty()) else {
                continue;
            };
            answers.insert(question.asks.to_string(), json!(OTHER_LABEL));
            note.insert("notes".to_string(), json!(words));
        } else {
            let mut labels: Vec<String> = match given {
                Some(Value::String(label)) => vec![label.clone()],
                Some(Value::Array(labels)) => labels.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                _ => Vec::new(),
            };
            if let Some(words) = own {
                note.insert("notes".to_string(), json!(words));
                // The words stand for `Other`: said once, beside the options that were ticked.
                if labels.is_empty() || question.several && !labels.iter().any(|label| label == OTHER_LABEL) {
                    labels.push(OTHER_LABEL.to_string());
                }
            }
            if labels.is_empty() {
                continue;
            }
            // A preview belongs to a choice of one: the preview of the option that was chosen.
            if !question.several
                && let Some(preview) = question.options.iter().find(|(label, ..)| *label == labels[0]).and_then(|(.., preview)| *preview)
            {
                note.insert("preview".to_string(), json!(preview));
            }
            answers.insert(question.asks.to_string(), if question.several { json!(labels) } else { json!(labels[0]) });
        }
        if !note.is_empty() {
            annotations.insert(question.asks.to_string(), Value::Object(note));
        }
    }
    let mut reply = json!({"outcome": "accepted", "answers": answers});
    if !annotations.is_empty() {
        reply["annotations"] = Value::Object(annotations);
    }
    reply
}

/// The tags of the line that Grok ends the output of a helper with. SEEN on 1.0.89 (a real helper turn, whose `spawn_subagent` call ended with the text `...` and then `<subagent_meta>id=..., tool_calls=1, turns=1,
/// duration_ms=5239</subagent_meta>` on a line of its own); the `rawOutput` of that update is `{type: "SubagentCompleted", output, subagent_id, subagent_type}`, with the helper's words and none of these numbers.
const META_OPEN: &str = "<subagent_meta>";
const META_CLOSE: &str = "</subagent_meta>";
/// The block that the program writes after that line since it is Cursor's program too (SEEN on 2026-12-06, the `grok` of this Mac): `<subagent_result>` and how to go on with the helper
/// (`subagent_id: ...` and `resume_from=...`), on lines of its own, as the last thing of the text. It is no word of the helper's either.
const RESULT_OPEN: &str = "<subagent_result>";
const RESULT_CLOSE: &str = "</subagent_result>";

/// The words of a block of a call's content: the text of `{type: "text", text}`, or of `{type: "content", content: {type: "text", text}}`.
fn block_words(block: &Value) -> Option<&str> {
    block.pointer("/content/text").or_else(|| block.pointer("/text")).and_then(Value::as_str)
}

/// The same text, to be written over.
fn block_words_mut(block: &mut Value) -> Option<&mut Value> {
    if block.pointer("/content/text").is_some_and(Value::is_string) {
        block.pointer_mut("/content/text")
    } else if block.pointer("/text").is_some_and(Value::is_string) {
        block.pointer_mut("/text")
    } else {
        None
    }
}

/// The numbers that the bookkeeping line of a helper holds, as far as it says them.
#[derive(Default)]
struct HelperNumbers {
    tool_calls: Option<u64>,
    duration_ms: Option<u64>,
}

/// A text without its LAST line where that line is the bookkeeping of a helper, and the numbers it says: the line, trimmed, begins with `<subagent_meta>` and ends with `</subagent_meta>` and has neither tag in
/// between. The blank lines that parted it from the words go with it. A text whose last line only mentions the tag, begins or ends otherwise, or has the line before another line of words, is kept to the byte,
/// and so is a line that stands anywhere but at the end. The program's own `<subagent_result>` block may stand under the line (`without_result_block`): it is left out first, so the line is the last one again.
fn meta_line_of(words: &str) -> Option<(&str, HelperNumbers)> {
    let body = without_result_block(words.trim_end());
    let start = body.rfind('\n').map_or(0, |at| at + 1);
    let inner = body[start..].trim().strip_prefix(META_OPEN)?.strip_suffix(META_CLOSE)?;
    if inner.contains(META_OPEN) || inner.contains(META_CLOSE) {
        return None;
    }
    let number = |key: &str| inner.split(',').find_map(|part| part.trim().strip_prefix(key)?.strip_prefix('=')?.trim().parse::<u64>().ok());
    Some((body[..start].trim_end(), HelperNumbers { tool_calls: number("tool_calls"), duration_ms: number("duration_ms") }))
}

/// The text without a `<subagent_result>` block that is its end: the text, trimmed, closes with `</subagent_result>`, and the last opening of the tag stands at the start of a line with no second closing in
/// the block. A text that only mentions the tag, opens it in the middle of a line or closes it twice is given back whole, and then the rule of `meta_line_of` finds the line or finds nothing.
fn without_result_block(body: &str) -> &str {
    let Some(before_close) = body.strip_suffix(RESULT_CLOSE) else { return body };
    let Some(start) = before_close.rfind(RESULT_OPEN) else { return body };
    let (before, inner) = (&before_close[..start], &before_close[start + RESULT_OPEN.len()..]);
    let on_a_line_of_its_own = before.is_empty() || before.ends_with('\n');
    if !on_a_line_of_its_own || inner.contains(RESULT_CLOSE) {
        return body;
    }
    before.trim_end()
}

/// What a helper's call ends with: the call named `spawn_subagent` by the program's own `_meta["x.ai/tool"]`, or an output that says `SubagentCompleted`.
fn ends_a_helper(update: &Value) -> bool {
    update.pointer("/rawOutput/type").and_then(Value::as_str) == Some("SubagentCompleted")
        || update.get("_meta").and_then(|meta| meta.get("x.ai/tool")).and_then(|tool| tool.get("name")).and_then(Value::as_str) == Some("spawn_subagent")
}

/// The update that ends a helper's call as the engine reads one from every agent, without the bookkeeping line in its text (and in the `output` of its `rawOutput`, where that has it too), or `None` where the
/// update ends no helper's call or has no such line at the end of its words. The helper's words are kept whole. What the line counted (`tool_calls`, `duration_ms`) is put in `rawOutput` for the roster beside the
/// call, where that has no number of its own under the name: a number that the program says there is the one that stands.
fn without_meta_line(update: &Value) -> Option<Value> {
    if !ends_a_helper(update) {
        return None;
    }
    let mut frame = update.clone();
    let numbers = frame.get_mut("content").and_then(Value::as_array_mut).and_then(|blocks| {
        let at = blocks.iter().rposition(|block| block_words(block).is_some())?;
        let (kept, numbers) = meta_line_of(block_words(&blocks[at])?)?;
        let kept = kept.to_string();
        if kept.is_empty() {
            blocks.remove(at);
        } else {
            *block_words_mut(&mut blocks[at])? = Value::String(kept);
        }
        Some(numbers)
    });
    if let Some(raw) = frame.get_mut("rawOutput").and_then(Value::as_object_mut) {
        let said = raw.get("output").and_then(Value::as_str).and_then(meta_line_of).map(|(kept, numbers)| (kept.to_string(), numbers));
        let said = said.map(|(kept, numbers)| {
            raw.insert("output".into(), Value::String(kept));
            numbers
        });
        if let Some(numbers) = numbers.as_ref().or(said.as_ref()) {
            for (key, number) in [("tool_calls", numbers.tool_calls), ("duration_ms", numbers.duration_ms)] {
                if let Some(number) = number
                    && !raw.contains_key(key)
                {
                    raw.insert(key.into(), json!(number));
                }
            }
        }
    }
    (numbers.is_some() || frame != *update).then_some(frame)
}

/// The number of a line of a file and the arrow that Grok puts after it (`12→text`), with the rest of the line: `None` for a line that does not begin so. Spaces before the number are the program's padding.
fn numbered_line(line: &str) -> Option<(u64, &str)> {
    let body = line.trim_start_matches(' ');
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    // Nine digits are more than a file has lines, and a longer run is somebody's text and no number of the program's.
    if digits == 0 || digits > 9 {
        return None;
    }
    let rest = body[digits..].strip_prefix('\u{2192}')?;
    Some((body[..digits].parse().ok()?, rest))
}

/// What a read gave back, without the numbers of its lines. SEEN on 1.0.89 (the real read of a three-line `notes.txt`): the text of the result is `1→alpha line`, `beta line`, `gamma line` and a line break at the end,
/// the number and the arrow before the FIRST line, while `rawOutput.FileContent.raw_output` holds the file as it is. A longer read (SEEN on 1.0.89 as well: a file of thirty lines, and twenty lines from the 220th) has them
/// before every TENTH line as well (`10→`, `20→`, `230→`), the file's own number of that line. The numbers are the agent's way of citing a line and no part of what a read shows, so a row of the Thread keeps the
/// lines and leaves them out. Only a text whose first line begins with a number and an arrow is touched, and after it only the lines of a run that carry the numbers that follow (a file of numbered lines is
/// stripped to its end; the first line that does not carry the next number ends the run, and what follows it is the file's own, even a line that begins with a digit and an arrow) and the lines whose number is a
/// multiple of ten and is the number that the line has in that place; the rest of the text is kept to the byte, line breaks included.
fn without_arrows(text: &str) -> Option<String> {
    let mut lines = text.split('\n');
    let (first, rest) = numbered_line(lines.next()?)?;
    let mut next = first.checked_add(1);
    let mut kept = String::with_capacity(text.len());
    kept.push_str(rest);
    for (after, line) in (1u64..).zip(lines) {
        kept.push('\n');
        match (numbered_line(line), next) {
            (Some((number, rest)), Some(wanted)) if number == wanted => {
                kept.push_str(rest);
                next = number.checked_add(1);
            }
            // The mark of a tenth line stands among lines that carry none, so it does not go on a run: the next line is the file's own.
            (Some((number, rest)), _) if number % 10 == 0 && first.checked_add(after) == Some(number) => {
                kept.push_str(rest);
                next = None;
            }
            _ => {
                kept.push_str(line);
                next = None;
            }
        }
    }
    Some(kept)
}

use super::effort_look::{EffortLook, Handle, Show};
/// What Grok keeps of the seven kinds of the Customize view (`customize.rs`), as the pages of its own user guide say it (`docs/user-guide/`, which the program ships into its home; each line names
/// its page). No place of these was tried on a real run: only its hooks were SEEN (above), and `grok inspect --json` named `skills`, `agents` and `hooks` among what it discovers. Rules, commands and
/// subagents are read from the folders the guide names, its hooks from the card (the hooks slice) and its MCP servers from the file that the card's MCP group names (`mcp_config_rel`, SEEN in a private
/// home); skills are read from the folders below and given none, and plugins stay `Unknown`, which is drawn as a line that says Cursio does not read it, never as none. The guide reads the same kinds out of
/// `.agents/`, `.claude/` and `.cursor/` too, by default and configurably (`compat`), and no place of those is listed but `.agents/skills`: each is the folder of an agent whose own cell reads it, and a mark of Grok on a
/// thing found there is a choice that is not made here.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, MD, Place, Shape, Spot};
    Customize {
        // `08-skills.md` ("Skill Locations") names `skills/`, a folder with a `SKILL.md` each, in `~/.grok/` (`$GROK_HOME`) and in `.grok/` from the working folder up to the repository root; the study of the agents' skill
        // folders (2026-12-05) adds `.agents/skills` in the home and in a project, which is read as Devin's is (its own two spots, not the whole `SHARED` set). The cell READS and the card gives none: a skills cell that
        // reads is not the card's `skills_subdir` (`customize_tests.rs` names the cards that read skills and give none), and that field is what makes the Library give a skill to `~/.grok/skills` as a SYMLINK into its
        // own folder (`library_skills.rs`) and the first screen's Continue link the Cursio skill there (`welcome/plan.rs`). The guide says nothing of whether Grok follows a link that leaves `skills/`, and
        // `09-plugins.md` (Troubleshooting) says it does NOT load a plugin's skill that links outside the plugin: so that stays a question for one real run and for the owner, not a side effect of a cell.
        skills: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".grok/skills", Shape::SkillDirs),
            Spot::new(Base::Home, ".agents/skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".agents/skills", Shape::SkillDirs),
        ])),
        // `07-mcp-servers.md`: TOML in `~/.grok/config.toml` and `.grok/config.toml`, which `grok mcp add` writes (SEEN, `mcp_config_rel` below). The cell reads what the card's MCP group names (the file, the
        // project's file and the shape), and the view reads that file as TOML (`customize::servers_of`); `customize_tests.rs` ties a cell that reads to the card's `mcp_config_rel`.
        servers: Cell::Has(Place::FROM_CARD),
        // `12-project-rules.md`: each `*.md` directly in `rules/` of `$GROK_HOME` (`~/.grok/rules/`) and in `.grok/rules/` of every folder from the repository root to the working folder (a subfolder is
        // not scanned), and the instruction files `CLAUDE.md` ... of each folder, of which the shared rules file of a project is the one that no agent owns.
        rules: Cell::Has(Place::of(&[Spot::new(Base::Agent, "rules", MD), Spot::new(Base::Project, ".grok/rules", MD)]).shared()),
        // `08-skills.md` ("Skill Locations"): each `*.md` directly in `commands/` of `~/.grok/` and of `.grok/` is a slash command named by the file (or by its `name:`), Claude's older layout.
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "commands", MD), Spot::new(Base::Project, ".grok/commands", MD)])),
        hooks: Cell::Has(Place::FROM_CARD),
        // `16-subagents.md` and `05-configuration.md` (the table of its files): the definitions are `.md` files in `agents/` of `~/.grok/` and of `.grok/`; the built-in ones (`general-purpose`,
        // `explore`, `plan`: SEEN in `grok inspect --json`) are in the program and are no file.
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Agent, "agents", MD), Spot::new(Base::Project, ".grok/agents", MD)])),
        // `09-plugins.md`: plugin FOLDERS in `~/.grok/plugins/` and `.grok/plugins/`, each with an optional `plugin.json`, and OFF until the plugin is enabled in `[plugins]` of the config and trusted. No `Shape`
        // of `customize.rs` reads a folder of plugin folders (`PluginList` is Claude Code's file, `PluginCache` Cursor Agent's cache), and a listing of the folder would draw as present what the program does
        // not load.
        plugins: Cell::Unknown,
        // No reason is said for a kind that is not read: the skills were the one that had it (b4753), and they are read now. The card's `no_skills_reason` is the Library's and stays.
        unread: &[],
    }
};

/// What the settings sheet says of Grok (`agent_sheet`). SEEN on a real `~/.grok/config.toml` (its key names only, 2026-12-06): `marketplace.default_skills_installs_purged` and `marketplace.official_marketplace_auto_installed`,
/// both switches; `marketplace.sources`, a list of tables that each have a `name` and a `git`; and `cli.installer`, a string. None of them is a choice that a person makes for a Thread, so the sheet has no key: it
/// gives the door to the file, counts the marketplace sources without naming one (the address of a source is never shown), and names the rule files that the Customize slice above lists, except the folder
/// `~/.grok/rules`, which a sheet has no word for (the project's own `.grok/rules` is read). The same file holds the servers that `grok mcp add` writes, which the page lists as it does for Codex's, and a
/// project's own list is `.grok/config.toml`. Nothing is ever written.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Grok settings"),
    file: Some(SettingsFile { names: &["config.toml"], format: FileFormat::Toml }),
    keys: &[],
    counted: &[Counted { path: &["marketplace", "sources"], one: tr_const!("marketplace source"), many: tr_const!("marketplace sources") }],
    rules: &[project_file("AGENTS.md"), Rule::Folder { dir: ".grok/rules" }],
    project_servers: &[".grok/config.toml"],
};

/// What a start line of Grok may do (`power.rs`): the words of its help (1.0.89, run for real on 2026-11-21: `help.txt` of the records) and of the guide's pages of permissions (`22-permissions-and-safety.md`) and
/// of its sandbox (`18-sandbox.md`). A plain start asks for nothing by its words. The Thread (`grok agent stdio`) begins in ask mode (the page: "`grok -p` and `grok agent` start in ask mode"); the SCREEN begins in
/// auto-review, which `bare` cannot say, for `bare` names a row of the Thread's modes and the Thread lists none (SEEN): so a plain Manager of Grok is read at the floor, which under-reads a screen and is the safe
/// direction for a Manager, and a plain helper asks for nothing (owed: whether the default of a screen is a word that Cursio should read as `Edits`).
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--always-approve"],
            value: None,
            level: super::power::Level::Full,
            why: "its help (1.0.89): `--always-approve  Auto-approve all tool executions`; `22-permissions-and-safety.md`: always-approve passes tool calls through, and `deny` rules, hooks and some shell `ask` rules still apply",
        },
        super::power::PowerWord {
            flags: &["--yolo"],
            value: None,
            level: super::power::Level::Full,
            why: "`22-permissions-and-safety.md` (and the headless page): `--always-approve` has the alias `--yolo`; not in the help of 1.0.89, which hides it, so this is the page's and was not run",
        },
        super::power::PowerWord {
            flags: &["--dangerously-skip-permissions"],
            value: None,
            level: super::power::Level::Full,
            why: "the CLI reference (\"Common flags\"): \"Claude Code flag names are accepted as aliases where they overlap: `--allowedTools`, `--disallowedTools`, `--append-system-prompt`, `--system-prompt`, and `--dangerously-skip-permissions`\"; the name means in Claude Code what `--always-approve` means here (nothing asks), so it is read as that and a helper that carries it is held to its Manager; the help of 1.0.89 does not list it and none of it was run",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("bypassPermissions"),
            level: super::power::Level::Full,
            why: "its help (1.0.89) lists `--permission-mode <MODE>` with `bypassPermissions`; `22-permissions-and-safety.md`: `bypassPermissions` is always-approve (`deny` rules and hooks still apply)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("acceptEdits"),
            level: super::power::Level::Edits,
            why: "its help (1.0.89) lists `acceptEdits`; `22-permissions-and-safety.md`: `acceptEdits` runs file edits without a prompt",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("auto"),
            level: super::power::Level::Edits,
            why: "its help (1.0.89) lists `auto`; `22-permissions-and-safety.md` (Auto-review): it checks many tool calls before they run and routine local work often proceeds; read as Edits, for the ladder has no step between asking and files (as Claude Code's `auto` is)",
        },
        // ---- The words that the 2.x program adds (its `--help` of 2.0.9, which the Cursor card holds too): `grok` and `cursor-agent` are one file on a computer that Grok Build's updater has run on, and a
        // word of either name that raises a start must be read as raising under both cards, or a helper started as `grok --no-plan` would be read at the floor.
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("dontAsk"),
            level: super::power::Level::Full,
            why: "the 2.x program's help (2.0.9) lists `--permission-mode <default|acceptEdits|auto|dontAsk|bypassPermissions|plan>` and says nothing of what `dontAsk` does here; Claude Code's word of the same name refuses what it was not told it may do, but this program's own was not read, so it is held at the top until it is: a helper that asks for it is refused unless its Manager is Full",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: the 2.x program's help (2.0.9) lists `plan`, a mode that plans and changes nothing",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("default"),
            level: super::power::Level::Safe,
            why: "not raised: the 2.x program's help (2.0.9) lists `default`, the program's own: it asks as it always does",
        },
        super::power::PowerWord {
            flags: &["--no-plan"],
            value: None,
            level: super::power::Level::Full,
            why: "the 2.x program's help (2.0.9) lists `--no-plan`, and the words after it were not read: whether it only skips a plan or also skips the approval that a plan waits for is not known, so it is held at the top until it is",
        },
        super::power::PowerWord {
            flags: &["--deny"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: the 2.x program's help (2.0.9) names `--deny <RULE>`; a rule that denies narrows what the agent may do",
        },
        super::power::PowerWord {
            flags: &["--allow", "--allowedTools", "--allowed-tools"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: its help (1.0.89) names `--allow <RULE>` (aliases `--allowedTools` and `--allowed-tools`), and how wide a rule is cannot be read from the word (it may allow one command or every tool); nothing is refused for what is not understood",
        },
        super::power::PowerWord {
            flags: &["--sandbox"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: its help (1.0.89) names `--sandbox <PROFILE>`, and `18-sandbox.md` says that sandbox mode is off by default and a profile narrows what the agent can reach, so no profile asks for more",
        },
        super::power::PowerWord {
            flags: &["--no-leader"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: the help of `grok agent` (1.0.106) names `--no-leader  Start a new agent even when config enables leader mode`; it only keeps the Thread's agent apart from a process that the person's own screen may share, and lets it do nothing more",
        },
    ],
    mode_power: &[],
    bare: None,
    terminal_only: &[],
};

/// How Grok lists its sessions: Cursio reads no file of Grok's, and Grok says what it has when it is asked (ACP `session/list`, which its own `initialize` lists among its session capabilities: `list`, `resume`
/// and `close`, and no `fork` (SEEN on 1.0.89), and whose answer `asked` keeps). The shape of that answer was SEEN too, with one session in it: `{sessions: [{sessionId, cwd, title, updatedAt, _meta}]}`;
/// `acp/tests/grok_real_wire.rs` gives it to `acp::list` and to `asked`. The one file of a session that is read is the END of its `chat_history.jsonl`, for the preview that a Thread that goes back to it shows
/// before the program is up (`grok_tail`: SEEN on 2026-12-11), or, for a session that the 2.x program wrote, the END of its transcript (`unified_tail`: SEEN on 2026-12-12); the list of sessions is still what Grok says.
pub struct GrokAsked;

pub static ASKED: GrokAsked = GrokAsked;

impl super::VendorAskedStore for GrokAsked {
    fn sessions(&self, roots: &[PathBuf], dir: &Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Grok, dir, roots, reach)
    }

    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    fn reads_tail(&self) -> bool {
        super::grok_tail::can_read() || super::unified_tail::can_read()
    }

    /// The session's id says which program wrote it: the older program's folder of sessions has it, or the 2.x program's folder of transcripts does, and the other has no folder of that name.
    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        let rows = super::grok_tail::tail_rows(id, exchanges);
        if rows.is_empty() { super::unified_tail::tail_rows(id, exchanges) } else { rows }
    }
}

/// What Grok's own screen takes where Settings reaches it too (`own_screen`): `/logout`, `/mcps`, `/plugins` and `/hooks`.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Screen("/logout"),
    servers: super::own_screen::Way::Screen("/mcps"),
    plugins: super::own_screen::Way::Screen("/plugins"),
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Screen("/hooks"),
    allowed: super::own_screen::Way::Unknown,
    tasks: super::own_screen::Way::Unknown,
};

/// The box of Grok 1.0.89, found by its corners (`Edge::Box`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns): a rounded frame two columns in from the
/// left (`╭─╮`, `│ ❯ words │`, `╰─ glm-5.3-flash · auto-review ─╯`, the model and the mode sit in the bottom edge), one blank row and a row of keys under it (`Enter:send │ Opt+Enter:newline
/// │ ...`), and a row at the very top of the screen with the folder and the size of the context. The words wrap eight columns short of the frame's right edge. The box has no placeholder:
/// empty it is `│ ❯ │`. At work the keys row says `Ctrl+c:cancel` and the screen shows a spinner and `[stop]`, and the box is not read (`elsewhere`; `agent_sense` does not know these words).
/// Its cursor stands where the words end and nothing is added after them, so the card is not `ghost`.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Box,
    marks: &["\u{276f}"],
    indent: 2,
    foot: &[],
    status_row: false,
    foot_rows: 2,
    ghost: false,
    placeholders: &[],
    stands_for: &[],
    elsewhere: &["ctrl+c:cancel", "[stop]", "to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Grok,
    key: "grok",
    // Named Grok Build since Cursor became it (the unified program, 2026-11-30): the key and the chip's word stay `grok`, `grok-build` is the id that the name makes, and what a person saved under the
    // name Grok (`agents::same_agent`, the id in `catalogue`) is still theirs.
    display_name: "Grok Build",
    chip_label: "Grok",
    tui_binary: "grok",
    // `grok` stays first: it is what a start line is typed with and what the screen is. `gork` is the second name of the same program since 1.0.106 (its notes: "`gork` is a command alias that runs the same
    // Grok CLI"; the package's install step puts it beside `grok` where the name is free, and the program's own installer makes it too), so a pane or a Thread line that runs it is Grok's.
    binaries: &["grok", "gork"],
    aliases: &["grok-build"],
    // Grok's headless page says that a program which drives it passes `--no-auto-update` (or sets `[cli] auto_update = false` in its config), or a background
    // check for a newer version can stall the start. And `--no-leader` after `agent` (its help of 1.0.106: `Start a new agent even when config enables leader mode`): leader mode is opt-in
    // (`[cli] use_leader = true` in `~/.grok/config.toml`) and attaches `agent stdio` to a process that the person's own screen shares, which can be wedged, and the Thread then waits in silence
    // with nothing to say why; the clients that drive Grok over ACP start it this way. A program older than the flag says that it does not know it, and the Thread's card for a start that ended
    // that way (`thread_states::ended`) reads the words of this line. The flags stand on the Thread's line only: the agent's own screen is the person's own `grok`.
    default_acp_command: Some("grok --no-auto-update agent --no-leader stdio"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // SEEN, 1.0.89, in its real help: `Usage: grok [OPTIONS] [PROMPT] [COMMAND]` with `[PROMPT]  Initial prompt for the interactive session`, so the first words of a start are the last argument of its
    // line, as Claude Code's are. `agents::first_words_flag` reads this word (the line that reads a long first message from a file is made from it), so the two cannot differ. A prompt on the line still
    // meets the question of a folder that is new first (`first_screen` below).
    initial_prompt_flag: Some(""),
    config_env_var: Some("GROK_HOME"),
    config_env_vars: &["GROK_HOME"],
    default_home_rel: ".grok",
    // Grok saves every conversation under `~/.grok/sessions/<encoded-cwd>/<session-id>/`, the same for its own screen, headless and ACP (its sessions page, `17-sessions.md`: `updates.jsonl`,
    // `chat_history.jsonl`, `summary.json`, `signals.json` ...): `grok sessions list|search|delete`, `grok export` and `grok import` are its commands for them, and `--resume [ID]`, `-c`, `-s UUID` and
    // `--fork-session` go back to one. That layout is the page's: no sample file of the real run was kept with its records, and nothing of Cursio reads those files (a reader is not written here). So
    // this is false, as it must be while `sessions` is None; what it lists is what Grok says when it is asked (`asked_sessions`).
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-grok.svg",
    // The MCP group (b3781). SEEN (`grok mcp add|disable|remove|list`, a private home, 2026-11-21): MCP is TOML, `~/.grok/config.toml` (`-s user`) or `./.grok/config.toml` (`-s project`): `[mcp_servers.NAME]` with
    // `command`, `args = [...]` and `enabled = true`, a `[mcp_servers.NAME.env]` table for `-e K=v`, and for a URL `url = "..."` (`-t sse` for SSE) with a `[mcp_servers.NAME.headers]` table for `-H`; `disable`
    // writes `enabled = false` AND a top-level `disabled_mcp_servers = ["NAME"]` (a name in that list is left off whatever its table says, so the Library's give-again puts the entry back and takes the name out of it:
    // `library_mcp::off_list`, b4019); `remove` leaves the file as it was. So the file is the card's, the shape is the table of tables that Codex's file has
    // (`CodexToml`; the settings sheet's reader, `agent_sheet`, reads it as TOML), the headers are `headers` (`VendorSpec::mcp_headers_key`), and a server that the Library writes takes `enabled = true` as `grok mcp add` writes it
    // (`VendorSpec::mcp_entry_enabled`). A card that names its file is told on the Tools page by the sentence for a card with a file and no way in (`mcp_setup::apart`: `mcp_install` is false below), and the
    // Library, which gives servers to the agents of its own list (`library::Agent`), lists Grok for its servers and says why it gives it no skills (`no_skills_reason`).
    mcp_config_rel: Some("config.toml"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(super::McpConfigShape::CodexToml),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[".grok/config.toml"],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    // None: the guide names the folder (`08-skills.md`, see `CUSTOMIZE` above), and a folder here makes the Library give a skill to it as a symlink, which no page says Grok follows (it refuses one for a
    // plugin), makes the first screen's Continue link the Cursio skill there (`welcome/plan.rs`) and changes the agents that the docs name (`docs_tests/teaching_page_tests.rs` reads them from the cards).
    // Owed to one real run with a linked skill, and a decision after it; `grok_mcp_group_tests.rs` pins it (the Library gives Grok no skills and says why). The reason is what makes Grok an agent of the Library
    // (`library::Agent` takes a card that has a folder of skills or a reason for none): it is given servers there, and no skills.
    skills_subdir: None,
    no_skills_reason: Some("its guide names a folder of skills, but Cursio has not seen it follow a link into that folder"),
    parent_dir_marks_presence: false,
    // False, and `grok_real_hooks_tests.rs` holds it there. The hint is text that a `SessionStart` hook hands to the agent, and the guide's page of hooks makes `SessionStart` a passive event: only a
    // top-level `systemMessage` of its reply is read ("Passive Hooks"), and no page says that this reaches the model. A real `SessionStart` was SEEN (screen and ACP) and no reply was tried on it, so
    // nothing proves that the hint can be taken; it stays false until a real run shows a reply that does.
    can_take_session_start_hint: false,
    prompt_folders: &[],
    hooks: Some(&HOOKS),
    sessions: None,
    // The default holds for what the wire of the real run showed of a read: a read turn's `tool_call` `read_file` (no kind), its update of kind `read` titled ``Read `notes.txt` `` and the `completed` with no kind are read by
    // the default as one read that ends, with no ask (`acp/tests/grok_real_wire.rs`, from `acp_hooks.json`). A write, a shell command and a permission offer were not run, so the default's reading of THEIR words is not
    // proven for Grok (owed: one real turn that writes a file and one that runs a command). One thing is said in its own words (`GrokQuirks`, b5380): a tool of a server, which Grok calls through its `use_tool`.
    acp_quirks: &ACP_QUIRKS,
    // Its sessions are the ones it says it has when it is asked (`ASKED` above; `session/list` answered with one session on 1.0.89, SEEN): the Sessions panel lists them and a row goes back to one by `session.resume_words`.
    asked_sessions: Some(&ASKED),
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "no xAI icon is on this Mac (Grok Bot.app is another product): not sampled, and no colour is invented",
    },
    // The sheet above: Grok's own `config.toml` and the rule files of its Customize slice.
    settings_sheet: Some(&SHEET),
    // Grok: lime, a choice of this table (no xAI icon was sampled, see `mark`); columns that rise and fall. SEEN on 1.0.89: `session/new` lists the model alone (`configOptions` has just `model`), so a Thread of the
    // stand-in model drew no level at all. A model that reasons may list one: the help names `--reasoning-effort` (alias `--effort`) with no level, and the 1.0.41 capture (a third party's) had `reasoning_effort` with
    // four stops. No word is named for the top of its row (none is invented), and the slider is drawn from what an agent lists (`acp::tests::grok_dialect` pins that for the older shape,
    // `acp/tests/grok_real_wire.rs` the newer).
    effort_look: EffortLook {
        word: None,
        show: Show::Bars,
        handle: Handle::Disc,
    },
    // The words of its help (1.0.89, SEEN) and of the guide's pages of permissions and sandbox: `POWER` above.
    power: POWER,
    // Grok is published as the npm package `@xai-official/grok`: the ACP registry's entry runs `npx @xai-official/grok@1.0.89 agent stdio`, and that package
    // installed with npm gives the `grok` program (read on 2026-11-18). No page says that `grok update` takes its newest version from the same place, so
    // the row may name a version a little ahead of or behind the one that the line installs.
    update_feed: super::update_feed::Feed::Npm("@xai-official/grok"),
    // The command `grok update` is in Grok's CLI reference (docs.x.ai/build, the page of the CLI reference), as the agent's updater. Nothing was run: a real
    // `grok update` on a copy that npm installed is owed, for an updater may say that an npm copy is updated by npm.
    update_line: Some("grok update"),
    update_major: None,
    // None: the `session/new` of 1.0.89 lists no mode at all (SEEN: `modes` is absent), and that of 1.0.106 (2026-12-08) has no mode option either, only the model; its `sessionCapabilities` are `list`, `resume` and
    // `close`, so it has no fork. No read-only mode of its Thread is known and none could be made in a fork.
    side: super::side::NO_SIDE,
    // The answer of `grok agent stdio` 1.0.89 to `initialize` is recorded (SEEN on 2026-11-21, `acp/tests/grok_real_wire.rs`): `loadSession: true` and `close`, `list` and `resume` among its session capabilities. A real run of
    // 2026-12-09 (1.0.106) went back to the session of an earlier process by ACP's `session/load`: the old answer was told again and the next answer held the word that only the first turn had been given
    // (`traces/grok/grok_resume.jsonl`, read by `wake_traces_tests`).
    wake: super::wake::Wake::Load,
    // `Stdio` is the baseline of the protocol and what every card but one has. The real `initialize` of 1.0.89 lists `mcpCapabilities {http: true, sse: true}` (SEEN, `acp/tests/grok_real_wire.rs`), and no turn
    // that calls a tool of Cursio's own `--tools` server over `grok agent stdio` was run: whether Grok starts the program that a `session/new` names and talks to it is NOT seen, and owed to the
    // one who runs the real program.
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    // The ACP registry's entry for Grok runs the npm package `@xai-official/grok` through `npx`, and `npm install` of that package gave the `grok` program that every other
    // line of this card starts (it answered `initialize` in a private folder on 2026-11-18). No other line is on a page that was read, so no other is written: a curl line of
    // its own, if there is one, is not guessed. Nothing is said for Windows (`windows` below): the line is shown there as it is, and that it works there is not known.
    install: &[super::first_hour::InstallWay { label: "npm", line: "npm install -g @xai-official/grok", note: tr_const!("Grok needs Node.js.") }],
    // The enterprise page: `grok login` opens the browser (OIDC); `grok login --device-auth` is for a machine with no browser (ssh, a container) and has no place in this one
    // line; `XAI_API_KEY` or `model.api_key` in `~/.grok/config.toml` are other ways in, and `grok logout` ends one. A command that ends brings the first screen back by itself.
    sign_in: "grok login",
    known_bad: &[],
    // The one variable that a page names as a way in is `XAI_API_KEY` (the enterprise page, above). `GROK_API_KEY` stood here too and is on no page that was read: a person who had set it
    // was shown as signed in by a word that the program may not read, and the Agents page offered it as a way in (b2827).
    // THE QUESTION OF A FOLDER THAT IS NEW is not a field of this struct, so it is said here and held by `grok_trust_screen_tests.rs` (the screen of a first run is `fixtures/grok_trust_first.txt`): the first
    // run of a folder that Grok has not met asks, on its SCREEN, `Do you trust the contents of this directory?` with `Yes, proceed  y` and `No, quit  n` (SEEN, 1.0.89; the default is quit: Return on it ended the
    // program), and on a first run it comes AFTER the sign-in. Until it is answered the user's hooks are not read (`grok inspect --json`: `projectTrusted: false`, `hooks: []`), so a pane of a new folder shows no
    // `Working` and no `Done`. A Thread (`agent stdio`) is not asked. The answer is the PERSON's: Cursio sends no key for it, and the typing guard that holds a helper's message does not know this question
    // (`grok_trust_screen_tests.rs`, `known_gap_...`). What the standard sentence promises is true once the folder is trusted, and the sentence below says so in a clause (`grok_gives_tests.rs`).
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works, waits for you or asks, once its folder is trusted",
        // Grok has no status command (its reference lists `login` and `logout` only). Its authentication guide names the file where a login is kept, `~/.grok/auth.json`, which is only looked for,
        // never opened, and `XAI_API_KEY` is its other way in.
        signed_in: super::first_hour::SignedIn { files: &[".grok/auth.json"], vars: &["XAI_API_KEY"], ..super::first_hour::SignedIn::NOTHING },
        ..super::first_hour::FirstScreen::STANDARD
    },
    // `-m, --model <MODEL>` is an option of the TOP-LEVEL command: `grok agent stdio -m X` is an error (`unexpected argument '-m' found`, SEEN), so the flag goes on the line of a screen and never on a Thread's.
    terminal_model_flag: Some("--model"),
    // `grok --resume <id>` goes back to a session in its own screen: the help says `-r, --resume [<SESSION_ID_OR_TITLE>]  Resume a session by ID or title` and the sessions page that a conversation is saved under
    // `~/.grok/sessions/` the same for its screen, headless and ACP. SEEN in ONE run (one run is not a proof for every case): the id that a Thread's `session/new` gave (`01a1fd93-c43e-7283-a773-2a5935740b40`,
    // `acp_hooks.json`) is the id that the hooks of that session carried and the id that `session/list` listed afterwards (`acp_list_full.json`), so a Thread's id was a session id of Grok's own. SEEN in a real window
    // too (the check of 2026-11-21, `FACTS.md`, "IN A REAL WINDOW"): a Thread that had answered a turn went to the agent's own screen and the screen showed the same conversation, and back. The
    // line that window typed is not among the records, so that is not a pin of the words of `resume_words`; they are the help's. `-s/--session-id` makes a NEW session with a UUID and is never typed, and `-c/--continue`
    // takes the last one of the folder, which may not be the one of this Thread. `--fork-session` is named by the help WITH resuming (`When resuming, create a new session ID instead of reusing the original`) and by
    // the headless page (`With -r/-c, fork into a new session ID`; alone it is ignored with a warning), so the screen forks with the words below, as Claude Code's does. No fork was run: the id the fork gets, and
    // whether it shows in `session/list`, are owed.
    session: super::session_facts::SessionFacts {
        resume_words: &["grok", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::ResumeFlag(&["--resume", "{id}", "--fork-session"]),
        native_source: None,
        wire: "grok",
        in_a_thread: super::session_facts::InAThread::Never,
        in_another_folder: super::session_facts::InAnotherFolder::Unchecked,
        fork_at_a_message: false,
    },
    // False: the Tools page puts Cursio's own tools on the list of an agent whose card says how (`mcp_setup`), and for Grok that is not written: whether Grok starts the program that a server of its list names and
    // talks to it was not seen (`tools_door` above). The page says so in the sentence for a card with a file and no way in, and `grok mcp add` is the way in for a person.
    mcp_install: false,
    extension: None,
    hook_words: super::hook_words::HookWords { runs_hook_command: true, ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // False, and it stays false: the field is a spike (see its doc). The example of its headless page offers `terminal: true` among the client's capabilities, but no page says whether
    // Grok then runs its commands through the client's terminal or keeps its own: unknown: whether it uses the client's terminal. One real turn with a stand-in that offers it
    // would say, and only then may this change.
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // Grok's CLI reference lists the command `grok version` (alias `v`). SEEN on 1.0.89: `grok version` and `grok --version` both exit 0 and print the same line, `grok 1.0.89 (28be5bb1bf65) [stable]` (the help
    // lists `-v, --version` too). The read keeps the word the reference gives, which `version_args_tests.rs` pins, and takes the version out of that line (the build's hash has no dots: `grok_real_card_tests.rs`).
    // A line with no version in it is no version and no guess (`update_check::agents::look`). On a computer that Grok Build's updater has run on, `grok`, `cursor-agent` and `agent` are one program (the unified Grok CLI, whose line is
    // `grok 2.0.9 (a43f92cc35ed, public 1.0.100) [unified]`): this card and Cursor Agent's both run it and both read that line, and `vendors::cursor::kind::ProgramKind::of_line` is the one reader of what it means.
    version_args: Some(&["version"]),
    // The default: nothing seen is slower. SEEN: `initialize` answered in 0.3 s and `session/new` in 0.2 s (`acp_hooks.json`), and a window's switch to its screen drew the first frame 576 ms after (`switch-timeline.jsonl`
    // of the window check), all under the default (`chat_ui/window_tests/silent_start.rs` pins the seconds of every card).
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // The real help of 1.0.89 names `-m, --model <MODEL>  Model ID to use` (`terminal_model_flag` above), and the id was SEEN to be the Thread's own: a screen started with `-m glm-5.3-flash` drew `glm-5.3-flash` in
    // the border of its input box, and that is one of the ids that `session/new` lists as a model. So the model of a Thread goes on the line of its SCREEN (`grok --model ID --resume SESSION`). The level does not: the help
    // names `--reasoning-effort <EFFORT>` (alias `--effort`) and lists no level, and the `session/new` that was seen offers the model alone, so no word of a level is the card's (owed: the levels, from a run of a model that reasons).
    terminal_picks: super::terminal_picks::TerminalPicks { model: true, effort: None, typed: &[] },
    // No page says that a setting of Grok forces a level of thinking on every session; the pages that were read name only `model.api_key` and `model.env_key` under `[model]`.
    forced_effort: None,
    // The plan's table (section 4) did not check Grok on Windows: nothing is written.
    windows: super::windows::OnWindows::UNKNOWN,
    // Its session folder says the model (`summary.json`, and the `turn_started` lines of `events.jsonl`; SEEN on 1.0.89, 2026-12-04, `session_picks_newer`; the 2.x program keeps two small files under `agent-host/sessions/<id>/`,
    // which the same reader falls back to). The Thread of 1.0.89 has no mode to lay a permission state on; the Thread of the 2.x program lists `plan`, and its help (2.0.9) takes `--permission-mode plan`, so the screen
    // opens in the plan that the Thread was in (the Cursor card says the same of the same program, `cursor/kind.rs`).
    session_picks: super::session_picks::SessionPicks {
        record: Some(super::session_picks::Record::GrokSession),
        mode: Some(super::session_picks::ModeFlag { flag: "--permission-mode", words: &[("plan", "plan")], any_word: false }),
    },
    // No reader (build272): Grok keeps no list of what runs that a program which only looks can read.
    running: None,
    // None: the `session/new` of 1.0.89 lists no mode (SEEN: `modes` is absent and `configOptions` has the model alone), and the 1.0.41 capture (a third party's) listed none either. Its SCREEN has modes of its own
    // (`Shift+Tab:mode`, and the input box read `deepseek · auto-review` in a real window), and the permission mode of its hooks said `default`: none of those words reaches a Thread, so a mode is a quiet dot and
    // the table is empty (`--always-approve` is a flag of its start and not a mode: its row is in the power table). The 2.x program lists two (`session/new` of 2.0.9, read for the Cursor card): `default`, which
    // asks as it always does and so is no look of its own, and `plan`; naming them lets a Thread that goes back from Plan to `default` lose the Plan look instead of keeping it.
    mode_look: super::mode_look::ModeLook {
        modes: &[("default", super::mode_look::ModeKind::Other), ("plan", super::mode_look::ModeKind::Plan)],
        others: &[],
    },
    // No command of Grok CLI opens a second screen onto a session that runs (`screens.tsv` of build273).
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Grok CLI on it" },
    air: &[],
    // Grok's answer to `initialize` lists the models itself (`_meta.modelState`, SEEN with 1.0.89 and typed in `acp/tests/grok_real_wire.rs`: the same eight that its `session/new` gave), so they are read
    // from that answer and no session is made. Its `grok models` is not used: nothing that it printed was recorded.
    model_list: super::model_list::ModelList::Initialize,
    // The commands of Grok CLI's own screen, from the table of its docs page of commands (as a study saved it: the names and the aliases that sit beside them, in the page's order), but the ones that the
    // window answers first (`/new`, `/clear`, `/fork`, `/undo`, `/model`, `/effort`, `/plan`, `/btw`, ...) and the names of the common list (`chat_offer::TERMINAL_ONLY`: `/settings`, `/hooks`,
    // `/plugins`, `/resume`, `/theme`, ...). `/compact` is NOT one of them any more: the program says it has the command (its `available_commands_update` lists `compact`) and it runs when it is sent as a
    // prompt (the real run of 2026-12-11), so a typed `/compact` goes to the agent as words and the Thread says the compaction itself (`compaction_without_frames`). `/m` and `/t` are the short names of its
    // `/model` and `/theme` on its screen, which a Thread has neither of. The page is the docs and not
    // a run of the installed program (the names that its live `available_commands_update` gives are owed), so a name that its version lacks is a door to a screen that does not have it, which is quiet,
    // and a name that it says it has stays the agent's (`Talk::has`). `chat_offer::four_pages_tests` walks the page word by word. The nine at the end of the list (`auto-review`, `connectors`,
    // `create-workflow`, `density`, `queue`, `resume-claude`, `resume-codex`, `share`, `transcript`) are names of its table that the first reading of the page missed: they are on no list of the window
    // and not among what the program advertises over its protocol (`grok_read.jsonl`), so a typed one was words for the model and billed as a turn. `chat_offer::grok_antigravity_screen_tests` has each.
    screen_only: &[
        "dashboard", "agents-dashboard", "sessions", "context", "session-info", "info", "rewind", "copy", "export", "quit", "exit", "home", "welcome", "delete",
        "rename", "title", "m", "context-window", "always-approve", "auto", "multiline", "ml", "history", "compact-mode", "vim-mode", "edit-prompt", "minimal",
        "fullscreen", "full", "view-plan", "show-plan", "plan-view", "memory", "mem", "flush", "dream", "remember", "marketplace", "skills", "imagine", "imagine-video",
        "loop", "goal", "deep-research", "workflow", "workflows", "t", "feedback", "mcps", "terminal-setup", "terminal-check", "terminal-info", "release-notes",
        "changelog", "docs", "howto", "guides", "tutorial", "tour", "onboarding", "import-claude", "config-agents", "agents", "personas", "usage", "cost", "privacy",
        "preferences", "prefs", "timestamps", "find", "jump", "timeline", "expand", "auto-review", "connectors", "create-workflow", "density", "queue", "resume-claude",
        "resume-codex", "share", "transcript",
    ],
    // The page that Grok opened in the browser on 1.0.89 ended in a code to paste (the owner's words, 2026-11-21: «если бы я через туи был - норм. но в треде то где я вставлю»), and a Thread has no
    // place for it: `Sign in` with `grok.com` runs `grok login` at the terminal of the pane. On 1.0.106 that line is a device flow (SEEN, a real run of 2026-12-08, an empty home): it prints a link and
    // `Confirm this code in your browser: XXXX-XXXX` and waits for the page, so nothing is pasted; the code that the person confirms is printed at the terminal, which is where the route keeps it, and
    // the words that say it are `firstrun::code_words`. Its other way, `xai.api_key`, is a key of the person's own (`XAI_API_KEY` or the config file) and has no page, so it stays with the agent.
    sign_in_route: super::SignInRoute::AtTerminal(&["grok.com"]),
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // Grok's page of commands lists `/quit` and `/exit`, two names of the command that ends the program (`chat_offer::four_pages_tests` walks the page word by word); the card types the first.
    exit_line: Some("/quit"),
    delivery: super::delivery::Delivery::first_turn_and_nothing(
        "its SessionStart is a passive event and nothing shows that a reply reaches its model; Cursio has not seen it follow a link into a skills folder and does not install its tools",
    ),
    // Real screens and wires of Grok Build 1.0.89 (2026-12-04) and real runs of the Thread's cells on 1.0.106 (2026-12-09). The unified program that prints `grok 2.x [unified]` was read for its help and its
    // handshake only, so it stands above this range.
    tested_versions: Some(super::tested_versions::TestedVersions::between("1.0.89", "1.0.106")),
    profile_forms: None,
    restart_words: super::restart_words::GROK,
};

impl VendorHooks for GrokHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        grok(report)
    }

    /// Grok is the one that writes its keys in camel case: `hookEventName` and `sessionId` beside the keys of Claude Code's shape that it adds for the commands of Claude Code's settings
    /// (Claude Code writes `hook_event_name` and `session_id`, and no other agent's report says these two).
    fn report_marks(&self) -> &'static [&'static str] {
        &["hookEventName", "sessionId"]
    }

    fn folder(&self) -> PathBuf {
        grok_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let path = folder.join("hooks").join("cursio.json");
        let place = shown(&path);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match grok_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == GROK_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), GROK_EVENTS.len()),
        };
        (state, place)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        grok_command(verb, dry)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        grok_command_at(&folder.join("hooks").join("cursio.json"), verb, dry)
    }
}

/// What Grok is set to run: nothing at all outside a Cursio pane (kept by a test, see `RUN_CLAUDE`).
#[cfg(any(test, test_support))]
pub const RUN_GROK: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook grok"#;

/// The events of Grok that Cursio is told of: a session begins and ends, a
/// turn begins and ends (done, failed, or stopped by the user), a tool is done,
/// the user is asked, and a helper starts and stops.
pub const GROK_EVENTS: [&str; 10] = [
    "SessionStart",
    "UserPromptSubmit",
    "PostToolUse",
    "Notification",
    "Stop",
    "StopFailure",
    "StopCancelled",
    "SubagentStart",
    "SubagentStop",
    "SessionEnd",
];

/// How many seconds Grok lets one of Cursio's hooks take (it gives five, and
/// ten minutes to the ones that can hold a turn back).
pub const GROK_TIMEOUT: u64 = 5;

/// One of Cursio's hooks, as it stands in a file of Grok's `hooks` folder.
pub fn grok_hook() -> Value {
    json!({ "type": "command", "command": run_for("grok"), "timeout": GROK_TIMEOUT })
}

/// The file of Cursio's in Grok's `hooks` folder.
pub fn grok_settings() -> String {
    let hooks: Map<String, Value> = GROK_EVENTS
        .into_iter()
        .map(|event| (event.to_string(), json!([{ "hooks": [grok_hook()] }])))
        .collect();
    pretty_json(&json!({ "hooks": hooks }))
}

/// An event named the way Grok names it (`user_prompt_submit`) in Claude
/// Code's words (`UserPromptSubmit`).
fn pascal(snake: &str) -> String {
    snake
        .split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
        })
        .collect()
}

/// What Grok's hooks are told: the events of Claude Code, by its names, and
/// the fields in camelCase, with the tools it has of its own. What happens in a
/// helper's session carries the kind of helper it is (`subagentType`).
pub fn grok(report: &Value) -> Verdict {
    let event = text(report, "hook_event_name")
        .map(str::to_string)
        .or_else(|| text(report, "hookEventName").map(pascal));
    let Some(event) = event else {
        return Verdict::Nothing;
    };
    let helper = first_text(report, &["subagentType", "subagent_type"]);
    let said = first_text(report, &["lastAssistantMessage", "last_assistant_message"]).map(str::to_string);
    let tool = || {
        first_text(report, &["toolName", "tool_name"]).and_then(|tool| {
            other_step(tool, report.get("toolInput").or_else(|| report.get("tool_input")).unwrap_or(&Value::Null))
        })
    };
    // What a helper is known by, wherever it is told of: its kind, when it has
    // no number of its own.
    let note = |done: bool, activity: Option<String>| SubagentNote {
        id: first_text(report, &["subagentId", "agentId"]).or(helper).unwrap_or("helper").to_string(),
        name: helper.map(str::to_string),
        task: None,
        activity,
        done,
    };
    let helper_says = |note: SubagentNote| Verdict::Say(Told { subagent: Some(note), ..Told::default() });
    match event.as_str() {
        "UserPromptSubmit" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            let step = tool().filter(|_| event != "PreToolUse");
            if helper.is_some() {
                Verdict::Say(Told {
                    state: Some(AgentState::Working),
                    subagent: Some(note(false, step)),
                    ..Told::default()
                })
            } else {
                Verdict::Say(Told { state: Some(AgentState::Working), activity: step, ..Told::default() })
            }
        }
        "SubagentStart" => helper_says(note(false, None)),
        "SubagentStop" | "SubagentEnd" => helper_says(note(true, said)),
        // Only what waits for the user is told of: `idle_prompt` and
        // `task_complete` come after a turn is over, which `Stop` said.
        "Notification" => {
            let kind = first_text(report, &["notificationType", "notification_type", "type"]).unwrap_or("");
            if ["permission", "approval", "question", "input", "elicit"].iter().any(|word| kind.contains(word)) {
                Verdict::state(AgentState::Waiting, first_text(report, &["message", "body", "title"]).map(str::to_string))
            } else {
                Verdict::Nothing
            }
        }
        // `Stop` is told once more as the session ends, with another reason.
        "Stop" => match (helper, text(report, "reason")) {
            (Some(_), _) => helper_says(note(true, said)),
            (None, Some(reason)) if reason != "end_turn" => Verdict::Nothing,
            (None, _) => Verdict::state(AgentState::Done, said),
        },
        "StopFailure" => Verdict::state(
            AgentState::Error,
            first_text(report, &["errorDetails", "error_details"])
                .map(str::to_string)
                .or(said)
                .or_else(|| text(report, "error").map(str::to_string)),
        ),
        "StopCancelled" if helper.is_none() => Verdict::state(
            AgentState::Done,
            Some(
                match text(report, "reason") {
                    Some("permission_rejected") => "A tool was declined",
                    Some("max_turns") => "Reached its turn limit",
                    Some("no_progress") => "Gave up: no progress",
                    Some("user_interrupt" | "permission_cancelled") => "Interrupted",
                    _ => "Stopped",
                }
                .to_string(),
            ),
        ),
        // Grok's own words for the start: `new` for a fresh session (one from `/new` or `/clear` too) and `load` for a saved one that is opened again (the guide; `new` was SEEN on the
        // screen and over ACP). Claude Code's `startup`, `resume`, `clear` and `compact` are never said by Grok (the guide) and compaction fires no `SessionStart`: another word is no new
        // session and is left alone.
        "SessionStart" => match text(report, "source") {
            Some("new" | "load") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" if helper.is_none() => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// Where Grok keeps its things.
pub fn grok_folder() -> PathBuf {
    agent_folder("GROK_HOME", ".grok")
}

/// Cursio's own file among the hooks of Grok, which reads every file of its
/// `hooks` folder: what is there of other people's is never touched.
pub fn grok_path() -> PathBuf {
    grok_folder().join("hooks").join("cursio.json")
}

pub fn grok_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add(text, "grok", &GROK_EVENTS, &grok_hook())
}

pub fn grok_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "grok")
}

pub fn grok_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "grok", &GROK_EVENTS)
}

/// The same for Grok, whose file for Cursio is Cursio's own: when what is in it
/// is gone, so is the file.
pub fn grok_command(verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    grok_command_at(&grok_path(), verb, dry)
}

pub fn grok_command_at(path: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    let told = json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "grok", &GROK_EVENTS.len(), grok_has),
        |text| grok_add(text).map(|done| done.map(|(text, _)| text)),
        |text| grok_remove(text).map(|done| done.map(|(text, _)| text)),
    );
    // The file is read once more here, for every verb: a pipe or a device in its place is not waited for (`os_fs::read_their_text`), as the commands above have told.
    let empty = crate::os_fs::read_their_text(path).is_ok_and(|text| parse_json(Some(&text)).is_ok_and(|settings| settings.is_empty()));
    if verb == "uninstall" && !dry && told.1.is_none() && empty {
        let _ = std::fs::remove_file(path);
    }
    told
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-grok-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn grok_works_waits_is_done_failed_or_stopped() {
        let said = |report: Value| grok(&report);
        let event = |snake: &str, pascal: &str, more: Value| {
            let mut report = json!({"hookEventName": snake, "hook_event_name": pascal, "sessionId": "s", "cwd": "/w"});
            for (key, value) in more.as_object().unwrap() {
                report[key] = value.clone();
            }
            report
        };
        assert_eq!(
            said(event("user_prompt_submit", "UserPromptSubmit", json!({"prompt": "fix it"}))),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix it".into()), ..Told::default() })
        );
        assert_eq!(
            said(event("post_tool_use", "PostToolUse", json!({"toolName": "run_terminal_command", "toolInput": {"command": "npm test"}}))),
            working_at("Ran npm test")
        );
        assert_eq!(
            said(event("post_tool_use", "PostToolUse", json!({"toolName": "search_replace", "toolInput": {"file_path": "/a/x.rs"}}))),
            working_at("Edited x.rs")
        );
        assert_eq!(
            said(event("notification", "Notification", json!({"notificationType": "permission_prompt", "message": "Run rm?"}))),
            state(AgentState::Waiting, Some("Run rm?"))
        );
        // A reminder after the turn is over is not news.
        for kind in ["idle_prompt", "task_complete"] {
            assert_eq!(said(event("notification", "Notification", json!({"notificationType": kind}))), Verdict::Nothing, "{kind}");
        }
        assert_eq!(
            said(event("stop", "Stop", json!({"reason": "end_turn", "lastAssistantMessage": "All done."}))),
            state(AgentState::Done, Some("All done."))
        );
        assert_eq!(said(event("stop", "Stop", json!({}))), state(AgentState::Done, None));
        // The Stop that comes as the session ends is not a turn that ended.
        assert_eq!(said(event("stop", "Stop", json!({"reason": "shutdown"}))), Verdict::Nothing);
        assert_eq!(
            said(event("stop_failure", "StopFailure", json!({"error": "rate_limit", "errorDetails": "Too many requests"}))),
            state(AgentState::Error, Some("Too many requests"))
        );
        assert_eq!(said(event("stop_failure", "StopFailure", json!({"error": "unknown"}))), state(AgentState::Error, Some("unknown")));
        for (reason, said_of_it) in [
            ("user_interrupt", "Interrupted"),
            ("permission_rejected", "A tool was declined"),
            ("max_turns", "Reached its turn limit"),
            ("something_new", "Stopped"),
        ] {
            assert_eq!(
                said(event("stop_cancelled", "StopCancelled", json!({"reason": reason}))),
                state(AgentState::Done, Some(said_of_it)),
                "{reason}"
            );
        }
        // Mended to the new fact (pack_grok_real_look_card_m): Grok's word for a session that begins is `new` (SEEN on the screen and over ACP), not Claude Code's `startup`, which it never says.
        assert_eq!(said(event("session_start", "SessionStart", json!({"source": "new"}))), Verdict::Clear);
        assert_eq!(said(event("session_start", "SessionStart", json!({"source": "startup"}))), Verdict::Nothing);
        assert_eq!(said(event("session_end", "SessionEnd", json!({}))), Verdict::Clear);
        // Told by its own name for the event only, it is the same.
        assert_eq!(
            said(json!({"hookEventName": "user_prompt_submit", "prompt": "go"})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("go".into()), ..Told::default() })
        );
        assert_eq!(said(json!({"hookEventName": "pre_compact"})), Verdict::Nothing);
    }

    #[test]
    fn grok_tells_of_its_helpers_and_not_as_if_they_were_it() {
        let said = |report: Value| grok(&report);
        let (Verdict::Say(started), Verdict::Say(step), Verdict::Say(ended)) = (
            said(json!({"hook_event_name": "SubagentStart", "subagentType": "explore"})),
            said(json!({"hook_event_name": "PostToolUse", "subagentType": "explore", "toolName": "read_file", "toolInput": {"path": "/a/b.rs"}})),
            said(json!({"hook_event_name": "SubagentStop", "subagentType": "explore", "lastAssistantMessage": "Found it"})),
        ) else {
            panic!()
        };
        assert_eq!(started.state, None, "a helper starting leaves the agent as it was");
        assert_eq!(step.state, Some(AgentState::Working), "a step of a helper says the agent is at work");
        assert_eq!(step.activity, None, "but it is the helper's step, not the agent's");
        assert_eq!(step.subagent.as_ref().and_then(|note| note.activity.as_deref()), Some("Read b.rs"));
        assert_eq!(ended.state, None);
        let ended = ended.subagent.unwrap();
        assert!(ended.done);
        assert_eq!(ended.id, started.subagent.unwrap().id);
        // What a helper's session ends with is not the end of the agent's turn.
        assert!(matches!(
            said(json!({"hook_event_name": "Stop", "subagentType": "explore", "lastAssistantMessage": "x"})),
            Verdict::Say(Told { state: None, subagent: Some(_), .. })
        ));
        assert_eq!(said(json!({"hook_event_name": "SessionEnd", "subagentType": "explore"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "StopCancelled", "subagentType": "explore", "reason": "user_interrupt"})), Verdict::Nothing);
    }

    #[test]
    fn grok_names_the_events_in_its_own_way() {
        assert_eq!(pascal("user_prompt_submit"), "UserPromptSubmit");
        assert_eq!(pascal("stop"), "Stop");
        assert_eq!(pascal("StopFailure"), "StopFailure");
        assert_eq!(pascal(""), "");
    }

    #[test]
    fn grok_has_a_file_of_cursios_own() {
        let (text, added) = grok_add(None).unwrap().unwrap();
        assert_eq!(added, GROK_EVENTS);
        assert_eq!(grok_has(Some(&text)).unwrap().len(), GROK_EVENTS.len());
        assert!(grok_add(Some(&text)).unwrap().is_none());
        let (gone, _) = grok_remove(Some(&text)).unwrap().unwrap();
        assert!(parse_json(Some(&gone)).unwrap().is_empty());
    }

    #[test]
    fn grok_keeps_the_file_when_it_has_hooks_that_are_not_cursios() {
        let dir = folder("grokmine");
        let path = dir.join("cursio.json");
        std::fs::write(&path, r#"{"hooks": {"PreToolUse": [{"hooks": [{"type": "command", "command": "./mine.sh"}]}]}}"#).unwrap();
        assert!(grok_command_at(&path, "install", false).1.is_none());
        assert!(grok_command_at(&path, "uninstall", false).1.is_none());
        let kept = std::fs::read_to_string(&path).unwrap();
        assert!(kept.contains("mine.sh") && !kept.contains("CURSIO_BIN"), "{kept}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
