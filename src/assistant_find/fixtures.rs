//! What the tests of the search of tasks make again and again: a world in a scratch place with assistants on their file, tasks on theirs, stand-in accounts and Threads for the index of the words.
//! The folders are real (the gate looks at the disk), the accounts are stand-ins, and no agent is started and no network is asked.

use super::access::{Ground, Kept};
use crate::task_find::hit::{Found, Hit, Part};
use super::library::Library;
use crate::assistant_tasks::file::{self, Doc};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::store::Tasks;
use crate::assistants::boundary::{self, Cleared, Denied};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::record::{Allowed, Assistant, Draft, Scope, Seat};
use crate::assistants::store::Store as People;
use crate::session_index::{Index, Record, Said, Who};
use crate::sessions::Product;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// What the agents are signed in as, and how often a Computer that is not this one was asked about: it never should be.
#[derive(Default)]
pub(crate) struct Fake {
    accounts: Mutex<HashMap<String, String>>,
    far: AtomicUsize,
    /// The folder that holds the folders of the accounts of every agent, where a test says where the Threads of the accounts lie (`keep_threads_under`).
    homes: Mutex<Option<PathBuf>>,
}

impl Fake {
    pub fn sign_in(&self, agent: &str, account: &str) {
        self.accounts.lock().unwrap().insert(agent.to_string(), account.to_string());
    }

    /// The Threads of an account lie in the folder of its name under `root/AGENT` (`root/claude/work`), as those of a person's accounts lie under the accounts folder. Where a test does not say it,
    /// no Thread is told to be any account's.
    pub fn keep_threads_under(&self, root: &Path) {
        *self.homes.lock().unwrap() = Some(root.to_path_buf());
    }

    /// The agent's account cannot be read.
    pub fn sign_out(&self, agent: &str) {
        self.accounts.lock().unwrap().remove(agent);
    }

    /// How often the ground was asked about a Computer that is not this one.
    pub fn asked_far(&self) -> usize {
        self.far.load(Ordering::SeqCst)
    }
}

impl Ground for Fake {
    fn cleared(&self, assistant: &Assistant, host: &str, folder: &Path) -> Result<Cleared, Denied> {
        if !host.is_empty() {
            self.far.fetch_add(1, Ordering::SeqCst);
        }
        assistant.check_use(host, folder)
    }

    fn account(&self, host: &str, agent: &str, _folder: &Path) -> Option<String> {
        if !host.is_empty() {
            self.far.fetch_add(1, Ordering::SeqCst);
            return None;
        }
        self.accounts.lock().unwrap().get(agent).cloned()
    }

    fn kept(&self, host: &str, agent: &str, account: &str) -> Option<Kept> {
        if !host.is_empty() {
            return None;
        }
        self.homes.lock().unwrap().as_ref().map(|root| Kept::of(root.join(agent), account))
    }
}

/// A folder of the world: a real one, allowed as it would be to an assistant at the moment 500.
#[derive(Clone)]
pub(crate) struct Folder {
    pub path: PathBuf,
    pub project: ProjectId,
    pub allowed: Allowed,
}

impl Folder {
    /// The folder as the gate says it (links followed), which is what the tasks of it are written with.
    pub fn root(&self) -> String {
        self.allowed.root.clone()
    }
}

/// The account that the stand-in agents are signed in as.
pub(crate) const ACCOUNT: &str = "work";

thread_local! {
    /// The moment that the stores of the assistants are told it is (each test runs on a thread of its own).
    static MOMENT: std::cell::Cell<u64> = const { std::cell::Cell::new(1_000) };
}

fn moment() -> u64 {
    MOMENT.with(|moment| moment.get())
}

pub(crate) struct World {
    pub top: PathBuf,
    pub people_file: PathBuf,
    pub tasks_file: PathBuf,
    pub ground: Arc<Fake>,
    rows: Vec<Value>,
}

fn seat(agent: &str) -> Seat {
    Seat { agent: agent.to_string(), model: None }
}

impl World {
    /// A new world: no assistant, no task, and the agents `claude`, `codex` and `cursor` signed in as `work`.
    pub fn new(tag: &str) -> World {
        let top = crate::testkit::scratch::fresh(&format!("assistant-find-{tag}"));
        let ground = Arc::new(Fake::default());
        ground.sign_in("claude", ACCOUNT);
        ground.sign_in("codex", ACCOUNT);
        ground.sign_in("cursor", ACCOUNT);
        World { people_file: crate::assistants::file::place_in(&top.join("people")), tasks_file: file::place_in(&top.join("tasks")), top, ground, rows: Vec::new() }
    }

    /// A new world on the files that the window keeps its own in (`Store::here` and `Tasks::here` read them), in the data folder of this process, which has to be a scratch one. Nothing is signed in
    /// for it: the accounts of such a world are the ones in the accounts folder that the process is given, and `ground` is not used.
    pub fn in_the_profile() -> World {
        World { top: crate::config::data_dir(), people_file: crate::assistants::file::place(), tasks_file: file::place(), ground: Arc::new(Fake::default()), rows: Vec::new() }
    }

    /// The assistants as they are kept, with the clock at `now` (the clock of a store is a plain function, so the moment is the one this test's thread was given last).
    pub fn people_at(&self, now: u64) -> People {
        MOMENT.with(|moment| moment.set(now));
        People::at(self.people_file.clone()).with_clock(moment)
    }

    pub fn people(&self) -> People {
        self.people_at(1_000)
    }

    pub fn tasks(&self) -> Tasks {
        Tasks::at(self.tasks_file.clone())
    }

    /// The way in that the window is given, on this world's files: a new one each time, as a restart makes.
    pub fn library(&self) -> Library {
        Library::at(self.people(), self.tasks(), self.ground.clone())
    }

    /// A folder that is there, allowed as of the moment 500.
    pub fn folder(&self, name: &str) -> Folder {
        let path = self.top.join(name);
        std::fs::create_dir_all(&path).unwrap();
        let allowed = boundary::grant("", &path, 500).unwrap();
        Folder { path, project: allowed.project.clone(), allowed }
    }

    /// A personal assistant that may be used in `folders`.
    pub fn personal(&self, name: &str, folders: &[&Folder]) -> AssistantId {
        let draft = Draft {
            name: name.into(),
            role: "reviews diffs".into(),
            scope: Scope::Personal,
            host: String::new(),
            talks: seat("claude"),
            works: Some(seat("codex")),
            allowed: folders.iter().map(|folder| folder.allowed.clone()).collect(),
        };
        self.people().create(draft).unwrap()
    }

    /// The assistant of one Project.
    pub fn of_project(&self, name: &str, folder: &Folder) -> AssistantId {
        let draft = Draft {
            name: name.into(),
            role: "reviews diffs".into(),
            scope: Scope::Project { project: folder.project.clone() },
            host: String::new(),
            talks: seat("claude"),
            works: Some(seat("codex")),
            allowed: vec![folder.allowed.clone()],
        };
        self.people().create(draft).unwrap()
    }

    /// An assistant of another Computer, allowed in a folder there that this one cannot look at.
    pub fn far(&self, name: &str, host: &str, root: &str) -> (AssistantId, ProjectId) {
        let project = ProjectId::of(host, Path::new(root));
        let allowed = Allowed { project: project.clone(), root: root.to_string(), folder: None, since: 0 };
        let draft = Draft {
            name: name.into(),
            role: "reviews diffs".into(),
            scope: Scope::Personal,
            host: host.to_string(),
            talks: seat("claude"),
            works: Some(seat("codex")),
            allowed: vec![allowed],
        };
        (self.people().create(draft).unwrap(), project)
    }

    /// The assistant as the file holds it now.
    pub fn assistant(&self, id: &AssistantId) -> Assistant {
        self.people().read().get(id).unwrap().clone()
    }

    /// Writes the tasks down, whole, in the file that the world's tasks are read from.
    fn save(&self) {
        let doc = Doc { version: file::VERSION, revision: self.rows.len() as u64, operations: self.rows.clone(), unread: Vec::new(), other: Map::new() };
        std::fs::create_dir_all(self.tasks_file.parent().unwrap()).unwrap();
        std::fs::write(&self.tasks_file, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    }

    /// Adds a task to the file and says its id.
    pub fn add(&mut self, spec: Spec) -> OperationId {
        let id = format!("task-{:032x}", self.rows.len() + 1);
        self.rows.push(spec.row(&id, self.rows.len() + 1));
        self.save();
        OperationId::parse(&id).unwrap()
    }

    /// Takes the tasks that are written back to the file as they are (after a test changed the rows with `edit`).
    pub fn edit(&mut self, change: impl FnOnce(&mut Vec<Value>)) {
        change(&mut self.rows);
        self.save();
    }

    /// A look through the way in of the world, with no index and no stop.
    pub fn find(&self, typed: &str) -> Found {
        self.library_find(typed, None)
    }

    pub fn library_find(&self, typed: &str, index: Option<&Index>) -> Found {
        crate::task_find::port::Tasks::find(&self.library(), typed, index, &AtomicBool::new(false))
    }
}

/// One task as a test says it: only what the test is about differs from the common one, which is a read-only task that ended with no Thread.
#[derive(Clone)]
pub(crate) struct Spec {
    owner: AssistantId,
    project: ProjectId,
    folder: String,
    host: String,
    agent: String,
    account: String,
    title: String,
    brief: Option<String>,
    child: Option<String>,
    report: Option<String>,
    asks: Vec<String>,
    follows: Vec<String>,
    binding: Option<BindingId>,
    made: u64,
    changed: u64,
}

impl Spec {
    pub fn new(owner: &AssistantId, folder: &Folder) -> Spec {
        Spec {
            owner: owner.clone(),
            project: folder.project.clone(),
            folder: folder.root(),
            host: String::new(),
            agent: "claude".into(),
            account: ACCOUNT.into(),
            title: "Check the parser".into(),
            brief: None,
            child: None,
            report: None,
            asks: Vec::new(),
            follows: Vec::new(),
            binding: None,
            made: 1_000,
            changed: 1_000,
        }
    }

    /// The task is of a Project on another Computer.
    pub fn far(mut self, host: &str, project: &ProjectId, root: &str) -> Spec {
        self.host = host.to_string();
        self.project = project.clone();
        self.folder = root.to_string();
        self
    }

    pub fn title(mut self, title: &str) -> Spec {
        self.title = title.into();
        self
    }

    pub fn brief(mut self, brief: &str) -> Spec {
        self.brief = Some(brief.into());
        self
    }

    /// The agent that does the work, by the key of its card.
    pub fn agent(mut self, agent: &str) -> Spec {
        self.agent = agent.into();
        self
    }

    pub fn account(mut self, account: &str) -> Spec {
        self.account = account.into();
        self
    }

    /// The Thread that does the work, by the name the agent gave it.
    pub fn child(mut self, native: &str) -> Spec {
        self.child = Some(native.into());
        self
    }

    pub fn report(mut self, text: &str) -> Spec {
        self.report = Some(text.into());
        self
    }

    pub fn ask(mut self, text: &str) -> Spec {
        self.asks.push(text.into());
        self
    }

    /// More that the assistant asked for after the Thread had started, which the record still keeps.
    pub fn follow(mut self, text: &str) -> Spec {
        self.follows.push(text.into());
        self
    }

    pub fn binding(mut self, binding: &BindingId) -> Spec {
        self.binding = Some(binding.clone());
        self
    }

    pub fn made(mut self, made: u64) -> Spec {
        self.made = made;
        self.changed = self.changed.max(made);
        self
    }

    pub fn changed(mut self, changed: u64) -> Spec {
        self.changed = changed;
        self
    }

    /// The task as the JSON that the file keeps it as.
    fn row(&self, id: &str, number: usize) -> Value {
        let mut caller = json!({ "host": "", "agent": "claude", "thread": "parent-1" });
        if let Some(binding) = &self.binding {
            caller["binding"] = json!(binding.as_str());
        }
        let brief = self.brief.clone();
        let mut row = json!({
            "id": id,
            "press": format!("press-{number}"),
            "origin": { "kind": "on_demand" },
            "owner": self.owner.as_str(),
            "caller": caller,
            "executor": { "agent": self.agent },
            "host": self.host,
            "account": self.account,
            "project": self.project.as_str(),
            "folder": self.folder,
            "access": "read",
            "title": self.title,
            "packet": { "digest": format!("digest-{number}"), "bytes": brief.as_ref().map_or(0, |text| text.len()) },
            "digest": format!("basis-{number}"),
            "depth": 1,
            "phase": if self.report.is_some() { "ended" } else { "running" },
            "made": self.made,
            "changed": self.changed,
        });
        if let Some(brief) = &brief {
            row["packet"]["text"] = json!(brief);
        }
        if self.report.is_some() {
            row["outcome"] = json!("done");
        }
        if let Some(native) = &self.child {
            row["child"] = json!({ "native": native, "started": self.made });
        }
        if !self.asks.is_empty() {
            row["asks"] = Value::Array(
                self.asks
                    .iter()
                    .enumerate()
                    .map(|(seq, text)| json!({ "request": format!("request-{seq}"), "seq": seq, "text": text, "at": self.made, "state": { "state": "open" } }))
                    .collect(),
            );
        }
        if !self.follows.is_empty() {
            row["follows"] = Value::Array(
                self.follows
                    .iter()
                    .enumerate()
                    .map(|(seq, text)| {
                        json!({ "press": format!("follow-press-{seq}"), "digest": format!("follow-digest-{seq}"), "seq": seq, "key": format!("{id}-f{seq}"), "run": "run-1", "at": self.made, "text": text, "state": { "state": "claimed" } })
                    })
                    .collect(),
            );
        }
        if let Some(text) = &self.report {
            let thread = self.child.clone().unwrap_or_default();
            row["report"] = json!({ "kind": "result", "text": text, "at": self.changed, "link": { "host": self.host, "agent": self.agent, "thread": thread } });
        }
        row
    }
}

/// A Thread of the index of the words: the agent's own name for it and what was said in it, in order. Its file is one that is there.
pub(crate) fn thread(product: Product, native: &str, messages: &[(Who, &str)]) -> Arc<Record> {
    let file = std::env::current_exe().unwrap();
    let meta = file.metadata().unwrap();
    Arc::new(Record {
        product,
        id: native.to_string(),
        cwd: "/work/app".to_string(),
        title: format!("Thread {native}"),
        at: 1_000,
        file,
        len: meta.len(),
        stamp: crate::session_index::stamp_of(&meta),
        messages: messages.iter().map(|(who, text)| Said { who: *who, at: None, text: (*text).into() }).collect(),
    })
}

/// A Thread of the index of the words whose file is made in `folder`: where its file lies is what says which account's Thread it is (`access::Kept`).
pub(crate) fn thread_in(folder: &Path, product: Product, native: &str, messages: &[(Who, &str)]) -> Arc<Record> {
    std::fs::create_dir_all(folder).unwrap();
    let file = folder.join(format!("{native}.jsonl"));
    std::fs::write(&file, b"{}").unwrap();
    let mut record = thread(product, native, messages);
    let meta = file.metadata().unwrap();
    let row = std::sync::Arc::get_mut(&mut record).unwrap();
    row.len = meta.len();
    row.stamp = crate::session_index::stamp_of(&meta);
    row.file = file;
    record
}

pub(crate) fn index(threads: Vec<Arc<Record>>) -> Index {
    Index::build(threads)
}

/// The ids of the tasks of the hits, in the order of the hits.
pub(crate) fn tasks_of(found: &Found) -> Vec<String> {
    found.hits.iter().map(|hit| hit.task.clone()).collect()
}

/// The task ids and the parts that the hits say, in order.
pub(crate) fn parts_of(found: &Found) -> Vec<(String, Part)> {
    found.hits.iter().map(|hit| (hit.task.clone(), hit.part)).collect()
}

/// The one hit of `task`.
pub(crate) fn hit_of<'a>(found: &'a Found, task: &OperationId) -> &'a Hit {
    found.hits.iter().find(|hit| hit.task == task.as_str()).expect("the task is among the hits")
}
