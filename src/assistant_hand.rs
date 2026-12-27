//! What an assistant asks to hand to another agent, as it is left for the window to read (`cursio assistant hand`). The window listens on one line (`open_door`), and a task can be longer than a
//! line takes (the words of it, the passages it picked out), so the command leaves the request in a file of the data folder, under a key of its own, and puts only the key on the line. The window
//! reads the file and takes it away. Nothing in it is a secret that the command made: it is what the assistant wrote, and the window looks at it (and at what looks like a key) before it shows
//! it to anyone. The file is the person's alone (0600) and is never kept: it is taken away when it is read, and one that no window read is swept by the next request that is put.
//!
//! The same module reads what became of a task for the command that asks (`status_of`), from the file of the tasks, so that it needs no window to be asked.

use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::record::Operation;
use crate::assistant_tasks::store::Tasks;
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most bytes of a request: the words of a task and its passages are bounded by the packet (`assistant_grants::packet`), and this is what a file of one is allowed to be.
pub const MOST_REQUEST: usize = 128 * 1024;

/// How long a request that no window read is kept, in seconds.
const STALE: u64 = 10 * 60;

/// One passage that the assistant picked out of its Thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    pub source: String,
    pub text: String,
}

/// What is asked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub title: String,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passages: Vec<Passage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// `read` or `edit`.
    pub access: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// What this very request is known by: a second one with the same key is the same request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<String>,
}

fn folder() -> PathBuf {
    crate::config::data_dir().join("assistant_hand")
}

/// Whether `key` is one that `put` gives: letters, digits and dashes, and no longer than they are.
pub fn is_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 48 && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Leaves the request for the window, under a key of its own, and says the key.
#[cfg(test)]
pub fn put(request: &Request) -> Result<String, String> {
    leave(&folder(), request, "hand")
}

/// A caller can pin the expected assistant and conversation across pane reuse.
/// A nested request also makes older windows reject a targeted delivery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Target {
    pub assistant: crate::assistants::id::AssistantId,
    pub binding: crate::assistants::id::BindingId,
}

impl Target {
    pub(crate) fn matches(&self, owner: &str, caller: &crate::assistant_tasks::record::Caller) -> bool {
        self.assistant.as_str() == owner && caller.binding.as_ref() == Some(&self.binding)
    }
}

/// Discovery may precede the provider's session id. Only the window can
/// resolve a pane, and only a committed binding can address an operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Scope {
    pub assistant: crate::assistants::id::AssistantId,
    pub project: crate::assistants::id::ProjectId,
    /// Recomputed from the assistant's settings by the window, including on retry.
    pub offered: Vec<String>,
    pub binding: Option<crate::assistants::id::BindingId>,
}

impl Scope {
    pub(crate) fn here(pane: u32) -> Option<Self> {
        use crate::open_door::{self, Asked, Door};
        let Door::Answered(line) = open_door::ask(&open_door::question(&Asked::HandScope(pane))) else { return None };
        serde_json::from_str(&line).ok()
    }

    /// A pending Thread may acquire its first binding, never another
    /// assistant, Project or replacement conversation on the same server.
    pub(crate) fn pin(slot: &mut Option<Self>, live: Self) -> bool {
        if let Some(prior) = slot
            && (prior.assistant != live.assistant || prior.project != live.project
                || prior.binding.is_some() && prior.binding != live.binding)
        {
            return false;
        }
        *slot = Some(live);
        true
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Delivery {
    Exact { target: Target, request: Request },
    Current(Request),
}

pub(crate) fn put_for(request: &Request, pane: u32, target: Option<&Target>) -> Result<String, String> {
    let prefix = format!("hand-{pane}");
    if let Some(target) = target {
        return leave(&folder(), &Delivery::Exact { target: target.clone(), request: request.clone() }, &prefix);
    }
    leave(&folder(), request, &prefix)
}

fn leave(dir: &Path, request: &impl Serialize, prefix: &str) -> Result<String, String> {
    let bytes = serde_json::to_vec(request).map_err(|error| error.to_string())?;
    if bytes.len() > MOST_REQUEST {
        return Err(format!("the request is longer than {MOST_REQUEST} bytes: give the task less to go on"));
    }
    atomic_file::make_private_folders(dir).map_err(|error| crate::io_words::why(&error))?;
    sweep(dir);
    let token = crate::assistant_tasks::id::run_token();
    let key = format!("{prefix}-{}", token.trim_start_matches("run-"));
    if !atomic_file::write_new(&dir.join(format!("{key}.json")), &bytes, atomic_file::PRIVATE).map_err(|error| crate::io_words::why(&error))? {
        return Err("the request key is already in use".into());
    }
    Ok(key)
}

/// Takes away what no window read and is old.
fn sweep(dir: &std::path::Path) {
    let Ok(listing) = std::fs::read_dir(dir) else { return };
    for entry in listing.flatten() {
        let path = entry.path();
        if !matches!(path.extension().and_then(|ext| ext.to_str()), Some("json" | "owner" | "receipt")) {
            continue;
        }
        let old = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age.as_secs() >= STALE);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// A paused caller may retry the same offer. Bind it on first delivery,
/// before checking availability, so another assistant cannot inherit it.
pub(crate) fn take_for(key: &str, owner: &str, pane: u32, caller: &crate::assistant_tasks::record::Caller) -> Result<Request, String> {
    let identity = serde_json::to_string(&(owner, caller)).map_err(|error| error.to_string())?;
    receive(&folder(), key, identity.as_bytes(), pane, || crate::assistant_availability::check(owner))
}

#[cfg(test)]
fn take(key: &str) -> Result<Request, String> {
    receive(&folder(), key, b"", 0, || Ok(()))
}

fn discard(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(path.with_extension("owner"));
}

/// Keep the operation id under the delivery key before the socket replies.
/// A reused press by itself cannot prove which window accepted the offer.
pub(crate) fn acknowledge(key: &str, id: &str) {
    if is_key(key) && OperationId::parse(id).is_some() {
        let path = folder().join(format!("{key}.receipt"));
        if let Err(error) = atomic_file::write_new(&path, id.as_bytes(), atomic_file::PRIVATE) {
            eprintln!("cursio assistant hand: {}", crate::io_words::why(&error));
        }
    }
}

/// Cancel a question that is still in the queue, or collect its receipt once.
pub(crate) fn finish(key: &str) -> Option<String> {
    if !is_key(key) {
        return None;
    }
    let path = folder().join(format!("{key}.json"));
    let pending = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("owner"));
    let receipt = path.with_extension("receipt");
    let id = std::fs::read_to_string(&receipt).ok();
    let _ = std::fs::remove_file(receipt);
    if matches!(pending, Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
        return id;
    }
    None
}

fn receive(dir: &Path, key: &str, identity: &[u8], pane: u32, check: impl FnOnce() -> Result<(), String>) -> Result<Request, String> {
    let Some(token) = key.strip_prefix("hand-").filter(|_| is_key(key)) else {
        return Err("that is not the key of a request".to_string());
    };
    // Older windows used hand-<token> without a pane.
    if let Some((bound, _)) = token.split_once('-') && bound.parse::<u32>() != Ok(pane) {
        return Err(tr!("This request belongs to another pane").to_string());
    }
    let path = dir.join(format!("{key}.json"));
    let file = std::fs::File::open(&path).map_err(|error| crate::io_words::why(&error))?;
    file.try_lock().map_err(|_| tr!("This request is already being read").to_string())?;
    let meta = file.metadata().map_err(|error| crate::io_words::why(&error))?;
    if !meta.is_file() || meta.len() > MOST_REQUEST as u64 {
        discard(&path);
        return Err(tr!("Invalid task request file").to_string());
    }
    let age = meta.modified().ok().and_then(|at| at.elapsed().ok());
    if !age.is_some_and(|age| age.as_secs() < STALE) {
        discard(&path);
        return Err(tr!("This request has expired").to_string());
    }
    let mut bytes = Vec::new();
    (&file).take(MOST_REQUEST as u64 + 1).read_to_end(&mut bytes).map_err(|error| crate::io_words::why(&error))?;
    if bytes.len() > MOST_REQUEST {
        discard(&path);
        return Err("the request is too long".to_string());
    }
    let request = match serde_json::from_slice(&bytes) {
        Ok(Delivery::Current(request)) => request,
        Ok(Delivery::Exact { target, request }) => {
            let (owner, caller): (String, crate::assistant_tasks::record::Caller) =
                serde_json::from_slice(identity).map_err(|error| error.to_string())?;
            if !target.matches(&owner, &caller) {
                return Err(tr!("This request belongs to another assistant or Thread").to_string());
            }
            request
        }
        Err(error) => {
            discard(&path);
            return Err(format!("the request cannot be read: {error}"));
        }
    };
    let binding = path.with_extension("owner");
    if !atomic_file::write_new(&binding, identity, atomic_file::PRIVATE).map_err(|error| crate::io_words::why(&error))?
        && std::fs::read(&binding).map_err(|error| crate::io_words::why(&error))? != identity
    {
        return Err(tr!("This request belongs to another assistant or Thread").to_string());
    }
    check()?;
    // Only the reader that successfully unlinks the offer may pass it on.
    std::fs::remove_file(&path).map_err(|error| crate::io_words::why(&error))?;
    let _ = std::fs::remove_file(binding);
    Ok(request)
}

/// Where a task stands, in one word that a program can tell apart: `blocked` and `uncertain` are never `running`, and nothing is `complete` that did not say so itself.
pub fn standing(phase: Phase, outcome: Option<Outcome>) -> &'static str {
    match (phase, outcome) {
        (Phase::Ended, Some(Outcome::Done)) => "complete",
        (Phase::Ended, Some(Outcome::Blocked)) => "blocked",
        (Phase::Ended, Some(Outcome::Failed)) => "failed",
        (Phase::Ended, Some(Outcome::Stopped)) => "stopped",
        (Phase::Ended, Some(Outcome::Withdrawn)) => "withdrawn",
        (Phase::Ended, Some(Outcome::Dropped)) => "dropped",
        (Phase::Ended, None) => "ended",
        (Phase::Proposed, _) => "asked",
        (Phase::Waiting, _) => "waiting",
        (Phase::Running, _) => "running",
        (Phase::NeedsAnswer, _) => "blocked",
        (Phase::Interrupted, _) => "stopped",
        (Phase::Uncertain, _) => "uncertain",
    }
}

// A follow-up can be in transit while the saved row still holds the
// previous reply. Only a claim against this settled round can reopen it.
pub(crate) fn observed_phase(task: &Operation) -> Phase {
    use crate::assistant_tasks::record::FollowState;
    if matches!(task.phase, Phase::Ended | Phase::Interrupted) && task.follows.iter().any(|follow| {
        follow.resume_round == Some(task.round) && matches!(follow.state, FollowState::Claimed | FollowState::Unproven { .. })
    }) {
        return Phase::Uncertain;
    }
    task.phase
}

// The legacy state folds an open question and a final blocker into
// "blocked". Both tools need the actual phase from the same snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Progress {
    pub phase: &'static str,
    pub round: u32,
    pub next_action: &'static str,
}

pub(crate) fn progress(phase: Phase, round: u32) -> Progress {
    let (phase, next_action) = match phase {
        Phase::Proposed => ("awaiting_user", "Tell the user the proposal awaits their approval. No work has started. End the turn without polling."),
        Phase::Waiting => ("queued", "Approval recorded. Worker start is pending. Yield without polling."),
        Phase::Running => ("executing", "Work is in progress. Yield without polling and wait for the worker update."),
        Phase::NeedsAnswer => ("needs_answer", "Surface open questions. Only the user can approve access. Wait for input without polling."),
        Phase::Interrupted => ("interrupted", "Report the interruption and wait for user direction."),
        Phase::Uncertain => ("uncertain", "Delivery is unconfirmed. Pause without polling. Verify with the user before retrying."),
        Phase::Ended => ("finished", "Report the outcome from state. Use the matching result if available. Do not poll."),
    };
    Progress { phase, round, next_action }
}

/// What the file of the tasks says of one task: plain words that a program reads, and never more than the file holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Status {
    pub task: String,
    pub title: String,
    pub state: &'static str,
    #[serde(flatten)]
    pub(crate) progress: Progress,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What its Thread asks and waits for, one line each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<String>,
    /// What it said when it ended: its own last words, as they were kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}

impl Status {
    /// The lines of `key: value` that the command prints.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("task: {}", self.task), format!("title: {}", self.title), format!("state: {}", self.state)];
        lines.extend(self.replaced_by.iter().map(|next| format!("replaced_by: {next}")));
        lines.extend(self.note.iter().map(|note| format!("note: {note}")));
        lines.extend(self.asks.iter().map(|ask| format!("asks: {ask}")));
        lines.extend(self.result.iter().map(|result| format!("result: {result}")));
        lines
    }
}

/// What the file of the tasks says of the task `id`, or why it cannot be said.
pub fn status_of(tasks: &Tasks, id: &str) -> Result<Status, String> {
    status_for(tasks, id, None)
}

pub(crate) fn status_for(tasks: &Tasks, id: &str, target: Option<&Target>) -> Result<Status, String> {
    let id = OperationId::try_from(id.to_string()).map_err(|_| "that is not the id of a task".to_string())?;
    let book = tasks.read();
    let task = book.get(&id)
        .filter(|task| target.is_none_or(|want| want.matches(task.owner.as_str(), &task.caller)))
        .ok_or_else(|| "no task has that id".to_string())?;
    // A replacement is another record. Check its recipient independently
    // before advertising a link across the tool boundary.
    let next = task.replaced_by.as_ref().filter(|_| target.is_none()
        || crate::assistant_tasks::replaced::superseded(book.all()).contains(&id));
    let words = |text: &str| {
        if target.is_some() { one_line(&crate::report::redact(text)) } else { one_line(text) }
    };
    let phase = observed_phase(task);
    Ok(Status {
        task: id.to_string(),
        title: words(&task.title),
        state: standing(phase, task.outcome),
        progress: progress(phase, task.round),
        replaced_by: next.map(ToString::to_string),
        note: task.note.as_deref().map(words),
        asks: task.asks.iter().filter(|ask| task.phase != Phase::Ended && ask.is_live()).map(|ask| {
            use crate::assistant_tasks::record::{AskKind, AskState};
            let text = words(&ask.text);
            if target.is_none() { return text }
            match (&ask.state, &ask.kind) {
                (AskState::Sending { .. }, _) => format!("Answer in transit: {text}"),
                (AskState::Unproven { .. }, _) => format!("Delivery uncertain, check with the user before retrying: {text}"),
                (_, AskKind::Access) => format!("User approval required in the worker Thread: {text}"),
                (_, AskKind::Question) => text,
            }
        }).collect(),
        result: current_result(task, phase).map(|text| {
            // Keep code blocks and indentation intact in the JSON tool result.
            if target.is_some() { crate::report::redact(text) } else { one_line(text) }
        }),
    })
}

// Use the same worker identity check as delivery. A follow-up can
// reuse the task id, and only a closed round may supply a final reply.
fn current_result(task: &Operation, phase: Phase) -> Option<&str> {
    use crate::assistant_tasks::record::Kind;
    if phase != Phase::Ended { return None }
    let report = crate::assistant_tasks::deliver::worker_report(task)?;
    match (task.outcome, report.kind) {
        (Some(Outcome::Done), Kind::Result)
        | (Some(Outcome::Blocked | Outcome::Failed), Kind::Blocker) => Some(&report.text),
        _ => None,
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        Request {
            title: "Check the first launch".to_string(),
            statement: "Run it twice and say what differs.".to_string(),
            passages: vec![Passage { source: "the log".to_string(), text: "two lines\nof it".to_string() }],
            files: vec!["README.md".to_string()],
            access: "read".to_string(),
            folder: None,
            press: Some("press-1".to_string()),
        }
    }

    #[test]
    fn a_server_may_connect_late_but_never_switch_owners_projects_or_threads() {
        use crate::assistants::id::{AssistantId, BindingId, ProjectId};
        let pending = Scope {
            assistant: AssistantId::fresh(|_| false).unwrap(),
            project: ProjectId::of("", std::path::Path::new("one")),
            offered: Vec::new(),
            binding: None,
        };
        let mut saved = None;
        assert!(Scope::pin(&mut saved, pending.clone()));
        let mut live = pending.clone();
        live.binding = BindingId::fresh(|_| false);
        assert!(Scope::pin(&mut saved, live.clone()));
        let mut other = live.clone();
        other.assistant = AssistantId::fresh(|_| false).unwrap();
        let mut moved = live.clone();
        moved.project = ProjectId::of("", std::path::Path::new("two"));
        let mut resumed = live.clone();
        resumed.binding = BindingId::fresh(|_| false);
        for invalid in [pending, other, moved, resumed] {
            assert!(!Scope::pin(&mut saved, invalid));
            assert!(Scope::pin(&mut saved, live.clone()));
        }
    }

    #[test]
    fn exact_delivery_checks_both_ids_before_claiming_the_offer() {
        use crate::assistants::id::{AssistantId, BindingId};
        use crate::assistant_tasks::record::Caller;

        let dir = crate::testkit::scratch::fresh("hand-exact");
        let target = Target { assistant: AssistantId::fresh(|_| false).unwrap(), binding: BindingId::fresh(|_| false).unwrap() };
        let delivery = Delivery::Exact { target: target.clone(), request: request() };
        let key = leave(&dir, &delivery, "hand-7").unwrap();
        let caller = Caller { host: String::new(), agent: "fake".into(), thread: "shared".into(), binding: Some(target.binding.clone()) };
        let identity = |owner: &str, chat: &Caller| serde_json::to_vec(&(owner, chat)).unwrap();
        let owner = target.assistant.as_str();
        let other = AssistantId::fresh(|_| false).unwrap();
        let mut changed = caller.clone();
        changed.binding = BindingId::fresh(|_| false);
        for wrong in [identity(other.as_str(), &caller), identity(owner, &changed)] {
            assert!(receive(&dir, &key, &wrong, 7, || panic!("wrong recipient")).is_err());
        }
        let right = identity(owner, &caller);
        assert!(receive(&dir, &key, &right, 7, || Err("paused".into())).is_err());
        assert_eq!(receive(&dir, &key, &right, 7, || Ok(())).unwrap(), request());
    }

    #[test]
    fn disconnection_cancels_unread_work_and_a_receipt_belongs_to_one_delivery() {
        let key = put_for(&request(), 9, None).unwrap();
        assert_eq!(finish(&key), None);
        assert!(receive(&folder(), &key, b"one", 9, || Ok(())).is_err());
        let next = put_for(&request(), 9, None).unwrap();
        let other = put_for(&request(), 9, None).unwrap();
        assert_eq!(receive(&folder(), &next, b"one", 9, || Ok(())).unwrap(), request());
        let task = OperationId::fresh(|_| false).unwrap().to_string();
        acknowledge(&next, &task);
        acknowledge(&next, &OperationId::fresh(|_| false).unwrap().to_string());
        assert_eq!(finish(&other), None);
        assert_eq!(finish(&next), Some(task));
        assert_eq!(finish(&next), None);
    }

    #[test]
    fn paused_delivery_stays_bound_and_can_only_be_consumed_once() {
        let dir = crate::testkit::scratch::fresh("hand-bound");
        let key = leave(&dir, &request(), "hand-7").unwrap();
        assert!(receive(&dir, &key, b"one", 8, || Ok(())).is_err());
        assert!(receive(&dir, &key, b"one", 7, || Err("paused".into())).is_err());
        assert!(receive(&dir, &key, b"two", 7, || Ok(())).is_err());
        let got = receive(&dir, &key, b"one", 7, || {
            assert!(receive(&dir, &key, b"one", 7, || Ok(())).is_err());
            Ok(())
        });
        assert_eq!(got.unwrap(), request());
        assert!(receive(&dir, &key, b"one", 7, || Ok(())).is_err());
    }

    #[test]
    fn expiry_is_checked_on_delivery_without_another_writer() {
        let dir = crate::testkit::scratch::fresh("hand-expiry");
        let key = leave(&dir, &request(), "hand-7").unwrap();
        let path = dir.join(format!("{key}.json"));
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(STALE + 1);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(old).unwrap();
        assert!(receive(&dir, &key, b"one", 7, || panic!("expired")).is_err());
        assert!(!path.exists());
        let next = leave(&dir, &request(), "hand-7").unwrap();
        assert_eq!(receive(&dir, &next, b"one", 7, || Ok(())).unwrap(), request());
    }

    #[test]
    fn a_request_is_read_once_and_is_whole() {
        let key = put(&request()).unwrap();
        assert!(is_key(&key), "{key}");
        assert_eq!(take(&key).unwrap(), request());
        assert!(take(&key).is_err(), "the file was taken away when it was read");
    }

    #[test]
    fn a_key_that_is_a_path_is_no_key() {
        for word in ["", "../x", "a/b", "a.b", &"k".repeat(49)] {
            assert!(!is_key(word), "{word:?}");
            assert!(take(word).is_err(), "{word:?}");
        }
    }

    #[test]
    fn a_task_that_is_blocked_or_unsure_is_never_said_to_run_and_only_one_that_said_so_is_complete() {
        assert_eq!(standing(Phase::Running, None), "running");
        assert_eq!(standing(Phase::NeedsAnswer, None), "blocked");
        assert_eq!(standing(Phase::Uncertain, None), "uncertain");
        assert_eq!(standing(Phase::Interrupted, None), "stopped");
        assert_eq!(standing(Phase::Proposed, None), "asked");
        assert_eq!(standing(Phase::Waiting, None), "waiting");
        assert_eq!(standing(Phase::Ended, Some(Outcome::Done)), "complete");
        assert_eq!(standing(Phase::Ended, Some(Outcome::Blocked)), "blocked");
        assert_eq!(standing(Phase::Ended, Some(Outcome::Failed)), "failed");
        assert_eq!(standing(Phase::Ended, None), "ended");
        for phase in [Phase::Proposed, Phase::Waiting, Phase::Running, Phase::NeedsAnswer, Phase::Interrupted, Phase::Uncertain] {
            assert_ne!(standing(phase, Some(Outcome::Done)), "complete", "{phase:?} is not an end");
        }
        for outcome in [Outcome::Blocked, Outcome::Failed, Outcome::Stopped, Outcome::Withdrawn, Outcome::Dropped] {
            assert_ne!(standing(Phase::Ended, Some(outcome)), "complete", "{outcome:?} did not say it was done");
        }
    }

    #[test]
    fn a_preview_that_was_taken_back_is_told_as_taken_back_with_what_replaced_it_and_never_as_complete() {
        let taken_back = Status {
            task: "task-1".to_string(),
            title: "Check ordering".to_string(),
            state: standing(Phase::Ended, Some(Outcome::Withdrawn)),
            progress: progress(Phase::Ended, 0),
            replaced_by: Some("task-2".to_string()),
            note: None,
            asks: Vec::new(),
            result: None,
        };
        assert_eq!(taken_back.lines(), ["task: task-1", "title: Check ordering", "state: withdrawn", "replaced_by: task-2"], "what a program is told of it is what the file says, whatever a list shows");
        let stands = Status { task: "task-2".to_string(), state: standing(Phase::Ended, Some(Outcome::Done)), replaced_by: None, ..taken_back.clone() };
        assert_eq!(stands.lines(), ["task: task-2", "title: Check ordering", "state: complete"], "the one that stands says how it is, and names nothing that replaced it");
        let nothing_replaced_it = Status { replaced_by: None, ..taken_back };
        assert_eq!(nothing_replaced_it.lines().len(), 3, "a task that was taken back and has no replacement says only that it was");
    }

    #[test]
    fn receipts_and_scoped_reads_track_the_current_worker_round() {
        use crate::assistant_tasks::file::{self, Doc};
        use crate::assistants::id::{AssistantId, BindingId, ProjectId};
        use serde_json::json;

        let path = crate::testkit::scratch::fresh("assistant-hand-round").join("tasks.json");
        let tasks = Tasks::at(path.clone());
        let target = Target {
            assistant: AssistantId::fresh(|_| false).unwrap(),
            binding: BindingId::fresh(|_| false).unwrap(),
        };
        let id = OperationId::fresh(|_| false).unwrap();
        let mut row = json!({
            "id": id, "press": "review-change", "origin": {"kind": "on_demand"}, "owner": target.assistant,
            "caller": {"host": "", "agent": "parent", "thread": "main", "binding": target.binding},
            "executor": {"agent": "reader"}, "host": "", "account": "",
            "project": ProjectId::of("", &path), "folder": "project", "access": "read",
            "title": "Compare output", "packet": {"digest": "brief", "bytes": 0},
            "digest": "basis", "depth": 1, "phase": Phase::Proposed, "made": 8, "changed": 9,
        });
        let read = |row: &serde_json::Value| {
            file::save(&path, &Doc { operations: vec![row.clone()], ..Doc::empty() }).unwrap();
            status_for(&tasks, id.as_str(), Some(&target)).unwrap()
        };
        let offer = read(&row);
        assert_eq!(offer, status_for(&tasks, id.as_str(), Some(&target)).unwrap());
        for other in [
            Target { assistant: AssistantId::fresh(|a| *a == target.assistant).unwrap(), ..target.clone() },
            Target { binding: BindingId::fresh(|b| *b == target.binding).unwrap(), ..target.clone() },
        ] {
            assert!(status_for(&tasks, id.as_str(), Some(&other)).is_err());
        }
        row["asks"] = json!([{"request":"input", "seq":1, "at":10, "text":"Open the folder?", "kind":"access"}]);
        row["phase"] = json!(Phase::NeedsAnswer);
        assert_eq!(read(&row).asks.len(), 1);
        row["phase"] = json!(Phase::Ended);
        assert!(read(&row).asks.is_empty());
        row["asks"] = json!([]);
        let mut stages = std::collections::HashSet::new();
        for phase in Phase::ALL {
            row["phase"] = json!(phase);
            let status = read(&row);
            let wire = serde_json::to_value(&status).unwrap();
            assert_eq!(wire["state"], standing(phase, None));
            assert_eq!(wire["phase"], progress(phase, 0).phase);
            assert!(stages.insert(status.progress.phase));
            assert!(status.result.is_none());
        }
        row["phase"] = json!(Phase::Ended);
        let successor = OperationId::fresh(|other| other == &id).unwrap();
        let mut old = row.clone();
        old["outcome"] = json!(Outcome::Withdrawn);
        old["replaced_by"] = json!(successor);
        let mut preview = row.clone();
        preview["id"] = json!(successor);
        preview["press"] = json!("edited");
        preview["phase"] = json!(Phase::Proposed);
        let link = |preview: &serde_json::Value| {
            file::save(&path, &Doc { operations: vec![old.clone(), preview.clone()], ..Doc::empty() }).unwrap();
            status_for(&tasks, id.as_str(), Some(&target)).unwrap().replaced_by
        };
        assert_eq!(link(&preview), Some(successor.to_string()));
        preview["account"] = json!("another");
        assert!(link(&preview).is_none());
        let text = "diff\n    nested\n\nend";
        row["child"] = json!({"native": "branch", "started": 11});
        row["outcome"] = json!(Outcome::Done);
        row["report"] = json!({"kind": "result", "text": text, "at": 13,
            "link": {"host": "", "agent": "reader", "thread": "branch"}});
        let finished = read(&row);
        assert_eq!(finished.result.as_deref(), Some(text));
        use crate::assistant_tasks::record::FollowState;
        row["follows"] = json!([{
            "press": "resume", "digest": "message", "seq": 1, "key": id.follow_key(1),
            "run": "local", "at": 17, "resume_round": 0, "state": FollowState::Claimed,
        }]);
        assert!(read(&row).result.is_none());
        row["follows"][0]["state"] = json!(FollowState::Unproven { why: "timeout".into() });
        let unresolved = read(&row);
        assert_eq!(unresolved.state, standing(Phase::Uncertain, None));
        assert!(unresolved.result.is_none());
        row["follows"][0]["state"] = json!(FollowState::Refused { why: "offline".into() });
        assert_eq!(read(&row), finished);
        row["follows"][0]["state"] = json!(FollowState::Sent { at: 19 });
        for field in ["host", "agent", "thread"] {
            let mut foreign = row.clone();
            foreign["report"]["link"][field] = json!("elsewhere");
            assert!(read(&foreign).result.is_none());
        }
        row["outcome"] = json!(Outcome::Blocked);
        assert!(read(&row).result.is_none());
        row["report"]["kind"] = json!("blocker");
        let blocked = read(&row);
        assert_eq!(blocked.result.as_deref(), Some(text));
        assert_ne!(blocked.progress.phase, progress(Phase::NeedsAnswer, 0).phase);
        row["phase"] = json!(Phase::Running);
        row["round"] = json!(1);
        assert!(read(&row).result.is_none());
        row["phase"] = json!(Phase::Ended);
        row["report"]["text"] = json!("updated");
        row["outcome"] = json!(Outcome::Done);
        row["report"]["kind"] = json!("result");
        let retry = read(&row);
        assert!(retry.progress.round > finished.progress.round);
        assert_eq!(retry.result.as_deref(), Some("updated"));
    }

    #[test]
    fn what_is_asked_of_a_task_that_is_not_there_is_an_answer_and_not_a_guess() {
        let tasks = Tasks::at(crate::testkit::scratch::fresh("assistant-hand-status").join("tasks.json"));
        assert!(status_of(&tasks, "not a task id").is_err());
        let unknown = crate::assistant_tasks::id::OperationId::fresh(|_| false).expect("an id is made").to_string();
        assert_eq!(status_of(&tasks, &unknown), Err("no task has that id".to_string()));
    }

    #[test]
    fn a_request_that_is_too_long_is_not_left() {
        let mut long = request();
        long.statement = "x".repeat(MOST_REQUEST);
        assert!(put(&long).is_err());
    }
}
