//! The events of a session (`session.event`) told as what the engine reads: the updates of an ACP session, and the marks that the bridge's own state moves by.
//!
//! The server streams only what is DURABLE: a message of the model comes when its step is over, whole, and never as the words that it is made of, so the Thread gets the words of a step at
//! once and not as they are written. Every kind of event that the server's `dsh-session` knows (the list that its package generates: 65 in 0.2.3-alpha.4) has its way in the table of this file (`KINDS`, which the tests walk), and a
//! kind that is not on the list is left alone, as the readers of the log leave an event that is marked ignorable. What is left out is left out on purpose, and the reason stands beside it.
//!
//! The shapes of an event's `data` are read from the pages of `dsh-session` and `dsh-llm` (the ones of `assistant/message`, `tool/call`, `tool/result`, `turn/end`, `request/context`) and
//! from what the logs of dsh hold, which `dsh_history` already reads (`todo/write`, `session/title`, and the `tool-result` parts of a `tool/result`). The events of the plugins (`compaction/*`, `llm/retry`, `job/*`) are read as far as their
//! pages go and no further: a field that is not there is not guessed, and the real run that is owed says the rest.

use super::*;
use std::collections::HashSet;

/// What the bridge does with one kind of event.
#[cfg(any(test, test_support))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// It becomes words or rows of the Thread (updates).
    Told,
    /// It moves the bridge's own state (a turn begins or ends, a message is read, a job opens) and is told as nothing of its own: a message that the program put in for a helper or a job is said as a note by the mark
    /// it makes (`signals`), never by the kind.
    Marks,
    /// It is kept for what comes after it (the size of the context window), and is told as nothing of its own.
    Kept,
    /// It is left out on purpose, and this is why.
    Left(&'static str),
}

#[cfg(any(test, test_support))]
const DESKTOP: &str = "the Desktop app's own: nothing in a Thread shows it";
#[cfg(any(test, test_support))]
const LOG_COPY: &str = "the log's own copy of what the Thread was already told in another way";
#[cfg(any(test, test_support))]
const MODEL_SIDE: &str = "what the model is given, not what a person is told";

/// Every kind of event that `dsh-session` generates (`KNOWN_SESSION_EVENT_TYPES` of 0.2.3-alpha.4), and what becomes of it. The tests walk this table against `Tracker::hear`, kind by kind, so that a kind that
/// is told, a kind that moves the bridge and a kind that is left out each do what the table says (and the table is what the map of the wire is made from).
#[cfg(any(test, test_support))]
pub(super) const KINDS: [(&str, Way); 65] = [
    ("action-cards/decision", Way::Left(DESKTOP)),
    ("agent-preset/selected", Way::Left("the preset that the session was composed from is the program's own setting")),
    ("agent/inbox/spliced", Way::Left("bookkeeping of the queue: the message itself comes as `user/message`, which is what says that it was read and, for one that the program put in for a helper or a job, what the Thread says of it (`signals`)")),
    ("approval/asked", Way::Left(LOG_COPY)),
    ("approval/decided", Way::Left(LOG_COPY)),
    ("approval/policy", Way::Left("a setting of the session, not an event of its work")),
    ("assistant/attempt", Way::Left("an attempt that committed no message (failed, retried, cancelled): what became of it comes as `turn/end` or `llm/retry`")),
    ("assistant/message", Way::Told),
    // The events of the commands (`command/done`, `goal/change`, `permission/preset`, `plan/mode`): the goal's and the preset's payloads are on the pages (`commands.rs` reads them, and the likely names of the other fields where the page has none), and nothing is said of a payload it cannot read.
    ("command/done", Way::Marks),
    ("command/run", Way::Left("the start of a command: the Thread waits for its end (`command/done`, the answer to the query, `session.query.completed`), and the command's own words come with that")),
    ("compaction/end", Way::Told),
    ("compaction/prune", Way::Left("old tool output cut away with no summary made: nothing to say of it")),
    ("compaction/start", Way::Told),
    ("compaction/summary", Way::Told),
    ("deliverables/presented", Way::Left(DESKTOP)),
    ("developer/message", Way::Left(MODEL_SIDE)),
    ("feedback/message-delete", Way::Left(DESKTOP)),
    ("feedback/message-put", Way::Left(DESKTOP)),
    ("feedback/record", Way::Left(DESKTOP)),
    ("goal/change", Way::Told),
    ("hook/invoked", Way::Left("a hook of the program's own configuration ran: bookkeeping")),
    ("hook/result", Way::Left("a hook of the program's own configuration ran: bookkeeping")),
    ("image/offload", Way::Left(MODEL_SIDE)),
    ("job/registered", Way::Marks),
    ("job/settled", Way::Marks),
    ("llm/retry", Way::Told),
    ("llm/retry-started", Way::Left("the start of the attempt that `llm/retry` already said")),
    ("model/selection", Way::Left("the route is the one `initialize` named")),
    ("permission/preset", Way::Told),
    ("plan/mode", Way::Told),
    ("request/context", Way::Kept),
    ("request/header", Way::Left(MODEL_SIDE)),
    ("sandbox/mode", Way::Left("a setting of the session, not an event of its work")),
    ("schedule/change", Way::Left("the reminders of the session belong to the program: the turn that one starts is followed as a turn of the agent's own (`startsOwnTurns`), and the list of them is not shown")),
    ("session-log-deepseek/delivery-accepted", Way::Left("bookkeeping of the log's own delivery")),
    ("session/end-seed", Way::Left("a marker between history and new work")),
    ("session/title", Way::Told),
    ("session/title-llm-request", Way::Left("the request that makes a title: the title itself comes as `session/title`")),
    ("step/end", Way::Left("the end of a step: the turn's end is what the Thread waits for")),
    ("step/start", Way::Left("a step is the model's own round: what it says and does is told as it comes")),
    ("subagent/catalog", Way::Left("the list of the kinds of helper that the model may call")),
    ("subagent/descriptor", Way::Left("its payload is not on the pages that were read: the name and the task of a helper come from the call of the tool that began it and from its first message")),
    ("subagent/model-selection-policy", Way::Left("a setting of the helpers")),
    ("system/message", Way::Left(MODEL_SIDE)),
    ("team/member", Way::Left(DESKTOP)),
    ("team/message/delivered", Way::Left(DESKTOP)),
    ("team/message/queued", Way::Left(DESKTOP)),
    ("team/mode", Way::Left(DESKTOP)),
    ("team/task", Way::Left(DESKTOP)),
    ("todo/write", Way::Told),
    ("tool-workflow/agent-end", Way::Left(DESKTOP)),
    ("tool-workflow/agent-start", Way::Left(DESKTOP)),
    ("tool-workflow/run-end", Way::Left(DESKTOP)),
    ("tool-workflow/run-start", Way::Left(DESKTOP)),
    ("tool/call", Way::Told),
    ("tool/ptc-dispatch", Way::Left("a call made from inside a code run: the call of the run is the row")),
    ("tool/ptc-dispatch-start", Way::Left("a call made from inside a code run: the call of the run is the row")),
    ("tool/result", Way::Told),
    ("turn/end", Way::Marks),
    ("turn/start", Way::Left("the start of a turn is the prompt that began it, which the bridge sent: the end of the turn is what the Thread needs")),
    ("user/message", Way::Marks),
    ("web/deepseek-search-llm-request", Way::Left(LOG_COPY)),
    ("working-directory/change", Way::Left("the folder of a Thread is the Thread's own")),
    ("workspace-root/change", Way::Left("the folder of a Thread is the Thread's own")),
    ("workspace/changes", Way::Left("the program's own tracking of changes: Cursio keeps its own snapshots")),
];

/// What becomes of an event of this kind. A kind that is not on the list (a newer program's, or a record of a plugin, `plugin:` and its name) is left alone.
#[cfg(any(test, test_support))]
pub(super) fn way_of(kind: &str) -> Way {
    KINDS.iter().find(|(known, _)| *known == kind).map_or(Way::Left("a kind that this build does not know: left alone"), |(_, way)| *way)
}

/// How a turn ended, as `turn/end` says it (`TurnEndReasonMap`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Over {
    Done,
    /// A cancellation interrupted it (`aborted`), or a crashed one was closed after the fact (`interrupted`).
    Stopped,
    /// A plugin blocked it.
    Blocked,
    /// A step reached the ceiling of the model's output.
    Cut,
    /// It failed: the words of the failure and its code.
    Failed { message: String, code: String },
}

/// What an event moves in the bridge, apart from what it tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    TurnOver(Over),
    /// A command of the program's own is over (`command/done`): how it ended, and the id that the server gave it where the event says one, for the query that waits for it.
    CommandDone(commands::Ended, Option<String>),
    /// A message entered a step: the id it was queued under, its first words, and whether it is one of a person's (`source.kind` is `user`) and not a context that the program put in.
    Read { id: Option<String>, said: Option<String>, person: bool },
    JobOpened(Option<String>),
    JobSettled(Option<String>),
    /// A call of the `subagent` tool, with what it was given: the name and the task of the helper that comes of it.
    HelperCalled { call: String, input: Value },
    /// A call of the `subagent` tool has its result: a helper that came of it began before this, and one that did not (a call that was refused or failed) will not come.
    HelperCallOver(String),
    /// A message that the program put in for a helper or a job entered a step (`user/message` whose source is a helper that settled, a job that ended or a helper's message): the Thread says what woke the agent.
    Signal(super::signals::Signal),
}

/// What one event came to.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Heard {
    /// The `update` objects of ACP's `session/update`, in order.
    pub updates: Vec<Value>,
    pub marks: Vec<Mark>,
}

impl Heard {
    fn update(update: Value) -> Heard {
        Heard { updates: vec![update], marks: Vec::new() }
    }

    fn mark(mark: Mark) -> Heard {
        Heard { updates: Vec::new(), marks: vec![mark] }
    }
}

/// The most characters of a note's reason.
const MOST_REASON: usize = 300;

/// What the translation remembers between events: which calls have a row, the size of the context window, whether a compaction is open, and the last use of the context.
#[derive(Default)]
pub(super) struct Tracker {
    calls: HashSet<String>,
    /// The calls of the `subagent` tool that have no result yet, for the mark that says one is over.
    helper_calls: HashSet<String>,
    /// The size of the model's context, from `request/context`.
    pub(super) window: Option<u64>,
    /// How much of it the last step used, kept for the size that comes after.
    used: Option<u64>,
    compactions: u64,
    compacting: bool,
    /// Whether the session is in plan mode, as far as the bridge knows: what the person chose through the Mode control and what `plan/mode` said.
    pub(super) plan: bool,
    /// The permission preset that dsh is in, as far as the bridge knows: what dsh said last (so that a note is a change and not the same word again) and what the person chose through the Permissions control.
    pub(super) preset: Option<String>,
    /// The ids of the messages of the program's that were said as a note, so that a message that the stream says twice is said once. It is cleared when it is full, which a Thread that long has never needed.
    signalled: HashSet<String>,
}

/// The most ids of said messages that are kept.
const MOST_SIGNALLED: usize = 512;

impl Tracker {
    /// The facts that a restarted bridge keeps of the one before it: the window of the model's context, which the new process does not say again (`request/context` is logged only
    /// where the route or its size changes), and the mode and the permission preset that the Thread shows.
    pub(super) fn kept(window: Option<u64>, plan: bool, preset: Option<String>) -> Tracker {
        Tracker { window, plan, preset, ..Tracker::default() }
    }

    /// One `session.event` of the root session of the Thread.
    pub(super) fn hear(&mut self, event: &Value) -> Heard {
        let kind = text(event, "type").unwrap_or_default();
        let data = event.get("data").unwrap_or(&Value::Null);
        match kind {
            "assistant/message" => self.assistant(data),
            "tool/call" => self.call(data),
            "tool/result" => self.result(data),
            "todo/write" => plan_of(data),
            "session/title" => match words(data, "title") {
                Some(title) => Heard::update(json!({"sessionUpdate": "session_info_update", "title": title})),
                None => Heard::default(),
            },
            "compaction/start" => self.compaction_began(data),
            "compaction/end" => self.compaction_ended(data),
            "compaction/summary" => summary_of(data),
            "llm/retry" => retry_of(data),
            "request/context" => self.context(data),
            "turn/end" => Heard::mark(Mark::TurnOver(over_of(data.get("reason")))),
            "plan/mode" => self.plan_mode(data),
            "permission/preset" => self.preset(data),
            "goal/change" => commands::goal_update(data).map_or_else(Heard::default, Heard::update),
            "command/done" => Heard::mark(Mark::CommandDone(commands::ended(data), commands::command_id(data))),
            "user/message" => self.message(data),
            "job/registered" => Heard::mark(Mark::JobOpened(job_id_of(data))),
            "job/settled" => Heard::mark(Mark::JobSettled(job_id_of(data))),
            // Everything else is on the list as left out, or is not on it: nothing becomes of it.
            _ => Heard::default(),
        }
    }

    /// A message that entered a step: it is read (the prompt that has its receipt, or the first that was not read), and one that the program put in for a helper or a job is said as a note of what woke the agent
    /// (`signals`). A message that the stream says twice is said once; one that has no id cannot be told from another, and is said each time.
    fn message(&mut self, data: &Value) -> Heard {
        let id = text(data, "id").or_else(|| data.pointer("/message/id").and_then(Value::as_str)).map(str::to_string);
        let mut heard = Heard::mark(Mark::Read { id: id.clone(), said: said_by_person(data), person: is_person(data) });
        if let Some(signal) = super::signals::of(data) {
            let first_time = id.is_none_or(|id| {
                if self.signalled.len() >= MOST_SIGNALLED {
                    self.signalled.clear();
                }
                self.signalled.insert(id)
            });
            if first_time {
                heard.marks.push(Mark::Signal(signal));
            }
        }
        heard
    }

    /// The words, the thoughts and the use of the context of one step of the model. The calls that the message names are not told here: each comes as `tool/call` when it runs, with its
    /// arguments whole, and a row made now would be made twice.
    fn assistant(&mut self, data: &Value) -> Heard {
        let message = data.get("message").unwrap_or(data);
        let id = text(message, "id").unwrap_or_default();
        let mut heard = Heard::default();
        match message.get("content") {
            Some(Value::String(words)) if !words.is_empty() => heard.updates.push(said(id, words)),
            Some(Value::Array(blocks)) => {
                for block in blocks {
                    match (text(block, "type"), text(block, "text")) {
                        (Some("reasoning" | "thinking"), Some(words)) if !words.is_empty() => {
                            heard.updates.push(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": words}}));
                        }
                        (Some("text") | None, Some(words)) if !words.is_empty() => heard.updates.push(said(id, words)),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        if let Some(used) = data.get("usage").and_then(used_by) {
            self.used = Some(used);
            // Said BEFORE the step's words and not after them: where the server began the turn itself (a round of a goal) the engine takes a `usage_update` for the end of the work that it was doing and ends such a
            // turn a moment after it, unless something of the turn comes in that moment. Said first, the step's own words come in that moment and the turn goes on; said last, a call that runs for some seconds after
            // the step would lose its Working. The end of such a turn is said once more where it is known (`DshSdkBridge::turn_over`).
            if let Some(usage) = self.usage() {
                heard.updates.insert(0, usage);
            }
        }
        heard
    }

    /// The use of the context as the engine reads it, once the size is known: what the step used (its prompt and its answer, which is what the next prompt holds) out of the window.
    pub(super) fn usage(&self) -> Option<Value> {
        Some(json!({"sessionUpdate": "usage_update", "used": self.used?, "size": self.window.filter(|size| *size > 0)?}))
    }

    fn context(&mut self, data: &Value) -> Heard {
        let window = whole(data, "contextWindow").filter(|size| *size > 0);
        let changed = window.is_some() && window != self.window;
        if window.is_some() {
            self.window = window;
        }
        Heard { updates: if changed { self.usage().into_iter().collect() } else { Vec::new() }, marks: Vec::new() }
    }

    /// The row of a call that the model made, which is at work from now: the name that the model gave, what it asked for, and what kind of thing that is.
    fn call(&mut self, data: &Value) -> Heard {
        let Some(id) = words(data, "callId").or_else(|| words(data, "id")) else { return Heard::default() };
        if !self.calls.insert(id.clone()) {
            return Heard::default();
        }
        let name = words(data, "name").unwrap_or_else(|| "tool".to_string());
        let input = match data.get("arguments") {
            Some(Value::String(raw)) => serde_json::from_str::<Value>(raw).unwrap_or_else(|_| Value::String(raw.clone())),
            Some(other) if !other.is_null() => other.clone(),
            _ => json!({}),
        };
        let mut heard = Heard::update(call_row(&id, &name, &input));
        if name == "subagent" {
            self.helper_calls.insert(id.clone());
            heard.marks.push(Mark::HelperCalled { call: id, input });
        }
        heard
    }

    /// What a call came to: the words it printed, and whether it failed. The page of the server words a result as the message of one tool (`toolCallId`, `isError` and `content` on the message); its logs, which
    /// keep these very events, word it as a message whose `content` is a list of `tool-result` parts, one for each call that it answers, with the id, the failure and the words on the part (and the id once more
    /// on the message's `source`). Both are read, and a message of several parts ends several calls. A result for a call that was never told (the server was started again over a session that was at work)
    /// first makes the row that it is the end of.
    fn result(&mut self, data: &Value) -> Heard {
        let message = data.get("message").unwrap_or(data);
        let parts: Vec<&Value> = message.get("content").and_then(Value::as_array).map(|blocks| blocks.iter().filter(|block| text(block, "type") == Some("tool-result")).collect()).unwrap_or_default();
        // What a failed call says to the person is its reason, which the model's own words (`content`) are not: the model is told how to retry, the person what went wrong. The event has one reason, so it
        // is the reason of a call only where the event answers one call.
        let reason = data.get("error").and_then(|error| words(error, "reason").or_else(|| words(error, "name"))).filter(|_| parts.len() <= 1);
        let mut heard = Heard::default();
        if parts.is_empty() {
            self.ended(message, message, reason.as_deref(), &mut heard);
        }
        for part in parts {
            self.ended(message, part, reason.as_deref(), &mut heard);
        }
        heard
    }

    /// The end of one call: `part` is what holds its id, its failure and its words, which is the message itself where the server words a result as its page does.
    fn ended(&mut self, message: &Value, part: &Value, reason: Option<&str>, heard: &mut Heard) {
        let Some(id) = words(part, "toolCallId").or_else(|| words(message, "toolCallId")).or_else(|| message.pointer("/source/callId").and_then(Value::as_str).filter(|id| !id.is_empty()).map(str::to_string)) else { return };
        if self.calls.insert(id.clone()) {
            heard.updates.push(call_row(&id, "tool", &json!({})));
        }
        if self.helper_calls.remove(&id) {
            heard.marks.push(Mark::HelperCallOver(id.clone()));
        }
        let failed = [part, message].iter().find_map(|holder| holder.get("isError").and_then(Value::as_bool)).unwrap_or(false);
        let content = match (failed, reason) {
            (true, Some(reason)) => vec![text_content(reason)],
            _ => content_of(part.get("content")),
        };
        heard.updates.push(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": if failed { "failed" } else { "completed" }, "content": content}));
    }

    /// The mode of the session, said by the program: the Mode control shows it where it is not the one that it showed (a plan that the person approved leaves plan mode by the program's own doing). A payload
    /// that says neither mode, and a mode that is the one shown, tell nothing.
    fn plan_mode(&mut self, data: &Value) -> Heard {
        match commands::plan_of_event(data) {
            Some(plan) if plan != self.plan => {
                self.plan = plan;
                Heard::update(commands::mode_update(plan))
            }
            _ => Heard::default(),
        }
    }

    /// The permission preset of the session, said by the program: a note where it is not the one that was said last, and the options again, so that the Permissions control shows it.
    fn preset(&mut self, data: &Value) -> Heard {
        let Some(preset) = commands::preset_of_event(data) else { return Heard::default() };
        if self.preset.as_deref() == Some(preset.as_str()) {
            return Heard::default();
        }
        let note = json!({"sessionUpdate": "notice", "level": "info", "message": commands::preset_words(&preset)});
        let options = commands::options_update(self.plan, Some(&preset));
        self.preset = Some(preset);
        Heard { updates: vec![note, options], marks: Vec::new() }
    }

    fn compaction_began(&mut self, data: &Value) -> Heard {
        self.compactions += 1;
        self.compacting = true;
        let mut update = json!({"sessionUpdate": "compaction_update", "compactionId": format!("c{}", self.compactions), "status": "in_progress"});
        if let Some(reason) = words(data, "reason") {
            update["reason"] = json!(reason);
        }
        Heard::update(update)
    }

    /// The end of a compaction: failed where the event says an error, cancelled where it says it was, and else done, with the sizes where they are numbers. An end that no beginning came
    /// before (a restart over a session that was compacting) is told as a beginning and an end, so that the Thread never shows a compaction that only ended.
    fn compaction_ended(&mut self, data: &Value) -> Heard {
        let mut heard = Heard::default();
        if !self.compacting {
            heard.updates.extend(self.compaction_began(&Value::Null).updates);
        }
        self.compacting = false;
        let id = format!("c{}", self.compactions);
        let failure = data.get("error").and_then(|error| error.as_str().map(str::to_string).or_else(|| words(error, "message"))).or_else(|| data.get("failed").and_then(Value::as_bool).filter(|failed| *failed).map(|_| String::new()));
        let status = if failure.is_some() || data.get("ok").and_then(Value::as_bool) == Some(false) {
            "failed"
        } else if data.get("aborted").and_then(Value::as_bool) == Some(true) || data.get("cancelled").and_then(Value::as_bool) == Some(true) {
            "cancelled"
        } else {
            "completed"
        };
        let mut update = json!({"sessionUpdate": "compaction_update", "compactionId": id, "status": status});
        for (key, said) in [("tokensBefore", whole(data, "tokensBefore")), ("tokensAfter", whole(data, "tokensAfter"))] {
            if let Some(count) = said {
                update[key] = json!(count);
            }
        }
        if let Some(why) = failure.filter(|why| !why.is_empty()) {
            heard.updates.push(json!({"sessionUpdate": "notice", "level": "error", "message": cut(&format!("{}: {why}", tr!("Context compaction failed")), MOST_REASON)}));
        }
        heard.updates.push(update);
        heard
    }
}

/// A message of the model as a chunk of the Thread's own.
fn said(id: &str, words: &str) -> Value {
    let mut chunk = json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}});
    if !id.is_empty() {
        chunk["messageId"] = json!(id);
    }
    chunk
}

/// The non-empty text of a field, trimmed of nothing: the words are kept as the model wrote them.
fn words(value: &Value, key: &str) -> Option<String> {
    text(value, key).filter(|words| !words.is_empty()).map(str::to_string)
}

/// A whole number of a field, from a number that is whole or one that has a fraction (a count that a program wrote as a float).
fn whole(value: &Value, key: &str) -> Option<u64> {
    let said = value.get(key)?;
    said.as_u64().or_else(|| said.as_f64().filter(|count| count.is_finite() && *count >= 0.0).map(|count| count as u64))
}

/// What a step used of the context: the total that the adapter gave, else its prompt and its answer together.
fn used_by(usage: &Value) -> Option<u64> {
    whole(usage, "totalTokens").or_else(|| Some(whole(usage, "inputTokens")?.saturating_add(whole(usage, "outputTokens").unwrap_or(0))))
}

/// Whether a user message is a person's: its source says `user`. What the program puts in as context (file notices, a skill, a reminder, a goal's round) has another source, and a message
/// whose source is not there is taken for the person's, as the logs have read it.
fn is_person(data: &Value) -> bool {
    let source = data.get("source").or_else(|| data.pointer("/message/source"));
    source.and_then(|source| text(source, "kind")).is_none_or(|kind| kind == "user")
}

/// The first line of the words of a message that entered a step, as the stream says them (a string, or the text blocks of its content), for the one that waits to be told from the others by its words
/// where it has no id yet.
pub(super) fn said_by_person(data: &Value) -> Option<String> {
    let message = data.get("message").unwrap_or(data);
    let line = |words: &str| words.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_string);
    match message.get("content") {
        Some(Value::String(words)) => line(words),
        Some(Value::Array(blocks)) => blocks.iter().filter(|block| text(block, "type").is_none_or(|kind| kind == "text")).find_map(|block| text(block, "text").and_then(line)),
        _ => None,
    }
}

/// The id of a job in the event that opens or ends it, where the event has one.
fn job_id_of(data: &Value) -> Option<String> {
    ["jobId", "id", "callId"].iter().find_map(|key| words(data, key)).or_else(|| data.get("job").and_then(|job| words(job, "id")))
}

fn over_of(reason: Option<&Value>) -> Over {
    let Some(reason) = reason else { return Over::Done };
    match text(reason, "kind") {
        Some("aborted" | "interrupted") => Over::Stopped,
        Some("blocked") => Over::Blocked,
        Some("max-tokens") => Over::Cut,
        Some("error") => {
            let error = reason.get("error");
            let message = error.and_then(|error| words(error, "message")).unwrap_or_default();
            let code = error.and_then(|error| words(error, "code")).unwrap_or_default();
            Over::Failed { message, code }
        }
        // `completed`, `forked` and a kind that is not known: the turn is over, and nothing says that it went wrong.
        _ => Over::Done,
    }
}

/// How a call looks in the Thread: what kind of work it is, a title that says what it was asked to do, the places it names, and what it was given.
fn call_row(id: &str, name: &str, input: &Value) -> Value {
    let title = if name == EXIT_PLAN_MODE { tr!("Plan ready").to_string() } else { super::super::omp_rpc::tool_title(name, input, None) };
    let mut row = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "title": title,
        "kind": kind_of(name),
        "status": "in_progress",
        "rawInput": input,
    });
    let places = super::super::omp_rpc::tool_locations(input, None);
    if !places.is_empty() {
        row["locations"] = Value::Array(places);
    }
    row
}

/// What kind of work a tool of dsh is (the names are those of the packages that publish them: `dsh-tool-fs`, `dsh-tool-fs-search`, `dsh-tool-bash`, `dsh-tool-web`, `dsh-tool-subagent`).
pub(super) fn kind_of(name: &str) -> &'static str {
    match name {
        "read" | "read_image" => "read",
        "write" | "edit" | "apply_patch" => "edit",
        "grep" | "glob" => "search",
        "bash" | "job_output" | "job_kill" => "execute",
        "web_search" => crate::activity::WEB_SEARCH,
        "web_fetch" => "fetch",
        "todo_write" => "think",
        // The tool that asks to leave plan mode with a plan (`dsh-plan-mode`): the kind that every agent's plan is read as (`ask::plan_of`), so that the card of the plan stands for it.
        EXIT_PLAN_MODE => "switch_mode",
        // A helper's card is made from the helper's own announcement (`subagent.started`), and a second card of the same kind for the call that began it would stand beside it.
        _ => "other",
    }
}

/// The name of the tool that asks to leave plan mode with the plan the model wrote (`dsh-plan-mode`).
pub(super) const EXIT_PLAN_MODE: &str = "exit_plan_mode";

fn text_content(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// The blocks that a call's result holds, as the rows of its card: the text of each. A picture is a durable reference and not bytes, so it is said as that it was a picture.
fn content_of(content: Option<&Value>) -> Vec<Value> {
    match content {
        Some(Value::String(words)) if !words.is_empty() => vec![text_content(words)],
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|block| match (text(block, "type"), text(block, "text")) {
                (Some("text") | None, Some(words)) if !words.is_empty() => Some(text_content(words)),
                (Some("image"), _) => Some(text_content("[image]")),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The list of the model's own tasks (`todo/write`), whole, as the plan of the Thread; a list that has nothing in it is a list that was cleared.
fn plan_of(data: &Value) -> Heard {
    let Some(todos) = data.get("todos").and_then(Value::as_array) else { return Heard::default() };
    let entries: Vec<Value> = todos
        .iter()
        .filter_map(|item| {
            let content = text(item, "content")?.trim();
            (!content.is_empty()).then(|| json!({"content": content, "status": text(item, "status").unwrap_or("pending"), "priority": "medium"}))
        })
        .collect();
    Heard::update(json!({"sessionUpdate": "plan", "entries": entries}))
}

/// The summary that a compaction made, as the chunk that the Thread keeps with it.
fn summary_of(data: &Value) -> Heard {
    match ["summary", "text", "content"].iter().find_map(|key| words(data, key)) {
        Some(summary) => Heard::update(json!({"sessionUpdate": "compaction_summary_chunk", "content": {"type": "text", "text": summary}})),
        None => Heard::default(),
    }
}

/// The wait before the model's provider is asked again (`llm/retry`), as a note: the attempt, and why where the event says.
fn retry_of(data: &Value) -> Heard {
    let why = data.get("error").and_then(|error| error.as_str().map(str::to_string).or_else(|| words(error, "message"))).or_else(|| words(data, "message")).map(|why| cut(why.lines().next().unwrap_or_default(), MOST_REASON));
    let attempt = whole(data, "attempt");
    let message = match (attempt, why.filter(|why| !why.is_empty())) {
        (Some(attempt), Some(why)) => tr_f!("dsh is asking the model again (attempt {attempt}): {why}", attempt = attempt, why = why),
        (Some(attempt), None) => tr_f!("dsh is asking the model again (attempt {attempt})", attempt = attempt),
        (None, Some(why)) => tr_f!("dsh is asking the model again: {why}", why = why),
        (None, None) => tr!("dsh is asking the model again").to_string(),
    };
    Heard::update(json!({"sessionUpdate": "notice", "level": "warning", "message": message}))
}
