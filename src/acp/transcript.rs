use super::*;

// ---- what it says ---------------------------------------------------------------------

/// What there is to show of what an agent said.
#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    /// A piece of what it says; `fresh` when a new message begins with it.
    Said { text: String, fresh: bool },
    /// A piece of what it thinks.
    Thought(String),
    /// It began something. `parent` is the call that it is a step of, when it is one of a child agent's, and `agent` the kind of child
    /// agent that it starts, when it starts one (see `child`); `args` what it was given, for a call that its title does not say more of.
    Began { id: String, title: String, kind: String, parent: Option<String>, agent: Option<String>, args: Option<String> },
    /// What is now known of a call that began before: its title, kind, parent, agent and arguments, as `Began` says them. Agents tell
    /// the whole of a call a little after they begin it, and the screen of the pane has no more to say of it.
    Info { id: String, title: String, kind: String, parent: Option<String>, agent: Option<String>, args: Option<String> },
    /// It ended something.
    Ended { id: String, title: String, ok: bool, details: Vec<Detail> },
    /// What it means to do, as it is now.
    Plan(Vec<Step>),
    /// What the user said, told again: when a session is gone back to, the agent says what was said in it.
    Asked(String),
    /// What a tool printed, as much of it as is kept, when the lines of its `Ended` leave some out: told after it.
    Output { id: String, lines: Vec<Detail> },
}

/// A line of what a tool did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    Output(String),
    File(String),
    Added(String),
    Removed(String),
    /// A line that is the same on both sides, next to a change: what it is in the middle of.
    Same(String),
    /// Lines that are the same on both sides, between two changes, and are left out.
    Skip(usize),
    More(usize),
    /// Lines of what a tool printed, between the first of them and the last, that are left out.
    Left(usize),
    /// A command ended with this code, which is not 0 (zero is not told). It is the last of the details, after what it printed.
    Exit(i32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub what: String,
    pub status: StepStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Doing,
    Done,
}

/// What a tool call is, as far as it was told.
#[derive(Debug, Clone, Default)]
pub struct Tool {
    pub title: String,
    pub kind: String,
    status: String,
    /// What the agent calls the tool, when it says (see `child::name_of`).
    name: Option<String>,
    /// The call that this one is a step of, and the kind of child agent that it starts (an empty word where that is not said), as far as
    /// they were told: once known they stay.
    parent: Option<String>,
    agent: Option<String>,
    args: Option<String>,
    /// What a window was last told of the call, so that it is told again only when it changes (see `Tool::facts`).
    told: Option<Facts>,
    pub(super) content: Vec<Value>,
    pub(super) input: Option<Value>,
    /// What it came to, as the agent said it besides `content` (`rawOutput`): where some agents say a command's output and code.
    output: Option<Value>,
    locations: Option<Value>,
    streamed_output: String,
    exit_code: Option<i32>,
    /// Whether its diff was already shown, to ask for a permission.
    diff_shown: bool,
    ended: bool,
}

/// What a window is told of a call besides what it printed: its title, kind, parent, agent and arguments.
type Facts = (String, String, Option<String>, Option<String>, Option<String>);

impl Tool {
    /// What the call is, as a window is told: a call that starts a child agent is of the kind `subagent`, whatever kind the agent gave it;
    /// the arguments are told for calls of tools of a server (their title says nothing of what they were given).
    fn facts(&self) -> Facts {
        let starts = self.agent.is_some();
        let kind = if starts { child::KIND.to_string() } else { self.kind.clone() };
        let said = self
            .args
            .clone()
            .or_else(|| (!starts && child::is_mcp(&self.title, self.name.as_deref())).then(|| child::args_of(self.input.as_ref())).flatten());
        (self.title.clone(), kind, self.parent.clone(), self.agent.clone().filter(|agent| !agent.is_empty()), said)
    }
}

/// The conversation as far as it was told, so that what is said in pieces
/// can be shown as a whole.
#[derive(Default)]
pub struct Transcript {
    pub(super) tools: HashMap<String, Tool>,
    pub(super) left_out_tools: usize,
    last_subagent: Option<String>,
    plan: Vec<Step>,
    message: Option<String>,
    /// What it said since its last step: the answer, if this is the last.
    said: String,
    /// What the user said, as the agent tells it again (see `Draw::Asked`): in pieces, until it is whole.
    asked: Option<(Option<String>, String)>,
}

pub(super) const MOST_DETAIL: usize = 8;
/// Of what a tool printed, so many lines from its head and so many from its tail are what a card shows: the end of a test
/// run that failed is looked for as much as its beginning.
pub(super) const HEAD: usize = 6;
pub(super) const TAIL: usize = MOST_DETAIL * 2 - HEAD;
/// What a card can be opened to show of what a tool printed: so many lines from its head and from its tail, and no more
/// than `MOST_WHOLE` bytes of them as JSON, which a window takes in one event of at most `osc::REPORT_LIMIT`.
pub(super) const WHOLE_HEAD: usize = 60;
pub(super) const WHOLE_TAIL: usize = 180;
const MOST_WHOLE: usize = 48 * 1024;
/// A message of the user's that is told again is at most so long: what is asked of the agent can be a whole file.
const MOST_ASKED: usize = 6000;
/// What is kept of what an agent said since it last did something, which is its end (it is the end that says how it went).
const MOST_SAID: usize = 64 * 1024;
/// How many steps a plan has, and how long the words of one are: real plans have a few dozen steps, and an agent that says more
/// is not better understood, and a window is told all of them at each change.
pub(super) const MOST_STEPS: usize = 1000;
pub(super) const MOST_STEP: usize = 2000;
/// How many tool calls one turn may hold in memory; a runaway agent that starts more is noted once and the rest are left out.
pub(super) const MOST_TOOLS: usize = 2000;
/// How many lines of a plan are shown; it is long, and what is shown of it is to judge by.
pub(super) const MOST_PLAN: usize = 40;
pub(super) const MOST_LINE: usize = 160;

/// A block of content as text.
pub(super) fn block_text(content: Option<&Value>) -> String {
    let Some(content) = content else {
        return String::new();
    };
    match text(content, "type") {
        Some("text") | None => text(content, "text").unwrap_or_default().to_string(),
        Some("image") => picture_text(content),
        Some("audio") => "[audio]".to_string(),
        Some("resource_link") => {
            let what = text(content, "name").or_else(|| text(content, "uri")).unwrap_or("link");
            format!("[{what}]")
        }
        Some("resource") => {
            let resource = content.get("resource").unwrap_or(&Value::Null);
            resource
                .get("text")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("[{}]", text(resource, "uri").unwrap_or("resource")))
        }
        Some(_) => String::new(),
    }
}

/// A picture that an agent sent inside what it said (a base64 `image` block) as Markdown that points at a file that holds it, which is
/// what a window shows in its place. A picture that cannot be kept (see `kept_picture`) is `[image]`, as it always was.
fn picture_text(content: &Value) -> String {
    match kept_picture(content) {
        Some(path) => format!("![image]({})", super::wire::file_uri(&path)),
        None => "[image]".to_string(),
    }
}

/// The file that the picture of an `image` block is kept in. A picture is kept only if it says that it is a kind that is shown as it is
/// (a drawing can ask for more files, and so is not), is base64, is not empty and weighs no more than `MOST_IMAGE`.
fn kept_picture(content: &Value) -> Option<std::path::PathBuf> {
    let extension = match text(content, "mimeType")?.to_ascii_lowercase().as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return None,
    };
    let data = text(content, "data")?;
    // What weighs `MOST_IMAGE` is a third more as base64: a longer text is not read at all.
    if data.len() as u64 > super::wire::MOST_IMAGE / 3 * 4 + 4 {
        return None;
    }
    let bytes = crate::term_images::decode_base64(data.as_bytes())?;
    if bytes.is_empty() || bytes.len() as u64 > super::wire::MOST_IMAGE {
        return None;
    }
    keep_picture(&bytes, extension, &std::env::temp_dir().join("cursio-images")).ok()
}

/// A picture as a file in `dir`, named by what it is made of so that the same picture twice is the one file, and the user's alone: what
/// an agent shows may be private. `dir` is among the temporary files, where everyone can write and another user can make the folder first,
/// so one that is not the user's own, or that others can write in, is refused before anything is written in it. The file is written to a
/// name of its own and renamed, so that what is there under its name is whole.
fn keep_picture(bytes: &[u8], extension: &str, dir: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let folder = std::fs::symlink_metadata(dir)?;
    // SAFETY: geteuid takes nothing and cannot fail.
    if !folder.is_dir() || folder.uid() != unsafe { libc::geteuid() } || folder.mode() & 0o077 != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the folder for pictures is not the user's alone"));
    }
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    let path = dir.join(format!("image-{:x}-{hash:016x}.{extension}", bytes.len()));
    if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64) {
        crate::scrollsave::write_atomic_file(&path, bytes, 0o600)?;
    }
    Ok(path)
}

/// A line cut to what can be shown of it.
pub(super) fn cut(line: &str, most: usize) -> String {
    let line = line.trim_end();
    if line.chars().count() <= most {
        return line.to_string();
    }
    let mut short: String = line.chars().take(most.saturating_sub(1)).collect();
    short.push('\u{2026}');
    short
}

/// What the content of a tool call shows: its words, and the changes of its files, all of them (`cap` is what a card
/// shows of them).
pub(super) fn details_of(content: &[Value], diff_shown: bool) -> Vec<Detail> {
    let mut details = Vec::new();
    for entry in content {
        match text(entry, "type") {
            Some("diff") if diff_shown => {}
            Some("diff") => {
                let path = text(entry, "path").unwrap_or("a file");
                details.push(Detail::File(path.to_string()));
                details.extend(diff_lines(
                    text(entry, "oldText").unwrap_or_default(),
                    text(entry, "newText").unwrap_or_default(),
                ));
            }
            Some("content") => {
                let said = block_text(entry.get("content"));
                for line in said.lines().filter(|line| !line.trim().is_empty()) {
                    details.push(Detail::Output(cut(line, MOST_LINE)));
                }
            }
            _ => {}
        }
    }
    details
}

/// How many unchanged lines are kept on each side of a change.
const CONTEXT: usize = 2;
/// Texts that have more lines than this where they differ are not compared line by line: what is there is shown as gone
/// and as new.
const MOST_COMPARED: usize = 400;

/// Two lines are the same unless more than the ends of them differ.
fn same(a: &str, b: &str) -> bool {
    a.trim_end() == b.trim_end()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Same,
    Gone,
    New,
}

/// How the lines of two texts go with each other, as the longest run of lines that both have in order says: for each
/// line, whether it is in both, or only in the old one (gone), or only in the new one.
fn compare<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(Mark, &'a str)> {
    let (n, m) = (old.len(), new.len());
    // How many lines `old[i..]` and `new[j..]` have in common, in order.
    let mut table = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[at(i, j)] = if same(old[i], new[j]) {
                table[at(i + 1, j + 1)] + 1
            } else {
                table[at(i + 1, j)].max(table[at(i, j + 1)])
            };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::with_capacity(n.max(m)));
    while i < n || j < m {
        if i < n && j < m && same(old[i], new[j]) {
            lines.push((Mark::Same, old[i]));
            i += 1;
            j += 1;
        } else if j >= m || (i < n && table[at(i + 1, j)] >= table[at(i, j + 1)]) {
            lines.push((Mark::Gone, old[i]));
            i += 1;
        } else {
            lines.push((Mark::New, new[j]));
            j += 1;
        }
    }
    lines
}

/// What differs between two texts: the lines that are gone and the ones that are new, each in its place among the lines
/// that are the same, of which a few next to a change are kept, and the others are counted.
pub(super) fn diff_lines(old: &str, new: &str) -> Vec<Detail> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let start = old.iter().zip(&new).take_while(|(a, b)| same(a, b)).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let (gone, fresh) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    if gone.is_empty() && fresh.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<(Mark, &str)> = old[..start].iter().map(|line| (Mark::Same, *line)).collect();
    if gone.len().max(fresh.len()) <= MOST_COMPARED {
        rows.extend(compare(gone, fresh));
    } else {
        rows.extend(gone.iter().map(|line| (Mark::Gone, *line)));
        rows.extend(fresh.iter().map(|line| (Mark::New, *line)));
    }
    rows.extend(old[old.len() - end..].iter().map(|line| (Mark::Same, *line)));
    let changed = |at: usize| rows.get(at).is_some_and(|(mark, _)| *mark != Mark::Same);
    let first = rows.iter().position(|(mark, _)| *mark != Mark::Same).unwrap_or(0);
    let last = rows.iter().rposition(|(mark, _)| *mark != Mark::Same).unwrap_or(0);
    let mut lines = Vec::new();
    let mut left_out = 0;
    for (at, (mark, line)) in rows.iter().enumerate() {
        let line = cut(line, MOST_LINE);
        let detail = match mark {
            Mark::Gone => Detail::Removed(line),
            Mark::New => Detail::Added(line),
            Mark::Same => {
                let near = (at.saturating_sub(CONTEXT)..=at + CONTEXT).any(changed);
                if !near {
                    // Between two changes it is counted; beyond the first and the last it is not shown at all.
                    if at > first && at < last {
                        left_out += 1;
                    }
                    continue;
                }
                Detail::Same(line)
            }
        };
        if left_out > 0 {
            lines.push(Detail::Skip(left_out));
            left_out = 0;
        }
        lines.push(detail);
    }
    lines
}

/// Whether some of the lines are changes to a file.
fn changes(details: &[Detail]) -> bool {
    details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)))
}

/// Few enough lines to be read at a glance. A change to a file is let have more, as it is what is looked for, and is cut
/// at its end; what was printed is cut in its middle, which is said (`Detail::Left`), and has its first lines and its last.
pub(super) fn cap(mut details: Vec<Detail>) -> Vec<Detail> {
    if !changes(&details) {
        return ends(details, HEAD, TAIL);
    }
    let most = MOST_DETAIL * 5;
    if details.len() > most {
        let more = details.len() - most;
        details.truncate(most);
        details.push(Detail::More(more));
    }
    details
}

/// What `cap` leaves out of the lines: only what was printed, and only when it is more than it keeps.
pub(super) fn is_cut(details: &[Detail]) -> bool {
    details.len() > HEAD + TAIL + 1 && !changes(details)
}

/// The first `head` lines and the last `tail` of them, with how many are between, when there are more. A line that is
/// left out alone is shown instead: it would take as much room to say that it is not there.
fn ends(mut lines: Vec<Detail>, head: usize, tail: usize) -> Vec<Detail> {
    if lines.len() <= head + tail + 1 {
        return lines;
    }
    let left = lines.len() - head - tail;
    let last = lines.split_off(lines.len() - tail);
    lines.truncate(head);
    lines.push(Detail::Left(left));
    lines.extend(last);
    lines
}

/// What a card can be opened to show of what was printed: far more than it shows, and still not all of what a build or a
/// test run can print. A line that is full of what a terminal is told with is long as JSON, so what is kept is made less
/// until an event of it is short enough for a window to take.
pub(super) fn whole_of(printed: &[Detail]) -> Vec<Detail> {
    let (mut head, mut tail) = (WHOLE_HEAD, WHOLE_TAIL);
    loop {
        let whole = ends(printed.to_vec(), head, tail);
        if (head, tail) == (HEAD, TAIL) || serde_json::to_string(&whole).is_ok_and(|json| json.len() <= MOST_WHOLE) {
            return whole;
        }
        head = (head / 2).max(HEAD);
        tail = (tail / 2).max(TAIL);
    }
}

/// What a terminal shows of the details of a step: what changed or was printed, and not what is around it, as many of
/// them as can be read at a glance; and how many there are beyond them.
pub(super) fn glance(details: &[Detail]) -> Vec<Detail> {
    let mut hidden = 0;
    let mut shown: Vec<Detail> = details
        .iter()
        .filter(|detail| match detail {
            Detail::More(count) => {
                hidden += count;
                false
            }
            Detail::Same(_) | Detail::Skip(_) | Detail::Exit(_) => false,
            _ => true,
        })
        .cloned()
        .collect();
    // What was printed is cut in its middle already, and the line that says so is not one of those that are counted.
    let most = MOST_DETAIL * 2 + shown.iter().filter(|detail| matches!(detail, Detail::Left(_))).count();
    hidden += shown.len().saturating_sub(most);
    shown.truncate(most);
    if hidden > 0 {
        shown.push(Detail::More(hidden));
    }
    // How a command ended is the last line, whatever of what it printed is not shown.
    shown.extend(details.iter().filter(|detail| matches!(detail, Detail::Exit(_))).cloned());
    shown
}

pub(super) fn command_of(input: &Value) -> Option<String> {
    let command = input.get("command").or_else(|| input.get("cmd"))?;
    match command {
        Value::String(text) => Some(text.clone()),
        Value::Array(words) => Some(
            words
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

impl Transcript {
    /// Parses a `usage_update`, `task_done`, or `omp` usage metadata payload into `chat::Event::Usage`.
    pub fn usage_of(update: &Value) -> Option<chat::Event> {
        super::wire::usage_of(update)
    }

    /// What a `session/update` is to show.
    pub fn update(&mut self, update: &Value) -> Vec<Draw> {
        if text(update, "sessionUpdate") == Some("user_message_chunk") {
            return self.user_chunk(update);
        }
        // What the user said is whole when something else is told.
        let mut draws = self.whole_asked();
        draws.extend(self.told(update));
        draws
    }

    /// A piece of what the user said, told again.
    fn user_chunk(&mut self, update: &Value) -> Vec<Draw> {
        let id = text(update, "messageId").map(str::to_string);
        // Another message than the one that was told: that one is whole.
        let mut draws = Vec::new();
        if self.asked.as_ref().is_some_and(|(was, _)| id.is_some() && was.is_some() && *was != id) {
            draws = self.whole_asked();
        }
        let content = update.get("content");
        let piece = block_text(content);
        if piece.is_empty() {
            return draws;
        }
        let words = matches!(content.and_then(|content| text(content, "type")), Some("text") | None);
        let (_, said) = self.asked.get_or_insert((id, String::new()));
        // What is not words (a picture, a file) is on a line of its own.
        if !said.is_empty() && !words {
            said.push('\n');
        }
        // Only the start of it is ever shown (`MOST_ASKED` characters of at most four bytes): the rest is not kept.
        let mut upto = piece.len().min((MOST_ASKED * 4).saturating_sub(said.len()));
        while !piece.is_char_boundary(upto) {
            upto -= 1;
        }
        said.push_str(&piece[..upto]);
        draws
    }

    /// What the user said, as far as it was told, as one message.
    pub fn whole_asked(&mut self) -> Vec<Draw> {
        match self.asked.take() {
            Some((_, said)) if !said.trim().is_empty() => {
                // A new turn begins: drop ended tools from prior turns so a long session replay
                // does not hit the per-turn MOST_TOOLS cap across the whole conversation.
                self.tools.retain(|_, tool| !tool.ended);
                self.left_out_tools = 0;
                vec![Draw::Asked(cut(&said, MOST_ASKED))]
            }
            _ => Vec::new(),
        }
    }

    fn told(&mut self, update: &Value) -> Vec<Draw> {
        match text(update, "sessionUpdate") {
            Some("agent_message_chunk") => {
                let piece = block_text(update.get("content"));
                if piece.is_empty() {
                    return Vec::new();
                }
                let id = text(update, "messageId").map(str::to_string);
                let fresh = id.is_some() && id != self.message;
                if id.is_some() {
                    self.message = id;
                }
                if fresh {
                    self.said.clear();
                }
                self.said.push_str(&piece);
                // Kept to its end, and trimmed at twice that, so that a message that never ends costs little at each piece.
                if self.said.len() > 2 * MOST_SAID {
                    let mut from = self.said.len() - MOST_SAID;
                    while !self.said.is_char_boundary(from) {
                        from += 1;
                    }
                    self.said.drain(..from);
                }
                vec![Draw::Said { text: piece, fresh }]
            }
            Some("agent_thought_chunk" | "compaction_summary_chunk") => {
                let piece = block_text(update.get("content"));
                let piece = if piece.is_empty() {
                    text(update, "text").unwrap_or_default().to_string()
                } else {
                    piece
                };
                if piece.is_empty() { Vec::new() } else { vec![Draw::Thought(piece)] }
            }
            Some("tool_call") => self.tool_call(update),
            Some("tool_call_update") => self.tool_call(update),
            Some("plan" | "plan_update") => {
                let steps: Vec<Step> = update
                    .get("entries")
                    .and_then(Value::as_array)
                    .map(|entries| {
                        entries
                            .iter()
                            .take(MOST_STEPS)
                            .map(|entry| Step {
                                what: cut(text(entry, "content").unwrap_or_default(), MOST_STEP),
                                status: match text(entry, "status") {
                                    Some("completed") => StepStatus::Done,
                                    Some("in_progress") => StepStatus::Doing,
                                    _ => StepStatus::Pending,
                                },
                            })
                            .collect()
                    })
                    .or_else(|| dialect::steps_of(update))
                    .unwrap_or_default();
                if steps == self.plan {
                    return Vec::new();
                }
                self.plan = steps.clone();
                vec![Draw::Plan(steps)]
            }
            Some("todo_reminder" | "todo_state" | "todo_auto_clear") => {
                let Some(phases) = dialect::todo_phases_of(update, "") else {
                    return Vec::new();
                };
                let steps = crate::tsp::phases_to_plan(&phases);
                if steps == self.plan {
                    return Vec::new();
                }
                self.plan = steps.clone();
                vec![Draw::Plan(steps)]
            }
            Some("plan_removed") => {
                if self.plan.is_empty() {
                    return Vec::new();
                }
                self.plan.clear();
                vec![Draw::Plan(Vec::new())]
            }
            Some("subagent_progress") => {
                let fallback = self.last_subagent.clone();
                let Some((parent_id, agents)) = dialect::task_agents_of(update, fallback.as_deref()) else {
                    return Vec::new();
                };
                let mut draws = Vec::new();
                self.sync_subagents(&parent_id, &agents, &mut draws);
                draws
            }
            _ => Vec::new(),
        }
    }

    /// A tool call, new or told of again: only what it says changes it.
    pub(super) fn tool_call(&mut self, update: &Value) -> Vec<Draw> {
        let Some(id) = text(update, "toolCallId") else {
            return Vec::new();
        };
        let mut draws = Vec::new();
        let new = !self.tools.contains_key(id);
        if new && self.tools.len() >= MOST_TOOLS {
            self.left_out_tools += 1;
            if self.left_out_tools == 1 {
                draws.push(Draw::Said {
                    text: format!("\u{2026} tool calls beyond {MOST_TOOLS} in this turn are left out\n"),
                    fresh: true,
                });
            }
            return draws;
        }
        let tool = self.tools.entry(id.to_string()).or_default();
        if let Some(title) = text(update, "title").or_else(|| text(update, "name")) {
            tool.title = title.to_string();
        }
        if let Some(kind) = text(update, "kind") {
            tool.kind = kind.to_string();
        }
        if let Some(status) = text(update, "status") {
            tool.status = status.to_string();
        }
        if let Some(content) = update.get("content").and_then(Value::as_array) {
            tool.content = content.clone();
        }
        if let Some(input) = update.get("rawInput").filter(|input| !input.is_null()) {
            tool.input = Some(input.clone());
        }
        if let Some(output) = update.get("rawOutput").filter(|output| !output.is_null()) {
            tool.output = Some(output.clone());
        }
        if let Some(locs) = update.get("locations").and_then(Value::as_array).filter(|locs| !locs.is_empty()) {
            tool.locations = Some(json!({"locations": locs}));
        }
        if let Some(meta) = update.get("_meta").and_then(Value::as_object) {
            if let Some(chunk) = ["terminal_output_delta", "terminal_output", "mcp_output_delta"]
                .iter()
                .find_map(|key| meta.get(*key))
                .and_then(|val| val.as_str().or_else(|| text(val, "data")).or_else(|| text(val, "output")))
                .filter(|chunk| !chunk.is_empty())
                && tool.streamed_output.len() < MOST_SAID
            {
                tool.streamed_output.push_str(chunk);
            }
            if let Some(exit) = meta
                .get("terminal_exit")
                .and_then(|val| val.get("exit_code").or_else(|| val.get("exitCode")))
                .and_then(|val| val.as_i64().and_then(|n| i32::try_from(n).ok()))
            {
                tool.exit_code = Some(exit);
            }
        }
        if tool.title.is_empty() {
            tool.title = "tool call".to_string();
        }
        if tool.kind.is_empty() {
            tool.kind = "other".to_string();
        }
        // What is known of the child agents: which call this is a step of, and whether it starts one. Once known it stays (a later
        // update may leave it out), and what a child was sent to do is what its row is called where the agent only names the tool.
        if let Some(name) = child::name_of(update) {
            tool.name = Some(name);
        }
        if tool.kind == "other" || text(update, "kind").is_some() {
            tool.kind = dialect::canonical_kind(Some(&tool.kind), tool.name.as_deref(), &tool.title, tool.input.as_ref());
        }
        let span_in = tool.input.as_ref().or(tool.locations.as_ref());
        let span_out = tool.output.as_ref().or(tool.locations.as_ref());
        if new || text(update, "title").is_some() || dialect::file_span_of(span_in, span_out).is_some() {
            tool.title = dialect::normalize_title(&tool.title, &tool.kind, tool.name.as_deref(), span_in, span_out);
        }
        if let Some(parent) = child::parent_of(update) {
            tool.parent = Some(parent);
        }
        let task_agents = dialect::task_agents_of(update, Some(id));
        if let Some(agent) = child::agent_of(tool.name.as_deref(), &tool.title, tool.input.as_ref()) {
            if !agent.is_empty() || tool.agent.is_none() {
                tool.agent = Some(agent);
            }
        } else if tool.agent.is_none()
            && let Some((_, agents)) = &task_agents
        {
            tool.agent = Some(agents.first().map(|sub| sub.agent.clone()).unwrap_or_default());
        }
        if tool.agent.as_deref().is_none_or(str::is_empty)
            && let Some(sub_type) = update
                .get("_meta")
                .and_then(|meta| meta.get("claudeCode"))
                .and_then(|cc| cc.get("toolResponse"))
                .and_then(|resp| text(resp, "subagentType").or_else(|| text(resp, "subagent_type")))
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            tool.agent = Some(cut(sub_type, 40));
        }
        if tool.agent.is_some()
            && child::is_generic(&tool.title, tool.name.as_deref())
            && let Some(about) = child::about_of(tool.input.as_ref())
        {
            tool.title = about;
        }
        let is_root_subagent = tool.parent.is_none() && (tool.agent.is_some() || tool.kind == child::KIND);
        let facts = tool.facts();
        if new {
            // What it is called on its first mention is what it is shown as.
            tool.told = Some(facts.clone());
            let (title, kind, parent, agent, args) = facts;
            draws.push(Draw::Began { id: id.to_string(), title, kind, parent, agent, args });
        } else if !tool.ended && (facts.2.is_some() || facts.3.is_some() || facts.4.is_some()) && tool.told.as_ref() != Some(&facts) {
            // A call of a child agent, or that starts one, or of a tool of a server, is told again when it becomes better known: the window
            // shows it as a tree, or with what it was given. Any other is not: what it was called on its first mention is what it is.
            tool.told = Some(facts.clone());
            let (title, kind, parent, agent, args) = facts;
            draws.push(Draw::Info { id: id.to_string(), title, kind, parent, agent, args });
        }
        let parent_ended = matches!(tool.status.as_str(), "completed" | "failed") && !tool.ended;
        let parent_ok = tool.status == "completed";
        if parent_ended {
            tool.ended = true;
            let mut shown = dialect::shown_of(&tool.content, tool.output.as_ref(), tool.input.as_ref(), &tool.status);
            if shown.content.is_empty() && !tool.streamed_output.trim().is_empty() {
                shown.content.push(json!({
                    "type": "content",
                    "content": {"type": "text", "text": tool.streamed_output.trim_matches(['\r', '\n'])}
                }));
            }
            if shown.exit.is_none() {
                shown.exit = tool.exit_code;
            }
            let printed = details_of(&shown.content, tool.diff_shown);
            // What a card leaves out of what was printed can be had by opening it.
            let whole = is_cut(&printed).then(|| whole_of(&printed));
            let mut details = cap(printed);
            // How a command ended, when not with 0: after what it printed, which is cut in its middle and not at its end.
            details.extend(shown.exit.filter(|code| *code != 0).map(Detail::Exit));
            draws.push(Draw::Ended { id: id.to_string(), title: tool.title.clone(), ok: parent_ok, details });
            if let Some(lines) = whole {
                draws.push(Draw::Output { id: id.to_string(), lines });
            }
        }
        if is_root_subagent {
            self.last_subagent = Some(id.to_string());
        }
        if let Some((parent_id, agents)) = task_agents {
            self.sync_subagents(&parent_id, &agents, &mut draws);
        }
        if parent_ended {
            let prefix = format!("{id}:");
            let open_children: Vec<String> = self
                .tools
                .iter()
                .filter(|(key, child)| key.starts_with(&prefix) && !child.ended)
                .map(|(key, _)| key.clone())
                .collect();
            for child_id in open_children {
                if let Some(child) = self.tools.get_mut(&child_id) {
                    child.ended = true;
                    child.status = if parent_ok { "completed" } else { "failed" }.to_string();
                    draws.push(Draw::Ended {
                        id: child_id,
                        title: child.title.clone(),
                        ok: parent_ok,
                        details: Vec::new(),
                    });
                }
            }
        }
        let call_title = self.tools.get(id).map(|tool| tool.title.clone()).unwrap_or_default();
        if let Some(phases) = dialect::todo_phases_of(update, &call_title) {
            let steps = crate::tsp::phases_to_plan(&phases);
            if steps != self.plan {
                self.plan = steps.clone();
                draws.push(Draw::Plan(steps));
            }
        }
        draws
    }

    pub(super) fn tool_title(&self, id: &str) -> Option<&str> {
        self.tools.get(id).map(|tool| tool.title.as_str())
    }

    fn sync_subagents(&mut self, parent_id: &str, agents: &[plan::Subagent], draws: &mut Vec<Draw>) {
        if let Some(parent_tool) = self.tools.get_mut(parent_id)
            && parent_tool.agent.is_none()
        {
            parent_tool.agent = Some(agents.first().map(|sub| sub.agent.clone()).unwrap_or_default());
            let facts = parent_tool.facts();
            if !parent_tool.ended && parent_tool.told.as_ref() != Some(&facts) {
                parent_tool.told = Some(facts.clone());
                let (title, kind, parent, agent, args) = facts;
                draws.push(Draw::Info { id: parent_id.to_string(), title, kind, parent, agent, args });
            }
        }
        for sub in agents {
            let child_id = format!("{parent_id}:{}", sub.id);
            if !self.tools.contains_key(&child_id) && self.tools.len() >= MOST_TOOLS {
                continue;
            }
            let child = self.tools.entry(child_id.clone()).or_default();
            child.parent = Some(parent_id.to_string());
            child.kind = child::KIND.to_string();
            if !sub.agent.is_empty() {
                child.agent = Some(sub.agent.clone());
            } else if child.agent.is_none() {
                child.agent = Some(String::new());
            }
            let desc = if !sub.description.is_empty() {
                sub.description.as_str()
            } else if !sub.task.is_empty() {
                sub.task.as_str()
            } else {
                sub.id.as_str()
            };
            if !desc.is_empty() {
                child.title = desc.to_string();
            }
            child.args = dialect::subagent_args_of(sub);
            let facts = child.facts();
            if child.told.as_ref() != Some(&facts) {
                child.told = Some(facts.clone());
                let (title, kind, parent, agent, args) = facts;
                draws.push(Draw::Info { id: child_id.clone(), title, kind, parent, agent, args });
            }
            if sub.status.is_over() && !child.ended {
                child.ended = true;
                child.status = match sub.status {
                    plan::AgentStatus::Completed => "completed",
                    plan::AgentStatus::Failed => "failed",
                    plan::AgentStatus::Aborted => "aborted",
                    _ => "completed",
                }
                .to_string();
                draws.push(Draw::Ended {
                    id: child_id,
                    title: child.title.clone(),
                    ok: sub.status == plan::AgentStatus::Completed,
                    details: Vec::new(),
                });
            }
        }
    }

    /// What an agent said since it last did something: what it would say
    /// of how it went.
    pub fn answer(&self) -> &str {
        &self.said
    }

    /// What changes a call makes were shown, and are not to be again.
    pub(super) fn shown_diff_of(&mut self, call: &str) {
        if let Some(tool) = self.tools.get_mut(call) {
            tool.diff_shown = tool.content.iter().any(|entry| text(entry, "type") == Some("diff"));
        }
    }

    /// A step was taken: what was said before it is not the answer.
    pub(super) fn stepped(&mut self) {
        self.said.clear();
    }

    /// A turn begins: what an agent numbers its tools by is its own, and may begin again with
    /// this one; the tools of the last are not the tools of this, and are not to be kept for ever.
    pub(super) fn began_turn(&mut self) {
        self.stepped();
        self.tools.clear();
        self.left_out_tools = 0;
        self.last_subagent = None;
    }

    /// Every call that is not ended is, now: a turn was cancelled. Which they
    /// were is given back, as `Draw::Ended` would have said it.
    pub(super) fn cancel_all(&mut self) -> Vec<Draw> {
        let mut ended = Vec::new();
        for (id, tool) in self.tools.iter_mut() {
            if !tool.ended {
                tool.status = "cancelled".to_string();
                tool.ended = true;
                ended.push(Draw::Ended { id: id.clone(), title: tool.title.clone(), ok: false, details: Vec::new() });
            }
        }
        ended
    }
}
