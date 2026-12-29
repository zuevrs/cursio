//! The real wires of 2026-12-06, replayed through the Thread's engine with a person at the window.
//!
//! `trace_tests.rs` replays what an agent said with every ask answered at once and nobody to speak. The traces of this family hold the
//! person's own moves besides the agent's lines (`{"person": "say" | "stop" | "answer"}`, see the README of `src/vendors/traces/`), so a Thread
//! that asks, a Stop that comes after the end of a turn and a second message are replayed in the order they were recorded. Each trace has an
//! `.expected` beside it: one line for each event that the Thread was told (the same words as the older table), one for each move of the person,
//! one for each note that went to the pane's Manager (`Told`), and one for each line that the engine sent to the agent after the handshake.
//!
//! The `.expected` of a trace is read as the page of a Thread: it is blessed (`CURSIO_BLESS=1 cargo test --locked --release --features offscreen
//! acp::trace_cells_tests`) only after it was read and what was wrong in it was mended or written down.

use super::tests::Talk;
use super::*;
use crate::vendors::VendorId;
use std::path::PathBuf;
use std::time::Duration;

mod mends;
mod note_titles;

/// One trace of the corpus: the card that reads it and the file, without the extension.
pub(super) struct Cell {
    pub(super) vendor: VendorId,
    pub(super) trace: &'static str,
}

pub(super) const CELLS: &[Cell] = &[
    Cell { vendor: VendorId::Droid, trace: "droid/droid_helper" },
    Cell { vendor: VendorId::Hermes, trace: "hermes/hermes_helper" },
    Cell { vendor: VendorId::Gemini, trace: "gemini/gemini_helper" },
    Cell { vendor: VendorId::Grok, trace: "grok/grok_helper" },
    Cell { vendor: VendorId::Devin, trace: "devin/devin_helper" },
    Cell { vendor: VendorId::Antigravity, trace: "antigravity/antigravity_helper" },
    Cell { vendor: VendorId::Hermes, trace: "hermes/hermes_loop" },
    Cell { vendor: VendorId::Hermes, trace: "hermes/hermes_attachments" },
    Cell { vendor: VendorId::Hermes, trace: "hermes/hermes_question" },
    Cell { vendor: VendorId::Hermes, trace: "hermes/hermes_question_stop" },
    Cell { vendor: VendorId::Gemini, trace: "gemini/gemini_question" },
    Cell { vendor: VendorId::Gemini, trace: "gemini/gemini_question_stop" },
    Cell { vendor: VendorId::Grok, trace: "grok/grok_question" },
    Cell { vendor: VendorId::Grok, trace: "grok/grok_title" },
    Cell { vendor: VendorId::OpenCode, trace: "opencode/opencode_helpers" },
    Cell { vendor: VendorId::OpenCode, trace: "opencode/opencode_helper_stop" },
    Cell { vendor: VendorId::Dsh, trace: "dsh/dsh_first" },
    Cell { vendor: VendorId::Pi, trace: "pi/pi_first" },
    Cell { vendor: VendorId::Grok, trace: "grok/grok_loop_fire" },
    Cell { vendor: VendorId::Hermes, trace: "hermes/hermes_failed_turns" },
];

/// The cells whose recording was made with Cursio's tool server given to the agent (`mcpServers` of its `session/new` names `cursio`): the replay opens the Thread's door for them as the window does, so that what the Thread
/// does with the agent's leave to call Cursio's own question tool is what it did in the window.
pub(super) const DOOR: &[&str] = &["gemini/gemini_question", "gemini/gemini_question_stop"];

fn traces_dir() -> PathBuf {
    crate::testkit::tree::root().join("core/src/vendors/traces")
}

fn bless_enabled() -> bool {
    std::env::var_os("CURSIO_BLESS").is_some_and(|v| v == "1" || v == "true")
}

// ---- the words of an event, as `trace_tests.rs` has them

fn format_detail(detail: &Detail) -> String {
    match detail {
        Detail::Output(text) => format!("out:{text:?}"),
        Detail::File(path) => format!("file:{path:?}"),
        Detail::Added(line) => format!("add:{line:?}"),
        Detail::Removed(line) => format!("del:{line:?}"),
        Detail::Same(line) => format!("same:{line:?}"),
        Detail::Skip(n) => format!("skip:{n}"),
        Detail::More(n) => format!("more:{n}"),
        Detail::Left(n) => format!("left:{n}"),
        Detail::Exit(code) => format!("exit:{code}"),
        Detail::Cut { added, removed, files } => format!("cut:{added}:{removed}:{files}"),
        Detail::At(line) => format!("at:{line}"),
    }
}

fn format_opt_str(value: Option<&str>) -> String {
    match value {
        Some(text) => format!("{text:?}"),
        None => "-".to_string(),
    }
}

fn format_chat_event(event: &chat::Event) -> String {
    match event {
        chat::Event::Hello { who, cwd, ready, session } => {
            format!("Hello who={who:?} cwd={cwd:?} ready={ready} session={}", format_opt_str(session.as_deref()))
        }
        chat::Event::Early { text } => format!("Early text={text:?}"),
        chat::Event::Forkable { can } => format!("Forkable can={can}"),
        chat::Event::Takes { image } => format!("Takes image={image}"),
        chat::Event::Wakeable { can } => format!("Wakeable can={can}"),
        chat::Event::Asleep { on } => format!("Asleep on={on}"),
        chat::Event::User { text, queued, files } => {
            if files.is_empty() {
                format!("User queued={queued} text={text:?}")
            } else {
                format!("User queued={queued} text={text:?} files={files:?}")
            }
        }
        chat::Event::Started => "Started".to_string(),
        chat::Event::Working { doing, secs } => format!("Working doing={} secs={secs}", format_opt_str(doing.as_deref())),
        chat::Event::Thought { text } => format!("Thought text={text:?}"),
        chat::Event::Said { text, fresh } => format!("Said fresh={fresh} text={text:?}"),
        chat::Event::ToolBegan { id, title, kind, parent, agent, args } => {
            let mut line = format!("ToolBegan id={id:?} kind={kind:?} title={title:?}");
            if let Some(parent) = parent {
                line.push_str(&format!(" parent={parent:?}"));
            }
            if let Some(agent) = agent {
                line.push_str(&format!(" agent={agent:?}"));
            }
            if let Some(args) = args {
                line.push_str(&format!(" args={args:?}"));
            }
            line
        }
        chat::Event::Assigned { id, text } => format!("Assigned id={id:?} text={text:?}"),
        chat::Event::Ink { id, lines } => {
            format!("Ink id={id:?} lines={:?}", lines.iter().map(|line| (line.text.as_str(), line.runs.len())).collect::<Vec<_>>())
        }
        chat::Event::ToolEnded { id, title, ok, details, stopped } => {
            let det: Vec<String> = details.iter().map(format_detail).collect();
            let mut line = format!("ToolEnded id={id:?} ok={ok} title={title:?}");
            if *stopped {
                line.push_str(" stopped=true");
            }
            line.push_str(&format!(" details=[{}]", det.join(", ")));
            line
        }
        chat::Event::Output { id, lines } => {
            let det: Vec<String> = lines.iter().map(format_detail).collect();
            format!("Output id={id:?} count={} lines=[{}]", lines.len(), det.join(", "))
        }
        chat::Event::Plan { steps } => {
            let items: Vec<String> = steps
                .iter()
                .map(|s| {
                    let st = match s.status {
                        StepStatus::Pending => "pending",
                        StepStatus::Doing => "doing",
                        StepStatus::Done => "done",
                    };
                    format!("{st}:{:?}", s.what)
                })
                .collect();
            format!("Plan steps=[{}]", items.join(", "))
        }
        chat::Event::Todos { phases } => {
            let items: Vec<String> = phases
                .iter()
                .map(|p| {
                    let tasks: Vec<String> = p
                        .tasks
                        .iter()
                        .map(|t| {
                            let st = match t.status {
                                plan::TodoStatus::Pending => "pending",
                                plan::TodoStatus::InProgress => "in_progress",
                                plan::TodoStatus::Completed => "completed",
                                plan::TodoStatus::Abandoned => "abandoned",
                                plan::TodoStatus::Blocked => "blocked",
                            };
                            format!("{st}:{:?}", t.content)
                        })
                        .collect();
                    format!("{:?}[{}]", p.name, tasks.join(", "))
                })
                .collect();
            format!("Todos phases=[{}]", items.join("; "))
        }
        chat::Event::Subagents { items } => {
            let subs: Vec<String> = items
                .iter()
                .map(|s| {
                    let st = match s.status {
                        plan::AgentStatus::Pending => "pending",
                        plan::AgentStatus::Running => "running",
                        plan::AgentStatus::Completed => "completed",
                        plan::AgentStatus::Failed => "failed",
                        plan::AgentStatus::Aborted => "aborted",
                    };
                    let tool = s.glance.as_ref().and_then(|g| g.tool.as_deref()).unwrap_or("-");
                    let count = s.glance.as_ref().map_or(0, |g| g.tool_count);
                    let tokens = s.glance.as_ref().map_or(0, |g| g.tokens);
                    let stop = if s.can_stop { ":stop" } else { "" };
                    format!("{}:{}:{st}{stop}:desc={:?}:tool={tool}:calls={count}:tokens={tokens}", s.id, s.agent, s.description)
                })
                .collect();
            format!("Subagents items=[{}]", subs.join(", "))
        }
        chat::Event::Usage { used, size, cost } => match cost {
            Some(c) => format!("Usage used={used} size={size} cost={:.4}:{}", c.amount, c.currency),
            None => format!("Usage used={used} size={size}"),
        },
        chat::Event::Done { how, words, secs } => {
            let how = match how {
                chat::How::Fine => "fine",
                chat::How::Stopped => "stopped",
                chat::How::Failed => "failed",
            };
            format!("Done how={how} words={words:?} secs={secs}")
        }
        chat::Event::Ask { id, what, title, details, offers, shape } => {
            let kind = match what {
                AskKind::Permission => "permission",
                AskKind::Question => "question",
                AskKind::Plan => "plan",
            };
            let det: Vec<String> = details.iter().map(format_detail).collect();
            let mut line = format!("Ask id={id} what={kind} title={title:?} offers={offers:?}");
            if !det.is_empty() {
                line.push_str(&format!(" details=[{}]", det.join(", ")));
            }
            let shape = serde_json::to_string(shape).unwrap_or_default();
            if shape != serde_json::to_string(&chat::Shape::default()).unwrap_or_default() {
                line.push_str(&format!(" shape={shape}"));
            }
            line
        }
        chat::Event::Answered { id, label, ok } => format!("Answered id={id} label={} ok={ok}", format_opt_str(label.as_deref())),
        chat::Event::Over => "Over".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// What the pane's Manager was told: only the parts that are said.
fn format_told(told: &Told) -> String {
    let mut line = "Told".to_string();
    if let Some(state) = &told.state {
        line.push_str(&format!(" state={state:?}"));
    }
    if let Some(message) = &told.message {
        line.push_str(&format!(" message={message:?}"));
    }
    if let Some(task) = &told.task {
        line.push_str(&format!(" task={task:?}"));
    }
    if let Some(activity) = &told.activity {
        line.push_str(&format!(" activity={activity:?}"));
    }
    if let Some(note) = &told.subagent {
        line.push_str(&format!(
            " subagent={{id={:?} name={} task={} activity={} done={}}}",
            note.id,
            format_opt_str(note.name.as_deref()),
            format_opt_str(note.task.as_deref()),
            format_opt_str(note.activity.as_deref()),
            note.done
        ));
    }
    if let Some(session) = &told.session {
        line.push_str(&format!(" session={session:?}"));
    }
    if let Some(background) = told.background {
        line.push_str(&format!(" background={background}"));
    }
    line
}

/// A value on one line, cut where it runs on.
fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() > 220 { format!("{}...", text.chars().take(220).collect::<String>()) } else { text }
}

/// What the engine sent to the agent after the handshake, in a line. The handshake itself is told by `Hello`.
fn format_sent(value: &Value) -> Option<String> {
    match value.get("method").and_then(Value::as_str) {
        Some("initialize" | "session/new") => None,
        Some("session/prompt") => {
            let blocks: Vec<String> = value["params"]["prompt"]
                .as_array()
                .map(|blocks| {
                    blocks
                        .iter()
                        .map(|block| match block["type"].as_str().unwrap_or("?") {
                            "text" => {
                                let text = block["text"].as_str().unwrap_or_default();
                                format!("text({})={:?}", text.chars().count(), text.chars().take(48).collect::<String>())
                            }
                            "resource_link" => format!("resource_link={:?}", block["uri"].as_str().unwrap_or_default()),
                            "resource" => format!("resource={:?}", block["resource"]["uri"].as_str().unwrap_or_default()),
                            other => other.to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(format!("Sent session/prompt blocks=[{}]", blocks.join(", ")))
        }
        Some(method) => Some(format!("Sent {method} {}", short(&value["params"]))),
        None => {
            let body = match (value.get("result"), value.get("error")) {
                (Some(result), _) => format!("result={}", short(result)),
                (None, Some(error)) => format!("error={}", short(error)),
                _ => "?".to_string(),
            };
            Some(format!("Sent answer id={} {body}", value["id"]))
        }
    }
}

// ---- the replay

/// What a replay left: the lines of its `.expected`.
struct Replayed {
    lines: Vec<String>,
}

/// How far the Thread's engine has been read: what it told the window, what it told the Manager, what it sent to the agent.
#[derive(Default)]
struct Seen {
    chat: usize,
    told: usize,
    sent: usize,
}

/// `line` with the scratch folder `folder` said as the recording says its project (`PROJECT`). Where the folder has backslashes in it (Windows: `C:\scratch`, which a line of JSON writes with every backslash twice), a name
/// below it follows a backslash too (twice, or once) up to the end of the path's word, and is put back as the recording has it, with a slash between the names; on Unix the folder is only replaced.
fn put_back(line: &str, folder: &str) -> String {
    if !folder.contains('\\') {
        return line.replace(folder, PROJECT);
    }
    let doubled = folder.replace('\\', "\\\\");
    let mut put = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((at, word)) = [doubled.as_str(), folder].into_iter().filter_map(|word| rest.find(word).map(|at| (at, word))).min_by_key(|(at, _)| *at) {
        put.push_str(&rest[..at]);
        put.push_str(PROJECT);
        rest = &rest[at + word.len()..];
        let end = rest.find(['"', ' ', '\'', ')', ',']).unwrap_or(rest.len());
        put.push_str(&rest[..end].replace("\\\\", "/").replace('\\', "/"));
        rest = &rest[end..];
    }
    put.push_str(rest);
    put
}

struct Run {
    label: String,
    /// The time of the replay: what the recording's silences add up to. A turn that the agent begins by itself ends when it has been quiet, so the engine needs it.
    clock: Duration,
    talk: Talk,
    seen: Seen,
    lines: Vec<String>,
    /// The asks that the window was given and nobody has answered, the newest last.
    open: Vec<u64>,
    /// The folder that stands in for the recording's project (`PROJECT`) once a file of it is attached: made at the first, taken away with the test.
    project: Option<PathBuf>,
}

/// The folder of the machine that made the recordings. It is not on the machine that replays them, and a file that is not there is told to the agent as gone, so a file that a recording attaches is
/// written to a scratch folder first, and the folder's name is put back in the lines (`Run::own_words`): what the page shows is the recording's.
const PROJECT: &str = "/work/project";

impl Run {
    /// The path of a file that a recording attaches, as the replay gives it to the engine: a file of the recording's project is written to the scratch folder, with a line of words in it as a file
    /// of a project has, if it is not there; any other path stays as the recording says it.
    fn attached(&mut self, path: &str) -> String {
        let Some(rest) = path.strip_prefix(PROJECT).and_then(|rest| rest.strip_prefix('/')) else {
            return path.to_string();
        };
        let root = self.project.get_or_insert_with(|| crate::testkit::scratch::fresh("trace-cell-project"));
        let file = root.join(rest);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{} cannot make {}: {e}", self.label, folder.display()));
        }
        if !file.exists() {
            std::fs::write(&file, "# Demo\n").unwrap_or_else(|e| panic!("{} cannot write {}: {e}", self.label, file.display()));
        }
        file.to_string_lossy().into_owned()
    }

    /// The lines of the replay with the name of the scratch folder put back for the recording's project, in a path and in the address of a file.
    fn own_words(self) -> Vec<String> {
        let Some(root) = self.project else { return self.lines };
        let (path, address) = (root.to_string_lossy().into_owned(), wire::file_uri(&root));
        let address_of_project = format!("file://{PROJECT}");
        self.lines.into_iter().map(|line| put_back(&line.replace(&address, &address_of_project), &path)).collect()
    }

    /// One event goes to the engine at the moment of the replay's clock, so that no line of a replay depends on how long the machine took.
    fn feed(&mut self, ev: Ev) {
        // `Talk::ev` moves its own clock on by 50 ms before the event: it is set that far back.
        self.talk.now = self.clock.saturating_sub(Duration::from_millis(50));
        self.talk.ev(ev);
        for event in &self.talk.chat[self.seen.chat..] {
            match event {
                // The beat that the Thread sends the window once for each tick says nothing: it would make a line of the page for each second of a silence.
                chat::Event::Beat => continue,
                chat::Event::Ask { id, .. } => self.open.push(*id),
                chat::Event::Answered { id, .. } => self.open.retain(|open| open != id),
                _ => {}
            }
            self.lines.push(format_chat_event(event));
        }
        self.seen.chat = self.talk.chat.len();
        for told in &self.talk.told[self.seen.told..] {
            self.lines.push(format_told(told));
        }
        self.seen.told = self.talk.told.len();
        for sent in &self.talk.sent[self.seen.sent..] {
            if let Some(line) = format_sent(sent) {
                self.lines.push(line);
            }
        }
        self.seen.sent = self.talk.sent.len();
    }

    /// A silence of the recording: the time goes on a second at a time, and the engine is ticked at each, as the program ticks it while a Thread waits.
    fn wait(&mut self, by: Duration) {
        let mut left = by;
        while !left.is_zero() {
            let step = left.min(Duration::from_secs(1));
            self.clock += step;
            left -= step;
            self.feed(Ev::Tick);
        }
    }

    fn input(&mut self, input: chat::Input) {
        self.feed(Ev::Key(Key::Chat(chat::input_json(&input))));
    }

    /// The id that the engine gave a request, for the id that the trace gives its answer: 1 is `initialize`, 2 is `session/new`, and 3 on are the prompts, in
    /// the order the engine sent them. None where the engine never sent that request.
    fn engine_id(&self, canonical: u64) -> Option<u64> {
        let (method, nth) = match canonical {
            1 => ("initialize", 0),
            2 => ("session/new", 0),
            n => ("session/prompt", (n - 3) as usize),
        };
        self.talk.sent.iter().filter(|frame| frame["method"] == method).nth(nth).and_then(|frame| frame["id"].as_u64())
    }

    fn person(&mut self, value: &Value) {
        match value["person"].as_str().unwrap_or_default() {
            "say" => {
                let text = value["text"].as_str().unwrap_or_default().to_string();
                let named: Vec<String> = value["files"]
                    .as_array()
                    .map(|files| files.iter().filter_map(Value::as_str).map(|uri| uri.strip_prefix("file://").unwrap_or(uri).to_string()).collect())
                    .unwrap_or_default();
                let files: Vec<String> = named.iter().map(|path| self.attached(path)).collect();
                let with = if files.is_empty() { String::new() } else { format!(" files={files:?}") };
                self.lines.push(format!("Person says text={text:?}{with}"));
                self.input(chat::Input::Say { text, files });
            }
            "stop" => {
                self.lines.push("Person stops".to_string());
                self.input(chat::Input::Cancel);
            }
            "answer" => {
                let Some(&ask) = self.open.last() else {
                    self.lines.push("!! the recording has the person answer here and the Thread asks nothing: the move is left out".to_string());
                    return;
                };
                let choice = value["choice"].as_u64().map(|choice| choice as usize);
                self.lines.push(format!("Person answers ask={ask} choice={}", choice.map_or("-".to_string(), |choice| choice.to_string())));
                self.input(chat::Input::Answer { ask, choice });
            }
            other => panic!("{} a move of the person that is not known: {other}", self.label),
        }
    }
}

fn replay(vendor: VendorId, trace: &str) -> Replayed {
    replay_with(vendor, trace, false)
}

/// The replay of a trace, with the Thread's door to the tools open or shut (`DOOR`).
fn replay_with(vendor: VendorId, trace: &str, door: bool) -> Replayed {
    let label = format!("[{}: {trace}]", vendor.spec().key);
    let path = traces_dir().join(format!("{trace}.jsonl"));
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{label} failed to read {}: {e}", path.display()));
    replay_raw(vendor, &label, &raw, door)
}

/// The replay of the text of a trace: the file of the corpus as it is, or a copy that a test has changed.
fn replay_raw(vendor: VendorId, label: &str, raw: &str, door: bool) -> Replayed {
    let spec = vendor.spec();
    let label = label.to_string();
    let mut opts = parse_args(&[spec.tui_binary.to_string()], true, false, 80).unwrap_or_else(|e| panic!("{label} parse_args failed: {e}"));
    opts.cwd = PathBuf::from("/work/project");
    opts.chat = true;
    opts.approve = Approve::Ask;
    opts.prompt = None;
    opts.once = false;
    if door {
        opts.tools = crate::config::ChatTools::Panes;
        opts.mcp_servers = vec![super::tests::cursio_server(&["mcp"])];
    }
    let mut run = Run {
        label: label.clone(),
        clock: Duration::from_secs(1),
        talk: Talk::new(opts),
        seen: Seen::default(),
        lines: Vec::new(),
        open: Vec::new(),
        project: None,
    };
    // The calls that reach the door are the window's to answer, and nothing calls it here: the end that listens only has to stay up.
    let (tx, _calls) = std::sync::mpsc::channel();
    if door {
        run.talk.engine.listen_for_tools(tx);
    }
    run.feed(Ev::Start);
    for (number, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut value: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{label} line {} is not JSON: {e}", number + 1));
        if let Some(secs) = value.get("pause").and_then(Value::as_f64) {
            run.wait(Duration::from_secs_f64(secs));
            continue;
        }
        // The place where the recording was cut: this many pieces of a stream of thoughts are left out of the file, and nothing of the replay stands in their place.
        if value.get("cut").is_some() {
            continue;
        }
        if value.get("person").is_some() {
            run.person(&value);
            continue;
        }
        if value.get("method").is_none()
            && let Some(canonical) = value.get("id").and_then(Value::as_u64)
        {
            let Some(id) = run.engine_id(canonical) else {
                run.lines.push(format!("!! line {}: the agent answers request number {canonical}, which the engine never sent: the line is left out", number + 1));
                continue;
            };
            value["id"] = json!(id);
        }
        let Some(message) = wire::parse(&value.to_string()) else {
            run.lines.push(format!("!! line {} is not valid JSON-RPC: the line is left out", number + 1));
            continue;
        };
        run.feed(Ev::Agent(message));
    }
    // The window stays open after the last line of a recording: a turn that the agent began by itself ends when it has been quiet, and the engine is ticked until it has.
    run.wait(Duration::from_secs(15));
    Replayed { lines: run.own_words() }
}

fn rendered(replayed: &Replayed) -> String {
    let mut text = replayed.lines.join("\n");
    text.push('\n');
    text
}

fn run_cell(cell: &Cell) {
    let label = format!("[{}: {}]", cell.vendor.spec().key, cell.trace);
    let actual = rendered(&replay_with(cell.vendor, cell.trace, DOOR.contains(&cell.trace)));
    let path = traces_dir().join(format!("{}.expected", cell.trace));
    if bless_enabled() {
        std::fs::write(&path, &actual).unwrap_or_else(|e| panic!("{label} failed to write {}: {e}", path.display()));
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{label} missing expected file {} ({e}); run with CURSIO_BLESS=1 to generate", path.display()));
    assert_eq!(actual, expected, "{label} replay differed from {}.expected (run with CURSIO_BLESS=1 to update, after reading what changed)", cell.trace);
}

#[test]
fn cells_replay_expected_events() {
    for cell in CELLS {
        run_cell(cell);
    }
}
