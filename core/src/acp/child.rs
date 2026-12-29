use super::*;

// ---- calls that start a child agent, and the calls that a child agent makes ---------------------------------------
//
// An agent can hand a piece of its work to another agent (a subagent, a child), and says that as a tool call like any other: Claude Code's
// `Task` (now `Agent`), OpenCode's `task`, omp's `task`. What the child does in its turn is told as calls of their own, which Claude Code's
// adapter marks with the id of the call that began the child (`parentToolUseId`, in `_meta.claudeCode`); omp and OpenCode do not say it in
// ACP, and for them the call that began the child is all there is. Each shape is read here by what is in it and not by who sent it.

/// The keys under which an update says which call it is a step of.
const PARENT_KEYS: [&str; 6] = [
    "parentToolUseId",
    "parent_tool_use_id",
    "parentToolCallId",
    "parent_tool_call_id",
    "parentId",
    "parent_id",
];

/// The names under which agents call the tool that starts a child, as `_meta` or `name` say it (case does not matter). `spawn_subagent` is the unified `cursor-agent`'s (2.0.9), `invoke_subagent`
/// is Antigravity's (its frames carry the tool as `name`), `run_subagent` is Devin's (its frames carry it in `_meta["cognition.ai/inferenceToolName"]`, which `dialect::tool_name_of` reads) and `invoke_agent`
/// is Gemini CLI's (its name is only in the id of the call, `NAME__NAME_TIME`).
const CHILD_TOOLS: [&str; 11] = ["task", "agent", "subagent", "sub_agent", "spawn_agent", "spawnagent", "delegate", "spawn_subagent", "invoke_subagent", "run_subagent", "invoke_agent"];

/// What kind of call that starts a child it is, as the window is told: a kind of its own, since none of those of the protocol says it.
pub(super) const KIND: &str = "subagent";

/// The call that an update says it is a step of: the `parentToolUseId` / `parentToolCallId` that adapters put in `_meta`
/// (`claudeCode`, `cursor`, `codex`, `opencode`, `pi`), in `_meta` itself, or on the update, in any of the spellings that agents use.
pub(super) fn parent_of(update: &Value) -> Option<String> {
    let meta = update.get("_meta");
    [
        meta.and_then(|meta| meta.get("claudeCode")),
        meta.and_then(|meta| meta.get("cursor")),
        meta.and_then(|meta| meta.get("codex")),
        meta.and_then(|meta| meta.get("opencode")),
        meta.and_then(|meta| meta.get("pi")),
        meta,
        Some(update),
    ]
    .into_iter()
    .flatten()
    .find_map(|place| PARENT_KEYS.iter().find_map(|key| text(place, key).filter(|id| !id.is_empty())))
    .map(str::to_string)
}

/// The name that the agent calls the tool by: `_meta` (`claudeCode`, `cursor`, `codex`, `opencode`, `pi`, and Devin's key), or the `name` of the call.
pub(super) fn name_of(update: &Value) -> Option<String> {
    dialect::tool_name_of(update).or_else(|| structured_child_name(update))
}

/// The unified `cursor-agent` (2.0.9) marks each of its calls in `_meta["x.ai/tool"]` with a `name` and a `kind`, and gives the call that starts a helper the kind `task` (its name is
/// `spawn_subagent`). The name is read for that kind alone, and on every frame of the call: only its first frame is titled with the name, and the later ones carry the helper's description.
fn structured_child_name(update: &Value) -> Option<String> {
    let tool = update.get("_meta")?.get("x.ai/tool")?;
    if text(tool, "kind") != Some("task") {
        return None;
    }
    text(tool, "name").map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
}

/// Whether a name is that of a tool that starts a child agent.
fn is_child_tool(name: &str) -> bool {
    CHILD_TOOLS.iter().any(|known| name.eq_ignore_ascii_case(known))
}

/// A line of text, cut to what a row can say.
fn brief(words: &str, most: usize) -> Option<String> {
    let line = words.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(cut(line, most))
}

/// The tasks that an input hands out, where it is omp's batch (`tasks[]`, each with an `assignment`, or with an `agent` on the call).
fn batch(input: &Value) -> Option<&Vec<Value>> {
    let has_agent = text(input, "agent").is_some_and(|agent| !agent.trim().is_empty());
    input.get("tasks").and_then(Value::as_array).filter(|tasks| {
        !tasks.is_empty()
            && (tasks.iter().all(|task| task.get("assignment").is_some())
                || (has_agent && tasks.iter().all(|task| task.get("description").is_some() || task.get("id").is_some())))
    })
}

/// Whether `input` is an `omp` `task` call input (`agent` with `tasks`, `context`, or `assignment`).
fn is_omp_task_input(input: &Value) -> bool {
    batch(input).is_some()
        || (text(input, "agent").is_some_and(|agent| !agent.trim().is_empty())
            && (input.get("context").is_some() || input.get("assignment").is_some()))
}

/// Extracts the `<agent>` role from an omp task title like `"Task (explore)"` or `"Task (code-review): Check diff"`.
fn title_task_agent(title: &str) -> Option<String> {
    let rest = title.trim().strip_prefix("Task (").or_else(|| title.trim().strip_prefix("task ("))?;
    let (agent, after) = rest.split_once(')')?;
    let after = after.trim();
    if !after.is_empty() && !after.starts_with(':') {
        return None;
    }
    let agent = agent.trim();
    (!agent.is_empty()).then(|| cut(agent, 40))
}

/// Where a child agent is in its life, as Codex's adapter words it for a client that has no sessions of subagents of its own: one
/// activity of the child for each of these, titled `Start subagent NAME`, `Interact with subagent NAME`, `Interrupt subagent NAME`
/// and `Complete subagent NAME` (NAME is the last word of the child's path), with the child's thread and path as its input and no
/// word of what it was sent to do: that is in the input of the `spawnAgent` call that began it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Started,
    Interacted,
    Interrupted,
    Completed,
}

/// The stage and the name of the child that a title of Codex's adapter tells of, when it is one.
pub fn stage_of(title: &str) -> Option<(Stage, &str)> {
    const WORDS: [(&str, Stage); 4] = [
        ("Start subagent ", Stage::Started),
        ("Interact with subagent ", Stage::Interacted),
        ("Interrupt subagent ", Stage::Interrupted),
        ("Complete subagent ", Stage::Completed),
    ];
    let title = title.trim();
    WORDS.iter().find_map(|(prefix, stage)| title.strip_prefix(prefix).map(|name| (*stage, name.trim()))).filter(|(_, name)| !name.is_empty())
}

/// What kind of child agent a call starts, when it starts one: the `subagent_type` that Claude Code and OpenCode say, or the `agent` of
/// omp, or nothing (an empty word) where the call is a child's but its kind is not said. `None` for any other call. It is a child when its
/// tool is called `Task`, `Agent` or `task`, or its input is shaped like one: a `subagent_type`, or a batch of tasks with assignments.
pub(super) fn agent_of(name: Option<&str>, title: &str, input: Option<&Value>) -> Option<String> {
    let said = |key: &str| input.and_then(|input| text(input, key)).filter(|word| !word.trim().is_empty()).map(|word| cut(word.trim(), 40));
    if let Some(kind) = said("subagent_type")
        .or_else(|| said("subagentType"))
        .or_else(|| said("agent_type"))
        .or_else(|| said("role"))
    {
        return Some(kind);
    }
    if input.is_some_and(is_omp_task_input) {
        return Some(said("agent").or_else(|| title_task_agent(title)).unwrap_or_else(|| "task".to_string()));
    }
    if let Some(kind) = title_task_agent(title) {
        return Some(said("agent").unwrap_or(kind));
    }
    // What Codex's adapter says of a child in its life names the child, whichever stage it is (`stage_of`).
    if let Some((_, name)) = stage_of(title) {
        return Some(cut(name, 40));
    }
    let named = name.is_some_and(is_child_tool) || (name.is_none() && is_child_tool(title.trim()));
    // A tool of that name that was given a task to do (a `prompt`, a `description`) starts a child; one that was given nothing yet may be
    // told of before its input is, and is one all the same by its name. Its kind is said by the `agent` of omp's, the `TypeName` of Antigravity's or the `profile` of Devin's
    // (`subagent_explore`: the plain word is `explore`), which are read for a tool that is named so and for no other (a `profile` is the input of any browser).
    named.then(|| said("agent").or_else(|| said("TypeName")).or_else(|| said("profile").map(|profile| plain_profile(&profile))).unwrap_or_default())
}

/// The kind of helper that a profile names: Devin words it `subagent_explore` and the plain word is the one after the `subagent_`; a profile that is only that, or has no such head, is read as it is.
fn plain_profile(profile: &str) -> String {
    profile.strip_prefix("subagent_").filter(|plain| !plain.trim().is_empty()).unwrap_or(profile).trim().to_string()
}

/// What a call that starts a child was sent to do, in a line, when the input says: its `description`, or, for omp's batch, that of the
/// first task and how many others there are.
pub(super) fn about_of(input: Option<&Value>) -> Option<String> {
    let input = input?;
    if let Some(tasks) = batch(input) {
        let first = tasks
            .iter()
            .find_map(|task| text(task, "description").or_else(|| text(task, "assignment")).or_else(|| text(task, "id")).and_then(|words| brief(words, 120)))?;
        return Some(if tasks.len() > 1 { format!("{first} (+{} more)", tasks.len() - 1) } else { first });
    }
    text(input, "description")
        .or_else(|| text(input, "prompt"))
        .or_else(|| text(input, "assignment"))
        .or_else(|| text(input, "context"))
        .and_then(|words| brief(words, 120))
}

/// The most characters of what a child was sent to do that are told to a window: more is cut here, with an ellipsis, so that one call can never be
/// a report bigger than the wire carries (`osc::REPORT_LIMIT`) however long the agent's brief is.
const MOST_ASSIGNED: usize = 8_000;

/// What a call that starts a child was sent to do, whole and as the agent wrote it, for the card that rests on its row (`t2`): the `prompt` of
/// Claude Code's `Task` (`Prompt` for Antigravity's), the `assignment` of omp's, the `message` of Codex's spawn, the `task` of Devin's. For omp's batch each task is told, under its `description` in
/// bold where that says something other than the task itself. Nothing for an input with no words in it: a call that was sent nothing has no card.
/// Marks that move a terminal are not words and are taken out (a line end and a tab stay).
pub(super) fn assignment_of(input: Option<&Value>) -> Option<String> {
    let input = input?;
    let whole = match batch(input) {
        Some(tasks) => tasks
            .iter()
            .filter_map(|task| {
                let words = text(task, "assignment").or_else(|| text(task, "description"))?.trim();
                if words.is_empty() {
                    return None;
                }
                let name = text(task, "description").or_else(|| text(task, "id")).and_then(|name| brief(name, 80));
                Some(match name {
                    Some(name) if name != words => format!("**{name}**\n\n{words}"),
                    _ => words.to_string(),
                })
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        None => ["prompt", "Prompt", "assignment", "message", "context", "task"]
            .iter()
            .find_map(|key| text(input, key).map(str::trim).filter(|words| !words.is_empty()))
            .unwrap_or_default()
            .to_string(),
    };
    let whole = whole.replace("\r\n", "\n").replace('\r', "\n");
    let whole: String = whole.chars().filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t')).collect();
    (!whole.trim().is_empty()).then(|| cut(&whole, MOST_ASSIGNED))
}

/// The most characters of what a command is FOR that are told to a window: the row of the command and the live line say it in one line, whatever the agent wrote.
const MOST_PURPOSE: usize = 200;

/// What a command was run FOR, in the agent's own words, where the call carries them (b2311): the `description` that Claude Code's `Bash` and OpenCode's `bash` send beside the
/// `command`. The first line, without the marks that move a terminal, cut to what one line can say. Nothing for a call that has none, or only space: the command line itself is
/// never taken for it, and nothing is made up. The row of the command says these words (`Tool::purpose`), and the live line says them where the command line says too little.
pub(super) fn purpose_of(input: Option<&Value>) -> Option<String> {
    let words = text(input?, "description")?;
    let line = words.lines().map(str::trim).find(|line| !line.is_empty())?;
    let line: String = line.chars().filter(|ch| !ch.is_control()).collect();
    let line = line.trim();
    (!line.is_empty()).then(|| cut(line, MOST_PURPOSE))
}

/// Whether a title says nothing of its own: it is the name of the tool, which is what an agent calls a call that it has told nothing
/// about yet.
pub(super) fn is_generic(title: &str, name: Option<&str>) -> bool {
    let title = title.trim();
    title.is_empty()
        || title == "tool call"
        || is_child_tool(title)
        || (title_task_agent(title).is_some() && !title.contains(':'))
        || name.is_some_and(|name| title.eq_ignore_ascii_case(name))
}

/// How many keys of an input are told, and how long a value is told.
const MOST_KEYS: usize = 3;
const MOST_VALUE: usize = 48;

/// What a call was given, in a line, for a call of a tool that the row cannot say more of: the first keys of its input with their values,
/// each value cut short (`query: is:open label:bug, repo: cursio/cursio, limit: 5`). Nothing for an input that is not an object, or is empty.
pub(super) fn args_of(input: Option<&Value>) -> Option<String> {
    let object = input?.as_object().filter(|object| !object.is_empty())?;
    let told: Vec<String> = object
        .iter()
        .take(MOST_KEYS)
        .map(|(key, value)| {
            let said = match value {
                Value::String(words) => brief(words, MOST_VALUE).unwrap_or_default(),
                Value::Array(items) => format!("[{}]", items.len()),
                Value::Object(fields) => format!("{{{}}}", fields.len()),
                other => other.to_string(),
            };
            format!("{key}: {said}")
        })
        .collect();
    let more = object.len().saturating_sub(MOST_KEYS);
    Some(if more > 0 { format!("{}, +{more} more", told.join(", ")) } else { told.join(", ") })
}

/// Whether a call is of a tool of a server that the agent has (an MCP tool), by how agents word it: Claude Code's and omp's `mcp__server__tool`,
/// Codex's `Tool: server/tool`.
pub(super) fn is_mcp(title: &str, name: Option<&str>) -> bool {
    let words = name.unwrap_or(title);
    words.starts_with("mcp__") || title.starts_with("mcp__") || title.starts_with("Tool: ")
}

/// A child process placed in its own process group (`pgid == pid`) so that terminating it also cleans up any backgrounded
/// subagent processes it spawned, even if the leader process exits before its descendants.
#[cfg(any(test, test_support))]
#[cfg(unix)]
pub(super) struct ManagedChild {
    child: std::process::Child,
    group: i32,
    reaped: Option<std::process::ExitStatus>,
}

#[cfg(any(test, test_support))]
#[cfg(unix)]
impl ManagedChild {
    #[cfg(unix)]
    pub(super) fn spawn(cmd: &mut std::process::Command) -> std::io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
        let child = cmd.spawn()?;
        let group = child.id() as i32;
        Ok(Self { child, group, reaped: None })
    }

    /// Sends `SIGTERM` to the entire process group (`-group`), waits up to `grace` for all members of the group to exit,
    /// escalates to `SIGKILL` on `-group` if any member remains alive, and reaps the leader process.
    #[cfg(unix)]
    pub(super) fn kill_and_wait(&mut self, grace: Duration) -> Option<std::process::ExitStatus> {
        if self.group > 0 {
            // Always signal `-group`, even if the leader has already exited, so backgrounded descendants receive SIGTERM.
            unsafe {
                libc::kill(-self.group, libc::SIGTERM);
            }
            let deadline = Instant::now() + grace;
            while Instant::now() < deadline {
                if self.reaped.is_none()
                    && let Ok(Some(status)) = self.child.try_wait()
                {
                    self.reaped = Some(status);
                }
                if self.reaped.is_some() && unsafe { libc::kill(-self.group, 0) } != 0 {
                    return self.reaped;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            if self.reaped.is_none() || unsafe { libc::kill(-self.group, 0) } == 0 {
                unsafe {
                    libc::kill(-self.group, libc::SIGKILL);
                }
            }
        }
        if self.reaped.is_none() {
            self.reaped = self.child.wait().ok();
        }
        self.reaped
    }
}

// ---- OpenCode 2: the helper's own session, told on the session of the turn that began it --------------------------------
//
// With `agentCapabilities._meta["opencode/child-session-updates"]` OpenCode 2 tells what a helper (its `subagent` tool) does as updates of the SESSION OF THE TURN, each marked in `_meta`
// with the helper's session, and the calls that the helper makes are named `ses_X:call_Y` (the helper's session, the call it made). What the call that started the helper says of it is one
// word, `rawOutput.metadata.sessionID`, in its LAST update, and that update has none of the input (`agent`, `description`, `prompt`) that the first ones said.

/// The `_meta` key under which OpenCode 2 says that an update is a step of a helper's own session: `{id, parentID, depth, title}` (the helper's session, the session that began it,
/// how deep it is, what it is called). The same key marks a session of a helper in a page of `session/list`.
pub(super) const CHILD_SESSION: &str = "opencode/child-session";

/// The session of the helper that an update is a step of, where the agent says it: `_meta["opencode/child-session"].id`, or, for a call, the session in front of the colon of its id
/// (`ses_X:call_Y`). None for an update of the session's own, and for an id with a colon that does not begin as a session of OpenCode's does.
pub(super) fn helper_session_of(update: &Value) -> Option<&str> {
    let by_meta = update.get("_meta").and_then(|meta| meta.get(CHILD_SESSION)).and_then(|child| text(child, "id")).filter(|id| !id.is_empty());
    by_meta.or_else(|| {
        let (session, call) = text(update, "toolCallId")?.split_once(':')?;
        (session.starts_with("ses_") && !call.is_empty()).then_some(session)
    })
}

/// Whether an update is a step or a word of a helper of Claude Code's: its adapter stamps each of them with the id of the call that began the helper (`_meta.claudeCode.parentToolUseId`), also
/// those that come after the answer of the turn, while a helper that runs in the background goes on.
pub(super) fn is_claude_helper_step(update: &Value) -> bool {
    update.get("_meta").and_then(|meta| meta.get("claudeCode")).and_then(|claude| text(claude, "parentToolUseId")).is_some_and(|id| !id.is_empty())
}

/// The call by which a helper of Claude Code hands its answer back to the model that started it: the answer is its `message`.
const HANDBACK: &str = "SubagentHandback";

/// How the end of a foreground helper's card begins in Claude Code's adapter: a sentence for the model, which says that the helper's report came to it as a message.
const DELIVERED: &str = "This agent's report was delivered to you";

/// How the end of a background helper's card begins: the launch, in words for the model (it is told that the result is internal, to keep the helper's id to itself, and to wait for a notice).
const LAUNCHED: &str = "Async agent launched successfully";

/// What a helper of Claude Code reported, as the `message` of its `SubagentHandback` call, where `name` is the tool's name that the adapter stamps and `title` what the call is shown as. None for any
/// other call, and for a message with nothing in it.
pub(super) fn handback_report(name: Option<&str>, title: &str, input: Option<&Value>) -> Option<String> {
    if name != Some(HANDBACK) && title != HANDBACK {
        return None;
    }
    let message = input?.get("message")?.as_str()?.trim();
    (!message.is_empty()).then(|| message.to_string())
}

/// Takes out of the end of a helper's card what Claude Code's adapter wrote there for the model that started the helper, which a person should not read: where a foreground helper handed its report back the
/// card ends with "This agent's report was delivered to you as a message from ... Read it there; it is not repeated here.", and where a background helper was started with "Async agent launched successfully.
/// (This tool result is internal metadata ..." and the helper's own id. The first becomes the report itself, which the helper's own `SubagentHandback` call carried (`report`), and where none came it becomes
/// nothing; the second becomes nothing (the model says in its own words when the helper has ended). Any other end of a card is left as it is.
pub(super) fn without_model_words(content: &mut Vec<Value>, report: Option<String>) {
    let said = content.iter().filter_map(|block| block.get("content").and_then(|inner| text(inner, "text"))).collect::<Vec<_>>().join("\n");
    let said = said.trim_start();
    if said.starts_with(DELIVERED) {
        *content = report.map(|report| vec![json!({"type": "content", "content": {"type": "text", "text": report}})]).unwrap_or_default();
    } else if said.starts_with(LAUNCHED) {
        content.clear();
    }
}

/// The session of the helper that a call began, as the last update of the call says it (`rawOutput.metadata.sessionID`): the key that the helper's steps find the call by.
pub(super) fn helper_began_by(update: &Value) -> Option<&str> {
    update.get("rawOutput").and_then(|output| output.get("metadata")).and_then(|metadata| text(metadata, "sessionID")).filter(|id| !id.is_empty())
}

/// Whether a session of a page of `session/list` is a helper's own (OpenCode 2 marks each in `_meta`): the person made none of them and cannot go back to one.
pub(super) fn is_listed_helper(session: &Value) -> bool {
    session.get("_meta").and_then(|meta| meta.get(CHILD_SESSION)).is_some_and(|child| !child.is_null())
}

#[cfg(unix)]
#[cfg(any(test, test_support))]
impl Drop for ManagedChild {
    fn drop(&mut self) {
        let _ = self.kill_and_wait(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_a_step_belongs_to_is_found_wherever_the_agent_says_it() {
        let claude = json!({"sessionUpdate": "tool_call", "toolCallId": "c", "_meta": {"claudeCode": {"toolName": "Read", "parentToolUseId": "t1"}}});
        assert_eq!(parent_of(&claude).as_deref(), Some("t1"));
        assert_eq!(name_of(&claude).as_deref(), Some("Read"));
        for update in [
            json!({"_meta": {"parentToolUseId": "t2"}}),
            json!({"_meta": {"claudeCode": {"parent_tool_use_id": "t2"}}}),
            json!({"parentToolCallId": "t2"}),
            json!({"_meta": {"parent_tool_call_id": "t2"}}),
        ] {
            assert_eq!(parent_of(&update).as_deref(), Some("t2"), "{update}");
        }
        // Nothing, an empty id and a number are no parent.
        for update in [json!({}), json!({"_meta": {"claudeCode": {"parentToolUseId": ""}}}), json!({"_meta": {"parentToolUseId": 7}}), json!({"_meta": null})] {
            assert_eq!(parent_of(&update), None, "{update}");
        }
        assert_eq!(name_of(&json!({"name": "read_file"})).as_deref(), Some("read_file"));
        assert_eq!(name_of(&json!({"title": "x"})), None);
    }

    #[test]
    fn a_call_that_starts_a_child_is_known_by_its_tool_or_its_input_and_says_what_kind() {
        let claude = json!({"description": "Explore it", "prompt": "Look.", "subagent_type": "Explore"});
        assert_eq!(agent_of(Some("Task"), "Explore it", Some(&claude)).as_deref(), Some("Explore"));
        // The input alone is enough, and so is the name alone, before the input is told.
        assert_eq!(agent_of(None, "x", Some(&claude)).as_deref(), Some("Explore"));
        assert_eq!(agent_of(Some("Task"), "Task", Some(&json!({}))).as_deref(), Some(""));
        assert_eq!(agent_of(Some("Agent"), "Agent", None).as_deref(), Some(""));
        assert_eq!(agent_of(None, "task", None).as_deref(), Some(""));
        // omp: a batch of tasks that have assignments, by the agent that runs them (or the plain one).
        let omp = json!({"agent": "explore", "tasks": [{"id": "A", "description": "Find it", "assignment": "Target: x"}]});
        assert_eq!(agent_of(None, "task", Some(&omp)).as_deref(), Some("explore"));
        let plain = json!({"tasks": [{"id": "A", "assignment": "Do it"}, {"id": "B", "assignment": "Do that"}]});
        assert_eq!(agent_of(None, "Fix both", Some(&plain)).as_deref(), Some("task"));
        // Other calls are not children, whatever they are given: a todo list has tasks too, but no assignments.
        assert_eq!(agent_of(Some("Bash"), "ls", Some(&json!({"command": "ls"}))), None);
        assert_eq!(agent_of(Some("TodoWrite"), "Update todos", Some(&json!({"tasks": [{"content": "a"}]}))), None);
        assert_eq!(agent_of(Some("Read"), "Task list.md", Some(&json!({"file_path": "x"}))), None);
        assert_eq!(agent_of(None, "Run the task", None), None);
        // A long kind is cut and a blank one is none.
        assert_eq!(agent_of(Some("Task"), "t", Some(&json!({"subagent_type": "  "}))).as_deref(), Some(""));
        assert!(agent_of(None, "t", Some(&json!({"subagent_type": "x".repeat(200)}))).is_some_and(|kind| kind.chars().count() <= 40));
    }

    #[test]
    fn what_a_child_was_sent_to_do_is_one_line_and_a_batch_says_how_many_more() {
        assert_eq!(about_of(Some(&json!({"description": "  Explore it\nmore", "prompt": "p"}))).as_deref(), Some("Explore it"));
        assert_eq!(about_of(Some(&json!({"prompt": "\n\nLook at the rows\nand say"}))).as_deref(), Some("Look at the rows"));
        let batch = json!({"tasks": [{"description": "Find it", "assignment": "a"}, {"assignment": "b"}, {"assignment": "c"}]});
        assert_eq!(about_of(Some(&batch)).as_deref(), Some("Find it (+2 more)"));
        assert_eq!(about_of(Some(&json!({"tasks": [{"assignment": "Only one"}]}))).as_deref(), Some("Only one"));
        assert_eq!((about_of(None), about_of(Some(&json!({}))), about_of(Some(&json!("text")))), (None, None, None));
    }

    #[test]
    fn a_title_that_is_the_name_of_the_tool_says_nothing() {
        for title in ["", "  ", "tool call", "Task", "task", "Agent"] {
            assert!(is_generic(title, None), "{title:?}");
        }
        assert!(is_generic("Bash", Some("bash")));
        assert!(!is_generic("Explore the codebase", Some("Task")));
        assert!(!is_generic("Bash", None));
    }

    #[test]
    fn what_a_call_was_given_is_told_by_its_first_keys_each_cut_short() {
        let input = json!({"query": "is:open label:bug", "repo": "cursio/cursio", "limit": 5, "sort": "updated", "page": 2});
        assert_eq!(args_of(Some(&input)).as_deref(), Some("query: is:open label:bug, repo: cursio/cursio, limit: 5, +2 more"));
        assert_eq!(args_of(Some(&json!({"ids": [1, 2, 3], "filter": {"a": 1}}))).as_deref(), Some("ids: [3], filter: {1}"));
        let long = args_of(Some(&json!({"text": "w".repeat(500)}))).unwrap();
        assert!(long.chars().count() < 70, "{long}");
        assert_eq!((args_of(None), args_of(Some(&json!({}))), args_of(Some(&json!([1])))), (None, None, None));
    }

    fn call(id: &str, title: &str, kind: &str, status: &str, meta: Value, input: Value) -> Value {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": status, "_meta": meta, "rawInput": input})
    }

    fn update(id: &str, status: &str, meta: Value, input: Value) -> Value {
        json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status, "_meta": meta, "rawInput": input})
    }

    fn claude(tool: &str, parent: Option<&str>) -> Value {
        match parent {
            Some(parent) => json!({"claudeCode": {"toolName": tool, "parentToolUseId": parent}}),
            None => json!({"claudeCode": {"toolName": tool}}),
        }
    }

    /// What a window is told of the calls, as `(id, title, kind, parent, agent, args)`; `Info` is `+` and `Began` is `*`.
    fn told(draws: Vec<Draw>) -> Vec<String> {
        draws
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Began { id, title, kind, parent, agent, args } => Some(format!("* {id} {title:?} {kind} {parent:?} {agent:?} {args:?}")),
                Draw::Info { id, title, kind, parent, agent, args } => Some(format!("+ {id} {title:?} {kind} {parent:?} {agent:?} {args:?}")),
                Draw::Ended { id, ok, .. } => Some(format!("- {id} {ok}")),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_transcript_tells_a_window_which_calls_start_a_child_and_which_are_steps_of_one() {
        let mut transcript = Transcript::default();
        // Claude Code: the call that starts the child is told at first with nothing of what it was given, and told of again with all of it.
        let began = told(transcript.update(&call("t1", "Task", "think", "pending", claude("Task", None), json!({}))));
        assert_eq!(began, [r#"* t1 "Task" subagent None None None"#]);
        let given = json!({"description": "Explore the rows", "prompt": "Look.", "subagent_type": "Explore"});
        let known = told(transcript.update(&update("t1", "in_progress", claude("Task", None), given)));
        assert_eq!(known, [r#"+ t1 "Explore the rows" subagent None Some("Explore") None"#]);
        // What it does is told with the call it is a step of, once; and a call that says nothing new is told of no more.
        let step = told(transcript.update(&call("k1", "Read a.rs", "read", "pending", claude("Read", Some("t1")), json!({}))));
        assert_eq!(step, [r#"* k1 "Read a.rs" read Some("t1") None None"#]);
        assert!(told(transcript.update(&update("k1", "in_progress", claude("Read", Some("t1")), json!({"file_path": "a.rs"})))).is_empty());
        // A later update that leaves out what it said before does not take it away.
        assert!(told(transcript.update(&update("k1", "in_progress", Value::Null, Value::Null))).is_empty());
        assert_eq!(told(transcript.update(&update("k1", "completed", Value::Null, Value::Null))), ["- k1 true"]);
        assert_eq!(told(transcript.update(&update("t1", "completed", Value::Null, Value::Null))), ["- t1 true"]);
        // A call that is nobody's step and starts nobody is told as it always was: once, and its title on its first mention is what it is.
        let plain = told(transcript.update(&call("p1", "Run ls", "execute", "pending", claude("Bash", None), json!({"command": "ls"}))));
        assert_eq!(plain, [r#"* p1 "Run ls" execute None None None"#]);
        let more = json!({"sessionUpdate": "tool_call_update", "toolCallId": "p1", "title": "Run ls -la", "status": "in_progress"});
        assert!(told(transcript.update(&more)).is_empty());
    }

    #[test]
    fn a_transcript_knows_a_child_by_how_omp_and_opencode_start_one() {
        let mut transcript = Transcript::default();
        // omp says its batch of tasks in the input and names the call as it names any other: the title is what the intent was.
        let batch = json!({"agent": "explore", "tasks": [{"id": "A", "description": "Find the rows", "assignment": "Target: rows"}, {"id": "B", "assignment": "Target: cards"}]});
        let began = told(transcript.update(&call("o1", "task", "other", "pending", Value::Null, batch)));
        assert_eq!(began, [r#"* o1 "Find the rows (+1 more)" subagent None Some("explore") None"#]);
        // OpenCode: a call titled `task`, which says its input a little later.
        let began = told(transcript.update(&call("c1", "task", "other", "pending", Value::Null, Value::Null)));
        assert_eq!(began, [r#"* c1 "task" subagent None None None"#]);
        let given = json!({"description": "Check the cards", "prompt": "Check.", "subagent_type": "general"});
        let known = told(transcript.update(&update("c1", "in_progress", Value::Null, given)));
        assert_eq!(known, [r#"+ c1 "Check the cards" subagent None Some("general") None"#]);
        // A todo list is not a child, nor is a call that only has a task in its words.
        let todo = told(transcript.update(&call("d1", "Update todos", "other", "pending", claude("TodoWrite", None), json!({"todos": [{"content": "a"}]}))));
        assert_eq!(todo, [r#"* d1 "Update todos" other None None None"#]);
        let read = told(transcript.update(&call("r1", "Read Task list.md", "read", "pending", Value::Null, json!({"file_path": "Task list.md"}))));
        assert_eq!(read, [r#"* r1 "Read Task list.md" read None None None"#]);
    }

    #[test]
    fn a_transcript_tells_what_a_tool_of_a_server_was_given_when_it_is_known() {
        let mut transcript = Transcript::default();
        let began = told(transcript.update(&call("m1", "mcp__github__search_issues", "other", "pending", claude("mcp__github__search_issues", None), json!({}))));
        assert_eq!(began, [r#"* m1 "mcp__github__search_issues" other None None None"#]);
        let given = json!({"query": "is:open label:bug", "repo": "cursio/cursio", "limit": 5});
        let known = told(transcript.update(&update("m1", "in_progress", Value::Null, given)));
        assert_eq!(known, [r#"+ m1 "mcp__github__search_issues" other None None Some("query: is:open label:bug, repo: cursio/cursio, limit: 5")"#]);
        assert!(told(transcript.update(&update("m1", "in_progress", Value::Null, Value::Null))).is_empty());
        // Codex says a tool of a server in its title, and says its arguments when it begins it.
        let began = told(transcript.update(&call("m2", "Tool: github/get_issue", "other", "pending", Value::Null, json!({"number": 7}))));
        assert_eq!(began, [r#"* m2 "Tool: github/get_issue" other None None Some("number: 7")"#]);
    }

    #[test]
    fn a_tool_of_a_server_is_known_by_how_agents_word_it() {
        assert!(is_mcp("mcp__github__search_issues", None));
        assert!(is_mcp("Search issues", Some("mcp__github__search_issues")));
        assert!(is_mcp("Tool: github/search_issues", None));
        assert!(!is_mcp("Read src/main.rs", Some("Read")));
        assert!(!is_mcp("mcp is a word", None));
    }

    #[cfg(unix)]
    #[test]
    fn managed_child_kills_process_group_even_after_leader_exits() {
        use std::io::BufRead;
        let mut cmd = std::process::Command::new("sh");
        cmd.args([
            "-c",
            "(trap '' TERM; exec sh -c 'echo $$; exec sleep 30 >/dev/null 2>&1') & exit 0",
        ]);
        cmd.stdout(std::process::Stdio::piped());
        let mut managed = ManagedChild::spawn(&mut cmd).expect("spawn managed child");
        let mut stdout = BufReader::new(managed.child.stdout.take().expect("stdout"));
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read descendant pid");
        let descendant: i32 = line.trim().parse().expect("descendant pid");

        // Wait briefly so the leader shell has already exited while the backgrounded descendant remains in `-group`.
        std::thread::sleep(Duration::from_millis(50));
        managed.kill_and_wait(Duration::from_millis(150));

        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        while Instant::now() < until && unsafe { libc::kill(descendant, 0) } == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        let alive = unsafe { libc::kill(descendant, 0) } == 0;
        unsafe {
            libc::kill(descendant, libc::SIGKILL);
        }
        assert!(!alive, "backgrounded descendant in process group must be terminated");
    }

    /// What Codex's adapter says of a child, as `CollabAgentReporter` and `SubagentActivityReporter` of codex-acp word it: the tool of a
    /// `collabAgentToolCall` is the title and the prompt is in the input; an activity of a child is titled by what it did, names the child
    /// by the last word of its path, and says nothing of what it was sent to do (that is in the input of the call that began it).
    #[test]
    fn what_codex_says_of_a_child_in_its_life_is_read_by_the_words_of_the_adapter() {
        assert_eq!(stage_of("Start subagent codex"), Some((Stage::Started, "codex")));
        assert_eq!(stage_of("Interact with subagent explorer-2"), Some((Stage::Interacted, "explorer-2")));
        assert_eq!(stage_of("Interrupt subagent reviewer"), Some((Stage::Interrupted, "reviewer")));
        assert_eq!(stage_of("  Complete subagent codex "), Some((Stage::Completed, "codex")));
        // Not a stage: no name, another tool, a title that only has some of the words.
        for title in ["Complete subagent", "Complete subagent ", "Complete the subagent", "spawnAgent", "Delegate to a subagent", "Start subagents now", ""] {
            assert_eq!(stage_of(title), None, "{title:?}");
        }
    }

    #[test]
    fn all_four_stages_of_a_child_name_the_child_and_are_calls_of_a_child() {
        let input = json!({"agentThreadId": "th-1", "agentPath": "root/codex", "activityKind": "x"});
        for title in ["Start subagent codex", "Interact with subagent codex", "Interrupt subagent codex", "Complete subagent codex"] {
            assert_eq!(agent_of(None, title, Some(&input)).as_deref(), Some("codex"), "{title}");
            assert_eq!(dialect::canonical_kind(Some("other"), None, title, Some(&input)), KIND, "{title}");
        }
    }

    #[test]
    fn a_transcript_tells_a_window_how_codex_starts_a_child_and_what_the_child_does_after() {
        let mut transcript = Transcript::default();
        // The spawn: the tool is the title, the prompt is the input, and the row is called by the first line of the prompt.
        let spawn = json!({
            "prompt": "Audit the retry logic in src/net.rs\nand say what is wrong.",
            "senderThreadId": "th-0",
            "receiverThreadIds": ["th-1"],
            "agentsStates": {},
            "model": null,
            "reasoningEffort": null,
            "status": "inProgress"
        });
        let began = told(transcript.update(&call("c-spawn", "spawnAgent", "other", "in_progress", Value::Null, spawn)));
        assert_eq!(began, [r#"* c-spawn "Audit the retry logic in src/net.rs" subagent None None None"#]);
        // What the child does after: each activity is a call of its own, kept as the adapter titled it (the row words it), and each is
        // a call that is of a child, whatever the stage.
        let activity = |id: &str, title: &str, status: &str, kind: &str| {
            call(id, title, "other", status, Value::Null, json!({"agentThreadId": "th-1", "agentPath": "root/codex", "activityKind": kind}))
        };
        for (id, title, status, kind) in [
            ("a-1", "Start subagent codex", "in_progress", "started"),
            ("a-2", "Interact with subagent codex", "in_progress", "interacted"),
            ("a-3", "Interrupt subagent codex", "in_progress", "interrupted"),
            ("a-4", "Complete subagent codex", "completed", "completed"),
        ] {
            let said = told(transcript.update(&activity(id, title, status, kind)));
            assert_eq!(said.first().map(String::as_str), Some(format!(r#"* {id} "{title}" subagent None Some("codex") None"#).as_str()), "{title}: {said:?}");
        }
    }
}
