//! What a look through the tasks of assistants finds, as plain data: no store, no disk and no window. The palette draws it and the window goes where `Source` says; what makes it and what
//! lets a task be looked at at all are in `assistant_find`.
//!
//! Every id here is the text of an id (`task-…`, `asst-…`, `proj-…`), never a name: a name is for the person to read, and two assistants, two Projects or two helpers may have the same one.

use crate::session_index::{Who, Words};
use crate::sessions::Product;

/// Where in a task the words were found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// What the assistant asked for: the title of the task, or the brief that its Thread was begun with.
    Assignment,
    /// A question that the Thread of the task asked.
    Question,
    /// What the Thread of the task told the assistant when it was over: its result, or what stops it.
    Answer,
    /// A message of the Thread of the task.
    Reply,
}

/// The assistant that is answerable for a task, as a row says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    /// Its id: what stays when it is renamed, and what a filter is made on.
    pub id: String,
    /// What it is called now.
    pub name: String,
    /// The person's own (not one Project's).
    pub personal: bool,
    /// The name of the folder of the Project that is its own, where it is one Project's.
    pub own_project: Option<String>,
    /// The Computer it works on, empty for this one.
    pub computer: String,
    /// Another assistant of the same name is among the rows of the same look, so the name alone does not say which: the row says what else it is (its Project, its Computer).
    pub clash: bool,
}

/// The Project that a task is about, as a row says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its id (`proj-…`): the Computer and the real place of its folder.
    pub id: String,
    /// The folder, as the assistant was allowed in it.
    pub root: String,
    /// What the folder is called.
    pub name: String,
    /// The folder that holds it, by its name.
    pub parent: String,
    /// The Computer it is on, empty for this one.
    pub computer: String,
    /// Another Project of the same name is among the rows of the same look, so the name alone does not say which: the row says where it is.
    pub clash: bool,
}

/// The agent that does the work of a task, as a row says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Executor {
    /// The key of its card.
    pub agent: String,
    /// What the agent is called.
    pub name: String,
    pub model: Option<String>,
}

/// Where a hit is to be gone to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A message of the Thread that did the task, which the index of the words has said: the Thread by agent and id and the message by how many that say the words come before it, as the one
    /// search of words goes to a message (`ChatView::show_hit`).
    Message(Box<crate::session_index::Hit>),
    /// The Thread that did the task, and no message to point to: what the record of the task says is not in a message.
    Thread { product: Product, id: String, cwd: String, title: String },
    /// There is no Thread to go to: it was never begun, it is on another Computer, or its agent keeps no file of it.
    Nowhere,
}

/// One task that says the words.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The task, by its id: what a row is told apart by, and what is judged again before a row is gone to.
    pub task: String,
    pub owner: Owner,
    pub project: Place,
    pub executor: Executor,
    pub part: Part,
    /// Who said it, where it is a message of a Thread.
    pub who: Option<Who>,
    /// The sentence that says the words, on one line, and the places in it (in letters) that are the words.
    pub sentence: String,
    pub marks: Vec<usize>,
    /// When the task last changed, in seconds since 1970.
    pub at: u64,
    pub source: Source,
    /// The words that were looked for, none where the list is only of the tasks that the filters let through.
    pub words: Option<Words>,
}

/// Tasks that were looked through by their records only, and why their Threads were not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    /// The Computers whose Threads are not looked through from here, each once.
    pub elsewhere: Vec<String>,
    /// Tasks whose agent keeps no file of its Threads (Cursor Agent, OpenCode).
    pub not_kept: usize,
    /// Tasks whose Thread is not in the index of the words (yet): it is new, or the search of words is off.
    pub not_read: usize,
}

impl Skipped {
    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.elsewhere.is_empty() && self.not_kept == 0 && self.not_read == 0
    }
}

/// Why a look ended before every task was looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// It was asked to stop: the words moved on, or the palette went away.
    Asked,
    /// It had looked at as much as one look may: what was found is the newest of what there is.
    Budget,
}

/// What the look has to say besides its hits, where there are none or where they are not all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Said {
    #[default]
    Nothing,
    /// The person has no assistant that may be looked through, so nothing is. (Nothing is made up for a person who has made none.)
    NoAssistants,
    /// No assistant has that name now.
    NoSuchAssistant(String),
    /// No Project of an assistant has that name.
    NoSuchProject(String),
    /// No assistant has that name now, and these had it once: it goes to none of them.
    Renamed { was: String, now: Vec<String> },
    /// The words are too short to be looked for.
    TooShort,
    /// The file of the assistants or of the tasks cannot be read: the words say why.
    Unreadable(String),
}

/// What a look came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// One hit for each task that says the words, the best first.
    pub hits: Vec<Hit>,
    /// How many tasks more say them, that were not given.
    pub more: usize,
    pub skipped: Skipped,
    pub stopped: Option<Stopped>,
    pub said: Said,
    /// How much was read to find them (`engine::Limits::looked`): what a limit is counted in, and what a test measures a look by.
    pub looked: usize,
    /// What the rights that this look judged by add up to (`Tasks::stamp`, made of the same read), where the door says it. The rows are for those rights and for no others: a look that ends under other
    /// rights than it was made under is shown to nobody, even where the stamp is the same on both sides of it, as it is when an account is turned and turned back in the middle of it.
    pub stamp: Option<u64>,
}

/// Why a hit cannot be gone to now. The words say it for a person; none of them says what the task was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gone {
    /// The task may not be looked at any more: the assistant was put away or let go of, its Project was taken back, or the account is another. Nothing of it is shown.
    Closed,
    /// The Thread is on another Computer, which judges there whether it may be opened.
    Elsewhere(String),
    /// The task has no Thread to go to.
    NoThread,
    /// What holds the tasks cannot be read now (the words say why).
    Unreadable(String),
}
