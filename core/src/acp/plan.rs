//! omp's plan as plain data: the todo list it keeps in phases, and the subagents it runs.
//!
//! ACP says a plan as one flat list of steps (`Step`), and omp's own list has more in it: its phases have names, a task that is
//! blocked says by what, a task may be given up, and notes are kept of it. The whole tree comes with the result of omp's `todo`
//! tool (`rawOutput.details.phases` of its `tool_call_update`, which is where its ACP server reads the flat list from, acp-event-mapper
//! `mapTodoResultToPlanUpdate`) and with its RPC mode (`get_state.todoPhases`, the answer to `set_todos`); both are read here into the
//! same types. The subagents come from RPC (`subagent_lifecycle`, `subagent_progress`, `get_subagents`) and, as far as omp's own card of
//! the `task` tool says it (`details.progress` of that tool's updates), from ACP too.
//!
//! Nothing here is drawn. A window is told these as `chat::Event::Todos` and `chat::Event::Subagents`, keeps them in `ChatLog`, and
//! the chat's own view draws them. Every reader is as forgiving as omp's own: a field that is not there, or is not what it should be,
//! is left out, and what is not an object is no entry; and what an agent tells is cut to what a window can hold.

use super::*;

/// The most phases, tasks (all phases together), notes of one task and subagents that are kept, and the longest text.
const MOST_PHASES: usize = 100;
pub const MOST_TASKS: usize = 1000;
const MOST_NOTES: usize = 20;
/// The most subagents that the roster keeps; the bridge says it, with how many were left out (`Roster::left_out_news`).
pub(super) const MOST_AGENTS: usize = 200;
const MOST_WORDS: usize = 2000;
/// What a subagent's instructions are cut to: they are a whole brief, and a row shows the first of it.
const MOST_ASSIGNMENT: usize = 600;

// ---- the todo list ---------------------------------------------------------------------------

/// How far a task of omp's todo list has come (`TodoStatus` of its wire).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
    /// Given up: it is over, and it was not done.
    Abandoned,
    /// It waits for something (`Todo::blocker`).
    Blocked,
}

impl TodoStatus {
    /// A status as omp words it. One that is not known is pending, as omp's own reader takes it.
    pub fn of(word: &str) -> TodoStatus {
        match word {
            "in_progress" => TodoStatus::InProgress,
            "completed" => TodoStatus::Completed,
            "abandoned" => TodoStatus::Abandoned,
            "blocked" => TodoStatus::Blocked,
            _ => TodoStatus::Pending,
        }
    }

    /// There is no more to do about it, whether it was done or not.
    pub fn is_over(self) -> bool {
        matches!(self, TodoStatus::Completed | TodoStatus::Abandoned)
    }
}

/// One task of the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub content: String,
    pub status: TodoStatus,
    /// What a blocked task waits on, when omp says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    /// What omp wrote down about it while it worked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// More than the line of `content` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

/// A named group of tasks, which omp works through in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    pub name: String,
    pub tasks: Vec<Todo>,
}

/// How the tasks of a list stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub total: usize,
    /// Done, or given up: what there is no more to do about.
    pub done: usize,
    pub blocked: usize,
}

impl Tally {
    /// What a chip says: `3/7`, and what is blocked after it: `3/7, 1 blocked`.
    pub fn words(&self) -> String {
        let blocked = if self.blocked > 0 { format!(", {} blocked", self.blocked) } else { String::new() };
        format!("{}/{}{blocked}", self.done, self.total)
    }
}

/// How the tasks of all the phases stand.
pub fn tally(phases: &[Phase]) -> Tally {
    let mut tally = Tally::default();
    for task in phases.iter().flat_map(|phase| &phase.tasks) {
        tally.total += 1;
        match task.status {
            status if status.is_over() => tally.done += 1,
            TodoStatus::Blocked => tally.blocked += 1,
            _ => {}
        }
    }
    tally
}

/// The task that omp is at: the first that is in progress, else the first that waits to be done.
pub fn current(phases: &[Phase]) -> Option<&Todo> {
    let tasks = || phases.iter().flat_map(|phase| &phase.tasks);
    tasks().find(|task| task.status == TodoStatus::InProgress).or_else(|| tasks().find(|task| task.status == TodoStatus::Pending))
}

/// A number that omp's side may say as an integer or as a float (it is a JavaScript number), from this field.
fn whole(value: &Value, key: &str) -> Option<u64> {
    let number = value.get(key)?;
    number.as_u64().or_else(|| number.as_f64().filter(|float| float.is_finite() && *float >= 0.0).map(|float| float as u64))
}

/// A text that is there and has something in it, cut.
fn words(value: &Value, key: &str, most: usize) -> Option<String> {
    text(value, key).filter(|words| !words.trim().is_empty()).map(|words| cut(words, most))
}

fn todo_of(value: &Value) -> Option<Todo> {
    // A task with nothing written in it is no task: omp's own reader leaves it out as well.
    let content = words(value, "content", MOST_WORDS)?;
    Some(Todo {
        content,
        status: text(value, "status").map_or(TodoStatus::Pending, TodoStatus::of),
        blocker: words(value, "blocker", MOST_WORDS),
        notes: value
            .get("notes")
            .and_then(Value::as_array)
            .map(|notes| notes.iter().filter_map(Value::as_str).filter(|note| !note.trim().is_empty()).take(MOST_NOTES).map(|note| cut(note, MOST_WORDS)).collect())
            .unwrap_or_default(),
        details: words(value, "details", MOST_WORDS),
    })
}

/// A flat list of tasks (`TodoItem[]`, as in `todo_reminder` or `todo_write` inputs).
pub fn todos_of(value: &Value) -> Option<Vec<Todo>> {
    let items = value.as_array()?;
    let tasks: Vec<Todo> = items.iter().filter_map(todo_of).take(MOST_TASKS).collect();
    if !items.is_empty() && tasks.is_empty() {
        return None;
    }
    Some(tasks)
}

/// The phases that a list says (`TodoPhase[]` of omp's wire): none when it is no list; an entry that has no list of tasks is no phase.
/// A list with nothing in it is a list: the list that was cleared.
pub fn phases_of(value: &Value) -> Option<Vec<Phase>> {
    let mut room = MOST_TASKS;
    let mut phases = Vec::new();
    for phase in value.as_array()?.iter().take(MOST_PHASES) {
        let Some(tasks) = phase.get("tasks").and_then(Value::as_array) else {
            continue;
        };
        let tasks: Vec<Todo> = tasks.iter().filter_map(todo_of).take(room).collect();
        room -= tasks.len();
        phases.push(Phase { name: cut(text(phase, "name").unwrap_or_default(), MOST_WORDS), tasks });
    }
    Some(phases)
}

/// The phases that the result of omp's `todo` tool carries (`details.phases` or top-level `phases`; it is the `rawOutput` of the update that ends the call):
/// none when the result is of another tool, or says no list.
pub fn phases_of_result(result: &Value) -> Option<Vec<Phase>> {
    result
        .get("details")
        .and_then(|d| d.get("phases"))
        .or_else(|| result.get("phases"))
        .and_then(phases_of)
}

/// The phases that omp's RPC says: in the data of `get_state` (`todoPhases`) and in the answer to `set_todos`.
pub fn phases_of_state(state: &Value) -> Option<Vec<Phase>> {
    phases_of(state.get("todoPhases")?)
}

/// The list, a line to each phase and to each task, for a test or a script to read. Nothing, for a list with nothing in it.
pub fn describe_todos(phases: &[Phase]) -> Vec<String> {
    if phases.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![format!("todos {}", tally(phases).words())];
    lines.extend(current(phases).map(|task| format!("todo at: {}", task.content)));
    for phase in phases {
        let inside = tally(std::slice::from_ref(phase));
        lines.push(format!("phase {} {}/{}", phase.name, inside.done, inside.total));
        for task in &phase.tasks {
            let mark = match task.status {
                TodoStatus::Completed => "x",
                TodoStatus::InProgress => ">",
                TodoStatus::Abandoned => "-",
                TodoStatus::Blocked => "!",
                TodoStatus::Pending => " ",
            };
            let why = task.blocker.as_ref().map_or(String::new(), |blocker| format!(" (blocked: {blocker})"));
            let notes = if task.notes.is_empty() { String::new() } else { format!(" [{} notes]", task.notes.len()) };
            lines.push(format!("  [{mark}] {}{why}{notes}", task.content));
        }
    }
    lines
}

// ---- the subagents ---------------------------------------------------------------------------

/// How a subagent is doing (`SubagentStatus` of omp's wire).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    #[default]
    Pending,
    Running,
    Completed,
    Failed,
    Aborted,
}

impl AgentStatus {
    /// A status as omp words it, in its snapshots and its progress records, and in its lifecycle frames, where `started` is
    /// running. None for a word that is none of them.
    pub fn of(word: &str) -> Option<AgentStatus> {
        Some(match word {
            "pending" => AgentStatus::Pending,
            "running" | "started" => AgentStatus::Running,
            "completed" => AgentStatus::Completed,
            "failed" => AgentStatus::Failed,
            "aborted" => AgentStatus::Aborted,
            _ => return None,
        })
    }

    /// It will do no more.
    pub fn is_over(self) -> bool {
        matches!(self, AgentStatus::Completed | AgentStatus::Failed | AgentStatus::Aborted)
    }
}

/// What a subagent has done so far, as its progress record says. The record is a raw one on omp's wire (`Raw AgentProgress record`),
/// and each of these is read when it is there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glance {
    pub tool_count: u64,
    pub tokens: u64,
    pub millis: u64,
    /// The tool it is using now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// What it said it meant to do with the last tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    /// The step it says it is at (`Reading the loaders`), as one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// The model it runs, as `provider/id`, without the thinking level that omp may add after a colon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// What it has cost so far, in millionths of a dollar: a whole number, so that a glance stays one that two of them can be compared by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_micros: Option<u64>,
    /// The tokens that its context holds now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<u64>,
    /// How far it says it is, 0 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<u8>,
    /// The try that it is at after a failure: the attempt that its record names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<u64>,
    /// How many characters of what it said its card left out, where the card keeps a helper's words only up to a bound (a Codex helper's, which the engine reads from the session of its own).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub words_left_out: u64,
}

/// Whether a count is none, for the fields that are left out of what is told while they are.
fn is_zero(count: &u64) -> bool {
    *count == 0
}

impl Glance {
    /// The counts of its work that are worth telling, `(tools, tokens)`: both when either is more than zero, and nothing when both are zero (`0 tools, 0 tokens`
    /// said nothing, b941). It is the ONE rule of the row that the window draws (`rich::subagent_metrics`) and of the line that a script reads
    /// (`describe_agents`), so that the two cannot part again (b989).
    pub fn counted(&self) -> Option<(u64, u64)> {
        (self.tool_count > 0 || self.tokens > 0).then_some((self.tool_count, self.tokens))
    }

    /// The facts of its record in ONE line of short words, and only the ones that are there (`Reading the loaders \u{b7} claude-sonnet-4-5 \u{b7} $0.04
    /// \u{b7} 12k tokens \u{b7} 60% \u{b7} retry 2`): the step it is at, the model, what it cost, what its context holds, how far it says it is and the try it
    /// is at. A helper that is `over` is at no step, has no way to go and sleeps in no retry, so it says the other three. The counts of its work are not
    /// among them: they have the line that they had before.
    pub fn facts_words(&self, over: bool) -> Option<String> {
        let mut said: Vec<String> = Vec::new();
        if !over {
            said.extend(self.stage.clone());
        }
        said.extend(self.model.as_deref().map(|model| model.rsplit('/').next().unwrap_or(model).to_string()));
        said.extend(self.cost_micros.map(cost_words));
        said.extend(self.context.map(|tokens| format!("{} tokens", super::omp_rpc::compact_tokens(tokens))));
        if !over {
            said.extend(self.percent.map(|percent| format!("{percent}%")));
            said.extend(self.retry.map(|attempt| format!("retry {attempt}")));
        }
        (!said.is_empty()).then(|| said.join(" \u{b7} "))
    }
}

/// What a cost is in a line, as everywhere else money is said (`figures::money_words`): dollars and cents, and `<$0.01` for what a cent would round to nothing, and for a cost that was said as none.
fn cost_words(micros: u64) -> String {
    crate::figures::money_words(micros.max(1) as f64 / 1_000_000.0, Some("$"), "")
}

/// omp's own words for how hard a model thinks (`--thinking`): what may follow the colon after a model's id in a record, and is no part of the model.
const LEVELS: [&str; 8] = ["off", "minimal", "low", "medium", "high", "xhigh", "max", "auto"];

/// The model a record says its helper runs: the identity omp resolved, which has no level in it, else the model it was given, with its level cut
/// where the last colon is followed by one of omp's words for it (`provider/id:high`), and left where it is the model's own (`llama3:8b`).
fn model_of(record: &Value) -> Option<String> {
    let one_line = |key: &str| text(record, key).and_then(|model| crate::wire::tidy(model, 80));
    if let Some(identity) = one_line("resolvedModelIdentity") {
        return Some(identity);
    }
    let given = one_line("resolvedModel")?;
    match given.rsplit_once(':') {
        Some((model, level)) if LEVELS.contains(&level) && !model.is_empty() => Some(model.to_string()),
        _ => Some(given),
    }
}

fn glance_of(record: &Value) -> Option<Glance> {
    let tool = words(record, "currentTool", 80).or_else(|| {
        record
            .get("recentTools")
            .and_then(Value::as_array)
            .and_then(|tools| tools.last())
            .and_then(|entry| words(entry, "tool", 80).or_else(|| entry.as_str().map(|word| cut(word, 80))))
    });
    let glance = Glance {
        tool_count: whole(record, "toolCount").unwrap_or(0),
        tokens: whole(record, "tokens").unwrap_or(0),
        millis: whole(record, "durationMs").unwrap_or(0),
        tool,
        intent: words(record, "lastIntent", 200),
        stage: text(record, "stage").and_then(|stage| crate::wire::tidy(stage, 80)),
        model: model_of(record),
        // A cost that is not above nothing says nothing (a model that is free is `$0.00` for ever), and one that is not a number is none.
        cost_micros: record
            .get("cost")
            .and_then(Value::as_f64)
            .filter(|cost| cost.is_finite() && *cost > 0.0)
            .map(|cost| (cost * 1_000_000.0).round() as u64),
        context: whole(record, "contextTokens").filter(|tokens| *tokens > 0),
        percent: record.get("completionPercent").and_then(Value::as_f64).filter(|percent| percent.is_finite() && *percent >= 0.0).map(crate::figures::percent_shown),
        retry: record.get("retryState").and_then(|state| whole(state, "attempt")).filter(|attempt| *attempt > 0),
        words_left_out: 0,
    };
    (glance != Glance::default()).then_some(glance)
}

/// A glance as the bridge tells it to the engine (`Glance` itself, as JSON), read as carefully as a record of omp's: what the bridge keeps of a helper
/// is told to the engine as a list of helpers, and the engine reads that list with the readers of a record (`snapshot_of`).
fn glance_told(told: &Value) -> Option<Glance> {
    let glance = Glance {
        tool_count: whole(told, "tool_count").unwrap_or(0),
        tokens: whole(told, "tokens").unwrap_or(0),
        millis: whole(told, "millis").unwrap_or(0),
        tool: words(told, "tool", 80),
        intent: words(told, "intent", 200),
        stage: text(told, "stage").and_then(|stage| crate::wire::tidy(stage, 80)),
        model: text(told, "model").and_then(|model| crate::wire::tidy(model, 80)),
        cost_micros: whole(told, "cost_micros").filter(|micros| *micros > 0),
        context: whole(told, "context").filter(|tokens| *tokens > 0),
        percent: whole(told, "percent").map(|percent| percent.min(100) as u8),
        retry: whole(told, "retry").filter(|attempt| *attempt > 0),
        words_left_out: whole(told, "words_left_out").unwrap_or(0),
    };
    (glance != Glance::default()).then_some(glance)
}

/// One subagent that omp runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subagent {
    pub id: String,
    /// Its place among the ones that began together (a `task` call runs a batch of them).
    pub index: u64,
    /// The kind of agent it is: `explore`, `task`...
    pub agent: String,
    /// Where that kind of agent is defined: `bundled`, `user`, `project`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The line that says what it is for. It is for the screen: the subagent never sees it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub status: AgentStatus,
    /// The name of its task.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub task: String,
    /// What it was told to do: the first of it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub assignment: String,
    /// The file of omp's in which its conversation is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_file: Option<String>,
    /// The call of the `task` tool that began it: the card that it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_call: Option<String>,
    /// It runs as a job in the background, apart from the call that began it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detached: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glance: Option<Glance>,
    /// The agent said in the frame of this background task that it can end it itself (`canStop` of `async_task_spawned`): the tray draws a Stop for it, and only for it. A helper that the
    /// engine knows the way to end (its card's `helper_stop`) carries it too, and the list of the Thread's helpers draws the Stop.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_stop: bool,
    /// What kind of background task the agent calls it (`taskType`: `shell`, `workflow`, `monitor`, `task`, `turn`), where it said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_type: Option<String>,
    /// A Stop was asked of the agent for this task and it has not said the end yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopping: bool,
    /// The file in which the agent says the output of this background task is kept (`outputFilePath` of `async_task_spawned`), as the agent wrote it: the row of the tray has a `Log` that shows it.
    /// Nothing here reads, makes or checks the file; the press is a path that a row of a tool says, and is looked at as one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_file: Option<String>,
    /// This task is a command that the agent put in the background and that a card read from the agent's own words (`VendorAcpQuirks::background_command`): it is kept to be shown, and it is not counted among the
    /// tasks that will wake the agent. A turn that leaves it running is finished, as it was before the row existed, and not done for now as a turn is that leaves a task that will wake the agent (`Engine::background_tasks`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wakes_nobody: bool,
}

impl Subagent {
    /// What another telling of the same subagent says: where it is now and what it has said, and what that leaves out stays.
    fn absorb(&mut self, told: Subagent) {
        self.index = told.index;
        self.status = told.status;
        // A helper that was told to run apart from its turn is not told otherwise by a telling that does not say it (omp's tool result never does).
        self.detached |= told.detached;
        // What a task's frame said it can do, and what kind it is, stand for the words of progress and of state that come after it and say neither.
        self.can_stop |= told.can_stop;
        self.wakes_nobody |= told.wakes_nobody;
        self.task_type = told.task_type.or(self.task_type.take());
        for (mine, theirs) in [
            (&mut self.agent, told.agent),
            (&mut self.source, told.source),
            (&mut self.description, told.description),
            (&mut self.task, told.task),
            (&mut self.assignment, told.assignment),
        ] {
            if !theirs.is_empty() {
                *mine = theirs;
            }
        }
        self.session_file = told.session_file.or(self.session_file.take());
        self.output_file = told.output_file.or(self.output_file.take());
        self.parent_call = self.parent_call.take().or(told.parent_call);
        self.glance = told.glance.or(self.glance.take());
    }
}

/// A subagent as `get_subagents` lists it (`SubagentSnapshot` of omp's wire). The list that the bridge tells the engine (`Subagent` itself, as JSON) is
/// read here too, by the names it has (`source`, `session_file`, `parent_call`, `glance`): what it kept of a helper reaches the window by this reader.
fn snapshot_of(value: &Value) -> Option<Subagent> {
    let id = words(value, "id", 200)?;
    Some(Subagent {
        id,
        index: whole(value, "index").unwrap_or(0),
        agent: words(value, "agent", 200).unwrap_or_default(),
        source: words(value, "agentSource", 40).or_else(|| words(value, "source", 40)).unwrap_or_default(),
        description: words(value, "description", MOST_WORDS).unwrap_or_default(),
        status: text(value, "status").and_then(AgentStatus::of).unwrap_or_default(),
        task: words(value, "task", MOST_WORDS).unwrap_or_default(),
        assignment: words(value, "assignment", MOST_ASSIGNMENT).unwrap_or_default(),
        session_file: words(value, "sessionFile", 1000).or_else(|| words(value, "session_file", 1000)),
        parent_call: words(value, "parentToolCallId", 200).or_else(|| words(value, "parent_call", 200)),
        // The roster that the bridge tells the engine is this record in its own form, and it says of a helper that it runs apart from its turn: that must reach the
        // engine's roster too, or the window stops the job at the end of the turn that began it.
        detached: value.get("detached").and_then(Value::as_bool).unwrap_or(false),
        glance: value.get("progress").and_then(glance_of).or_else(|| value.get("glance").and_then(glance_told)),
        can_stop: false,
        task_type: None,
        stopping: false,
        output_file: None,
        wakes_nobody: false,
    })
}

/// A subagent that omp's own record of its progress (`AgentProgress`) says: the shape of one entry of `details.progress` in the updates
/// of the `task` tool. The reference copy of omp has no file that defines it, so this takes what is known of it (`id`, `status`,
/// `description` from omp's RPC roster; the rest from omp's own screen) and leaves out what is not there.
fn progress_agent_of(record: &Value) -> Option<Subagent> {
    let mut agent = snapshot_of(record)?;
    agent.glance = glance_of(record).or(agent.glance);
    Some(agent)
}

/// Reads one or more `AgentProgress` records from a `progress` value (either a single record or an array).
pub fn agents_of_progress(progress: &Value) -> Option<Vec<Subagent>> {
    if let Some(list) = progress.as_array() {
        let agents: Vec<Subagent> = list.iter().filter_map(progress_agent_of).take(MOST_AGENTS).collect();
        return (!agents.is_empty()).then_some(agents);
    }
    progress_agent_of(progress).map(|agent| vec![agent])
}

/// The subagents that the updates of omp's `task` tool say it is running: the `progress` of its `details`, which is what omp's own
/// screen draws its rows from while the call goes on. None when the result says none.
pub fn agents_of_result(result: &Value) -> Option<Vec<Subagent>> {
    let list = result.get("details")?.get("progress")?;
    agents_of_progress(list)
}

/// Whether the frame or payload that says of a subagent is of the one that is known: omp's own roster takes the call that began it
/// for its owner, else the file of its conversation, and where neither is known on both sides it takes what it is told.
fn same_owner(payload: &Value, known: &Subagent) -> bool {
    if let (Some(theirs), Some(ours)) = (text(payload, "parentToolCallId"), known.parent_call.as_deref()) {
        return theirs == ours;
    }
    if let (Some(theirs), Some(ours)) = (text(payload, "sessionFile"), known.session_file.as_deref()) {
        return theirs == ours;
    }
    true
}

/// A field that is told is what it is now; one that is not told stays what it was.
fn set(field: &mut String, told: Option<String>) {
    if let Some(told) = told {
        *field = told;
    }
}

/// The subagents that omp is running, and that it ran in this session: kept in the order they began, from the frames that omp's RPC
/// sends (`subagent_lifecycle`, `subagent_progress`) and the answer to `get_subagents`. omp's own roster forgets a subagent when it
/// ends; this keeps it with its last status, for a row that says how it went, and the host forgets it when it likes (`clear`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roster {
    agents: Vec<Subagent>,
    /// How many subagents the list let go of to stay within `MOST_AGENTS` (the oldest that were over, else the oldest): they are no longer in `agents`.
    left_out: usize,
    /// The count, as a power of ten, that the Thread was last told (`left_out_news`).
    told: usize,
}

impl Roster {
    pub fn agents(&self) -> &[Subagent] {
        &self.agents
    }

    /// How many subagents the list let go of to stay within its bound.
    #[cfg(any(test, test_support))]
    pub fn left_out(&self) -> usize {
        self.left_out
    }

    /// The count of those left out, when it is time to tell it: once where it first passes one, ten, a hundred and so on, and not between those. The list keeps the newest, and a person
    /// who reads a long session's list is told that it is not the whole of what ran (b2673).
    pub fn left_out_news(&mut self) -> Option<usize> {
        let order = self.left_out.checked_ilog10().map_or(0, |power| 10usize.pow(power));
        if order <= self.told {
            return None;
        }
        self.told = order;
        Some(self.left_out)
    }

    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }

    /// A Stop was asked of the agent for the background task or helper `id` (`on`), or the agent answered that it did not stop it (not `on`): the row says so until the agent says the end.
    /// A row that is neither a task that runs nor a helper that can be stopped, or that already says it, is left as it is. Whether the roster changed.
    pub fn stopping(&mut self, id: &str, on: bool) -> bool {
        match self.agents.iter_mut().find(|agent| agent.id == id && (agent.detached || agent.can_stop) && !agent.status.is_over()) {
            Some(agent) if agent.stopping != on => {
                agent.stopping = on;
                true
            }
            _ => false,
        }
    }

    /// How many of them are at work.
    #[cfg(any(test, test_support))]
    pub fn running(&self) -> usize {
        self.agents.iter().filter(|agent| matches!(agent.status, AgentStatus::Running | AgentStatus::Pending)).count()
    }

    /// The host forgets what ended, or what was: a new session.
    #[cfg(any(test, test_support))]
    pub fn clear(&mut self) -> bool {
        let had = !self.agents.is_empty();
        *self = Roster::default();
        had
    }

    /// A frame of omp's RPC: whether the roster changed. A frame that is not of subagents changes nothing.
    pub fn frame(&mut self, frame: &Value) -> bool {
        let Some(payload) = frame.get("payload") else {
            return false;
        };
        match text(frame, "type") {
            Some("subagent_lifecycle") => self.lifecycle(payload),
            Some("subagent_progress") => self.progress(payload),
            _ => false,
        }
    }

    /// The payload of a `subagent_lifecycle` frame. A subagent is known from its beginning (`started`): the end of one that was never
    /// seen to begin says nothing, as in omp's own roster.
    pub fn lifecycle(&mut self, payload: &Value) -> bool {
        let Some(id) = words(payload, "id", 200) else {
            return false;
        };
        let Some(status) = text(payload, "status").and_then(AgentStatus::of) else {
            return false;
        };
        let known = self.agents.iter().find(|agent| agent.id == id);
        if known.is_some_and(|known| !same_owner(payload, known)) || (known.is_none() && status != AgentStatus::Running) {
            return false;
        }
        self.touch(&id, |agent| {
            agent.status = status;
            agent.index = whole(payload, "index").unwrap_or(agent.index);
            set(&mut agent.agent, words(payload, "agent", 200));
            set(&mut agent.source, words(payload, "agentSource", 40));
            set(&mut agent.description, words(payload, "description", MOST_WORDS));
            agent.session_file = words(payload, "sessionFile", 1000).or(agent.session_file.take());
            agent.parent_call = words(payload, "parentToolCallId", 200).or(agent.parent_call.take());
            agent.detached = payload.get("detached").and_then(Value::as_bool).unwrap_or(agent.detached);
        })
    }

    /// The payload of a `subagent_progress` frame: the record of its progress says which subagent it is (`progress.id`), and only one
    /// that was seen to begin is taken up.
    pub fn progress(&mut self, payload: &Value) -> bool {
        let Some(record) = payload.get("progress") else {
            return false;
        };
        let Some(id) = words(record, "id", 200) else {
            return false;
        };
        let Some(known) = self.agents.iter().find(|agent| agent.id == id) else {
            return false;
        };
        if !same_owner(payload, known) {
            return false;
        }
        self.touch(&id, |agent| {
            agent.index = whole(payload, "index").unwrap_or(agent.index);
            set(&mut agent.agent, words(payload, "agent", 200));
            set(&mut agent.source, words(payload, "agentSource", 40));
            set(&mut agent.description, words(record, "description", MOST_WORDS));
            agent.status = text(record, "status").and_then(AgentStatus::of).unwrap_or(agent.status);
            set(&mut agent.task, words(payload, "task", MOST_WORDS));
            set(&mut agent.assignment, words(payload, "assignment", MOST_ASSIGNMENT));
            agent.session_file = words(payload, "sessionFile", 1000).or(agent.session_file.take());
            agent.parent_call = words(payload, "parentToolCallId", 200).or(agent.parent_call.take());
            agent.detached = payload.get("detached").and_then(Value::as_bool).unwrap_or(agent.detached);
            agent.glance = glance_of(record).or(agent.glance.take());
        })
    }

    /// The answer to `get_subagents` (`{"subagents": [...]}`, or the list itself): what it lists is the roster now, and it lists the
    /// ones that run.
    #[cfg(any(test, test_support))]
    pub fn replace(&mut self, answer: &Value) -> bool {
        let Some(list) = answer.get("subagents").unwrap_or(answer).as_array() else {
            return false;
        };
        let agents: Vec<Subagent> = list.iter().filter_map(snapshot_of).take(MOST_AGENTS).collect();
        let changed = agents != self.agents;
        self.agents = agents;
        changed
    }

    /// What omp's `task` tool says it runs (see `agents_of_result`), in the update of this call: each that is told is what it is now,
    /// what it did not say again stays, and the others stay as they were. A telling that names no call (`call` is empty: a notice of the agent's own, which no call carries) gives the helper none, so that
    /// the call that comes to name it is the one whose card it is.
    pub fn told_by_task(&mut self, call: &str, agents: Vec<Subagent>) -> bool {
        let mut changed = false;
        for told in agents {
            let id = told.id.clone();
            changed |= self.touch(&id, |agent| {
                agent.absorb(told);
                if !call.is_empty() {
                    agent.parent_call.get_or_insert_with(|| call.to_string());
                }
            });
        }
        changed
    }

    /// The model that the agent says a child session runs (Codex's adapter sends it as a `config_option_update` on the child's session, after it announced the child): the
    /// label of the card. A helper that is not known gets none, so that a child is made by its own announcement and by nothing before it. Whether the roster changed.
    pub fn runs_model(&mut self, id: &str, model: &str) -> bool {
        let model = model.trim();
        if model.is_empty() || !self.agents.iter().any(|agent| agent.id == id) {
            return false;
        }
        self.touch(id, |agent| agent.glance.get_or_insert_with(Glance::default).model = Some(model.to_string()))
    }

    /// How many characters of a helper's words its card left out (`omp_helper::Words::child_left_out_news`), kept with what is known of what it did, for its panel to say. A helper that is not known gets
    /// none, so that a child is made by its own announcement and by nothing before it; none for a helper that had none leaves it as it is. Whether the roster changed.
    pub fn words_left_out(&mut self, id: &str, count: u64) -> bool {
        let Some(known) = self.agents.iter().find(|agent| agent.id == id) else { return false };
        if count == 0 && known.glance.as_ref().is_none_or(|glance| glance.words_left_out == 0) {
            return false;
        }
        self.touch(id, |agent| agent.glance.get_or_insert_with(Glance::default).words_left_out = count)
    }

    /// omp says that no background work remains (`session_settled`): a helper that runs apart from its turn and was never told to end is not at work, and the frame
    /// that would have said so was lost on the way (omp's own roster is known to invert or drop a terminal frame, and nothing asks it again). Each such row is marked
    /// as stopped and never as completed, since nobody said that it was; a word of its own that comes later is still taken. The rows that were closed, as they are now:
    /// nothing for a roster that has no helper of that kind at work.
    pub fn close_apart(&mut self) -> Vec<Subagent> {
        self.close_apart_where(|_| true)
    }

    /// The same for the helpers of these ids alone (`Engine::close_held_helpers`: an agent that says no end of a helper has it closed by its turns): the others are left as they are.
    pub fn close_apart_of(&mut self, ids: &[String]) -> Vec<Subagent> {
        self.close_apart_where(|agent| ids.contains(&agent.id))
    }

    fn close_apart_where(&mut self, wanted: impl Fn(&Subagent) -> bool) -> Vec<Subagent> {
        let mut closed = Vec::new();
        for agent in &mut self.agents {
            if agent.detached && matches!(agent.status, AgentStatus::Pending | AgentStatus::Running) && wanted(agent) {
                agent.status = AgentStatus::Aborted;
                closed.push(agent.clone());
            }
        }
        closed
    }

    /// The subagent with this id, made if it was not there, as the edit leaves it. Whether anything changed.
    fn touch(&mut self, id: &str, edit: impl FnOnce(&mut Subagent)) -> bool {
        let (at, created) = match self.agents.iter().position(|agent| agent.id == id) {
            Some(at) => (at, false),
            None => {
                if self.agents.len() >= MOST_AGENTS {
                    // The oldest of those that are over goes, else the oldest; it is counted, for the Thread to be told (`left_out_news`).
                    let gone = self.agents.iter().position(|agent| agent.status.is_over()).unwrap_or(0);
                    self.agents.remove(gone);
                    self.left_out += 1;
                }
                self.agents.push(Subagent { id: id.to_string(), ..Subagent::default() });
                (self.agents.len() - 1, true)
            }
        };
        let before = self.agents[at].clone();
        edit(&mut self.agents[at]);
        created || before != self.agents[at]
    }
}

/// What a person asks of the agent about one of its helpers when the helper has no stop or steer of its own to press: the panel of the helper has a button for each (`Ask to stop`, `Ask to steer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Stop,
    Steer,
}

/// The most characters of a helper's title or id that an ask says: the agent knows the helper by its id, and the title is for the person who reads the message in the Thread.
const MOST_NAMED: usize = 80;

/// What a title or an id looks like in a sentence: one line, with its words as they were, cut at `MOST_NAMED` letters.
fn named_in_a_sentence(name: &str) -> String {
    let one_line = name.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&one_line, MOST_NAMED).to_string()
}

/// The id of a helper as its agent knows it: the card of a Codex helper is `SESSION:subagent:THREAD`, and the agent calls the helper by its thread alone, so the session before it is left out of a
/// sentence that the agent reads (and the person, who would else read two long ids). Any other id is whole.
fn id_the_agent_knows(id: &str) -> &str {
    match id.rsplit_once(":subagent:") {
        Some((_, thread)) if !thread.is_empty() => thread,
        _ => id,
    }
}

/// The sentence of an ask, in the person's own voice, naming the helper by its title and its id in the Thread's word for it (a subagent), so that the agent knows which of its helpers is meant. Stop is a whole
/// message. Steer ends where the person goes on with what to change, so it is put in the field for them to finish and is not sent as it stands.
pub fn ask_words(ask: Ask, title: &str, id: &str) -> String {
    let (title, id) = (named_in_a_sentence(title), named_in_a_sentence(id_the_agent_knows(id)));
    match ask {
        Ask::Stop => tr_f!("Please stop the subagent \"{title}\" ({id}).", title = title, id = id),
        Ask::Steer => format!("{} ", tr_f!("Steer the subagent \"{title}\" ({id}) like this:", title = title, id = id)),
    }
}

/// What puts the words of an ask into the Thread as a message typed while a turn works is put there (`send_with` makes the same two inputs): it is told as said, and where the agent takes a message into the turn that
/// is at work `steer_at` is its place among the messages that wait, and it is sent in by the agent's own request (`Send now`). Where the agent takes none there is no second way: the ask is not offered.
pub fn ask_inputs(words: &str, steer_at: Option<usize>) -> Vec<crate::chat::Input> {
    let mut inputs = vec![crate::chat::Input::Say { text: words.to_string(), files: Vec::new() }];
    inputs.extend(steer_at.map(|at| crate::chat::Input::SendNow { at, text: words.to_string() }));
    inputs
}

/// Which of the two asks the panel of a helper offers: what the agent's card allows (`HelperAsks`), less the ask to stop where the window has a Stop of its own for the helper (the button is the better way), and
/// only where a message can reach the agent as the person means it. An agent that is not at work takes it as a message of its own (its helpers may go on after its turn, which is the time that a person most needs
/// to stop one), and one that is at work takes it into its turn where it does that (`may_steer`); else the message would wait for the end of the turn or end it, and an ask that is to be of use is not offered.
/// None where no ask is left.
pub fn asks_offered(card: crate::vendors::HelperAsks, real_stop: bool, working: bool, may_steer: bool) -> Option<crate::vendors::HelperAsks> {
    let offered = crate::vendors::HelperAsks { stop: card.stop && !real_stop, steer: card.steer };
    (offered.any() && (!working || may_steer)).then_some(offered)
}

/// The subagents, a line to each, for a test or a script to read. Nothing, when there are none. A count from a thousand up has its commas, as the row
/// that a person reads has them: `diff::thousands` is the one way the program writes a count (b339, b340). The counts of its work are told as the row of
/// the window tells them (`rich::subagent_metrics`, build159 item 4): only where one of the two is more than zero, and then both; `0 tools, 0 tokens` said
/// nothing and is not written (b941).
pub fn describe_agents(agents: &[Subagent]) -> Vec<String> {
    if agents.is_empty() {
        return Vec::new();
    }
    let running = agents.iter().filter(|agent| matches!(agent.status, AgentStatus::Running | AgentStatus::Pending)).count();
    let mut lines = vec![format!("subagents {running}/{} running", agents.len())];
    for agent in agents {
        let status = match agent.status {
            AgentStatus::Pending => "pending",
            AgentStatus::Running => "running",
            AgentStatus::Completed => "completed",
            AgentStatus::Failed => "failed",
            AgentStatus::Aborted => "aborted",
        };
        let doing = agent.glance.as_ref().map_or(String::new(), |glance| {
            let counts = glance
                .counted()
                .map(|(tools, tokens)| format!("{} tools, {} tokens", crate::diff::thousands_en(tools as usize), crate::diff::thousands_en(tokens as usize)));
            let told: Vec<String> = counts.into_iter().chain(glance.tool.as_ref().map(|tool| format!("at {tool}"))).collect();
            if told.is_empty() { String::new() } else { format!(" ({})", told.join(", ")) }
        });
        let what = if agent.description.is_empty() { agent.task.as_str() } else { agent.description.as_str() };
        lines.push(format!("subagent {status} {}#{}: {what}{doing}", agent.agent, agent.index));
    }
    lines
}

/// What the Thread is told of the helpers that the list let go of (b2673).
#[cfg(test)]
mod left_out_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// The result of omp's `todo` tool as its ACP server tells it (`rawOutput` of the update that ends the call): the phases are in
    /// `details`, as `extractTodoPhases` of acp-event-mapper.ts reads them; the shape of a task is `TodoItem` of `rpc/wire/state.ts`
    /// (content, status, blocker, details, notes). Written from those two files, not recorded.
    fn todo_result() -> Value {
        json!({
            "content": [{"type": "text", "text": "Todo list updated"}],
            "details": {"phases": [
                {"name": "Setup", "tasks": [
                    {"content": "Read the spec", "status": "completed"},
                    {"content": "Write the parser", "status": "in_progress", "notes": ["start from state.ts", "  "], "details": "both routes"}
                ]},
                {"name": "Ship", "tasks": [
                    {"content": "Get a review", "status": "blocked", "blocker": "waits for CI"},
                    {"content": "An old idea", "status": "abandoned"},
                    {"content": "", "status": "pending"},
                    {"content": "A task of a new kind", "status": "surprising"}
                ]},
                {"name": "No tasks listed"}
            ]}
        })
    }

    #[test]
    fn the_phases_of_the_todo_tool_come_whole() {
        let phases = phases_of_result(&todo_result()).expect("phases");
        // A phase with no list of tasks is no phase; a task with nothing in it is no task; a status that is not known is pending.
        assert_eq!(phases.len(), 2);
        assert_eq!(phases[0].name, "Setup");
        assert_eq!(phases[0].tasks.len(), 2);
        assert_eq!(phases[1].tasks.len(), 3);
        let write = &phases[0].tasks[1];
        assert_eq!(write.status, TodoStatus::InProgress);
        assert_eq!(write.notes, vec!["start from state.ts".to_string()], "a note of blanks is left out");
        assert_eq!(write.details.as_deref(), Some("both routes"));
        assert_eq!(phases[1].tasks[0].blocker.as_deref(), Some("waits for CI"));
        assert_eq!(phases[1].tasks[2].status, TodoStatus::Pending);
        assert_eq!(current(&phases).map(|task| task.content.as_str()), Some("Write the parser"));
        // What the flat plan says of it: the same tasks, and nothing of how they are grouped.
        assert_eq!(
            tally(&phases),
            Tally { total: 5, done: 2, blocked: 1 },
            "a task given up is over, as the flat plan says it too"
        );
        assert_eq!(tally(&phases).words(), "2/5, 1 blocked");
    }

    #[test]
    fn what_is_not_a_list_says_no_list_and_an_empty_one_says_it_was_cleared() {
        for result in [json!(null), json!("done"), json!({}), json!({"details": {"path": "a.rs"}}), json!({"details": {"phases": "none"}}), json!({"details": null})] {
            assert_eq!(phases_of_result(&result), None, "{result}");
        }
        assert_eq!(phases_of_result(&json!({"details": {"phases": []}})), Some(Vec::new()));
        assert_eq!(phases_of(&json!([1, "a", {"name": "x", "tasks": "no"}, null])), Some(Vec::new()));
        // The state that RPC tells has them as `todoPhases`.
        assert_eq!(phases_of_state(&json!({"todoPhases": [{"name": "P", "tasks": [{"content": "t", "status": "pending"}]}], "isStreaming": false})).map(|phases| phases.len()), Some(1));
        assert_eq!(phases_of_state(&json!({"isStreaming": false})), None);
    }

    #[test]
    fn a_list_is_described_a_line_to_each_phase_and_task() {
        assert_eq!(
            describe_todos(&phases_of_result(&todo_result()).unwrap()),
            vec![
                "todos 2/5, 1 blocked",
                "todo at: Write the parser",
                "phase Setup 1/2",
                "  [x] Read the spec",
                "  [>] Write the parser [1 notes]",
                "phase Ship 1/3",
                "  [!] Get a review (blocked: waits for CI)",
                "  [-] An old idea",
                "  [ ] A task of a new kind",
            ]
        );
        assert!(describe_todos(&[]).is_empty());
    }

    #[test]
    fn what_a_list_may_hold_is_bounded() {
        let long = "w".repeat(MOST_WORDS * 3);
        let many: Vec<Value> = (0..MOST_PHASES * 2).map(|at| json!({"name": format!("p{at}"), "tasks": (0..50).map(|n| json!({"content": format!("t{n}"), "status": "pending"})).collect::<Vec<_>>()})).collect();
        let phases = phases_of(&Value::Array(many)).unwrap();
        assert!(phases.len() <= MOST_PHASES);
        assert_eq!(phases.iter().map(|phase| phase.tasks.len()).sum::<usize>(), MOST_TASKS);
        let one = phases_of(&json!([{"name": long, "tasks": [{"content": long, "status": "blocked", "blocker": long}]}])).unwrap();
        assert!(one[0].name.chars().count() <= MOST_WORDS);
        assert!(one[0].tasks[0].content.chars().count() <= MOST_WORDS);
        assert!(one[0].tasks[0].blocker.as_ref().is_some_and(|blocker| blocker.chars().count() <= MOST_WORDS));
    }

    #[test]
    fn a_list_goes_over_the_window_protocol_and_back() {
        let phases = phases_of_result(&todo_result()).unwrap();
        let said = serde_json::to_string(&phases).unwrap();
        assert!(said.contains(r#""status":"in_progress""#), "{said}");
        // A task with no blocker or notes says neither.
        assert!(said.contains(r#"{"content":"Read the spec","status":"completed"}"#), "{said}");
        assert_eq!(serde_json::from_str::<Vec<Phase>>(&said).unwrap(), phases);
    }

    // ---- subagents. The frames are those of `rpc/wire/frames.ts` (SubagentLifecyclePayload, SubagentProgressPayload), and the
    // snapshot is `SubagentSnapshot` of `rpc/wire/state.ts`; the progress record is the raw one, of which `id`, `status` and
    // `description` are what omp's own roster (`rpc-subagents.ts`) reads.

    fn lifecycle(id: &str, status: &str) -> Value {
        json!({"type": "subagent_lifecycle", "payload": {
            "id": id, "agent": "explore", "agentSource": "bundled", "description": "Find the loader", "status": status,
            "sessionFile": format!("/tmp/{id}.jsonl"), "parentToolCallId": "call-1", "index": 0
        }})
    }

    fn progress(id: &str, status: &str, tokens: u64) -> Value {
        json!({"type": "subagent_progress", "payload": {
            "index": 0, "agent": "explore", "agentSource": "bundled", "task": "FindLoader", "parentToolCallId": "call-1",
            "assignment": "Find where the sessions are loaded and say which file it is.",
            "progress": {"id": id, "status": status, "description": "Find the loader", "toolCount": 3, "tokens": tokens, "durationMs": 2500.5,
                         "currentTool": "grep", "lastIntent": "Looking for the loader"}
        }})
    }

    #[test]
    fn a_subagent_is_known_from_its_beginning_to_its_end() {
        let mut roster = Roster::default();
        // The end of one that was never seen to begin, and progress of one that is not known, say nothing.
        assert!(!roster.frame(&lifecycle("a", "completed")));
        assert!(!roster.frame(&progress("a", "running", 10)));
        assert!(roster.is_empty());

        assert!(roster.frame(&lifecycle("a", "started")));
        assert!(!roster.frame(&lifecycle("a", "started")), "the same thing told again changes nothing");
        assert_eq!(roster.running(), 1);
        let began = roster.agents()[0].clone();
        assert_eq!((began.agent.as_str(), began.source.as_str(), began.status), ("explore", "bundled", AgentStatus::Running));
        assert_eq!(began.parent_call.as_deref(), Some("call-1"));

        assert!(roster.frame(&progress("a", "running", 1200)));
        let at = &roster.agents()[0];
        assert_eq!((at.task.as_str(), at.assignment.starts_with("Find where")), ("FindLoader", true));
        assert_eq!(at.glance, Some(Glance { tool_count: 3, tokens: 1200, millis: 2500, tool: Some("grep".into()), intent: Some("Looking for the loader".into()), ..Default::default() }));
        // b339: a count from a thousand up has its comma in this line too (it said `1200 tokens`).
        assert_eq!(describe_agents(roster.agents()), vec!["subagents 1/1 running", "subagent running explore#0: Find the loader (3 tools, 1,200 tokens, at grep)"]);

        // It ends, and is kept with how it ended: omp's roster forgets it, a row says how it went.
        assert!(roster.frame(&lifecycle("a", "failed")));
        assert_eq!(roster.running(), 0);
        assert_eq!(roster.agents()[0].status, AgentStatus::Failed);
        assert_eq!(roster.agents()[0].glance.as_ref().map(|glance| glance.tokens), Some(1200), "what it had done stays");
        assert_eq!(describe_agents(roster.agents())[0], "subagents 0/1 running");
    }

    #[test]
    fn a_frame_of_another_owner_is_not_taken_as_the_one_that_is_known() {
        let mut roster = Roster::default();
        assert!(roster.frame(&lifecycle("a", "started")));
        let mut other = lifecycle("a", "completed");
        other["payload"]["parentToolCallId"] = json!("call-2");
        assert!(!roster.frame(&other), "the same id under another call is another subagent's");
        let mut other_file = progress("a", "completed", 5);
        other_file["payload"].as_object_mut().unwrap().remove("parentToolCallId");
        other_file["payload"]["sessionFile"] = json!("/tmp/elsewhere.jsonl");
        assert!(!roster.frame(&other_file));
        assert_eq!(roster.agents()[0].status, AgentStatus::Running);
        // Frames that are not about subagents, and ones that are broken, change nothing.
        for frame in [json!({"type": "message_update"}), json!({"type": "subagent_lifecycle"}), json!({"type": "subagent_lifecycle", "payload": {"id": "z", "status": "nonsense"}}), json!(7)] {
            assert!(!roster.frame(&frame), "{frame}");
        }
    }

    #[test]
    fn a_batch_keeps_the_order_it_began_in_and_what_get_subagents_lists_is_the_roster() {
        let mut roster = Roster::default();
        for (id, index) in [("b", 1), ("a", 0)] {
            let mut frame = lifecycle(id, "started");
            frame["payload"]["index"] = json!(index);
            frame["payload"]["parentToolCallId"] = json!("call-1");
            roster.frame(&frame);
        }
        let ids: Vec<&str> = roster.agents().iter().map(|agent| agent.id.as_str()).collect();
        assert_eq!(ids, ["b", "a"], "in the order they began, which omp's own roster re-sorts by index and id");

        let answer = json!({"subagents": [
            {"id": "a", "index": 0, "agent": "explore", "agentSource": "bundled", "status": "running", "lastUpdate": 5, "description": "One", "assignment": "x"},
            {"id": "c", "index": 1, "agent": "task", "agentSource": "user", "status": "pending", "lastUpdate": 6, "progress": {"tokens": 7}},
            {"index": 2, "agent": "task", "status": "running"}
        ]});
        assert!(roster.replace(&answer));
        assert!(!roster.replace(&answer));
        let ids: Vec<&str> = roster.agents().iter().map(|agent| agent.id.as_str()).collect();
        assert_eq!(ids, ["a", "c"], "one with no id is no subagent");
        assert_eq!(roster.agents()[1].glance.as_ref().map(|glance| glance.tokens), Some(7));
        assert_eq!(roster.running(), 2);
        assert!(!roster.replace(&json!("nothing")));
        assert!(roster.clear());
        assert!(roster.is_empty());
    }

    #[test]
    fn the_task_tool_says_what_it_runs_in_the_updates_of_its_card() {
        // `details.progress` of the `task` tool's updates, as omp's own screen draws its rows from: a list of progress records.
        let update = json!({"content": [], "details": {"results": [], "progress": [
            {"id": "FindLoader", "index": 0, "agent": "explore", "agentSource": "bundled", "status": "running", "task": "FindLoader",
             "description": "Find the loader", "toolCount": 2, "tokens": 900, "durationMs": 1500, "currentTool": "read"},
            {"id": "FindWriter", "index": 1, "agent": "explore", "agentSource": "bundled", "status": "pending", "task": "FindWriter"},
            "not a record"
        ]}});
        let agents = agents_of_result(&update).expect("agents");
        assert_eq!(agents.len(), 2);
        let mut roster = Roster::default();
        assert!(roster.told_by_task("call-9", agents.clone()));
        assert!(!roster.told_by_task("call-9", agents));
        assert_eq!(roster.agents()[0].parent_call.as_deref(), Some("call-9"), "the card it belongs to");
        assert_eq!(roster.agents()[1].status, AgentStatus::Pending);
        assert_eq!(roster.running(), 2);
        // A result that has no progress (the end of the call, or another tool) says none.
        for result in [json!({"details": {"results": []}}), json!({"details": {"progress": []}}), json!({"details": {"progress": "x"}}), json!(null)] {
            assert_eq!(agents_of_result(&result), None, "{result}");
        }
        // The same subagent told again later is the same one, and what it said before stays where it is not said again.
        let again = json!({"details": {"progress": [{"id": "FindLoader", "index": 0, "agent": "explore", "status": "completed", "tokens": 4000}]}});
        assert!(roster.told_by_task("call-9", agents_of_result(&again).unwrap()));
        assert_eq!(roster.agents().len(), 2);
        assert_eq!(roster.agents()[0].status, AgentStatus::Completed);
        assert_eq!(roster.agents()[0].parent_call.as_deref(), Some("call-9"));
        assert_eq!(roster.agents()[0].description, "Find the loader", "what it did not say again stays");
        assert_eq!(roster.agents()[0].glance.as_ref().map(|glance| glance.tokens), Some(4000));
    }

    #[test]
    fn a_roster_is_bounded() {
        let mut roster = Roster::default();
        for at in 0..MOST_AGENTS + 20 {
            let mut frame = lifecycle(&format!("id-{at}"), "started");
            frame["payload"].as_object_mut().unwrap().remove("sessionFile");
            frame["payload"].as_object_mut().unwrap().remove("parentToolCallId");
            roster.frame(&frame);
            if at % 2 == 0 {
                let mut end = lifecycle(&format!("id-{at}"), "completed");
                end["payload"].as_object_mut().unwrap().remove("sessionFile");
                end["payload"].as_object_mut().unwrap().remove("parentToolCallId");
                roster.frame(&end);
            }
        }
        assert_eq!(roster.agents().len(), MOST_AGENTS);
        assert!(roster.agents().iter().any(|agent| agent.id == format!("id-{}", MOST_AGENTS + 19)), "the newest is kept");
    }
}
