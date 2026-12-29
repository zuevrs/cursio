//! Which tasks of which assistants may be looked at NOW: the one gate that every look and every jump goes through, before anything is matched, counted, cut into a sentence or gone to.
//!
//! A task is looked at only when everything that made it the person's to see still holds, each read again at the moment of asking and none kept from the time before:
//!
//! 1. the assistant that is answerable for it is there and in use (one that was let go of, and one that was put away, show nothing of what they were given);
//! 2. the Project of the task is one that the assistant is allowed in now, by its id, and the allowance is not newer than the task (a decision that was taken back is not brought back by a new
//!    one); a Project's own assistant is that Project's alone;
//! 3. the assistant is on the Computer the task ran on, and this Computer can say the folder is still the folder that was allowed (`Assistant::check_use`: the disk is looked at). A task of another
//!    Computer is judged there: here the record of the allowance stands, and the task is shown as one whose Thread is not looked through from here (`Standing::Elsewhere`);
//! 4. the agent that did the work is signed in as the account the task was said yes to, and the conversation that handed it out has not ended or gone to another account (`Binding::holds_for`): a new
//!    account carries nothing of the old, and neither does a search;
//! 5. where the index has the Thread that did the work, that Thread lies where the account of the task keeps its Threads (`Kept`). The account of a task is a name, and the name is empty for a task
//!    that was made with no account told apart, which is how the window writes one: the same words for a task that ran on the login of the agent and for one that ran on an account. The folder that
//!    holds a Thread is what the agent chose, and where the record says nothing it is the one thing that says whose the Thread is. A Thread that the index does not have is not judged by this.
//!
//! Where the answer cannot be had (an account that cannot be read), the task is left out. Nothing is said of what was left out, or how many: a person who may not look at a task is not told it is there.
//! What is let through is `Gated`, one read of both files with the verdict of each task in it, and is no leave to keep: the next look reads and asks again (`library`).
//!
//! The account of 4 and 5 is asked once more for a message of the one search of the words (`is_of_another_account`), when the window is asked to go to it: the window's own reading of where the Threads are
//! is as old as the last read of them, and a switch of account is not told to it.

use crate::assistant_tasks::book::Book;
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::Operation;
use crate::assistant_tasks::store::Tasks;
use crate::assistants::binding::{Identity, Mismatch};
use crate::assistants::boundary::{Cleared, Denied, Held};
use crate::assistants::id::AssistantId;
use crate::assistants::record::Assistant;
use crate::assistants::snapshot::Snapshot;
use crate::assistants::store::Store;
use crate::sessions::Product;
use crate::task_find::hit::{Hit, Source};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What the gate asks of the world outside the two files.
pub trait Ground: Send + Sync {
    /// Whether `assistant` may be used in `folder` of the Computer `host` now, and what cleared it. The disk is looked at, never an earlier answer.
    fn cleared(&self, assistant: &Assistant, host: &str, folder: &Path) -> Result<Cleared, Denied>;

    /// The account that `agent` is signed in as for `folder` on the Computer `host`, by the name of the account's folder and never anything inside it (empty where the agent has none to tell
    /// apart). None where it cannot be said from here: a Computer that is not this one.
    fn account(&self, host: &str, agent: &str, folder: &Path) -> Option<String>;

    /// Where the Threads of `agent` lie for the account `account` (a name that `account` gave) on the Computer `host`. None where that cannot be said from here: a Computer that is not this one,
    /// and an agent that keeps no file of its own for a Thread.
    fn kept(&self, host: &str, agent: &str, account: &str) -> Option<Kept>;
}

/// Where the Threads of one account of an agent lie. The folder that holds the file of a Thread is what the agent chose, and where a task says no account it is the one thing that says whose the
/// Thread is: an account has a folder of its own among those of the accounts of its agent, and an agent on its own login keeps its Threads anywhere but in one of them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Kept {
    /// The folder of the account. None where the agent is on its own login.
    account: Option<PathBuf>,
    /// The folder that holds the folders of all the accounts of the agent.
    among: PathBuf,
}

impl Kept {
    /// Where the account `account` of an agent keeps its Threads, when the folders of the accounts of that agent are in `among`: the account is a folder of that name there, and the empty name is no
    /// account told apart.
    pub fn of(among: PathBuf, account: &str) -> Kept {
        Kept { account: (!account.is_empty()).then(|| among.join(account)), among }
    }

    /// Whether a Thread whose file is `file` is one of this account's.
    pub fn holds(&self, file: &Path) -> bool {
        match &self.account {
            Some(account) => crate::os_fs::is_within(file, account),
            None => !crate::os_fs::is_within(file, &self.among),
        }
    }

    /// Compare real paths against the resolved profile container. A system
    /// alias above it is harmless. An alias between sibling accounts is not.
    pub fn resolved(&self) -> Option<Self> {
        let among = match self.among.canonicalize() {
            Ok(path) => path,
            Err(error) if self.account.is_none() && error.kind() == std::io::ErrorKind::NotFound => self.among.clone(),
            Err(_) => return None,
        };
        let account = match &self.account {
            Some(path) => Some(among.join(path.strip_prefix(&self.among).ok()?)),
            None => None,
        };
        Some(Self { among, account })
    }

    /// Whether the Thread whose file is `file` lies with an account of the agent that is not this one: in the folder of an account among the accounts, and not in this account's own. A smaller question than the
    /// no of `holds`: a file that lies with no account is the login's own, which the agent keeps anywhere, and a list that was read while a profile that had no Threads of its own yet was in use looks through
    /// those as well (`sessions::Homes::here_for`), so a file like that is never taken for another account's here.
    pub fn lies_with_another(&self, file: &Path) -> bool {
        crate::os_fs::is_within(file, &self.among) && !self.account.as_deref().is_some_and(|account| crate::os_fs::is_within(file, account))
    }
}

/// The ground that Cursio stands on: the disk of this Computer and the accounts that its agents are signed in with.
pub struct Disk;

/// The agent of the card `agent`, as the sessions know it.
pub(super) fn product_of(agent: &str) -> Option<Product> {
    Product::try_from(crate::vendors::by_key(agent)?).ok()
}

impl Ground for Disk {
    fn cleared(&self, assistant: &Assistant, host: &str, folder: &Path) -> Result<Cleared, Denied> {
        assistant.check_use(host, folder)
    }

    fn account(&self, host: &str, agent: &str, folder: &Path) -> Option<String> {
        if !host.is_empty() {
            return None;
        }
        // An agent with no sessions of its own has no account that Cursio tells apart: the name is empty, as it is for a Thread of one (`Identity::account`).
        let Some(product) = product_of(agent) else { return Some(String::new()) };
        let folder = crate::accounts::active_env_for(product, Some(folder)).map(|(_, folder)| folder);
        Some(folder.and_then(|folder| folder.file_name().map(|name| name.to_string_lossy().into_owned())).unwrap_or_default())
    }

    fn kept(&self, host: &str, agent: &str, account: &str) -> Option<Kept> {
        if !host.is_empty() {
            return None;
        }
        let product = product_of(agent).filter(|product| product.keeps_files())?;
        // The folder of an account is `profile_dir_in` of its name: the folders of all the accounts of the agent are the ones that hold it.
        Some(Kept::of(crate::accounts::accounts_dir().join(crate::accounts::product_slug(product)), account))
    }
}

/// Whether the Thread in `file` of `product`, begun in `folder` (empty where the record has none), lies positively with another account than the one that the agent works on in that folder now. The one search
/// of the words asks it of a message that it listed before that message is gone to, since what the window holds of where the Threads are (`session_index::Scope::accounts`) is as it was when they were
/// last read, and a switch of account is not told to the window. It is the question that `Disk::account` and `Disk::kept` answer for a task (the account of the folder by the name of its folder, and where that
/// account keeps its Threads), asked as the thread that draws the window may ask it: of the store and of what the window last heard of the projects (`accounts::active_env_kept`), which waits for no disk.
/// Where a project's disk has not answered yet the account in use is the answer, as it is for the plan of a Thread. A person who set the folder of the agent himself is on that one whatever the store says, an
/// agent that has no accounts is on none, and a Thread that lies with no account (`Kept::lies_with_another`) is not another's: for each of them nothing is turned away. A test that has not named a store
/// (`accounts::accounts_dir_for_test`) has none to ask.
pub fn is_of_another_account(product: Product, folder: &str, file: &Path) -> bool {
    store_of_the_window().is_some_and(|base| is_of_another_account_in(&base, product, folder, file, folder_is_set))
}

/// `is_of_another_account` by the store in `base`; `own` says whether the person set a variable that moves the folder of the agent themselves.
pub(super) fn is_of_another_account_in(base: &Path, product: Product, folder: &str, file: &Path, own: impl Fn(&str) -> bool) -> bool {
    account_in_at(base, product, folder, own).is_some_and(|account| Kept::of(base.join(crate::accounts::product_slug(product)), &account).lies_with_another(file))
}

/// The account that `product` works on in `folder` (a record that tells none is asked of the account in use), by the name of the account's folder, empty where the agent is on its own login, as `Disk::account`
/// says it and as `is_of_another_account` asks it: of the store and of what the window last heard of the projects, which waits for no disk. None where no account is told apart: the person set the folder of the
/// agent, the agent has no accounts, or no store is asked (`store_of_the_window`).
fn account_in(product: Product, folder: &str) -> Option<String> {
    store_of_the_window().and_then(|base| account_in_at(&base, product, folder, folder_is_set))
}

/// `account_in` by the store in `base`; `own` says whether the person set a variable that moves the folder of the agent themselves.
pub(super) fn account_in_at(base: &Path, product: Product, folder: &str, own: impl Fn(&str) -> bool) -> Option<String> {
    if crate::accounts::env_var(product).is_none() || !product.keeps_files() {
        return None;
    }
    // What the person set is the folder of the agent whatever the store says: any variable that the card reads for it, as the lists of Threads do (`sessions::Homes::here_for`).
    if product.spec().config_env_vars.iter().any(|var| own(var)) {
        return None;
    }
    let folder = (!folder.is_empty()).then(|| Path::new(folder));
    // The name of the account is the name of its folder, empty where the agent is on its own login, as `Disk::account` says it.
    let account = crate::accounts::active_env_kept(base, product, folder)
        .and_then(|(_, dir)| dir.file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_default();
    Some(account)
}

/// The account that the agent of a task's row works on in the folder of its Thread, noted when the row is pressed and asked again when the window has the door's answer (`Workspace::task_opened`). The door judges
/// the task again on a thread of its own and may wait for a disk, and the person can turn the account, or give the project one of its own, in that time: what it answered is then a Thread of the account that was
/// left. The one question is asked on both sides of the wait and the two answers are compared, so a Thread that has no file to say whose it is (a task that only its record knows) is held to it too, and an account
/// that was turned and turned back is the one that the row was pressed on.
#[derive(Clone, Debug)]
pub struct AccountAtPress {
    product: Product,
    folder: String,
    account: Option<String>,
}

impl AccountAtPress {
    /// The account of the agent of `hit` now, in the folder of the Thread that the row names, or in the folder of its Project where the row names no Thread. None where the row names no Thread and its agent is one
    /// that Cursio has no sessions of.
    pub fn of(hit: &Hit) -> Option<AccountAtPress> {
        let (product, folder) = match &hit.source {
            Source::Message(found) => (found.product, found.cwd.clone()),
            Source::Thread { product, cwd, .. } => (*product, cwd.clone()),
            Source::Nowhere => (product_of(&hit.executor.agent)?, hit.project.root.clone()),
        };
        let account = account_in(product, &folder);
        Some(AccountAtPress { product, folder, account })
    }

    /// Whether the agent works on another account than the one the row was pressed on.
    pub fn turned(&self) -> bool {
        account_in(self.product, &self.folder) != self.account
    }
}

/// The account in use of each agent whose Threads the window reads, as the store says it now: the folder of that account, None where the agent is on its own login. A read of the Threads is told by the same
/// answer (`sessions::Homes::here`), so when it differs from the one a read was made under, what the window holds of the Threads is the account of before's, and a switch of account is told to no window. Only
/// the store is asked, which waits for no disk and may be asked again and again. A test that has not named a store has none to ask (`store_of_the_window`), and the answer is empty.
pub fn accounts_in_use() -> Vec<(Product, Option<PathBuf>)> {
    if store_of_the_window().is_none() {
        return Vec::new();
    }
    [Product::Claude, Product::Codex, Product::Omp, Product::Pi]
        .into_iter()
        .map(|product| (product, crate::accounts::active_env_for(product, None).map(|(_, folder)| folder)))
        .collect()
}

/// The store of accounts that the window asks: the person's own. A test that has not named one has none, so the tests of the window never read the store of whoever runs them.
#[cfg(not(any(test, test_support)))]
fn store_of_the_window() -> Option<PathBuf> {
    Some(crate::accounts::accounts_dir())
}

#[cfg(any(test, test_support))]
fn store_of_the_window() -> Option<PathBuf> {
    crate::accounts::store_is_named_in_test().then(crate::accounts::accounts_dir)
}

/// Whether the person set the variable `var`, which moves the folder of an agent, in the environment that Cursio runs in or that their login shell exports (`moved_homes::var_os`, which never waits): what they
/// set is theirs, and no account replaces it, as for the agent of a Thread (`acp::cli`). A build for a test reads none, for the computer that runs it may have set any.
#[cfg(not(any(test, test_support)))]
fn folder_is_set(var: &str) -> bool {
    crate::moved_homes::var_os(var).is_some_and(|value| !value.is_empty())
}

#[cfg(any(test, test_support))]
fn folder_is_set(_: &str) -> bool {
    false
}

/// How far a look could judge a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// This Computer judged the folder and the account itself.
    Checked,
    /// The task ran on another Computer: the record of the allowance stands here, and the rest is judged there.
    Elsewhere,
}

/// Why a task may not be looked at now. Only the tests are told: nobody is told that something is hidden, or how much.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Hidden {
    /// No assistant has the id of the one that was answerable: it was let go of.
    NoAssistant,
    Archived,
    /// The Project is not one that the assistant is allowed in now.
    Project,
    /// The assistant was allowed in the Project again after the task was made: what an earlier allowance covered is not given back by the next.
    Superseded,
    /// The assistant is on another Computer than the task ran on.
    Computer,
    /// The folder is not the folder that was allowed (the words of `Denied`).
    Folder(Denied),
    /// The agent is signed in as another account now (none where that cannot be told).
    Account { now: Option<String> },
    /// The conversation that handed the task out is no binding of the assistant any more.
    NoBinding,
    /// The conversation that handed the task out has ended or is for another identity.
    Binding(Mismatch),
}

impl From<Held> for Hidden {
    fn from(held: Held) -> Hidden {
        match held {
            Held::NoAssistant => Hidden::NoAssistant,
            Held::Archived => Hidden::Archived,
            Held::Project => Hidden::Project,
            Held::Superseded => Hidden::Superseded,
            Held::Computer => Hidden::Computer,
        }
    }
}

/// What an answer of the disk is for a folder, kept for the length of one read so that a folder that many tasks are in is looked at once.
#[derive(Default)]
struct Memo {
    cleared: HashMap<(AssistantId, String, String), Result<Cleared, Denied>>,
    account: HashMap<(String, String, String), Option<String>>,
    kept: HashMap<(String, String, String), Option<Kept>>,
}

impl Memo {
    fn cleared(&mut self, ground: &dyn Ground, assistant: &Assistant, host: &str, folder: &str) -> Result<Cleared, Denied> {
        let key = (assistant.id.clone(), host.to_string(), folder.to_string());
        self.cleared.entry(key).or_insert_with(|| ground.cleared(assistant, host, Path::new(folder))).clone()
    }

    fn account(&mut self, ground: &dyn Ground, host: &str, agent: &str, folder: &str) -> Option<String> {
        let key = (host.to_string(), agent.to_string(), folder.to_string());
        self.account.entry(key).or_insert_with(|| ground.account(host, agent, Path::new(folder))).clone()
    }

    fn kept(&mut self, ground: &dyn Ground, host: &str, agent: &str, account: &str) -> Option<Kept> {
        let key = (host.to_string(), agent.to_string(), account.to_string());
        self.kept.entry(key).or_insert_with(|| ground.kept(host, agent, account)).clone()
    }
}

/// The verdict on one task: where its assistant is among `people`, how far it could be judged, and where the Threads of its account lie where that can be said; or why it may not be looked at.
fn judge(people: &Snapshot, op: &Operation, ground: &dyn Ground, memo: &mut Memo) -> Result<(usize, Standing, Option<Kept>), Hidden> {
    let at = people.all().iter().position(|one| one.id == op.owner).ok_or(Hidden::NoAssistant)?;
    let assistant = &people.all()[at];
    // What needs no disk is asked in one place (`Assistant::answers_for`): the other ways back to a task's Thread and files put the same questions.
    assistant.answers_for(&op.project, &op.host, op.made)?;
    let standing = if op.host.is_empty() { Standing::Checked } else { Standing::Elsewhere };
    let mut kept = None;
    if standing == Standing::Checked {
        let cleared = memo.cleared(ground, assistant, &op.host, &op.folder).map_err(Hidden::Folder)?;
        if cleared.project != op.project {
            return Err(Hidden::Project);
        }
        let now = memo.account(ground, &op.host, &op.executor.agent, &op.folder);
        if now.as_deref() != Some(op.account.as_str()) {
            return Err(Hidden::Account { now });
        }
        // The name is the one that the agent is signed in as now, which is the one the task was said yes to: the Threads that are of it are where that account keeps them.
        kept = memo.kept(ground, &op.host, &op.executor.agent, &op.account);
    }
    if let Some(binding) = &op.caller.binding {
        let binding = assistant.bindings.iter().find(|have| &have.id == binding).ok_or(Hidden::NoBinding)?;
        // The account that the Thread which handed the task out is signed in as, where this Computer can say it: a conversation that was made on one account is never taken for the next one's.
        let account = match memo.account(ground, &op.caller.host, &op.caller.agent, &op.folder) {
            Some(account) => account,
            None if !op.caller.host.is_empty() => binding.who.account.clone(),
            None => return Err(Hidden::Account { now: None }),
        };
        let who = Identity { host: op.caller.host.clone(), agent: op.caller.agent.clone(), account };
        binding.holds_for(&who, &op.project).map_err(Hidden::Binding)?;
    }
    Ok((at, standing, kept))
}

/// History already has the two snapshots. Share the palette's verdict and
/// cache folder and account checks only for the lifetime of this page build.
pub fn history_gate<'a>(
    people: &'a Snapshot,
    book: &Book,
    ground: &'a dyn Ground,
    owner: &'a AssistantId,
    project: &'a crate::assistants::id::ProjectId,
) -> impl FnMut(&Operation) -> bool + 'a {
    let readable = unreadable_in(people, book).is_none();
    let mut memo = Memo::default();
    move |op| {
        readable && &op.owner == owner && &op.project == project && op.host.is_empty() && op.caller.host.is_empty()
            && judge(people, op, ground, &mut memo).is_ok()
    }
}

/// One task that may be looked at, with the assistant that is answerable for it.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub op: &'a Operation,
    pub assistant: &'a Assistant,
    pub standing: Standing,
    /// Where the Threads of the account of the task lie, where this Computer can say it.
    pub kept: Option<&'a Kept>,
}

impl View<'_> {
    /// Whether a Thread whose file is `file` is one of the account that the task was judged for. It is where this Computer cannot say where that account keeps its Threads: nothing is held against
    /// a Thread for what is not known.
    pub fn keeps(&self, file: &Path) -> bool {
        // An intermediate folder can now be an alias into a different
        // profile, even when the last component is a regular file.
        self.kept.is_none_or(|kept| {
            kept.holds(file) && kept.resolved().is_some_and(|home| file.canonicalize().is_ok_and(|actual| home.holds(&actual)))
        })
    }
}

/// A task that was let through: where it is in the book, where its assistant is among the people, how far it could be judged, and where the Threads of its account lie.
struct Seen {
    task: usize,
    assistant: usize,
    standing: Standing,
    kept: Option<Kept>,
}

/// The tasks that may be looked at, as one read of the two files and one judgement of each task. It owns what it was made from, so that nothing in a look is read from anywhere else, and it
/// holds no verdict about the tasks that were left out.
pub struct Gated {
    people: Snapshot,
    book: Book,
    seen: Vec<Seen>,
    #[cfg(any(test, test_support))]
    hidden: Vec<(OperationId, Hidden)>,
}

impl Gated {
    /// Reads both files and judges every task now.
    pub fn read(people: &Store, tasks: &Tasks, ground: &dyn Ground) -> Gated {
        Gated::of(people.read(), tasks.read(), ground)
    }

    /// Judges every task of `book` against `people` now.
    pub fn of(people: Snapshot, book: Book, ground: &dyn Ground) -> Gated {
        let mut memo = Memo::default();
        let mut seen = Vec::new();
        #[cfg(any(test, test_support))]
        let mut hidden = Vec::new();
        for (task, op) in book.all().iter().enumerate() {
            match judge(&people, op, ground, &mut memo) {
                Ok((assistant, standing, kept)) => seen.push(Seen { task, assistant, standing, kept }),
                #[cfg(any(test, test_support))]
                Err(why) => hidden.push((op.id.clone(), why)),
                #[cfg(not(any(test, test_support)))]
                Err(_) => {}
            }
        }
        Gated {
            people,
            book,
            seen,
            #[cfg(any(test, test_support))]
            hidden,
        }
    }

    /// Reads both files and judges the one task `id` now, nothing else: what is done where a row is gone to. None where it may not be looked at.
    pub fn read_one(people: &Store, tasks: &Tasks, ground: &dyn Ground, id: &OperationId) -> Result<Gated, Option<String>> {
        let (people, book) = (people.read(), tasks.read());
        if let Some(words) = unreadable_in(&people, &book) {
            return Err(Some(words));
        }
        let Some(task) = book.all().iter().position(|op| &op.id == id) else { return Err(None) };
        let mut memo = Memo::default();
        match judge(&people, &book.all()[task], ground, &mut memo) {
            Ok((assistant, standing, kept)) => Ok(Gated {
                people,
                book,
                seen: vec![Seen { task, assistant, standing, kept }],
                #[cfg(any(test, test_support))]
                hidden: Vec::new(),
            }),
            Err(_) => Err(None),
        }
    }

    /// The assistants as they were read: where a typed name is found.
    pub fn people(&self) -> &Snapshot {
        &self.people
    }

    /// The tasks that may be looked at, the newest change first and, of two changed together, the one that was made last.
    pub fn views(&self) -> Vec<View<'_>> {
        let mut views: Vec<View<'_>> = self
            .seen
            .iter()
            .map(|seen| View { op: &self.book.all()[seen.task], assistant: &self.people.all()[seen.assistant], standing: seen.standing, kept: seen.kept.as_ref() })
            .collect();
        views.sort_by(|a, b| b.op.changed.cmp(&a.op.changed).then(b.op.made.cmp(&a.op.made)).then(a.op.id.cmp(&b.op.id)));
        views
    }

    /// A number that is the same for as long as the same tasks may be looked at by the same assistants, in the same places for the Threads of their accounts, and is another once any was let through
    /// or taken away: what a window that shows rows asks every little while, to take them away at once when it moves (and look again). It is made of the verdicts only, never of anything that was said.
    pub fn stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for view in self.views() {
            view.op.id.hash(&mut hasher);
            view.op.changed.hash(&mut hasher);
            view.assistant.id.hash(&mut hasher);
            view.assistant.name.hash(&mut hasher);
            view.kept.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Whether the person has made any assistant at all, in use or not: with none, nothing is ever looked through and nothing is made up.
    pub fn has_assistants(&self) -> bool {
        self.people.active().next().is_some()
    }

    /// Why the files cannot be read, where they cannot: a file that a newer build wrote, or one that could not be read or kept beside itself.
    pub fn unreadable(&self) -> Option<String> {
        unreadable_in(&self.people, &self.book)
    }

    #[cfg(any(test, test_support))]
    pub(super) fn why_hidden(&self, id: &OperationId) -> Option<&Hidden> {
        self.hidden.iter().find(|(hidden, _)| hidden == id).map(|(_, why)| why)
    }
}

fn unreadable_in(people: &Snapshot, book: &Book) -> Option<String> {
    people.found().forbids_writing().map(|fault| fault.to_string()).or_else(|| book.found().forbids_writing().map(|fault| fault.to_string()))
}
