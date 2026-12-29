//! What the rows of the tools say beyond their titles, as data and not as pictures: the verb and the object of a title, the paths, the
//! hits of a search, the page of a fetch, the server of a tool, the lines that a read began and ended at, the tree that the calls of
//! child agents make (`Tree`), and the plan that is pinned over the field (`Strip`). The window (`chat_ui`, `chat_ui/rich`) sets them.
//! Everything is a function of the items of the conversation, so that it is tried without a window.

use crate::acp::{Detail, StepStatus};
use crate::chat::{Item, Tool, ToolState};
use crate::deed_voice::{self, Which};
use std::collections::HashMap;

/// The kind that says a call starts a child agent (see `acp::child`); the model that says what agents do names it too.
pub use crate::activity::{Looks, SLASH, SUBAGENT, WEB_SEARCH, web_query};

// ---- what a command printed ------------------------------------------------------------------------------------------

/// What a line of output says without the escapes of the terminal that was to show it: colours, cursor moves and titles are not
/// words (a person reads the words, and a card that kept the escapes would show their bytes), and what a progress bar wrote before
/// a carriage return was written over by what follows it. The sequences are found by the one grammar that the other places that clean a
/// stranger's text read by too (`escapes`): a cut-off one never takes the words after it.
pub fn strip_ansi(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for c in crate::escapes::without_escapes(text).chars() {
        match c {
            '\t' => plain.push('\t'),
            c if c.is_control() && c != '\r' => {}
            c => plain.push(c),
        }
    }
    // A line that was written over: what it comes to is what follows the last return that has something after it.
    match plain.trim_end_matches('\r').rsplit('\r').next() {
        Some(last) if plain.contains('\r') => last.to_string(),
        _ => plain.trim_end_matches('\r').to_string(),
    }
}

/// The one line that stands for what a call printed when that was bytes and not text (b1812): the program that `cat /bin/ls` sends to the screen, a picture, an archive.
/// A card that showed those lines showed boxes and a line of replacement marks that nobody can read. What a call printed is bytes when a NUL is in it (no text has one), or
/// when more than a quarter of its characters are control marks or replacement marks (U+FFFD, what a reader makes of bytes that are no text); the escapes of a terminal are
/// no marks, so a line in colours is text, and a tab, a break and a return are no marks either. The words say how big it was, in the bytes of the lines that the Thread holds
/// of it (a long output is held in part, so for one it is the least that it was); the lines themselves stay in the call, so what a copy takes of the card is as it came.
/// None for any call that printed text, and for one that printed nothing. This reads the lines as they came, never after `strip_ansi`, which takes the control marks away.
pub fn binary_words(lines: &[Detail]) -> Option<String> {
    let (mut chars, mut marks, mut bytes, mut seen, mut nul) = (0usize, 0usize, 0usize, 0usize, false);
    for line in lines {
        let Detail::Output(text) = line else { continue };
        seen += 1;
        bytes += text.len();
        for c in crate::escapes::without_escapes(text).chars() {
            chars += 1;
            match c {
                '\0' => {
                    nul = true;
                    marks += 1;
                }
                '\u{fffd}' => marks += 1,
                '\t' | '\n' | '\r' => {}
                c if c.is_control() => marks += 1,
                _ => {}
            }
        }
    }
    if seen == 0 || (!nul && marks * 4 <= chars) {
        return None;
    }
    // The breaks between the lines are bytes of it too.
    bytes += seen - 1;
    Some(tr_n!(bytes, "binary output, {shown} byte", "binary output, {shown} bytes", shown = crate::diff::thousands(bytes)))
}

/// The printed lines of the details, without the escapes of the terminal, and the notes that stand for lines that were left out:
/// how many were left out, in all.
pub fn printed(details: &[Detail]) -> (Vec<String>, usize) {
    let mut left = 0;
    let lines = details
        .iter()
        .filter_map(|detail| match detail {
            Detail::Output(text) => Some(strip_ansi(text)),
            Detail::Left(count) | Detail::More(count) => {
                left += count;
                None
            }
            _ => None,
        })
        .collect();
    (lines, left)
}

// ---- what a title says ---------------------------------------------------------------------------------------------

/// A title as a verb and what it was done to: `Read` and `src/main.rs`. The verb is of the kind of the call and of how it is going
/// (`Running` while it does, `Ran` when it did, `Run` when it was stopped before it did), except when an `execute` call's title is a
/// human description that already begins with its own capitalised verb (`Reading opencode's latest full answer`), which keeps that verb,
/// and when it is a command that only looks (`cat`, `ls`, `rg` ...): that is said as the read, the listing or the search it is (`said`).
pub fn words(tool: &Tool, state: ToolState) -> (String, String) {
    let row = said(tool, state);
    (row.verb, row.object)
}

/// What a row of a call says of it: the verb and the object (`words`), whether the call is a command that only looks and how, and the command
/// as the agent worded it where the row says it in other words (the shell round it, the folder before it, or what it looks at), so that the card
/// of the row can keep it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub verb: String,
    pub object: String,
    pub looks: Option<Looks>,
    pub raw: Option<String>,
}

/// The verb of a command that only looks, as that of the read, the search or the listing of a tool of the agent's own: `Reading` while it goes,
/// `Read` when it did.
fn looking_verb(looks: Looks, state: ToolState) -> &'static str {
    match (looks, state) {
        (Looks::Read, ToolState::Running) => tr!("Reading"),
        (Looks::List, ToolState::Running) => tr!("Listing"),
        (Looks::Search, ToolState::Running) => tr!("Searching"),
        (Looks::Read, _) => tr!("Read"),
        (Looks::List, ToolState::Stopped) => tr!("List"),
        (Looks::List, _) => tr!("Listed"),
        (Looks::Search, ToolState::Stopped) => tr!("Search"),
        (Looks::Search, _) => tr!("Searched"),
    }
}

/// The verb of a command that goes on and has no verb of its own in its title.
const RUNNING: &str = tr_const!("Running");

/// The words that a title of a command may begin with, which are its verb and not part of the command (`Run`, `bash`, `$`).
const COMMAND_VERBS: &[&str] = &["run", "running", "ran", "bash", "shell", "execute", "terminal", "$"];

/// The verb of a command whose title has none of its own: `Running` while it goes, `Stopped` where the person's Stop ended it and `Ran` where it ended. The plain `Run` that the other kinds use
/// for a call that did not happen (`Edit`, `Search`) is not said of a command: beside the commands that ran it read as one that had finished, and nothing in its row said it was stopped.
fn command_verb(state: ToolState) -> &'static str {
    match state {
        ToolState::Running => tr!(RUNNING),
        ToolState::Stopped => tr!("Stopped"),
        ToolState::Done | ToolState::Failed => tr!("Ran"),
    }
}

/// The verb of a call of a tool of a server, the one of a command (Cursor's line has the same verbs for both: `Ran search_issues in github`): `Running` while it goes, `Stopped` where it was stopped,
/// `Ran` where it ended and `Run attempted` where it did not come to anything. The tool comes first and the server after it, joined by `server_call_joint`; the row draws the three as boxes
/// (`chat_ui::rich::by_server`) and the live line says them as one text (`step_words`), so both ask here and cannot word the call apart.
pub fn server_call_verb(state: ToolState) -> &'static str {
    match state {
        ToolState::Failed => tr!("Run attempted"),
        _ => command_verb(state),
    }
}

/// What the verb of a row says in place of its own when the call failed, as Cursor says it: `Read attempted` of a read that did not come to anything, and so for an edit, a search, a fetch, a
/// delete, a move, a search of the web and a call of a tool. A call that failed and was told it had `Searched`, `Fetched` or `Deleted` said what was not so. Nothing is said of a command that
/// failed (it ran, and its code is in its box), of a call of the agent's own that has words for what it does (`Started a worker`), or of a call that was stopped or that went well. The one table
/// that the row and the line of the call both ask (`said`, `chat_ui::rich::frame_with`), so that none of them can say it in other words.
pub fn attempted_words(kind: &str, state: ToolState) -> Option<&'static str> {
    if state != ToolState::Failed {
        return None;
    }
    match kind {
        "read" => Some(tr!("Read attempted")),
        "edit" | "write" => Some(tr!("Edit attempted")),
        "search" => Some(tr!("Search attempted")),
        "fetch" => Some(tr!("Fetch attempted")),
        "delete" => Some(tr!("Delete attempted")),
        "move" => Some(tr!("Move attempted")),
        WEB_SEARCH => Some(tr!("Search the web attempted")),
        "call" => Some(tr!(CALL_ATTEMPTED)),
        // A call of computer use is worded as what it is (`USED_COMPUTER`), and the one that failed is not told it was used: the row of it (`chat_ui::rich::server_row`) asks for this kind.
        "computer" => Some(tr!(COMPUTER_ATTEMPTED)),
        _ => None,
    }
}

/// The verb of a call of a tool that did not come to anything, whether the agent worded the call as a call (`call`) or the row is the one of a tool of a server whose name is all it has.
const CALL_ATTEMPTED: &str = tr_const!("Call attempted");

/// The verb of a call of computer use that did not come to anything.
const COMPUTER_ATTEMPTED: &str = tr_const!("Computer use attempted");

/// The word between the tool and the server of a call of a tool of a server: `search_issues in github`.
pub fn server_call_joint() -> &'static str {
    tr!("in")
}

/// The calls that an agent names by a tool of its own, and that the Thread says as what they do (`call_by_its_name`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    StartWorker,
    ReadTodos,
    CheckWorkers,
    StopWorker,
    ReadTranscript,
    ListResources,
    ReadResource,
    WriteToShell,
    /// A prompt to the agent in a pane: `agent_prompt` of Cursio's own server.
    TellWorker,
}

/// The names that the agents give these calls, read without their case, their underscores and their spaces (`agent_stop`, `AgentStop` and `agent stop` are one name). Read in the agents' own
/// tool lists: Codex's `list_agents`, `close_agent`, `stop_agent`, `list_mcp_resources`, `read_mcp_resource` and `write_stdin` (its tool specs), Claude Code's `ListMcpResourcesTool` and
/// `ReadMcpResourceTool` (its tools reference), omp's `agent_start`, and `todo_read` of the older Claude Code (the dialect's own list). No agent's list names a tool that reads a transcript or the
/// todos in so many words: those two names are the plain ones that Cursor's own table calls them by (`readAgentTranscriptToolCall`, `readTodosToolCall`), kept in case one comes.
const NAMED_CALLS: &[(Named, &[&str])] = &[
    (Named::StartWorker, deed_voice::START_NAMES),
    (Named::ReadTodos, &["readtodos", "readtodo", "todoread", "gettodos"]),
    (Named::CheckWorkers, deed_voice::LIST_NAMES),
    (Named::StopWorker, deed_voice::STOP_NAMES),
    (Named::ReadTranscript, &["readtranscript", "gettranscript", "agenttranscript", "readagenttranscript"]),
    (Named::ListResources, &["listmcpresources", "listresources", "listmcpresourcestool"]),
    (Named::ReadResource, &["readmcpresource", "readresource", "readmcpresourcetool"]),
    (Named::WriteToShell, &["writestdin", "writetoshell", "writeshell", "shellwrite"]),
    (Named::TellWorker, deed_voice::TELL_NAMES),
];

/// What a named call says, by the state it is in: `Starting a worker` while it goes, `Started a worker` when it did (and when it did not: the row marks that in its own way, in the red of a
/// failed call, as it does for `Ran`), `Start a worker` when it was stopped before it did. A call that ends in the same words whatever came of it (`Read todos`) says them once.
fn named_words(call: Named, state: ToolState) -> &'static str {
    use ToolState::{Done, Failed, Running, Stopped};
    match (call, state) {
        (Named::StartWorker, state) => Which::Start.words(state),
        (Named::ReadTodos, Running) => tr!("Reading todos"),
        (Named::ReadTodos, Stopped | Done | Failed) => tr!("Read todos"),
        (Named::CheckWorkers, state) => Which::List.words(state),
        (Named::StopWorker, state) => Which::Stop.words(state),
        (Named::ReadTranscript, Running) => tr!("Reading transcript"),
        (Named::ReadTranscript, Stopped | Done | Failed) => tr!("Read transcript"),
        (Named::ListResources, Running) => tr!("Listing resources"),
        (Named::ListResources, Stopped) => tr!("List resources"),
        (Named::ListResources, Done | Failed) => tr!("Listed resources"),
        (Named::ReadResource, Running) => tr!("Reading resource"),
        (Named::ReadResource, Stopped | Done | Failed) => tr!("Read resource"),
        (Named::WriteToShell, Running) => tr!("Writing to shell"),
        (Named::WriteToShell, Stopped) => tr!("Write to shell"),
        (Named::WriteToShell, Done | Failed) => tr!("Wrote to shell"),
        (Named::TellWorker, state) => Which::Tell.words(state),
    }
}

/// Which of the calls that start, tell, stop or list agents a tool of Cursio's own server is (`agent_start`, `agent_prompt`, `agent_stop`, `agent_list` of the server that Cursio gives a
/// Thread), by the way agents word a tool of a server (`mcp__cursio__agent_start`, `Tool: cursio/agent_start`). A tool of another server that has the same name is its server's, and none.
fn own_deed(title: &str) -> Option<Named> {
    Which::of_title(title).map(|which| match which {
        Which::Start => Named::StartWorker,
        Which::Tell => Named::TellWorker,
        Which::Stop => Named::StopWorker,
        Which::List => Named::CheckWorkers,
    })
}

/// The verb and the object of the row of a call of one of Cursio's own tools that start, tell, stop or list agents, said as the deed that it is (`Started` `a worker`) in the words that the calls
/// of other agents that are named by a tool of their own say (`named_words`), and no name of a tool or of a server. A call that failed says that it was attempted, in the words of the deed
/// (`Attempted to start a worker`): `Started a worker` would say what was not so, and the names of a tool and a server (`Run attempted agent_start in cursio`) are what a person has no word for.
pub fn deed_words(title: &str, state: ToolState) -> Option<(&'static str, &'static str)> {
    let call = own_deed(title)?;
    let words = if state == ToolState::Failed { attempted_deed(call) } else { named_words(call, state) };
    Some(words.split_once(' ').unwrap_or((words, "")))
}

/// Whether a tool is one of the calls that `deed_words` says as a deed (`agent_start`, `agent_prompt`, `agent_stop` and `agent_list` of Cursio's own server).
pub fn is_deed(title: &str) -> bool {
    own_deed(title).is_some()
}

/// What a deed says when the call did not come to anything: the attempt, and what was tried. The one verb is the first word, as the verbs of the other deeds are.
fn attempted_deed(call: Named) -> &'static str {
    match call {
        Named::StartWorker => tr!("Attempted to start a worker"),
        Named::TellWorker => tr!("Attempted to tell a worker"),
        Named::StopWorker => tr!("Attempted to stop a worker"),
        Named::CheckWorkers => tr!("Attempted to check workers"),
        other => named_words(other, ToolState::Failed),
    }
}

/// What a call of one of those tools says of the agent: who it is for (`who`: the name that it was started with, or the pane that it was told or stopped by), the number of the pane
/// where that is known, so that the window can open it, and the first words of the work that it was given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deed {
    pub who: Option<String>,
    pub pane: Option<u32>,
    pub work: Option<String>,
}

/// What a call said of the agent it is for, from the line of what it was given (`given_for`) and, for a start, the number of the pane that it printed. Nothing for a call that is none of the tools above.
pub fn deed_of(tool: &Tool) -> Deed {
    let given = |key: &str| tool.args.as_deref().and_then(|args| given_for(args, key));
    let Some(which) = Which::of_title(&tool.title) else { return Deed::default() };
    let who = deed_voice::who_given(which, given);
    // A name is the agent's own and says no number: only a number opens its pane.
    let numbered = who.as_deref().and_then(|pane| pane.parse().ok());
    match which {
        Which::Start => Deed { who, pane: printed_pane(&tool.details), work: given("prompt") },
        Which::Tell => Deed { pane: numbered, who, work: given("prompt") },
        Which::Stop => Deed { pane: numbered, who, work: None },
        Which::List => Deed::default(),
    }
}

/// The pane that a start made, from what it printed. A start says the pane's number alone on its first line; a start that waits and that the door held (`mcp::hold::PRINTED_SO_FAR`) says its own
/// words first and the number after the line that tells what it had printed, so the number is read there too. Any other line that is only digits is no pane of the call's.
fn printed_pane(details: &[Detail]) -> Option<u32> {
    let mut lines = details.iter().filter_map(|detail| match detail {
        Detail::Output(line) => Some(line.trim()),
        _ => None,
    });
    let first = lines.next()?;
    let number = if first == crate::mcp::hold::PRINTED_SO_FAR {
        lines.next()?
    } else if first.chars().all(|c| c.is_ascii_digit()) {
        first
    } else {
        lines.skip_while(|line| *line != crate::mcp::hold::PRINTED_SO_FAR).nth(1)?
    };
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

/// What the line that tells what a call was given says for a key (`deed_voice::given_for`, which the hooks of a Terminal agent read the same call by).
pub use crate::deed_voice::{given_for, who_words};

/// Which named call a tool is, if its title is no more than the name of one (omp's write to the device `xd://agent_start`: the title is `agent_start`, and what the call is for is beside it).
/// The kind is `other`, that of a tool that nothing is known of; the writer to the input of a shell is the one name that the dialect puts with the commands (`execute`), and it is a
/// named call there too, while any other command that happens to carry one of these names is a command and is said as its command.
fn named_call(tool: &Tool) -> Option<Named> {
    if !matches!(tool.kind.as_str(), "other" | "execute") {
        return None;
    }
    let name: String = tool.title.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    let (call, _) = NAMED_CALLS.iter().find(|(_, names)| names.contains(&name.as_str()))?;
    (tool.kind == "other" || *call == Named::WriteToShell).then_some(*call)
}

/// Whether the row of a call is said by the table (`call_by_its_name`): what it says is words and never a line of a shell, even where the call is an `execute` (the writer to a shell's input).
pub fn is_named_call(tool: &Tool) -> bool {
    named_call(tool).is_some()
}

/// A call that the agent names by a tool of its own, and whose title is no more than that name, is said as what it does, in words of our own (`named_words`): the verb of the call and what
/// it was done to, in the words of the window (a helper that a Manager starts is a worker). The name is read without its case, its underscores and its spaces. A call of any other name
/// keeps the words it had (`Calling something_else`), and so does one of another kind.
fn call_by_its_name(tool: &Tool, state: ToolState) -> Option<Said> {
    let words = named_words(named_call(tool)?, state);
    let (verb, object) = words.split_once(' ').unwrap_or((words, ""));
    Some(Said { verb: verb.to_string(), object: object.to_string(), looks: None, raw: None })
}

/// The verbs that a call of a tool of the agent's own may begin with, which the row says in its own word (`Called`) and keeps out of what it names.
const CALL_WORDS: &[&str] = &["call", "calling", "called"];

/// The same, where the title is the agent's `Run` and the name of its tool (`run_named`).
const CALL_OR_RUN_WORDS: &[&str] = &["call", "calling", "called", "run"];

/// The name of the tool that a title of a call of the kind `other` words as `Run NAME` and nothing more: Antigravity titles each call of a tool of its own so (SEEN on 1.5.14, `Run schedule`),
/// and the same words are the question that asks leave for the call (`Run schedule?`), which stays as the agent said it. The row names the tool once: `Called schedule`, not `Run schedule`
/// or `Called Run schedule`. That agent tells no input in words for such a call (`args` is none), so the title alone says it is a call of a tool. A title with more words after `Run` says
/// what the call does (`Run the tests`), and is left as it came.
fn run_named(title: &str) -> Option<&str> {
    let (verb, name) = title.trim().split_once(char::is_whitespace)?;
    let name = name.trim();
    (verb.eq_ignore_ascii_case("run") && !name.is_empty() && !name.contains(char::is_whitespace)).then_some(name)
}

/// `words`, and what else the row of the call is told (`Said`).
pub fn said(tool: &Tool, state: ToolState) -> Said {
    if let Some(row) = call_by_its_name(tool, state) {
        return row;
    }
    let going = state == ToolState::Running;
    let title = tool.title.trim();
    let given = given_command(tool);
    let (verbs, now, then): (&[&str], &str, &str) = match tool.kind.as_str() {
        "execute" => (COMMAND_VERBS, tr!(RUNNING), command_verb(state)),
        "read" => (&["read", "reading", "view", "open", "cat"], tr!("Reading"), tr!("Read")),
        "edit" | "write" => {
            let wrote = tool.kind == "write"
                || first_word(title).is_some_and(|word| matches!(word.as_str(), "write" | "writing" | "wrote" | "create" | "creating" | "created"));
            (
                &["edit", "editing", "edited", "write", "writing", "wrote", "create", "creating", "created", "update", "updating", "modify", "patch", "apply"],
                if wrote { tr!("Writing") } else { tr!("Editing") },
                match (wrote, state == ToolState::Stopped) {
                    (true, true) => tr!("Write"),
                    (true, false) => tr!("Wrote"),
                    (false, true) => tr!("Edit"),
                    (false, false) => tr!("Edited"),
                },
            )
        }
        "delete" => (&["delete", "deleting", "remove", "removing", "rm"], tr!("Deleting"), tr!("Deleted")),
        "move" => (&["move", "moving", "rename", "renaming", "mv"], tr!("Moving"), tr!("Moved")),
        "search" => (&["grep", "glob", "search", "searching", "searched", "find", "list", "ls", "websearch"], tr!("Searching"), if state == ToolState::Stopped { tr!("Search") } else { tr!("Searched") }),
        "fetch" => (&["fetch", "fetching", "fetched", "webfetch", "web"], tr!("Fetching"), if state == ToolState::Stopped { tr!("Fetch") } else { tr!("Fetched") }),
        // The query is the whole of the title unless the title is worded round it: `web_query` reads that, so no word of it is the verb.
        WEB_SEARCH => (
            &[],
            tr!("Searching the web"),
            if state == ToolState::Stopped { tr!("Search the web") } else { tr!("Searched the web") },
        ),
        "call" => (CALL_WORDS, tr!("Calling"), tr!("Called")),
        "other"
            if first_word(title).is_some_and(|word| matches!(word.as_str(), "call" | "calling" | "called"))
                || (server_of(title).is_none()
                    && (tool.args.is_some() || run_named(title).is_some() || (!title.is_empty() && !title.contains(char::is_whitespace)))) =>
        {
            let verbs = if run_named(title).is_some() { CALL_OR_RUN_WORDS } else { CALL_WORDS };
            (verbs, tr!("Calling"), if state == ToolState::Failed { tr!(CALL_ATTEMPTED) } else { tr!("Called") })
        }
        _ => (&[], "", ""),
    };
    // A call that did not come to anything says so (`attempted_words`) and not the word of one that did.
    let then = attempted_words(&tool.kind, state).unwrap_or(then);
    let object = match first_word(title) {
        Some(word) if verbs.contains(&word.as_str()) => title[title.find(char::is_whitespace).unwrap_or(title.len())..].trim(),
        _ if tool.kind == "execute" => {
            if let Some((lead, rest)) = own_leading_verb(title) {
                return Said { verb: lead.to_string(), object: rest.to_string(), looks: None, raw: given.map(str::to_string) };
            }
            title
        }
        _ => title,
    };
    // What a command is is its words, which the agent may put in quotes of its own, without the shell round it and the folder before it.
    let worded = if tool.kind == "execute" { crate::activity::command_words(object) } else { object };
    let worded = if worded.is_empty() { title } else { worded };
    // The command as it was worded, when the row says it in other words, and a command of several lines that is at work whatever the row says: its card follows the
    // line that is being written (`chat_ui::command_follow`), where the row has only the first line and an ellipsis.
    let written = crate::activity::without_wrapping_ticks(object.trim()).trim();
    let several = going && written.lines().filter(|line| !line.trim().is_empty()).nth(1).is_some();
    let raw = (tool.kind == "execute" && !written.is_empty() && (written != worded || several)).then(|| written.to_string());
    // Where the title is no command line the command is the one that the agent gave beside it.
    let raw = given.map(str::to_string).or(raw);
    let object = worded;
    // A command that only looks is said as what it looks at, as the read, the listing or the search of a tool of the agent's own is; one that
    // did not go well is said as the command that ran.
    if tool.kind == "execute"
        && state != ToolState::Failed
        && !crate::activity::went_badly(tool)
        && let Some((looks, object)) = crate::activity::inspection(object)
    {
        let raw = given.map(str::to_string).or_else(|| Some(written.to_string()).filter(|written| !written.is_empty()));
        return Said { verb: looking_verb(looks, state).to_string(), object, looks: Some(looks), raw };
    }
    // What a search was for is its pattern and its places, not the flags and the quotes of the command line that Claude Code words it as, and the
    // query of a search of the web is in quotes once.
    let object = match tool.kind.as_str() {
        "search" => crate::activity::search_words(object),
        WEB_SEARCH => web_query(object),
        _ => object.to_string(),
    };
    Said { verb: if going { now } else { then }.to_string(), object, looks: None, raw }
}

/// What the live line says of a call that goes on, where `said` has no words for it and the line said the raw name of the tool in the place of a verb
/// (`mcp__github__search_issues`, `AskUserQuestion`, `Approve Plan` cut at its first word): the verb that Cursor's line gives the same step, as its table of what a
/// step is called has it (`Asking questions`, `Switching mode`, `Waiting`, `Messaging agent`, `Fetching page`...). The kind of the call and the name that the agent
/// gave the tool decide it, with the case, the underscores and the spaces of the name put aside (`AskUserQuestion`, `ask_user_question` and `Ask user question` are one
/// name). None for a call that has words already, and for a name that is not in the table: the line then says what the row says (`words`). `said` is the Thread's rows
/// and is not asked again here, so no row says anything new.
pub fn step_words(tool: &Tool) -> Option<String> {
    if tool.state != ToolState::Running || tool.parent.is_some() {
        return None;
    }
    let title = tool.title.trim();
    // The name without its case, its underscores and its spaces.
    let key = || -> String { title.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    match tool.kind.as_str() {
        "switch_mode" => return Some(tr!("Switching mode").to_string()),
        // A fetch whose title says nothing of the page (only the name of the tool) is the fetch of a page, as Cursor says it.
        "fetch" => return matches!(key().as_str(), "fetch" | "fetching" | "fetched" | "webfetch").then(|| tr!("Fetching page").to_string()),
        // What Codex's adapter says of a helper that it was told to talk to (`Interact with subagent Ada`) is a message to it.
        SUBAGENT => {
            let (crate::acp::Stage::Interacted, name) = crate::acp::stage_of(title)? else { return None };
            return Some(format!("{} {name}", tr!("Messaging agent")));
        }
        "other" | "think" | "call" | "" => {}
        _ => return None,
    }
    // The tool of a server: the row says `Ran`, the tool and `in` the server (`server_call_verb`), and so does the line, as `Running search_issues in github` in the place of the whole name as a
    // verb; Cursio's own question tool is a question put to the person, and a tool of computer use is computer use, as the row says them.
    if let Some((server, name)) = server_of(title) {
        if server == crate::mcp_setup::NAME && name == crate::mcp::ask::NAME {
            return Some(tr!("Asking questions").to_string());
        }
        // Computer use is what the step IS (Cursor's line says `Using computer`), as the row says it, and not the names of a server and a tool.
        if computer_use(title) {
            return Some(tr!(USING_COMPUTER).to_string());
        }
        // A call that starts, tells, stops or lists agents is said as the deed it is and who it is for, as every place that says what an agent does says it (`deed_voice`).
        if let Some(call) = deed_voice::Call::of_tool(tool) {
            return Some(call.said(tool.state));
        }
        return Some(format!("{} {name} {} {server}", server_call_verb(tool.state), server_call_joint()));
    }
    // By the name that each agent gives the tool (the table of them is in `chat_ui::tests::live_line_says`): Claude Code's `TodoWrite`, `TaskCreate`, `AskUserQuestion`,
    // `EnterPlanMode`, `ExitPlanMode` and `SendMessage`; Codex's `update_plan`, `request_user_input`, `sendInput` and `wait` (its calls of a child); OpenCode's `todowrite`,
    // `question`, `plan_enter` and `plan_exit`; omp's `todo_write`, `ask` and `await`; and the `Update todos` that Codex, Cursor Agent, OpenCode and pi word alike.
    let verb = match key().as_str() {
        "todowrite" | "updatetodos" | "updateplan" | "taskcreate" | "taskupdate" => updating_todos(),
        "askuserquestion" | "requestuserinput" | "question" | "ask" => tr!("Asking questions"),
        "enterplanmode" | "planenter" => tr!("Planning"),
        "exitplanmode" | "planexit" => tr!("Switching mode"),
        "wait" | "await" | "waitagent" => tr!("Waiting"),
        "sendinput" | "sendmessage" => tr!("Messaging agent"),
        _ => return None,
    };
    Some(verb.to_string())
}

/// Cursor's word for the step in which the agent updates its list of to-dos: `step_words` says it for a call that is an item, and the live line for one that the log keeps
/// out of the items (`ChatLog::updating_todos`), so that the two cannot word it apart.
pub fn updating_todos() -> &'static str {
    tr!("Updating todos")
}

/// The programs whose command line says what they run and nothing of what that does: a script or a piece of text that they are given. A program is known by its name without
/// the digits and dots of its version (`python3.12` is `python`). The tools that have a word of their own for each job (`bun test`, `deno task build`) are not here: they say it.
const RUN_A_SCRIPT: &[&str] = &["python", "pypy", "node", "nodejs", "ruby", "perl", "php", "lua", "bash", "sh", "zsh", "fish", "pwsh", "powershell"];

/// Whether the command line of a command, as the line over the field would say it (`Said::object`), says too much or too little to be the words of a step: more than the
/// characters of a line (`activity::LINE`) or more than one line of them, one that is a path, one that is a program that runs a script or text it is given (`python3 x.py`,
/// `bash run.sh`, `node -e '...'`), and one with nothing in it. A short command that says what it does (`cargo build`, `git status`, `npm test`) is not, and is said as it is.
pub fn says_little_or_much(command: &str) -> bool {
    let command = command.trim();
    // The length is asked first and stops at the first character past a line, so that a command of a megabyte costs no more to ask than one of a line, and only a command
    // that is a line or less is looked at for a break.
    if command.is_empty() || command.chars().nth(crate::activity::LINE).is_some() || command.contains('\n') {
        return true;
    }
    let program = command.split_whitespace().next().unwrap_or("");
    crate::os_paths::looks_like_a_path(program) || runs_a_script(program)
}

/// Whether the program of a command (a word with no separator in it) is one of `RUN_A_SCRIPT`. Windows runs a program by its ending and reads the letters of its name in either case, so there
/// `python3.12.exe` and `PowerShell` are `python` and `powershell`; a Unix reads the name as it is.
fn runs_a_script(program: &str) -> bool {
    #[cfg(windows)]
    let program = std::path::Path::new(program).file_stem().and_then(|stem| stem.to_str()).unwrap_or(program);
    let name = program.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == '.');
    RUN_A_SCRIPT.iter().any(|runner| if cfg!(windows) { runner.eq_ignore_ascii_case(name) } else { *runner == name })
}

/// What the live line says of a command that goes on, where the agent said what it is for (`Tool::purpose`, b2311) and the command line says too little or too much
/// (`says_little_or_much`): `Running` and the agent's words (`Running Count the lines of the Rust files`), the way that Cursor's line says it. None for a call that is no
/// command, one that is not at work, one that a helper runs, a command that is said as what it looks at (`Listing src`: its object says what it does) or as the verb of its own
/// title (`Checking git status`), a command that says what it does in a line, and where the agent said nothing; the line then says what `said` says. The row of the command
/// says the agent's words whenever it has them (`purposed`), and the line is quiet while that row is in sight, so these words are the line's where the row is not.
pub fn described_words(tool: &Tool, purpose: Option<&str>) -> Option<String> {
    if tool.kind != "execute" || tool.state != ToolState::Running || tool.parent.is_some() {
        return None;
    }
    let purpose = purpose?.trim();
    if purpose.is_empty() {
        return None;
    }
    let row = said(tool, ToolState::Running);
    if row.looks.is_some() || row.verb != tr!(RUNNING) || !says_little_or_much(&row.object) {
        return None;
    }
    Some(format!("{} {}", row.verb, purpose_words(purpose)))
}

/// The agent's words for what a command is for, as the row of the command says them after its verb (`Ran` and these), read the way Cursor's row reads a description: a leading `Run` is
/// cut, since the verb of the row says it already (`Ran Run the tests` is not a thing to read), and the first letter is a capital, so that the words of a row stand alike whether the agent
/// began its sentence with one or not. Nothing else is changed and nothing is added: the words are the agent's own.
pub fn purpose_words(purpose: &str) -> String {
    let purpose = purpose.trim();
    let rest = match purpose.split_once(char::is_whitespace) {
        Some((first, rest)) if first.eq_ignore_ascii_case("run") && !rest.trim().is_empty() => rest.trim(),
        _ => purpose,
    };
    let mut chars = rest.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => first.to_uppercase().chain(chars).collect(),
        _ => rest.to_string(),
    }
}

/// The command of a call of the `execute` kind as the agent worded it: the command it gave beside its title where the title is no command line (`given_command`), and else the
/// title without the verb that may stand before it (`Run`, `bash`, `$`) and without the backticks that an adapter puts round it. Empty where the title says no command, only the
/// name of the tool (`Terminal`) or words of the agent's own (`Checking git status`).
pub fn written(tool: &Tool) -> &str {
    given_command(tool).unwrap_or_else(|| command_of_title(tool))
}

/// The command that a call of the `execute` kind was given beside a title that is no command line (`Tool::args`): omp words a call of its shell by what it is for
/// (`Running deploy`, `Checking the build`) and says the command itself apart, so the card that the row opens to holds that line. None for a call of another kind, for one of a tool
/// of a server (what it was given is no command line), for a title that says the very command already (`Run ls -la`, backticks, `Bash:`), and for a call given none or only space.
fn given_command(tool: &Tool) -> Option<&str> {
    if tool.kind != "execute" || server_of(tool.title.trim()).is_some() {
        return None;
    }
    let given = crate::activity::without_wrapping_ticks(tool.args.as_deref()?.trim()).trim();
    (!given.is_empty() && given != command_of_title(tool)).then_some(given)
}

/// The command that the title of a call of the `execute` kind says: the title without the verb that may stand before it (`Run`, `bash`, `$`) and without the backticks that an
/// adapter puts round it. Empty where the title says no command, only the name of the tool (`Terminal`) or words of the agent's own (`Checking git status`).
fn command_of_title(tool: &Tool) -> &str {
    let title = tool.title.trim();
    // The order of `said`: a verb of a command (`Run`, `Bash:`) is taken off first, and only a title that does not begin with one can be words with a verb of their own.
    let command = match first_word(title) {
        Some(word) if COMMAND_VERBS.contains(&word.as_str()) => title[title.find(char::is_whitespace).unwrap_or(title.len())..].trim(),
        _ if own_leading_verb(title).is_some() => return "",
        _ => title,
    };
    crate::activity::without_wrapping_ticks(command.trim()).trim()
}

/// What the row of a command says where the agent said what it is for (`Tool::purpose`): the verb of a command (`Running`, `Ran`, `Run`) and the agent's words (`purpose_words`) in the place of
/// the command line, which the card that the row opens holds, whole, as its first line (`Said::raw`). The agent's own words win over what a command that only looks would say
/// (`Listing src`), for they are about this very call; the Thread groups such a call by what `said` says of it, as it always did. None for a call that is no command and where the
/// agent said nothing or only space: the row then says what `said` says.
pub fn purposed(tool: &Tool, state: ToolState) -> Option<Said> {
    if tool.kind != "execute" {
        return None;
    }
    let purpose = tool.purpose.as_deref()?.trim();
    if purpose.is_empty() {
        return None;
    }
    let command = written(tool);
    Some(Said { verb: command_verb(state).to_string(), object: purpose_words(purpose), looks: None, raw: Some(command.to_string()).filter(|command| !command.is_empty()) })
}

/// When an `execute` tool's title is a natural-language description that already begins with a capitalised verb or
/// participle (`Reading opencode's latest full answer`, `Checking git status`), split that leading word out as the row's
/// verb so we do not prepend `Running` or `Ran` in front of it.
fn own_leading_verb(title: &str) -> Option<(&str, &str)> {
    if title.starts_with(['`', '$', '/', '.', '~']) {
        return None;
    }
    let at = title.find(char::is_whitespace)?;
    let lead = title[..at].trim_end_matches(':');
    let rest = title[at..].trim();
    if lead.len() < 2 || rest.is_empty() {
        return None;
    }
    let mut chars = lead.chars();
    let is_title_case = chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_lowercase());
    if !is_title_case || rest.starts_with(['-', '|', '>', '<', '&', ';']) {
        return None;
    }
    Some((lead, rest))
}

/// The first word of a title in lower case, without the punctuation that may follow it.
fn first_word(title: &str) -> Option<String> {
    title.split_whitespace().next().map(|word| word.trim_end_matches(':').to_lowercase())
}

/// Strips any leading shell/execute verb (`Run`, `Running`, `Ran`, `Bash`, `Shell`, `Execute`, `Terminal`, `$`) and surrounding backticks.
pub fn clean_shell(text: &str) -> &str {
    let text = text.trim();
    let rest = match first_word(text).as_deref() {
        Some("run" | "running" | "ran" | "bash" | "shell" | "execute" | "terminal" | "$") => {
            text[text.find(char::is_whitespace).unwrap_or(text.len())..].trim()
        }
        _ => text,
    };
    let rest = crate::activity::without_wrapping_ticks(rest).trim();
    if rest.is_empty() { text } else { rest }
}

/// A path as the folder it is in, with its last slash (or, where the system reads one so, its last backslash), and the name of the file: the folder is said quietly and the name is not.
pub fn split_path(path: &str) -> (&str, &str) {
    let path = path.trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
    match path.rfind(crate::os_paths::separators()) {
        Some(at) if at + 1 < path.len() => (&path[..=at], &path[at + 1..]),
        _ => ("", path),
    }
}

// ---- reading, searching, fetching, calling tools of servers --------------------------------------------------------------------------

/// The number that a tool put before a line of a file it printed (`cat -n`: `  12\t`, `12\u{2192}`).
fn number_of(line: &str) -> Option<usize> {
    let digits = line.trim_start_matches(' ');
    let count = digits.bytes().take_while(u8::is_ascii_digit).count();
    match digits[count..].chars().next() {
        Some('\t' | '\u{2192}') if count > 0 => digits[..count].parse().ok(),
        _ => None,
    }
}

/// The lines of a file that a read printed, from the number of the first to that of the last, when the tool numbered them.
pub fn range(lines: &[String]) -> Option<(usize, usize)> {
    let first = lines.iter().find_map(|line| number_of(line))?;
    let last = lines.iter().rev().find_map(|line| number_of(line))?;
    (first <= last).then_some((first, last))
}

/// A place in a file that a search found: the path, and the line when the tool said it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub path: String,
    pub line: Option<usize>,
}

/// The places that a search found among what it printed, and the lines that were not places (what it says of itself: `No matches`).
/// A place is `path:line:text`, `path:line` or a path of its own on a line; a line of words is not one.
pub fn hits(lines: &[String]) -> (Vec<Hit>, Vec<String>) {
    let (mut found, mut others) = (Vec::new(), Vec::new());
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match hit_of(line) {
            Some(hit) => found.push(hit),
            None => others.push(line.to_string()),
        }
    }
    (found, others)
}

fn hit_of(line: &str) -> Option<Hit> {
    // A path has a folder in it or a name that ends in an extension; a word that ends a sentence is not one.
    let pathy = |path: &str| {
        !path.is_empty()
            && path.len() < 300
            && !path.contains(char::is_whitespace)
            && (crate::os_paths::looks_like_a_path(path) || path.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && (1..=8).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric())))
    };
    // The colon after the letter of a drive (`C:\proj\a.rs:12:text`, as a search on Windows prints a place) is no colon of a line.
    if let Some(colon) = crate::os_paths::position_colon(line) {
        let (path, rest) = (&line[..colon], &line[colon + 1..]);
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if pathy(path) && digits > 0 && rest[digits..].chars().next().is_none_or(|next| next == ':') {
            return Some(Hit { path: path.to_string(), line: rest[..digits].parse().ok() });
        }
    }
    pathy(line).then(|| Hit { path: line.to_string(), line: None })
}

/// A place that a search of the web found: what it is called (nothing where the tool did not say) and its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebHit {
    pub title: String,
    pub url: String,
}

/// The most places of a search of the web that are read, and the longest line that is read for them: what a search finds is a dozen, and a print
/// of more is not a list that a person reads.
const MOST_WEB_HITS: usize = 200;
const LONGEST_LINKS: usize = 262_144;
/// How many letters of the name of a place are kept: it is drawn in one line, and a name of a megabyte is not one that a person reads.
const LONGEST_TITLE: usize = 300;

/// Whether `text` is an address that a search of the web may have found: `http` or `https`, no white space, and not longer than a link is.
fn is_web_address(text: &str) -> bool {
    (text.starts_with("https://") || text.starts_with("http://")) && text.len() <= 2048 && !text.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// The places that a search of the web found, from what it printed. Claude Code prints `Links: [{"title":"...","url":"..."}, ...]` in one line;
/// other agents list a link on each line, as `[title](address)` (after a bullet or a number, perhaps) or as the address alone. A place has an address
/// with a scheme or it is none, and each address is one place, the first time it is told.
pub fn web_hits(lines: &[String]) -> Vec<WebHit> {
    let mut found: Vec<WebHit> = Vec::new();
    let add = |found: &mut Vec<WebHit>, title: &str, url: &str| {
        if found.len() < MOST_WEB_HITS && is_web_address(url) && !found.iter().any(|hit| hit.url == url) {
            let said = title.split_whitespace().take(LONGEST_TITLE).collect::<Vec<_>>().join(" ");
            found.push(WebHit { title: crate::graphemes::head(&said, LONGEST_TITLE).to_string(), url: url.to_string() });
        }
    };
    for line in lines {
        if found.len() >= MOST_WEB_HITS {
            break;
        }
        let line = line.trim();
        if let Some(json) = line.strip_prefix("Links:").filter(|json| json.len() <= LONGEST_LINKS)
            && let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json.trim())
        {
            for item in items.iter().take(MOST_WEB_HITS) {
                let text = |key: &str| item.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_string();
                add(&mut found, &text("title"), &text("url"));
            }
            continue;
        }
        let item = line.trim_start_matches(['-', '*', '\u{2022}']).trim_start();
        let item = item.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix(['.', ')']).map_or(item, str::trim_start);
        if let Some(rest) = item.strip_prefix('[')
            && let Some((title, address)) = rest.split_once("](")
            && let Some(url) = address.strip_suffix(')')
        {
            add(&mut found, title, url.trim());
        } else {
            add(&mut found, "", item);
        }
    }
    found
}

/// The page that a fetch was of: where, in words that are quick to read, and what it is called when what it printed says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub url: String,
    pub host: String,
    pub path: String,
    pub title: Option<String>,
    /// How the server answered, when what the tool printed says it.
    pub status: Option<u16>,
}

/// The page of a fetch: the address in its title (only `http` and `https` are addresses that are opened), and, among the lines that it
/// printed, its title (`<title>`, a first heading, a `Title:` line) and the status (`HTTP/1.1 200 OK`, `Status: 404`).
pub fn page(title: &str, lines: &[String]) -> Option<Page> {
    let word = title.split_whitespace().find(|word| word.contains("://"))?;
    let url = word.trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | '(' | ')' | '<' | '>' | ',' | '.' | ';'));
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = match rest.find(['/', '?', '#']) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    let host = host.rsplit('@').next().unwrap_or(host);
    if host.is_empty() {
        return None;
    }
    let mut name = None;
    let mut status = None;
    for line in lines.iter().take(40) {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if status.is_none() {
            let code = lower
                .strip_prefix("http/")
                .and_then(|rest| rest.split_whitespace().nth(1))
                .or_else(|| lower.strip_prefix("status:").or_else(|| lower.strip_prefix("status code:")).map(str::trim));
            status = code.and_then(|code| code.split_whitespace().next()).and_then(|code| code.parse::<u16>().ok()).filter(|code| (100..600).contains(code));
        }
        if name.is_none() {
            let found = if let (Some(open), Some(close)) = (lower.find("<title>"), lower.find("</title>")) {
                line.get(open + 7..close)
            } else if let Some(heading) = line.strip_prefix("# ") {
                Some(heading)
            } else {
                lower.strip_prefix("title:").map(|_| line[6..].trim())
            };
            name = found.map(str::trim).filter(|found| !found.is_empty()).map(|found| crate::graphemes::head(found, 120).to_string());
        }
    }
    Some(Page { url: url.to_string(), host: host.to_string(), path: path.to_string(), title: name, status })
}

/// How much text a card holds, in the units of a size: `812 B`, `12 KB`, `1.4 MB` (`figures::size_words`: every size of the window is said by it).
pub use crate::figures::size_words;

/// The server and the tool of a call of a tool of a server, as agents word it: `mcp__github__search_issues` (Claude Code, omp),
/// `Tool: github/search_issues` (Codex).
pub fn server_of(title: &str) -> Option<(String, String)> {
    server_and_tool(title).map(|(server, tool)| (server.to_string(), tool.to_string()))
}

/// `server_of` without copying the two names, which stand in `title` as they were said: for a reader that asks it of every call of a long Thread.
pub fn server_and_tool(title: &str) -> Option<(&str, &str)> {
    if let Some(rest) = title.trim().strip_prefix("mcp__") {
        let (server, tool) = rest.split_once("__")?;
        return (!server.is_empty() && !tool.is_empty()).then_some((server, tool));
    }
    let rest = title.trim().strip_prefix("Tool: ")?;
    let (server, tool) = rest.split_once('/')?;
    (!server.is_empty() && !tool.is_empty()).then(|| (server.trim(), tool.trim()))
}

/// Whether the title of a call names Cursio's own question tool (the tool `ask_user_question` of the server `cursio`), in the ways that agents word
/// the name of a tool of a server: the two that `server_of` reads, and the one name that Cursor Agent puts in the title of the permission it asks
/// before it calls an MCP tool, the server and the tool joined by a colon, a hyphen, a dot or a slash (`cursio: ask_user_question`). It is a
/// NAME and no proof of whose server it is, so the card uses it to say the call in plain words and never to answer for the person, who is still asked.
pub fn is_own_question_tool(title: &str) -> bool {
    let (server, tool) = (crate::mcp_setup::NAME, crate::mcp::ask::NAME);
    let title = title.trim().trim_end_matches(['?', '.']).trim();
    if let Some((named, called)) = server_of(title) {
        return named == server && called == tool;
    }
    let title = title.strip_prefix("MCP:").or_else(|| title.strip_prefix("Tool:")).map_or(title, str::trim);
    let Some(after) = title.strip_prefix(server).map(str::trim_start).and_then(|rest| rest.strip_prefix([':', '-', '.', '/'])) else {
        return false;
    };
    after.trim() == tool
}

// ---- computer use ---------------------------------------------------------------------------------------------------------

/// What the row of a call of computer use says while the call goes on and when it is gone, and what the line over the field says of it going on (Cursor's words for the step).
pub const USING_COMPUTER: &str = tr_const!("Using computer");
pub const USED_COMPUTER: &str = tr_const!("Used computer");
/// What a picture that such a call carries is, in the card of its row: what the agent saw, and the same with `(full)` where the call named no window, app, region or zoom.
pub const SCREENSHOT: &str = tr_const!("Computer use screenshot");
pub const SCREENSHOT_FULL: &str = tr_const!("Computer use screenshot (full)");

/// Whether a call is of computer use: a tool by which the agent sees a screen or drives one. Cursio's own tools of the screen (`screen_click`, `screen_screenshot`... of the server that
/// Cursio gives a Thread) are, every tool of a server that is called `computer-use`, and the tool that computer use is called by on a server of its own (`computer`, `computer_use`,
/// `ComputerUse`, `computer_20250124`). A name is read without its case, its underscores and its dashes, and the date of a version is no part of it. A tool of another server that only
/// begins like that (`computers`, `computer_list`) is not, and neither is a name that is no tool of a server.
pub fn computer_use(title: &str) -> bool {
    let Some((server, name)) = server_of(title) else { return false };
    if server == crate::mcp_setup::NAME {
        return name.starts_with("screen_");
    }
    plain(&server) == "computeruse" || is_the_computer(&name)
}

/// A name without its case, its underscores, its dashes and its spaces.
fn plain(words: &str) -> String {
    words.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether the name of a tool is that of the computer itself (`computer`, `computer_use`, `ComputerUse`, `computer_20250124`), a tool whose name says nothing of what a call of it does:
/// that is what it was given (`action: left_click`). The row of such a call has no name to say after its verb.
pub fn is_the_computer(name: &str) -> bool {
    plain(name).strip_prefix("computer").is_some_and(|rest| rest.strip_prefix("use").unwrap_or(rest).chars().all(|c| c.is_ascii_digit()))
}

/// The value of one key in the line of what a call was given (`args_of`: `x: 412, y: 220, window: 12`).
pub fn arg_of<'a>(args: &'a str, key: &str) -> Option<&'a str> {
    args.split(", ").find_map(|part| part.strip_prefix(key)?.strip_prefix(": "))
}

/// Where a call of computer use left the pointer, where it was given a place: the `x` and `y` of a click, a move or a scroll, the `to_x` and `to_y` where it dragged (the pointer is
/// where it let go). In whole points, as the screen tools say them; none where the call was given one number or none, or numbers that are not.
pub fn pointer_of(args: &str) -> Option<(i64, i64)> {
    let number = |key: &str| arg_of(args, key)?.trim().parse::<f64>().ok().filter(|number| number.is_finite()).map(|number| number.round() as i64);
    let at = |x: &str, y: &str| Some((number(x)?, number(y)?));
    at("to_x", "to_y").or_else(|| at("x", "y"))
}

/// What the picture that a call of computer use carries is, from what the call was given: `SCREENSHOT`, and `SCREENSHOT_FULL` where no window, app, region or zoom was named.
pub fn screenshot_caption(args: Option<&str>) -> &'static str {
    let named = args.is_some_and(|args| ["window", "app", "region", "zoom"].iter().any(|key| arg_of(args, key).is_some()));
    if named { tr!(SCREENSHOT) } else { tr!(SCREENSHOT_FULL) }
}

/// Where the pointer was, in words.
pub fn position_words((x, y): (i64, i64)) -> String {
    tr_f!("Cursor position {x}, {y}", x = x, y = y)
}

// ---- the tree of child agents ---------------------------------------------------------------------------------------------

/// How the calls of the conversation belong to each other: a call of a child agent is a step of the call that began the child, which
/// is shown with it and not among the others. It is by the turn: an agent may number its calls again in the next turn.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    /// For each item, the item it is a step of.
    parent: Vec<Option<usize>>,
    /// The steps of each item that has some, in the order that they came.
    steps: HashMap<usize, Vec<usize>>,
    /// For each item, whether the turn it is of is over: a call that is at work in a turn that is over is not.
    over: Vec<bool>,
}

/// How many levels of calls are shown inside each other: what is deeper is shown flat, in the last.
pub const DEPTH: usize = 3;

impl crate::chat::ChatLog {
    /// The tree of the calls as a window reads it: what goes on after the turn that began it (`going_on`) is at work, though a footer stands after it. It stands here, with the window's
    /// own reading of the log, so that the file of the engine says nothing of the window.
    pub fn tree(&self) -> Tree {
        let mut tree = Tree::of(&self.items);
        tree.carry(&self.items, &self.going_on);
        tree
    }
}

impl Tree {
    pub fn of(items: &[Item]) -> Tree {
        let mut tree = Tree { parent: vec![None; items.len()], steps: HashMap::new(), over: vec![false; items.len()] };
        // The calls that start a child agent, by turn and id.
        let mut starts: HashMap<(usize, &str), usize> = HashMap::new();
        // The latest of them by id alone, for the words of a helper that are told after a turn went on (the card of an earlier turn that is read late).
        let mut cards: HashMap<&str, usize> = HashMap::new();
        let mut turn_of = vec![0usize; items.len()];
        let mut turn = 0;
        for (at, item) in items.iter().enumerate() {
            turn_of[at] = turn;
            match item {
                Item::User { queued: false, .. } => turn = at + 1,
                Item::Tool(tool) if starts_child(tool) => {
                    starts.insert((turn, tool.id.as_str()), at);
                    cards.insert(tool.id.as_str(), at);
                }
                _ => {}
            }
        }
        // A step is of the call that began the child, wherever it is in the turn: the call may have been told of after its steps.
        for (at, item) in items.iter().enumerate() {
            let Item::Tool(tool) = item else { continue };
            let Some(parent) = tool
                .parent
                .as_deref()
                .and_then(|id| starts.get(&(turn_of[at], id)).or_else(|| cards.get(id).filter(|_| is_words(&tool.kind))))
                .copied()
            else {
                continue;
            };
            if parent != at {
                tree.parent[at] = Some(parent);
            }
        }
        pair_stages(items, 0, &mut tree.parent);
        // Calls that are steps of each other round and round are of no call: they are shown, where they are, one by one.
        for at in 0..items.len() {
            let (mut up, mut hops) = (tree.parent[at], 0);
            while let Some(parent) = up {
                hops += 1;
                if parent == at || hops > 32 {
                    tree.parent[at] = None;
                    break;
                }
                up = tree.parent[parent];
            }
        }
        for (at, parent) in tree.parent.iter().enumerate() {
            if let Some(parent) = parent {
                tree.steps.entry(*parent).or_default().push(at);
            }
        }
        let mut closed = false;
        for (at, item) in items.iter().enumerate().rev() {
            tree.over[at] = closed;
            match item {
                Item::Footer { .. } => closed = true,
                Item::User { queued: false, .. } => closed = false,
                _ => {}
            }
        }
        tree
    }

    /// Rebuilds the tree from `from` onward when earlier turns are unchanged.
    /// `from` must be the start of a turn (e.g. a non-queued `Item::User` or `0`).
    /// Built for the tests alone: a Thread hands over the tree it had (`of_from_taking`).
    #[cfg(any(test, test_support))]
    pub fn of_from(items: &[Item], from: usize, prev: &Tree) -> Tree {
        Self::of_from_taking(items, from, prev.clone())
    }

    /// `of_from` for a caller that has no more use for the tree it hands over: what stands before `from` is kept where it stands and not copied, so that one more item of a Thread
    /// costs the turn it is in and not every item that came before it (a word that streams into the last answer of a Thread of ten thousand rows copied them all).
    pub fn of_from_taking(items: &[Item], from: usize, prev: Tree) -> Tree {
        if from == 0 || from > prev.parent.len() || from > items.len() {
            return Self::of(items);
        }
        let Tree { mut parent, mut steps, mut over } = prev;
        parent.truncate(from);
        parent.resize(items.len(), None);
        over.truncate(from);
        over.resize(items.len(), false);
        // The steps of the turns before `from` are as they were; those of the turn from `from` on are found again below.
        steps.retain(|&call, list| {
            list.retain(|&step| step < from);
            call < from && !list.is_empty()
        });
        let mut tree = Tree { parent, steps, over };
        let mut starts: HashMap<(usize, &str), usize> = HashMap::new();
        let mut turn_of = vec![0usize; items.len() - from];
        let mut turn = from;
        for (offset, item) in items[from..].iter().enumerate() {
            let at = from + offset;
            if matches!(item, Item::User { queued: false, .. }) {
                turn = at + 1;
            }
            turn_of[offset] = turn;
            if let Item::Tool(tool) = item
                && starts_child(tool)
            {
                starts.insert((turn, tool.id.as_str()), at);
            }
        }
        // The cards of the turns before `from`, by id: made once, and only when the words of a helper are told after a turn went on.
        let mut before: Option<HashMap<&str, usize>> = None;
        for (offset, item) in items[from..].iter().enumerate() {
            let at = from + offset;
            let Item::Tool(tool) = item else { continue };
            let Some(id) = tool.parent.as_deref() else { continue };
            let parent = match starts.get(&(turn_of[offset], id)) {
                Some(parent) => *parent,
                None if is_words(&tool.kind) => {
                    let cards = before.get_or_insert_with(|| {
                        let mut cards = HashMap::new();
                        for (place, item) in items[..from].iter().enumerate() {
                            if let Item::Tool(card) = item
                                && starts_child(card)
                            {
                                cards.insert(card.id.as_str(), place);
                            }
                        }
                        cards
                    });
                    match cards.get(id) {
                        Some(card) => *card,
                        None => continue,
                    }
                }
                None => continue,
            };
            if parent != at {
                tree.parent[at] = Some(parent);
            }
        }
        pair_stages(items, from, &mut tree.parent);
        for at in from..items.len() {
            let (mut up, mut hops) = (tree.parent[at], 0);
            while let Some(parent) = up {
                hops += 1;
                if parent == at || hops > 32 {
                    tree.parent[at] = None;
                    break;
                }
                up = tree.parent[parent];
            }
        }
        for (offset, parent) in tree.parent[from..].iter().enumerate() {
            if let Some(parent) = parent {
                tree.steps.entry(*parent).or_default().push(from + offset);
            }
        }
        let mut closed = false;
        for (offset, item) in items[from..].iter().enumerate().rev() {
            let at = from + offset;
            tree.over[at] = closed;
            match item {
                Item::Footer { .. } => closed = true,
                Item::User { queued: false, .. } => closed = false,
                _ => {}
            }
        }
        tree
    }

    /// The call that the item is a step of.
    pub fn parent(&self, at: usize) -> Option<usize> {
        self.parent.get(at).copied().flatten()
    }

    /// Whether the turn of the item is over: a footer stands after it.
    pub fn is_over(&self, at: usize) -> bool {
        self.over.get(at).copied().unwrap_or(false)
    }

    /// The calls named in `carried`, and the steps under them, are at work though a footer stands after them: they go on after the turn that began them (`ChatLog::going_on`), and the window shows
    /// them so. Each name is the latest call of that id, for an agent may number its calls again in a later turn.
    pub fn carry(&mut self, items: &[Item], carried: &[String]) {
        if carried.is_empty() {
            return;
        }
        let mut held = vec![false; items.len()];
        for id in carried {
            if let Some(at) = items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == *id)) {
                held[at] = true;
            }
        }
        // A step comes after its call, so the one pass has the call's word before the step's.
        for at in 0..items.len() {
            if !held[at] && self.parent(at).is_some_and(|call| held.get(call).copied().unwrap_or(false)) {
                held[at] = true;
            }
            if held[at]
                && let Some(over) = self.over.get_mut(at)
            {
                *over = false;
            }
        }
    }

    /// The steps of a call that started a child, in the order that they came.
    pub fn steps(&self, at: usize) -> &[usize] {
        self.steps.get(&at).map_or(&[], Vec::as_slice)
    }

    /// How a call is, as far as it can be told: a call that is at work in a turn that is over is not (the agent never said that it
    /// ended: the turn was cut, or the agent forgot), and is shown as stopped, not as a wheel that turns for good.
    pub fn state(&self, items: &[Item], at: usize) -> ToolState {
        match items.get(at) {
            Some(Item::Tool(tool)) if tool.state == ToolState::Running && self.over.get(at).copied().unwrap_or(false) => ToolState::Stopped,
            Some(Item::Tool(tool)) => tool.state,
            _ => ToolState::Done,
        }
    }

    /// What a call that started a child came to, counting every call of it, and of its own children, down to `DEPTH` levels and no
    /// further (a loop that is not seen by `of` cannot make it go on).
    pub fn family(&self, items: &[Item], at: usize) -> Family {
        let mut family = Family::default();
        let mut stack: Vec<(usize, usize)> = self.steps(at).iter().map(|step| (*step, 1)).collect();
        while let Some((step, level)) = stack.pop() {
            if family.calls >= 100_000 {
                break;
            }
            // What a helper said is a row of its card and no call of it.
            if matches!(items.get(step), Some(Item::Tool(tool)) if is_words(&tool.kind)) {
                continue;
            }
            family.calls += 1;
            match self.state(items, step) {
                ToolState::Running => family.running += 1,
                ToolState::Failed => family.failed += 1,
                _ => {}
            }
            if level < 16 {
                stack.extend(self.steps(step).iter().map(|next| (*next, level + 1)));
            }
        }
        family
    }

    /// How many child agents are at work: calls that started one and are not ended, in a turn that is not over.
    pub fn running(&self, items: &[Item]) -> usize {
        self.running_from(items, 0)
    }

    /// The same for the calls from `from` on: what a Thread that is told one call at a time counts of the turn that goes on, with what it counted of the turns before it kept.
    pub fn running_from(&self, items: &[Item], from: usize) -> usize {
        items
            .iter()
            .enumerate()
            .skip(from)
            .filter(|(at, item)| matches!(item, Item::Tool(tool) if starts_child(tool) && self.state(items, *at) == ToolState::Running))
            .count()
    }

    /// What tells a call that started a child from what it was, when its steps changed: the row of it is of all that it holds.
    pub fn signature(&self, items: &[Item], at: usize) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        let mut stack: Vec<usize> = self.steps(at).to_vec();
        let mut seen = 0;
        while let Some(step) = stack.pop() {
            seen += 1;
            if seen > 100_000 {
                break;
            }
            if let Some(Item::Tool(tool)) = items.get(step) {
                (&tool.title, tool.details.len(), tool.whole.len(), self.state(items, step) as u8, &tool.args, &tool.agent).hash(&mut hasher);
            }
            stack.extend_from_slice(self.steps(step));
        }
        if let Some(Item::Tool(tool)) = items.get(at) {
            (&tool.agent, &tool.args).hash(&mut hasher);
        }
        (self.state(items, at) as u8).hash(&mut hasher);
        hasher.finish()
    }
}

/// Whether a call starts a child agent (the rule is the log's: `Tool::starts_child`).
pub fn starts_child(tool: &Tool) -> bool {
    tool.starts_child()
}

/// Makes the stages that Codex's adapter tells of a child the steps of the call that spawned it, for the turns from the one that begins at `from` on. The adapter says a child as the
/// call `spawnAgent`, which holds what the child was sent to do, and then one call for each stage of its life (`Start subagent NAME`, `Interact with`, `Interrupt`, `Complete subagent
/// NAME`: `acp::stage_of`), none of which says which spawn it comes of. They are told in order, so the first start is of the first spawn that no start came of yet, and the stages after it
/// are of the child that the start named. A stage that has no spawn before it in its turn (the child of an earlier turn) is nobody's step, and the calls that have a parent of their own
/// are left as they are.
fn pair_stages(items: &[Item], from: usize, parent: &mut [Option<usize>]) {
    use crate::acp::Stage;
    let mut free: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut named: HashMap<&str, usize> = HashMap::new();
    for (at, item) in items.iter().enumerate().skip(from) {
        match item {
            Item::User { queued: false, .. } => {
                free.clear();
                named.clear();
            }
            Item::Tool(tool) if tool.kind == SUBAGENT && tool.parent.is_none() && parent[at].is_none() => match crate::acp::stage_of(&tool.title) {
                None => free.push_back(at),
                Some((Stage::Started, name)) => {
                    if let Some(spawn) = free.pop_front() {
                        named.insert(name, spawn);
                        parent[at] = Some(spawn);
                    }
                }
                Some((_, name)) => {
                    if let Some(spawn) = named.get(name) {
                        parent[at] = Some(*spawn);
                    }
                }
            },
            _ => {}
        }
    }
}

// ---- what a helper says in its card ----------------------------------------------------------------------------------------

/// The kinds of the rows that hold the words of a helper in its card, the marks at the ends of their lines and the rules that say which rows they are and what
/// paragraphs they make are the log's own (`chat`), since the program that tells them runs in a build that has no window; the window asks for the ones it
/// draws by here, as it asks `starts_child`.
pub use crate::chat::{HELPER_READ, HELPER_TEXT, is_words, paragraphs};

/// What the steps of a call that started a child came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Family {
    pub calls: usize,
    pub running: usize,
    pub failed: usize,
}

/// `3 subagents running`, for the line that says the agent is at work; nothing when none is.
pub fn running_words(count: usize) -> Option<String> {
    match count {
        0 => None,
        count => Some(tr_n!(count, "{n} subagent running", "{n} subagents running")),
    }
}

/// How many calls a child agent made, in words: `1 call`, `12 calls`.
pub fn calls_words(count: usize) -> String {
    tr_n!(count, "{n} call", "{n} calls")
}

// ---- the plan that is pinned over the field --------------------------------------------------------------------------

/// What the strip over the field says of the plan of the turn that is at work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strip {
    /// The item of the plan, which the row of it in the conversation is.
    pub item: usize,
    pub done: usize,
    pub of: usize,
    /// The step at work, if one is.
    pub doing: Option<String>,
}

/// The strip: the plan of the turn that goes on (it began after the last footer and after what a session told again: `chat::run_start`, so a
/// message that the agent took into the turn does not hide it), while the agent is at it (`working`) and it has steps to take. When the plan
/// is done the strip is gone, and does not say so: the card of the plan in the conversation says how it came out, and a strip that stayed to
/// say `Plan done` under a card that says 6/6 said it twice. A plan of a turn that is over with steps not taken is not at work any more (the
/// chip over the field was gone then, too), and one of a turn before is not pinned: it is a row of the conversation, as it was.
pub fn strip(items: &[Item], history: usize, working: bool) -> Option<Strip> {
    if !working {
        return None;
    }
    let turn = crate::chat::run_start(items, history);
    let (item, steps) = items.iter().enumerate().skip(turn).rev().find_map(|(at, item)| match item {
        Item::Plan(steps) => Some((at, steps)),
        _ => None,
    })?;
    let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
    if steps.is_empty() || done == steps.len() {
        return None;
    }
    let doing = steps.iter().find(|step| step.status == StepStatus::Doing).map(|step| step.what.clone());
    Some(Strip { item, done, of: steps.len(), doing })
}

// ---- hunks of a diff card and reverting them on disk --------------------------------------------------------------------------------

/// Whether a hunk in an `edit` or `write` diff card is still undecided, accepted, or rejected (reverted on disk).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HunkState {
    #[default]
    Pending,
    Accepted,
    Rejected,
}

/// One hunk of an `edit` or `write` tool card, with its lines and the file it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolHunk {
    pub index: usize,
    pub path: Option<String>,
    pub skipped_before: Option<usize>,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<Detail>,
    /// The line of its first row in the file as it was and in the file as it is, where the change came with an exact patch (`Detail::At`, AIR `diffPatch`) and every line and gap from there to here was
    /// told: the card draws the numbers beside its rows from it. None for a change that came as text, which has no place in its file, and for what stands after lines that were not told.
    pub starts: Option<(usize, usize)>,
    /// The file is one that the call made (`ChatLog::made`, told by `hunks_in`; b2595): it was not there before, so that taking all of its lines away takes the file away. False
    /// for a hunk that `hunks_of` reads from the diffs alone, which do not say whether a file that was written whole was there before: the lines of such a file are all that it has
    /// to give back, and taking them away would leave an empty file where there was a file with something in it.
    pub made: bool,
}

/// `hunks_of`, with the hunks of the files that the call made told so (`ToolHunk::made`).
pub fn hunks_in(log: &crate::chat::ChatLog, tool: &Tool) -> Vec<ToolHunk> {
    let mut hunks = hunks_of(tool);
    for hunk in &mut hunks {
        hunk.made = hunk.path.as_deref().is_some_and(|path| log.made.get(&tool.id).is_some_and(|files| files.iter().any(|made| made.trim_matches(|c: char| matches!(c, '`' | '\'' | '"')) == path)));
    }
    hunks
}

/// Extracts the diff hunks from a `Tool` (`whole` when available, otherwise `details`).
pub fn hunks_of(tool: &Tool) -> Vec<ToolHunk> {
    let source = if tool.whole.is_empty() { &tool.details } else { &tool.whole };
    let (_, object) = words(tool, tool.state);
    let fallback = (!object.is_empty() && object != tool.title.trim()).then_some(object.as_str()).or_else(|| {
        let trimmed = tool.title.trim();
        (!trimmed.is_empty()).then_some(trimmed)
    });
    hunks_from_details(fallback, source)
}

/// Whether a hunk is of a file that is the agent's own (the plan that its Plan mode writes into its home folder, `vendors::own_files`): no
/// review, keep or undo of a turn is about it, and reverting it would delete or empty a file that the person never made. `fallback` is the
/// words of the tool where the hunk names no file itself, and `cwd` the folder of the Thread, which a relative path is under.
pub fn hunk_is_agents_own(cwd: &std::path::Path, fallback: Option<&str>, hunk: &ToolHunk) -> bool {
    hunk.path.as_deref().or(fallback).is_some_and(|raw| {
        let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
        crate::vendors::own_files::is_agents_own(cleaned, &cwd.to_string_lossy())
    })
}

/// Splits a slice of `Detail` lines into individual diff hunks separated by `Detail::File` or `Detail::Skip`. A hunk that has lines left out of it
/// (`Detail::More`, `Detail::Cut`) is not one: reverting the part that is told of it would put back a part that is not the whole, so it is not
/// emitted, and what stands after the words that say so is not read as a hunk either, up to the next file or the next gap that is not a change.
pub fn hunks_from_details(fallback_path: Option<&str>, details: &[Detail]) -> Vec<ToolHunk> {
    let mut out = Vec::new();
    // Whether the lines that come now are the rest of a hunk that was cut: they are read for none until the next file or gap.
    let mut cut = false;
    let mut current_path = fallback_path.map(|s| s.trim_matches(|c: char| matches!(c, '`' | '\'' | '"')).to_string());
    let mut skipped_before = None;
    let mut lines = Vec::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    // Where the next row is in the file as it was and in the file as it is: from the place that an exact patch told (`Detail::At`), moved on by each line and each gap (and by the words
    // of a cut, which stand for lines that were put in and taken away). None for a change that came as text, and from lines that were left out and not counted.
    let mut place: Option<(usize, usize)> = None;
    // Where the hunk that is being made begins.
    let mut starts: Option<(usize, usize)> = None;

    let flush = |out: &mut Vec<ToolHunk>,
                 current_path: &Option<String>,
                 skipped_before: &mut Option<usize>,
                 lines: &mut Vec<Detail>,
                 added: &mut usize,
                 removed: &mut usize,
                 starts: &mut Option<(usize, usize)>| {
        if *added > 0 || *removed > 0 {
            let index = out.len();
            out.push(ToolHunk {
                index,
                path: current_path.clone(),
                skipped_before: skipped_before.take(),
                added: *added,
                removed: *removed,
                lines: std::mem::take(lines),
                starts: starts.take(),
                made: false,
            });
        } else {
            lines.clear();
            *skipped_before = None;
            *starts = None;
        }
        *added = 0;
        *removed = 0;
    };

    for detail in details {
        let here = place;
        place = detail.place_after(place);
        match detail {
            Detail::File(path) => {
                flush(&mut out, &current_path, &mut skipped_before, &mut lines, &mut added, &mut removed, &mut starts);
                current_path = Some(path.trim_matches(|c: char| matches!(c, '`' | '\'' | '"')).to_string());
                cut = false;
            }
            Detail::Skip(n) => {
                flush(&mut out, &current_path, &mut skipped_before, &mut lines, &mut added, &mut removed, &mut starts);
                skipped_before = Some(*n);
                cut = false;
            }
            Detail::Added(_) if !cut => {
                if lines.is_empty() {
                    starts = here;
                }
                added += 1;
                lines.push(detail.clone());
            }
            Detail::Removed(_) if !cut => {
                if lines.is_empty() {
                    starts = here;
                }
                removed += 1;
                lines.push(detail.clone());
            }
            Detail::Same(_) if !cut => {
                if lines.is_empty() {
                    starts = here;
                }
                lines.push(detail.clone());
            }
            Detail::Added(_) | Detail::Removed(_) | Detail::Same(_) => {}
            Detail::More(_) | Detail::Left(_) | Detail::Cut { .. } => {
                lines.clear();
                added = 0;
                removed = 0;
                skipped_before = None;
                starts = None;
                cut |= matches!(detail, Detail::Cut { .. });
            }
            Detail::Output(_) | Detail::Exit(_) | Detail::At(_) => {}
        }
    }
    flush(&mut out, &current_path, &mut skipped_before, &mut lines, &mut added, &mut removed, &mut starts);
    out
}

/// What a hunk that names a place the folder does not hold is refused with: one sentence for the three looks of `resolve_hunk_path` (a `..` in the path, a share or a device of Windows
/// that the folder is not on, and a real path that resolves outside the folder), so that the words are written once.
fn outside_the_folder(raw: &str) -> String {
    tr_f!("Refused path outside the folder: {raw}", raw = raw)
}

fn resolve_hunk_path(cwd: &std::path::Path, raw: &str) -> Result<std::path::PathBuf, String> {
    resolve_hunk_place(cwd, raw, false)
}

/// `resolve_hunk_path`, for a hunk that may be of a file that is not there any more (`takes_a_file_away`: a file that the turn deleted is put back by its lines): the place of a file that is gone is the folder that
/// held it, made real, with its name after it, and it is held to the same rule as any other: it must lie inside the folder of the Thread.
fn resolve_hunk_place(cwd: &std::path::Path, raw: &str, may_be_gone: bool) -> Result<std::path::PathBuf, String> {
    if cwd.as_os_str().is_empty() {
        return Err(tr!("No folder for hunk path").to_string());
    }
    let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
    let direct = std::path::Path::new(cleaned);
    if direct.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(outside_the_folder(raw));
    }
    let candidate = if direct.is_absolute() {
        direct.to_path_buf()
    } else {
        let joined = cwd.join(direct);
        if !joined.exists()
            && let Some(stripped) = cleaned.strip_prefix("a/").or_else(|| cleaned.strip_prefix("b/"))
            && cwd.join(stripped).exists()
        {
            cwd.join(stripped)
        } else {
            joined
        }
    };
    // A share or a device of Windows that the folder is not on is not asked about: the disk would be the network (with the name of the person), to be told after that the path is outside the folder.
    if crate::os_fs::is_far_from(&candidate, Some(cwd)) {
        return Err(outside_the_folder(raw));
    }
    if std::fs::symlink_metadata(&candidate).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(tr_f!("Refused symlink path: {raw}", raw = raw));
    }
    let canon_cwd = crate::os_fs::canonical(cwd).map_err(|err| tr_f!("Resolving the folder failed: {}", crate::io_words::why(&err)))?;
    let canon_target = match crate::os_fs::canonical(&candidate) {
        Ok(real) => real,
        Err(err) if may_be_gone && err.kind() == std::io::ErrorKind::NotFound => real_place(&candidate),
        Err(err) => return Err(tr_f!("Reading {raw} failed: {}", crate::io_words::why(&err), raw = raw)),
    };
    // By the words of the places: a real path of 248 letters or more keeps the `\\?\` in front that the folder, which is shorter, has not (`canonical`).
    if !crate::os_fs::is_within(&canon_target, &canon_cwd) {
        return Err(outside_the_folder(raw));
    }
    Ok(candidate)
}

/// What a person is told where a change cannot be put on a file or taken off it because the file is no longer as the change found it: what happened (the file was written to after the
/// turn), what became of it (nothing was done to it) and where to see it. It said a conflict in a hunk and the lines that did not match, in red, and no way on (the words of the undo of a turn).
fn file_changed_words(path_display: &str) -> String {
    tr_f!("{path_display} changed after this turn, so it was left as it is. Look at it in the Changes panel.", path_display = path_display)
}

/// Computes the updated file contents after applying (`reverse = false`) or reverting (`reverse = true`) `hunk` on `content`.
/// Returns an error if the hunk's expected lines do not match `content` (conflict check).
pub fn patch_content_with_hunk(content: &str, path_display: &str, hunk: &ToolHunk, reverse: bool) -> Result<String, String> {
    // A line that was cut short when the change was told (`Detail::is_cut_short`) is not the line of the file: put in, it would leave the head of the line and an ellipsis in the person's
    // file, and looked for, it is never found, which the words below would call a file that changed. The change is refused as what it is.
    if hunk.lines.iter().any(Detail::is_cut_short) {
        return Err(tr_f!("{path_display} was left as it is: a line of this change is too long to be kept whole.", path_display = path_display));
    }
    // A byte order mark is no part of the first line: the lines of a hunk are the agent's own text and never have it, and the file keeps it.
    let (mark, content) = content.strip_prefix('\u{feff}').map_or(("", content), |rest| ("\u{feff}", rest));
    let mut steps = Vec::new();
    let mut expected = Vec::new();
    for line in &hunk.lines {
        let step = match line {
            Detail::Same(text) => Step::Keep(text.as_str()),
            Detail::Added(text) if reverse => Step::Take(text.as_str()),
            Detail::Added(text) => Step::Put(text.as_str()),
            Detail::Removed(text) if reverse => Step::Put(text.as_str()),
            Detail::Removed(text) => Step::Take(text.as_str()),
            _ => continue,
        };
        if let Step::Keep(text) | Step::Take(text) = step {
            expected.push(text);
        }
        steps.push(step);
    }
    let trailing_newline = content.ends_with('\n');
    let fallback = line_end_of(content);
    let file_lines = lines_with_ends(content);
    if expected.is_empty() {
        if file_lines.is_empty() {
            let put: Vec<&str> = steps.iter().filter_map(|step| if let Step::Put(text) = step { Some(*text) } else { None }).collect();
            let mut out = put.join("\n");
            if (trailing_newline || !out.is_empty()) && !out.ends_with('\n') {
                out.push('\n');
            }
            return Ok(format!("{mark}{out}"));
        }
        return Err(file_changed_words(path_display));
    }
    if expected.len() > file_lines.len() {
        return Err(file_changed_words(path_display));
    }
    let matches = first_two_places(&file_lines, &expected);
    let pos = match matches.as_slice() {
        [only] => *only,
        [] => return Err(file_changed_words(path_display)),
        _ => return Err(tr_f!("The change in {path_display} fits more than one place in it, so it was left as it is. Look at it in the Changes panel.", path_display = path_display)),
    };
    // Every line goes on with the end that it had, so that a file whose line ends are mixed is not made a file whose every line changed: the lines of the file that the hunk does not touch are
    // taken over as they are, and the lines that it puts in take the ends of the lines they stand in the place of (`put_in`).
    let mut kept: Vec<(&str, &str)> = file_lines[..pos].to_vec();
    let mut at = pos;
    let mut gone: Vec<&str> = Vec::new();
    let mut put: Vec<&str> = Vec::new();
    for step in &steps {
        match *step {
            Step::Keep(_) => {
                put_in(&mut kept, &mut gone, &mut put, fallback);
                kept.push(file_lines[at]);
                at += 1;
            }
            Step::Take(_) => {
                gone.push(file_lines[at].1);
                at += 1;
            }
            Step::Put(text) => put.push(text),
        }
    }
    put_in(&mut kept, &mut gone, &mut put, fallback);
    kept.extend_from_slice(&file_lines[at..]);
    if kept.is_empty() {
        return Ok(String::new());
    }
    let last = kept.len() - 1;
    let mut out = String::from(mark);
    for (place, (line, end)) in kept.iter().enumerate() {
        // A line that something follows has an end, and the last line of a file that did not end in a line end is left without one, as it was.
        let end: &str = if place == last && !trailing_newline {
            ""
        } else if end.is_empty() {
            fallback
        } else {
            end
        };
        out.push_str(line);
        out.push_str(end);
    }
    Ok(out)
}

/// Where the lines `want` stand in `lines`, as the places of the first of them: the first two, which is all that a hunk is told (one place fits it, none or more than one does not).
/// No line of the file is looked at more than twice (Knuth, Morris and Pratt), where a look from each line in turn took the product of the two lengths for a file of one line
/// repeated and a hunk of the same line that ends in another: the hunk is an agent's text and the file is whatever is in the folder, and the undo is asked of the window's own thread.
fn first_two_places(lines: &[(&str, &str)], want: &[&str]) -> Vec<usize> {
    if want.is_empty() {
        return Vec::new();
    }
    // For each length of the start of `want`, the longest start of it that is also the end of that part (what is still matched where the next line is not the one that was wanted).
    let mut border = vec![0usize; want.len()];
    let mut held = 0;
    for at in 1..want.len() {
        while held > 0 && want[at] != want[held] {
            held = border[held - 1];
        }
        if want[at] == want[held] {
            held += 1;
        }
        border[at] = held;
    }
    let mut found = Vec::new();
    let mut held = 0;
    for (at, (line, _)) in lines.iter().enumerate() {
        while held > 0 && *line != want[held] {
            held = border[held - 1];
        }
        if *line == want[held] {
            held += 1;
        }
        if held == want.len() {
            found.push(at + 1 - held);
            if found.len() == 2 {
                break;
            }
            held = border[held - 1];
        }
    }
    found
}

/// What a hunk does to the lines of a file, in the order of its rows: a line stays (`Keep`), a line of the file is taken out (`Take`), or a line is put in (`Put`).
#[derive(Clone, Copy)]
enum Step<'a> {
    Keep(&'a str),
    Take(&'a str),
    Put(&'a str),
}

/// The lines of a text, each with the line end that it has: CR LF, LF, or none where the last line has none. `str::lines` takes the CR away with the LF, and a file that is put together again
/// from its lines with one end for all of them is a file whose every line changed, where its line ends were of both kinds (a Windows editor and git see it so).
fn lines_with_ends(text: &str) -> Vec<(&str, &str)> {
    text.split_inclusive('\n')
        .map(|piece| match piece.strip_suffix("\r\n") {
            Some(line) => (line, "\r\n"),
            None => match piece.strip_suffix('\n') {
                Some(line) => (line, "\n"),
                None => (piece, ""),
            },
        })
        .collect()
}

/// Puts the lines that a change puts in (`put`) where the lines that it takes out (`gone`: their line ends) stood, and clears both. Line by line they take the end of the line they stand in the
/// place of, the lines that are more take the end of the last of those, and a change that takes nothing out takes the end of the line before it (or `fallback` where it has none).
fn put_in<'a>(kept: &mut Vec<(&'a str, &'a str)>, gone: &mut Vec<&'a str>, put: &mut Vec<&'a str>, fallback: &'a str) {
    let before = kept.last().map(|(_, end)| *end);
    for (place, line) in put.drain(..).enumerate() {
        let end = gone.get(place).or(gone.last()).copied().or(before).unwrap_or(fallback);
        kept.push((line, end));
    }
    gone.clear();
}

/// The line end for a line that has none of its own to follow, in a text that is put together again from its lines: CR LF where most of the line ends of the text are CR LF, else LF.
fn line_end_of(text: &str) -> &'static str {
    if text.matches("\r\n").count() * 2 > text.matches('\n').count() { "\r\n" } else { "\n" }
}

/// The most of a file that a hunk is put on or taken off: the window holds all of the file, and a slice for each of its lines, to do it.
const MOST_PATCHED: u64 = 32 << 20;

/// The text of the file at `target`, for a hunk to be put on it or taken off it. The path is the agent's word, and what stands there may be a pipe or a device, whose read never
/// ends and holds the window's thread that was asked for the undo, or a file of gigabytes that would be held in memory line by line. A folder is read as it is: its failure says what it is.
fn read_for_a_hunk(target: &std::path::Path) -> std::io::Result<String> {
    let meta = std::fs::metadata(target)?;
    if (!meta.is_file() && !meta.is_dir()) || meta.len() > MOST_PATCHED {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, crate::io_words::NOT_TEXT_WORDS));
    }
    std::fs::read_to_string(target)
}

/// Whether a hunk is lines that were taken out and nothing else: no line put in and no line of the file left standing beside them. That is what a file that a turn deleted says of itself (a patch that deletes
/// it, a command that removes it, a `Delete` of the agent's own), and the lines are the whole of what the file held. Putting such a hunk back makes the file again where it is gone.
pub fn takes_a_file_away(hunk: &ToolHunk) -> bool {
    let mut taken = false;
    for line in &hunk.lines {
        match line {
            Detail::Removed(_) => taken = true,
            Detail::Added(_) | Detail::Same(_) => return false,
            _ => {}
        }
    }
    taken
}

/// What the file of a hunk holds now, for a hunk that is put back: the text, or nothing for a file that is not there where the hunk is one that took the file away (`takes_a_file_away`). The second is whether the
/// file was missing, which is told so that it is made and not written over.
fn read_for_putting_back(target: &std::path::Path, hunk: &ToolHunk, reverse: bool) -> std::io::Result<(String, bool)> {
    match read_for_a_hunk(target) {
        Ok(text) => Ok((text, false)),
        Err(err) if reverse && err.kind() == std::io::ErrorKind::NotFound && takes_a_file_away(hunk) => Ok((String::new(), true)),
        Err(err) => Err(err),
    }
}

/// Makes a file that is not there, whole or not at all, in the folder that held it (and the folders above it that a turn took away with it), with the mode that a new file has.
fn write_new(target: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder)?;
    }
    crate::atomic_file::write(target, text.as_bytes(), crate::atomic_file::Mode::Usual)
}

/// Applies (`reverse = false`) or reverts (`reverse = true`) a single hunk on disk in `cwd`, checking for conflicts first.
pub fn apply_hunk(cwd: &std::path::Path, fallback_path: Option<&str>, hunk: &ToolHunk, reverse: bool) -> Result<std::path::PathBuf, String> {
    let raw_path = hunk
        .path
        .as_deref()
        .or(fallback_path)
        .ok_or_else(|| tr!("No file path associated with hunk").to_string())?;
    let target = resolve_hunk_place(cwd, raw_path, reverse && takes_a_file_away(hunk))?;
    let (content, missing) = read_for_putting_back(&target, hunk, reverse).map_err(|err| tr_f!("Reading {raw_path} failed: {}", crate::io_words::why_at(&target, &err), raw_path = raw_path))?;
    let updated = patch_content_with_hunk(&content, raw_path, hunk, reverse)?;
    if reverse && updated.is_empty() && !content.is_empty() {
        // The lines of the hunk are the whole of the file: a file that the turn wrote whole, and what a card that takes lines out would put back of it is an empty file. One that the call made
        // (`ToolHunk::made`) is taken away by the undo of the whole turn (`revert_turn_hunks_marking`) and is left alone here, as the words say. One that is not known to be made may have been
        // there before, with something in it that the diffs do not hold (an overwrite says no old text, as a new file does): the words say that, and not that it was made (`made_file_tests`).
        return Err(if hunk.made {
            tr_f!("{path} was made in this turn and is left as it is: taking out its lines would leave it empty.", path = raw_path)
        } else {
            left_words(raw_path)
        });
    }
    let written = if missing { write_new(&target, &updated) } else { write_whole(&target, &updated) };
    written.map_err(|err| tr_f!("Writing {raw_path} failed: {}", crate::io_words::why(&err), raw_path = raw_path))?;
    Ok(target)
}

/// What is said of a file that a turn wrote whole and that is left as it is when its changes are put back, because it is not known to be one that the turn made (`ToolHunk::made`).
pub fn left_words(path: &str) -> String {
    tr_f!("{path} was written whole in this turn, and what it held before is not in the changes: it is left as it is", path = path)
}

/// Where a path stands once the disk is asked: the part of it that is there is made real (links followed), and what is not there, or is not there any more, is put after it as it was written. A file that was taken away has no real path
/// of its own, and the folder that held it tells its place.
fn real_place(path: &std::path::Path) -> std::path::PathBuf {
    let mut rest = Vec::new();
    let mut here = path;
    loop {
        if let Ok(real) = crate::os_fs::canonical(here) {
            return rest.iter().rev().copied().fold(real, |place, part| place.join(part));
        }
        match (here.parent(), here.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name);
                here = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// Whether `target` lies outside the folder `root`, by where each of them stands on the disk: a link, or the `/private` in front of a temporary folder, does not change the answer. A share or a device of Windows that the folder is not on is
/// outside without the disk being asked.
fn lies_outside(root: &std::path::Path, target: &std::path::Path) -> bool {
    if crate::os_fs::is_far_from(target, Some(root)) {
        return true;
    }
    !crate::os_fs::is_within(&real_place(target), &real_place(root))
}

/// What is said of the files of a turn that lie outside the folder `root` of its checkpoints, once for each file, in the words that the patches refuse such a path with (`outside_the_folder`): no checkpoint holds such a file, so a turn that was put back
/// through them has left it as it was, and a window never writes there (`resolve_hunk_path`). `cwd` is the folder of the Thread, which a relative path is under; a hunk comes with the words of its tool, for where it names no file itself.
pub fn left_outside_words(root: &std::path::Path, cwd: &std::path::Path, hunks: &[(Option<String>, ToolHunk)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if root.as_os_str().is_empty() {
        return out;
    }
    for (fallback, hunk) in hunks {
        let Some(raw) = outside_name(root, cwd, fallback.as_deref(), hunk) else { continue };
        let words = outside_the_folder(raw);
        if !out.contains(&words) {
            out.push(words);
        }
    }
    out
}

/// The name that the tool gave to the file of a hunk, where that file lies outside the folder `root`: a path that is read from the folder `cwd` of the Thread where it is not whole. Without a folder of the Thread, a
/// relative path has no place to be read from, and nothing is said of it.
fn outside_name<'a>(root: &std::path::Path, cwd: &std::path::Path, fallback: Option<&'a str>, hunk: &'a ToolHunk) -> Option<&'a str> {
    let raw = hunk.path.as_deref().or(fallback)?;
    let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
    if cleaned.is_empty() {
        return None;
    }
    let direct = std::path::Path::new(cleaned);
    let target = if direct.is_absolute() {
        direct.to_path_buf()
    } else if cwd.as_os_str().is_empty() {
        return None;
    } else {
        cwd.join(direct)
    };
    lies_outside(root, &target).then_some(raw)
}

/// Which of the hunks of a turn are of a file that the patches may not write because it is outside the folder `cwd` of the Thread, one answer for each hunk in the order that they were given: a place that lies outside it by
/// the disk (`lies_outside`), and one that `resolve_hunk_path` refuses with the words of a place outside (a `..` in the path, which it does not follow, a share or a device of Windows). The undo by patches puts back the hunks
/// that are not these and says of these that they were left (`outside_hunks_words`), where it used to refuse the whole turn for one of them.
pub fn hunks_outside_the_folder(cwd: &std::path::Path, hunks: &[(Option<String>, ToolHunk)]) -> Vec<bool> {
    // A Thread with no folder has no place that a hunk is outside of: the undo says so in its own words (`resolve_hunk_path`).
    if cwd.as_os_str().is_empty() {
        return vec![false; hunks.len()];
    }
    hunks
        .iter()
        .map(|(fallback, hunk)| {
            outside_name(cwd, cwd, fallback.as_deref(), hunk).is_some()
                || hunk.path.as_deref().or(fallback.as_deref()).is_some_and(|raw| resolve_hunk_path(cwd, raw).is_err_and(|why| why == outside_the_folder(raw)))
        })
        .collect()
}

/// What is said of the hunks that the undo by patches left because their file is outside the folder (`hunks_outside_the_folder`): the words of the patches' refusal, once for each file.
pub fn outside_hunks_words(hunks: &[(Option<String>, ToolHunk)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (fallback, hunk) in hunks {
        let Some(raw) = hunk.path.as_deref().or(fallback.as_deref()) else { continue };
        let words = outside_the_folder(raw);
        if !out.contains(&words) {
            out.push(words);
        }
    }
    out
}

/// Writes a file of the person's, which is their own work, whole or not at all: a plain write cuts the file to nothing first, and a disk
/// that fills up half way (or a size limit, a crash) leaves half of it. The new file is made beside it and takes its place, with the mode
/// that the file has. Whether the file may be written at all is asked first, as a plain write asks it: a file that is read only, or is
/// another account's, is refused, where the rename would take its place whatever its own mode (whoever made it read only did so to keep it).
fn write_whole(target: &std::path::Path, text: &str) -> std::io::Result<()> {
    use crate::os_fs::PermissionsExt as _;
    drop(std::fs::OpenOptions::new().write(true).open(target)?);
    let mode = std::fs::metadata(target)?.permissions().mode() & 0o7777;
    crate::atomic_file::write(target, text.as_bytes(), crate::atomic_file::Mode::Exact(mode))
}

/// The names, as the hunks give them, of the files that a hunk of the turn takes away (`takes_a_file_away`). Another hunk of the same file, one that came before it, finds the file missing too while the
/// turn is put back from its end, and is held to the same rule: the place of a file that is gone is the folder that held it, and it must lie inside the folder of the Thread.
fn files_taken_away_by(hunks: &[(Option<String>, ToolHunk)]) -> std::collections::HashSet<&str> {
    hunks.iter().filter(|(_, hunk)| takes_a_file_away(hunk)).filter_map(|(fallback, hunk)| hunk.path.as_deref().or(fallback.as_deref())).collect()
}

/// Reverts a single hunk on disk in `cwd` (inverse patch application with conflict check).
pub fn revert_hunk(cwd: &std::path::Path, fallback_path: Option<&str>, hunk: &ToolHunk) -> Result<std::path::PathBuf, String> {
    apply_hunk(cwd, fallback_path, hunk, true)
}

/// Reverts a sequence of hunks from a turn in reverse order on disk, validating all hunks for conflicts before writing any file.
/// Returns the number of distinct files written.
pub fn revert_turn_hunks(cwd: &std::path::Path, hunks: &[(Option<String>, ToolHunk)]) -> Result<usize, String> {
    revert_turn_hunks_marking(cwd, hunks).map(|(count, _)| count)
}

/// `revert_turn_hunks`, and with the number of files that it wrote, which of the hunks were put back: one answer for each hunk, in the order that they were given, true where the file
/// of the hunk was written. A file that comes to nothing from something is a file that the turn wrote whole: one that it made is taken away, and counts as written; one that is not
/// known to be made is left as it is (`apply_hunk`), so its hunks are false: what a window marks as put back is what was.
pub fn revert_turn_hunks_marking(cwd: &std::path::Path, hunks: &[(Option<String>, ToolHunk)]) -> Result<(usize, Vec<bool>), String> {
    // (the file, its name in the hunk, what it comes to, whether it had text when this began, whether the turn made it, and whether it was missing: a file that the turn deleted is made again)
    let mut staged: Vec<(std::path::PathBuf, String, String, bool, bool, bool)> = Vec::new();
    // The file of each hunk, in the order that they were given.
    let mut targets = vec![std::path::PathBuf::new(); hunks.len()];
    let taken_away = files_taken_away_by(hunks);
    for (at, (fallback, hunk)) in hunks.iter().enumerate().rev() {
        let raw_path = hunk
            .path
            .as_deref()
            .or(fallback.as_deref())
            .ok_or_else(|| tr!("No file path associated with hunk").to_string())?;
        let target = resolve_hunk_place(cwd, raw_path, taken_away.contains(raw_path))?;
        targets[at] = target.clone();
        let (current, missing) = if let Some((_, _, content, ..)) = staged.iter().find(|(p, ..)| *p == target) {
            (content.clone(), false)
        } else {
            read_for_putting_back(&target, hunk, true).map_err(|err| tr_f!("Reading {raw_path} failed: {}", crate::io_words::why_at(&target, &err), raw_path = raw_path))?
        };
        let next = patch_content_with_hunk(&current, raw_path, hunk, true)?;
        if let Some(entry) = staged.iter_mut().find(|(p, ..)| *p == target) {
            entry.2 = next;
            entry.4 |= hunk.made;
        } else {
            staged.push((target, raw_path.to_string(), next, !current.is_empty(), hunk.made, missing));
        }
    }
    let mut written: Vec<std::path::PathBuf> = Vec::new();
    for (target, raw_path, content, had_text, made, missing) in staged {
        // A file that comes to nothing from something is a file that the turn wrote whole: one that it made is taken away, and is not written empty; one that is not known to be made is left
        // as it is (see `apply_hunk`).
        if content.is_empty() && had_text {
            if made {
                std::fs::remove_file(&target).map_err(|err| tr_f!("Taking {path} away failed: {why}", path = raw_path, why = crate::io_words::why_at(&target, &err)))?;
                written.push(target);
            }
            continue;
        }
        let done = if missing { write_new(&target, &content) } else { write_whole(&target, &content) };
        done.map_err(|err| tr_f!("Writing {raw_path} failed: {}", crate::io_words::why(&err), raw_path = raw_path))?;
        written.push(target);
    }
    let put_back = targets.iter().map(|target| written.contains(target)).collect();
    Ok((written.len(), put_back))
}

/// Reverts any non-conflicting files' hunks from a turn in reverse order on disk, skipping files whose hunks conflict.
/// Returns the number of distinct files written.
pub fn revert_nonconflicting_turn_hunks(cwd: &std::path::Path, hunks: &[(Option<String>, ToolHunk)]) -> usize {
    // (the file, what it comes to, whether it had text when this began, whether the turn made it, and whether it was missing: a file that the turn deleted is made again)
    let mut staged: Vec<(std::path::PathBuf, String, bool, bool, bool)> = Vec::new();
    let mut conflicted: std::collections::HashSet<std::path::PathBuf> = std::collections::HashSet::new();
    let taken_away = files_taken_away_by(hunks);
    for (fallback, hunk) in hunks.iter().rev() {
        let Some(raw_path) = hunk.path.as_deref().or(fallback.as_deref()) else {
            continue;
        };
        let Ok(target) = resolve_hunk_place(cwd, raw_path, taken_away.contains(raw_path)) else {
            continue;
        };
        if conflicted.contains(&target) {
            continue;
        }
        let (current, missing) = if let Some((_, content, ..)) = staged.iter().find(|(p, ..)| *p == target) {
            (content.clone(), false)
        } else {
            let Ok(disk) = read_for_putting_back(&target, hunk, true) else {
                conflicted.insert(target);
                continue;
            };
            disk
        };
        match patch_content_with_hunk(&current, raw_path, hunk, true) {
            Ok(next) => {
                if let Some(entry) = staged.iter_mut().find(|(p, ..)| *p == target) {
                    entry.1 = next;
                    entry.3 |= hunk.made;
                } else {
                    staged.push((target, next, !current.is_empty(), hunk.made, missing));
                }
            }
            Err(_) => {
                staged.retain(|(p, ..)| *p != target);
                conflicted.insert(target);
            }
        }
    }
    let mut written = 0;
    for (target, content, had_text, made, missing) in staged {
        // A file that comes to nothing from something is a file that the turn wrote whole: one that it made is taken away, and is not written empty; one that is not known to be made is
        // left as it is (see `apply_hunk`).
        if content.is_empty() && had_text {
            if made && std::fs::remove_file(&target).is_ok() {
                written += 1;
            }
            continue;
        }
        let done = if missing { write_new(&target, &content) } else { write_whole(&target, &content) };
        if done.is_ok() {
            written += 1;
        }
    }
    written
}

#[cfg(test)]
mod deleted_file_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod carry_tests;
#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(test)]
mod command_looks_tests;
#[cfg(test)]
mod omp_command_tests;
#[cfg(test)]
mod binary_words_tests;
#[cfg(test)]
mod byte_order_mark_tests;
#[cfg(test)]
mod line_ends_tests;
#[cfg(test)]
mod made_file_tests;
#[cfg(test)]
mod odd_names_tests;
#[cfg(test)]
mod windows_places_tests;
#[cfg(test)]
mod call_verbs_tests;
#[cfg(test)]
mod command_follow_tests;
#[cfg(test)]
mod purposed_tests;
#[cfg(test)]
mod hunk_starts_tests;
#[cfg(test)]
mod server_call_words_tests;
#[cfg(test)]
mod hunk_read_hostile_tests;
#[cfg(test)]
mod cut_line_tests;
#[cfg(test)]
mod outside_words_tests;
#[cfg(test)]
mod outside_hunks_tests;
#[cfg(test)]
mod stopped_command_tests;
#[cfg(test)]
mod attempted_tests;
#[cfg(test)]
mod deed_tests;
#[cfg(test)]
mod deed_pane_tests;
#[cfg(test)]
mod run_named_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::Step;
    use crate::chat::How;

    fn tool(id: &str, kind: &str, parent: Option<&str>, state: ToolState) -> Item {
        Item::Tool(Tool {
            id: id.into(),
            title: format!("{kind} {id}"),
            kind: kind.into(),
            state,
            details: vec![],
            whole: vec![],
            parent: parent.map(Into::into),
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn user() -> Item {
        Item::User { text: "go".into(), queued: false, files: vec![] }
    }

    fn done() -> Item {
        Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
    }

    fn lines(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| text.to_string()).collect()
    }

    #[test]
    fn the_escapes_of_a_terminal_are_not_words_and_a_line_that_was_written_over_is_what_it_came_to() {
        assert_eq!(strip_ansi("\u{1b}[31mred\u{1b}[0m and \u{1b}[1;4mbold\u{1b}[m"), "red and bold");
        assert_eq!(strip_ansi("\u{1b}]0;title\u{7}ready\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\"), "readylink");
        assert_eq!(strip_ansi("\u{1b}[2K\u{1b}[1Gbuilding 30%\rbuilding 60%\rbuilding 100%"), "building 100%");
        assert_eq!(strip_ansi("plain\r"), "plain");
        assert_eq!(strip_ansi("tab\there\u{7}"), "tab\there");
        assert_eq!(strip_ansi("cut \u{1b}"), "cut ");
        assert_eq!(strip_ansi("\u{1b}[31"), "");
        assert_eq!(strip_ansi("caf\u{e9} \u{2192} ok"), "caf\u{e9} \u{2192} ok");
    }

    #[test]
    fn a_sequence_is_read_by_its_grammar_and_never_eats_the_words_after_it() {
        // A character set is an intermediate and a final: neither is a letter of the words.
        assert_eq!(strip_ansi("\u{1b}(B\u{1b}[m"), "");
        assert_eq!(strip_ansi("a\u{1b}(0b"), "ab");
        // A string with no end ends with its line (a line has no break in it here, so the words after it are the next ones).
        assert_eq!(strip_ansi("a\u{1b}]0;title\nb"), "ab");
        // A control sequence that has no final byte ends at the byte that is none, and `hello` stays whole.
        assert_eq!(strip_ansi("\u{1b}[31\nhello"), "hello");
        // A device string goes with its body; the C1 forms of a control sequence and of a string are read as the others are.
        assert_eq!(strip_ansi("\u{1b}Pq#0;2;0;0;0\u{1b}\\after"), "after");
        assert_eq!(strip_ansi("\u{9b}31mred\u{9d}0;title\u{9c}!"), "red!");
    }

    #[test]
    fn what_a_command_printed_has_no_escapes_and_the_lines_left_out_are_counted() {
        let (printed, left) = printed(&[Detail::Output("a".into()), Detail::Left(40), Detail::Output("\u{1b}[32mz\u{1b}[0m".into()), Detail::Exit(1), Detail::More(2)]);
        assert_eq!((printed, left), (lines(&["a", "z"]), 42));
    }

    fn call(kind: &str, title: &str) -> Tool {
        let Item::Tool(tool) = tool("t", kind, None, ToolState::Done) else { unreachable!() };
        Tool { title: title.into(), ..tool }
    }

    #[test]
    fn a_title_is_a_verb_of_the_kind_and_how_it_goes_and_what_it_was_done_to() {
        let said = |kind: &str, title: &str, state| words(&call(kind, title), state);
        assert_eq!(said("read", "Read src/main.rs", ToolState::Done), ("Read".into(), "src/main.rs".into()));
        assert_eq!(said("read", "src/main.rs", ToolState::Running), ("Reading".into(), "src/main.rs".into()));
        assert_eq!(said("execute", "`cargo test --release`", ToolState::Done), ("Ran".into(), "cargo test --release".into()));
        assert_eq!(said("execute", "Run cargo build", ToolState::Running), ("Running".into(), "cargo build".into()));
        assert_eq!(said("execute", "Bash: ls -la", ToolState::Failed), ("Ran".into(), "ls -la".into()));
        // A call that was stopped did not do it: the verb says what it was to do. A command says it was stopped: its plain `Run` read as a command that had finished (mended to the new fact).
        assert_eq!(said("execute", "cargo build", ToolState::Stopped), ("Stopped".into(), "cargo build".into()));
        assert_eq!(said("fetch", "Fetch https://a.io", ToolState::Stopped).0, "Fetch");
        assert_eq!(said("edit", "Edit src/chat.rs", ToolState::Done), ("Edited".into(), "src/chat.rs".into()));
        assert_eq!(said("edit", "Write NOTES.md", ToolState::Done), ("Wrote".into(), "NOTES.md".into()));
        assert_eq!(said("edit", "Write NOTES.md", ToolState::Running), ("Writing".into(), "NOTES.md".into()));
        // Mended to the new words: a search is said as its pattern and where, with no quote of the command line.
        assert_eq!(said("search", "grep \"fn main\" src", ToolState::Done), ("Searched".into(), "fn main in src".into()));
        assert_eq!(said("fetch", "Fetch https://example.com/docs", ToolState::Done), ("Fetched".into(), "https://example.com/docs".into()));
        assert_eq!(said("delete", "Delete old.rs", ToolState::Done), ("Deleted".into(), "old.rs".into()));
        // A title that is only the verb is its own object; a word that is not a verb of the kind stays.
        assert_eq!(said("read", "Read", ToolState::Done).1, "Read");
        assert_eq!(said("read", "Reader of files", ToolState::Done).1, "Reader of files");
        assert_eq!(said("execute", "", ToolState::Done).1, "");
    }

    #[test]
    fn an_execute_title_with_its_own_leading_verb_has_no_double_verb() {
        let said = |title: &str, state| words(&call("execute", title), state);
        assert_eq!(
            said("Reading opencode's latest full answer", ToolState::Done),
            ("Reading".into(), "opencode's latest full answer".into()),
        );
        assert_eq!(
            said("Reading opencode's latest full answer", ToolState::Running),
            ("Reading".into(), "opencode's latest full answer".into()),
        );
        assert_eq!(said("Listing files in src/", ToolState::Done), ("Listing".into(), "files in src/".into()));
        assert_eq!(said("Checking git status", ToolState::Done), ("Checking".into(), "git status".into()));
        assert_eq!(said("Inspecting the build output", ToolState::Done), ("Inspecting".into(), "the build output".into()));
        assert_eq!(said("Read opencode's latest full answer", ToolState::Done), ("Read".into(), "opencode's latest full answer".into()));
        // Bare tool words (`Run`, `Bash`, `Shell`, `Execute`, `Terminal`) are stripped and replaced by `Ran`/`Running`.
        assert_eq!(said("Run git status -sb", ToolState::Done), ("Ran".into(), "git status -sb".into()));
        assert_eq!(said("Terminal: git status -sb", ToolState::Done), ("Ran".into(), "git status -sb".into()));
        // Plain shell commands still get `Ran` / `Running`.
        assert_eq!(said("git status -sb", ToolState::Done), ("Ran".into(), "git status -sb".into()));
        assert_eq!(said("cargo test --locked", ToolState::Running), ("Running".into(), "cargo test --locked".into()));
        // Mended to the new fact (b1665): the shell that was started only to run a command is not the command, and a command that only looks is
        // said as what it does: this was `Ran /bin/zsh -lc 'ls'`. The command as it was worded is kept for the card of the row
        // (`command_looks_tests.rs`).
        assert_eq!(said("/bin/zsh -lc 'ls'", ToolState::Done), ("Listed".into(), "files".into()));
        assert_eq!(said("/bin/zsh -lc 'cargo test'", ToolState::Done), ("Ran".into(), "cargo test".into()));
        assert_eq!(said("./scripts/run.sh", ToolState::Done), ("Ran".into(), "./scripts/run.sh".into()));
    }

    #[test]
    fn a_path_is_a_folder_said_quietly_and_a_name() {
        assert_eq!(split_path("src/workspace/card.rs"), ("src/workspace/", "card.rs"));
        assert_eq!(split_path("/Users/me/p/NOTES.md"), ("/Users/me/p/", "NOTES.md"));
        assert_eq!(split_path("Cargo.toml"), ("", "Cargo.toml"));
        assert_eq!(split_path("`src/a.rs`"), ("src/", "a.rs"));
        assert_eq!(split_path("src/"), ("", "src/"));
        assert_eq!(split_path(""), ("", ""));
    }

    #[test]
    fn the_lines_that_a_read_began_and_ended_at_are_told_by_the_numbers_the_tool_put_before_them() {
        assert_eq!(range(&lines(&["    10\tfn a() {", "    11\t}", "    12\t"])), Some((10, 12)));
        assert_eq!(range(&lines(&["     1\u{2192}use x;", "     2\u{2192}"])), Some((1, 2)));
        assert_eq!(range(&lines(&["fn a() {", "}"])), None);
        assert_eq!(range(&lines(&["3 apples", "4 pears"])), None);
        assert_eq!(range(&lines(&["    12\ta", "    11\tb"])), None);
        assert_eq!(range(&[]), None);
    }

    #[test]
    fn a_search_that_prints_places_has_them_as_places_and_what_else_it_says_as_words() {
        let (found, others) = hits(&lines(&["src/chat.rs:12:fn main() {", "src/chat_ui.rs:340", "README.md", "", "No matches in docs", "a:b", "weird path/with space.rs:3:x"]));
        assert_eq!(
            found,
            [
                Hit { path: "src/chat.rs".into(), line: Some(12) },
                Hit { path: "src/chat_ui.rs".into(), line: Some(340) },
                Hit { path: "README.md".into(), line: None },
            ]
        );
        assert_eq!(others, ["No matches in docs", "a:b", "weird path/with space.rs:3:x"]);
        // A time is not a place, nor is a sentence that has a dot in it.
        assert!(hits(&lines(&["12:30:45 started", "Done."])).0.is_empty());
        assert_eq!(hits(&lines(&["src/x.rs:7:"])).0, [Hit { path: "src/x.rs".into(), line: Some(7) }]);
    }

    #[test]
    fn a_fetch_is_a_host_a_path_and_what_the_page_is_called_when_it_says() {
        let got = page("Fetch https://docs.example.com/guide/start?x=1#top", &lines(&["HTTP/1.1 404 Not Found", "<title> The Guide </title>", "body"])).unwrap();
        assert_eq!((got.host.as_str(), got.path.as_str()), ("docs.example.com", "/guide/start?x=1#top"));
        assert_eq!((got.title.as_deref(), got.status), (Some("The Guide"), Some(404)));
        let got = page("WebFetch `https://example.com`.", &lines(&["# Example Domain", "text"])).unwrap();
        assert_eq!((got.url.as_str(), got.host.as_str(), got.path.as_str(), got.title.as_deref(), got.status), ("https://example.com", "example.com", "", Some("Example Domain"), None));
        assert_eq!(page("Fetch https://u:p@host.io:8080/x", &lines(&["Status: 200 OK", "Title: Hi"])).map(|got| (got.host, got.status, got.title)), Some(("host.io:8080".into(), Some(200), Some("Hi".into()))));
        // What is not a web address is not opened.
        assert_eq!(page("Fetch ftp://example.com/x", &[]), None);
        assert_eq!(page("Fetch example.com", &[]), None);
        assert_eq!(page("Fetch https://", &[]), None);
        assert_eq!(page("Fetch https://example.com/", &lines(&["HTTP/2 99999", "Status: 700"])).map(|got| got.status), Some(None));
        let unicode = page("Fetch https://example.com/", &lines(&["\u{0130} <title>The Guide</title>"])).unwrap();
        assert_eq!(unicode.title.as_deref(), Some("The Guide"));
    }

    #[test]
    fn a_tool_of_a_server_is_its_server_and_its_tool() {
        assert_eq!(server_of("mcp__github__search_issues"), Some(("github".into(), "search_issues".into())));
        assert_eq!(server_of("mcp__fs__read__file"), Some(("fs".into(), "read__file".into())));
        assert_eq!(server_of("Tool: github/get_issue"), Some(("github".into(), "get_issue".into())));
        // A title that says two names with a colon names no server here: the adapter of Claude Code from 0.109 words a tool of a server so, and omp words every tool so
        // (`bash: cargo test`), so a colon cannot tell a server from a program. What the engine tells for the first is the programmatic name (`acp::dialect::normalize_title`).
        for none in ["mcp__github", "mcp____x", "Tool: nothing", "Read a.rs", "", "github: create_issue", "bash: cargo test"] {
            assert_eq!(server_of(none), None, "{none:?}");
        }
    }

    #[test]
    fn the_names_of_a_server_and_its_tool_are_read_out_of_the_title_without_copying_them() {
        for (title, want) in [
            ("mcp__github__search_issues", Some(("github", "search_issues"))),
            ("  mcp__github__search_issues  ", Some(("github", "search_issues"))),
            ("mcp__fs__read__file", Some(("fs", "read__file"))),
            ("Tool: github/get_issue", Some(("github", "get_issue"))),
            ("Tool:  github /get_issue ", Some(("github", "get_issue"))),
            ("mcp__github", None),
            ("Tool: nothing", None),
            ("bash: cargo test", None),
        ] {
            let got = server_and_tool(title);
            assert_eq!(got, want, "{title:?}");
            if let Some((server, tool)) = got {
                let whole = title.as_bytes().as_ptr_range();
                assert!(whole.contains(&server.as_ptr()) && whole.contains(&tool.as_ptr()), "{title:?}: the names are parts of the title");
            }
        }
    }

    #[test]
    fn the_steps_of_a_child_are_with_the_call_that_began_it_in_the_order_they_came() {
        let items = vec![
            user(),
            tool("t1", SUBAGENT, None, ToolState::Running),
            tool("t2", SUBAGENT, None, ToolState::Running),
            tool("a", "read", Some("t1"), ToolState::Done),
            tool("b", "read", Some("t2"), ToolState::Running),
            tool("c", "execute", Some("t1"), ToolState::Failed),
            tool("plain", "read", None, ToolState::Done),
        ];
        let tree = Tree::of(&items);
        assert_eq!((tree.steps(1), tree.steps(2)), (&[3, 5][..], &[4][..]));
        assert_eq!((tree.parent(3), tree.parent(4), tree.parent(1), tree.parent(6)), (Some(1), Some(2), None, None));
        assert_eq!(tree.family(&items, 1), Family { calls: 2, running: 0, failed: 1 });
        assert_eq!(tree.family(&items, 2), Family { calls: 1, running: 1, failed: 0 });
        assert_eq!(tree.family(&items, 6), Family::default());
        assert_eq!(tree.running(&items), 2);
        assert_eq!(running_words(tree.running(&items)).as_deref(), Some("2 subagents running"));
    }

    #[test]
    fn a_step_that_is_told_before_its_call_is_still_its_step_and_a_step_of_another_turn_is_not() {
        let items = vec![
            user(),
            tool("late", "read", Some("t1"), ToolState::Running),
            tool("t1", SUBAGENT, None, ToolState::Running),
            done(),
            user(),
            // The next turn numbers its calls again: this one is of no call of the turn before.
            tool("x", "read", Some("t1"), ToolState::Done),
        ];
        let tree = Tree::of(&items);
        assert_eq!((tree.parent(1), tree.steps(2)), (Some(2), &[1][..]));
        assert_eq!(tree.parent(5), None);
        // A step of a call that is not one that starts a child is shown where it is.
        let items = vec![user(), tool("r", "read", None, ToolState::Done), tool("s", "read", Some("r"), ToolState::Done), tool("m", "read", Some("nobody"), ToolState::Done)];
        let tree = Tree::of(&items);
        assert_eq!((tree.parent(2), tree.parent(3)), (None, None));
    }

    #[test]
    fn calls_that_are_steps_of_each_other_round_and_round_are_shown_as_they_are_and_a_call_is_not_its_own_step() {
        let items = vec![tool("a", SUBAGENT, Some("b"), ToolState::Running), tool("b", SUBAGENT, Some("a"), ToolState::Running), tool("c", SUBAGENT, Some("c"), ToolState::Running)];
        let tree = Tree::of(&items);
        // Each is of no call that holds it; no row is lost.
        assert!((0..3).all(|at| tree.parent(at).is_none() || tree.parent(tree.parent(at).unwrap()).is_none()), "{tree:?}");
        assert_eq!(tree.parent(2), None);
        assert!(tree.family(&items, 0).calls <= 1);
        assert!(tree.running(&items) >= 1);
        // A chain of children of children has the calls of all its levels.
        let mut deep = vec![user(), tool("t0", SUBAGENT, None, ToolState::Running)];
        for level in 1..6 {
            deep.push(tool(&format!("t{level}"), SUBAGENT, Some(&format!("t{}", level - 1)), ToolState::Running));
        }
        deep.push(tool("leaf", "read", Some("t5"), ToolState::Done));
        let tree = Tree::of(&deep);
        assert_eq!(tree.family(&deep, 1), Family { calls: 6, running: 5, failed: 0 });
    }

    #[test]
    fn a_call_that_never_ended_is_not_at_work_in_a_turn_that_is_over() {
        let items = vec![user(), tool("t1", SUBAGENT, None, ToolState::Running), tool("a", "read", Some("t1"), ToolState::Running), done(), user(), tool("t2", SUBAGENT, None, ToolState::Running)];
        let tree = Tree::of(&items);
        assert_eq!((tree.state(&items, 1), tree.state(&items, 2)), (ToolState::Stopped, ToolState::Stopped));
        // The turn that goes on has its calls at work.
        assert_eq!(tree.state(&items, 5), ToolState::Running);
        assert_eq!(tree.family(&items, 1), Family { calls: 1, running: 0, failed: 0 });
        assert_eq!(tree.running(&items), 1);
        // What came to its end is as it ended.
        let items = vec![user(), tool("t", SUBAGENT, None, ToolState::Failed), done()];
        assert_eq!(Tree::of(&items).state(&items, 1), ToolState::Failed);
    }

    #[test]
    fn what_a_child_holds_changes_the_signature_of_its_call_and_nothing_else_does() {
        let items = |state| vec![user(), tool("t1", SUBAGENT, None, ToolState::Running), tool("a", "read", Some("t1"), state), tool("z", "read", None, ToolState::Running)];
        let one = items(ToolState::Running);
        let (tree, other) = (Tree::of(&one), items(ToolState::Done));
        let changed = Tree::of(&other);
        assert_ne!(tree.signature(&one, 1), changed.signature(&other, 1));
        assert_eq!(tree.signature(&one, 1), Tree::of(&one).signature(&one, 1));
        assert_eq!(tree.signature(&one, 3), changed.signature(&other, 3));
    }

    #[test]
    fn the_words_for_what_is_at_work() {
        assert_eq!((running_words(0), running_words(1).as_deref(), running_words(12).as_deref()), (None, Some("1 subagent running"), Some("12 subagents running")));
        assert_eq!((calls_words(1), calls_words(0), calls_words(14)), ("1 call".into(), "0 calls".into(), "14 calls".into()));
    }

    fn plan(steps: &[(&str, StepStatus)]) -> Item {
        Item::Plan(steps.iter().map(|(what, status)| Step { what: (*what).into(), status: *status }).collect())
    }

    #[test]
    fn the_plan_is_pinned_while_it_has_steps_to_take_and_is_gone_the_moment_it_is_done() {
        let begun = vec![user(), plan(&[("Read", StepStatus::Doing), ("Change", StepStatus::Pending)])];
        let got = strip(&begun, 0, true).unwrap();
        assert_eq!(((got.done, got.of), got.item, got.doing.as_deref()), ((0, 2), 1, Some("Read")));
        let half = vec![user(), plan(&[("Read", StepStatus::Done), ("Change", StepStatus::Doing)])];
        assert_eq!(strip(&half, 0, true).map(|got| (got.done, got.of)), Some((1, 2)));
        // All of it done: nothing is said, the card in the conversation has the six of six.
        let all = vec![user(), plan(&[("Read", StepStatus::Done), ("Change", StepStatus::Done)])];
        assert!(strip(&all, 0, true).is_none(), "no `Plan done` over the field under a card that says 2/2");
        // Not even for a plan that was at work a moment before: the strip keeps no memory of it.
        assert!(strip(&begun, 0, true).is_some());
        assert!(strip(&all, 0, true).is_none());
    }

    #[test]
    fn a_plan_of_a_turn_before_or_without_steps_or_of_a_turn_that_is_over_is_not_pinned() {
        let old = vec![user(), plan(&[("Read", StepStatus::Doing)]), done(), user(), Item::Said("hi".into())];
        assert!(strip(&old, 0, true).is_none());
        assert!(strip(&[user(), plan(&[])], 0, true).is_none());
        assert!(strip(&[], 0, true).is_none());
        // The last of the plans of a turn is the one; a turn that is over with a step not taken has no strip.
        let two = vec![user(), plan(&[("A", StepStatus::Doing)]), plan(&[("A", StepStatus::Done), ("B", StepStatus::Pending)])];
        let got = strip(&two, 0, true).unwrap();
        assert_eq!((got.item, got.done, got.of, got.doing), (2, 1, 2, None));
        assert!(strip(&two, 0, false).is_none(), "the agent is not at it");
        // Another plan of the same turn that is not done is what is said.
        let next = vec![user(), plan(&[("A", StepStatus::Done), ("B", StepStatus::Done)]), plan(&[("C", StepStatus::Doing)])];
        assert_eq!(strip(&next, 0, true).map(|got| (got.done, got.of)), Some((0, 1)));
    }

    #[cfg(unix)]
    #[test]
    fn hunks_are_split_and_reverted_with_conflict_detection() {
        let details = vec![
            Detail::File("src/parser.rs".into()),
            Detail::Same("fn parse(s: &str) {".into()),
            Detail::Removed("    old_call(s);".into()),
            Detail::Added("    new_call(s);".into()),
            Detail::Same("}".into()),
            Detail::Skip(10),
            Detail::Same("fn helper() {".into()),
            Detail::Added("    trace();".into()),
            Detail::Same("}".into()),
        ];
        let hunks = hunks_from_details(None, &details);
        assert_eq!(hunks.len(), 2);
        assert_eq!((hunks[0].index, hunks[0].path.as_deref(), hunks[0].added, hunks[0].removed), (0, Some("src/parser.rs"), 1, 1));
        assert_eq!((hunks[1].index, hunks[1].skipped_before, hunks[1].added, hunks[1].removed), (1, Some(10), 1, 0));

        let on_disk = "fn parse(s: &str) {\n    new_call(s);\n}\n\nfn helper() {\n    trace();\n}\n";
        let reverted_first = patch_content_with_hunk(on_disk, "src/parser.rs", &hunks[0], true).unwrap();
        assert_eq!(reverted_first, "fn parse(s: &str) {\n    old_call(s);\n}\n\nfn helper() {\n    trace();\n}\n");

        // Conflict when the file on disk was modified since the hunk.
        let modified = "fn parse(s: &str) {\n    hand_edited(s);\n}\n";
        assert!(patch_content_with_hunk(modified, "src/parser.rs", &hunks[0], true).is_err());

        // Reverting all hunks of a turn on disk in a temp dir.
        let dir = std::env::temp_dir().join(format!("cursio-hunk-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let file_path = dir.join("src/parser.rs");
        std::fs::write(&file_path, on_disk).unwrap();

        let turn_hunks: Vec<(Option<String>, ToolHunk)> = hunks.into_iter().map(|h| (None, h)).collect();
        let count = revert_turn_hunks(&dir, &turn_hunks).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            std::fs::read_to_string(&file_path).unwrap(),
            "fn parse(s: &str) {\n    old_call(s);\n}\n\nfn helper() {\n}\n"
        );

        let outside = std::env::temp_dir().join(format!("cursio-hunk-outside-{}", std::process::id()));
        std::fs::write(&outside, "secret\n").unwrap();
        let link = dir.join("link.txt");
        let _ = std::os::unix::fs::symlink(&outside, &link);
        for bad in ["../outside.txt", outside.to_str().unwrap(), "link.txt"] {
            let hunk = ToolHunk { index: 0, path: Some(bad.into()), skipped_before: None, added: 1, removed: 1, lines: vec![Detail::Removed("pwned".into()), Detail::Added("secret".into())], starts: None, made: false };
            assert!(revert_hunk(&dir, None, &hunk).is_err(), "must reject {bad}");
        }
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "secret\n");
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&dir);

        // A hunk cut short by Detail::More is not emitted, and an ambiguous multi-match hunk with Skip is rejected.
        assert!(hunks_from_details(Some("a.rs"), &[Detail::Added("x".into()), Detail::More(5)]).is_empty());
        let dup = ToolHunk { index: 0, path: Some("a.rs".into()), skipped_before: Some(2), added: 1, removed: 0, lines: vec![Detail::Added("dup();".into())], starts: None, made: false };
        assert!(patch_content_with_hunk("dup();\nother();\ndup();\n", "a.rs", &dup, true).is_err());
    }

    // A hunk that has lines left out in the middle of it (`Detail::Cut`) is not emitted either, nor what stands after the words that say so up to the next file
    // or gap: reverting the part that is told would put back a part that is not the whole. The hunks that are whole, before it and after it, are.
    #[test]
    fn a_hunk_with_a_cut_in_it_is_not_emitted_and_the_whole_ones_around_it_are() {
        let (rem, add) = (|text: &str| Detail::Removed(text.into()), |text: &str| Detail::Added(text.into()));
        let details = vec![
            Detail::File("a.rs".into()),
            rem("one"),
            add("uno"),
            Detail::Skip(40),
            rem("old"),
            Detail::Cut { added: 0, removed: 90, files: 0 },
            add("new"),
            Detail::Cut { added: 90, removed: 0, files: 0 },
            Detail::Skip(3),
            rem("last"),
            add("final"),
            Detail::File("b.rs".into()),
            rem("x"),
            Detail::Cut { added: 0, removed: 5, files: 0 },
            add("y"),
            Detail::File("c.rs".into()),
            rem("p"),
            add("q"),
        ];
        let hunks = hunks_from_details(None, &details);
        let told: Vec<(Option<&str>, usize, usize, Option<usize>)> = hunks.iter().map(|hunk| (hunk.path.as_deref(), hunk.added, hunk.removed, hunk.skipped_before)).collect();
        assert_eq!(told, [(Some("a.rs"), 1, 1, None), (Some("a.rs"), 1, 1, Some(3)), (Some("c.rs"), 1, 1, None)], "{told:?}");
        // A change that is one hunk, cut in its first stretch, gives none at all.
        let rewrite = vec![Detail::File("r.rs".into()), rem("a"), Detail::Cut { added: 0, removed: 2_999, files: 0 }, add("b"), Detail::Cut { added: 2_999, removed: 0, files: 0 }];
        assert!(hunks_from_details(None, &rewrite).is_empty());
    }
}
