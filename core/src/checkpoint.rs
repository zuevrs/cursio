//! Checkpoints of a project's files: what stood in the working tree when an agent's turn began and when it ended, so that
//! what the agent did in a turn can be shown apart from what the person did between turns, and taken back in one call.
//!
//! A checkpoint is a git commit that no branch has, made without touching the person's index, HEAD or files (a
//! temporary index file takes the tree, `git commit-tree` makes the commit) and kept alive by a ref of its own,
//! `refs/cursio/checkpoints/<scope>/<n>` in the project's `.git`, or in a bare shadow repository under Cursio's data
//! folder (`<data_dir>/shadows/<sha256>.git`) when the folder is not in a git repository. The scope is whatever the
//! caller counts turns in (a pane: `pane-3`) and `n` counts up in it. Why git and not a copy of the files: the objects
//! are shared across turns, a tree of thousands of files costs what changed and no more, and `git diff` already says
//! what changed.
//!
//! A turn has two, `N-start` (the person sent the prompt) and `N-end` (the agent stopped); the turn's own change is the
//! difference between them. Undo of a turn puts a path back to its `N-start` version only while it still is what
//! `N-end` had: a path that somebody touched since is a conflict, which is told and left alone unless the caller names
//! it to be forced. Undo makes a checkpoint before it writes (`N-before-undo`) and one after (`N-after-undo`), so that
//! an undo is itself a pair that undo can take back.
//!
//! What this is not: a checkpoint of the agent's conversation (each agent keeps its own: `claude --resume`, `/rewind`),
//! and of files that git ignores (`target/`, `node_modules/`: they are what a build makes again). Agents that work
//! side by side in one tree cannot be told apart by it: a turn's change is whatever changed in the tree meanwhile.
//! Content is put back as git keeps it, so a path with a clean/smudge filter (LFS, say) is left to git, and said.

use crate::config::Config;
use std::collections::{BTreeMap, HashMap};
#[cfg(test)]
use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use crate::os_fs::OsStrExt as _;
use crate::os_fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Files that a git on Windows cannot tell are changed: written again with as many bytes, with their time put back (b2103).
#[cfg(windows)]
mod restored_times;

/// The shadow stores that hold no checkpoint and that nothing has written in for a day (`prune_shadows`).
mod shadow_prune;

/// Where the refs are: one folder of them for each scope.
const NAMESPACE: &str = "refs/cursio/checkpoints/";

/// What a project may be for a checkpoint to be made of it: more files than this, or more bytes in them, and none is made.
pub const MAX_FILES: usize = 50_000;
pub const MAX_BYTES: u64 = 2 << 30;
/// A file larger than this is left out of the snapshot, with a note.
pub const MAX_FILE: u64 = 50 << 20;

/// How long a hook waits for a checkpoint before it lets the agent go on. Codex gives a hook three seconds in all.
pub const HOOK_WAIT: Duration = Duration::from_millis(2500);

/// How long a Thread's engine holds what the agent asks for its first tool (the leave to run it, or to run its command) for the FIRST snapshot it asks of
/// its folder (fix156 t7, his answer of 2026-10-31; the message itself goes at once since b2160). That one makes the folder's store: a folder with no `.git`
/// has all its files read into a store of Cursio's own, and a big project takes seconds, so with `HOOK_WAIT` the first turn of a big folder never had a way
/// back and the Thread said nothing of it. What a person typed is on the screen before the first file is read, and the agent has it, so what waits is only
/// the first tool of the agent, once; the turns after it read what changed and keep `HOOK_WAIT`.
pub const FIRST_WAIT: Duration = Duration::from_secs(10);

/// How long a refusal for being too big is taken as said: a project that is too big is not walked again for each turn.
const REFUSAL_FRESH: i64 = 3600;

/// The most turns a folder's checkpoint store keeps across all of its sessions; past this, the oldest sessions' copies go first.
pub const MAX_STORE_TURNS: usize = 200;

/// Heavy or generated paths left out of a shadow store even when the folder has no `.gitignore` of its own.
const SHADOW_EXCLUDE: &str = "\
node_modules/\n\
target/\n\
dist/\n\
build/\n\
.next/\n\
.venv/\n\
venv/\n\
__pycache__/\n\
*.pyc\n\
.DS_Store\n";

/// Where Cursio keeps the bare git stores of folders that have no `.git` of their own (`<data_dir>/shadows`).
pub fn shadows_dir() -> PathBuf {
    crate::config::data_dir().join("shadows")
}

/// The shadow store folder for a canonical project root (`<shadows>/<sha256(root)>.git`).
pub fn shadow_git_dir_in(shadows: &Path, top: &Path) -> PathBuf {
    let hash = crate::sha256::hex(top.as_os_str().as_bytes());
    shadows.join(format!("{hash}.git"))
}

fn known_shadows() -> &'static std::sync::Mutex<std::collections::HashSet<PathBuf>> {
    static KNOWN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<PathBuf>>> = std::sync::OnceLock::new();
    KNOWN.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

// ---- what can be asked, and what can go wrong -------------------------------------------------------------------

/// What becomes of the snapshot of a turn's start that is not made in the time the turn waits for it (`HOOK_WAIT`, `FIRST_WAIT`): the wait is
/// only how long the agent is held, and a snapshot that is slower is either given up or left to go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Late {
    /// It is let go of and cleared away when it comes: the turn goes on with no way back.
    Cleared,
    /// It goes on while the turn does, and when it comes it is the start of the turn, which then has its end, its row and its Undo All. Git takes
    /// half a second to start on Windows and longer on a busy PC, and a snapshot is several starts of it, so it may be late for the wait.
    Kept,
}

impl Late {
    /// What a system does: a Windows PC keeps a snapshot that comes late, anything else gives it up as it always did.
    pub const fn on(windows: bool) -> Late {
        if windows { Late::Kept } else { Late::Cleared }
    }
}

/// How much of a project is taken, how long git has for each thing it is asked, and what becomes of a snapshot that the turn did not wait for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    pub max_files: usize,
    pub max_bytes: u64,
    pub max_file: u64,
    pub timeout: Duration,
    pub late: Late,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_files: MAX_FILES, max_bytes: MAX_BYTES, max_file: MAX_FILE, timeout: Duration::from_secs(60), late: Late::Cleared }
    }
}

impl Limits {
    /// What the config says (`checkpoints_max_files`, `checkpoints_max_mib`); what it leaves out is the default. The program that runs asks what
    /// its own system does with a snapshot that comes late (`Late::on`); the default is the cautious one that a test and a Mac have.
    pub fn from_config(config: &Config) -> Limits {
        let more = Limits::default();
        Limits {
            max_files: config.checkpoints_max_files.unwrap_or(more.max_files),
            max_bytes: config.checkpoints_max_mib.map_or(more.max_bytes, |mib| mib.saturating_mul(1 << 20)),
            late: Late::on(cfg!(windows)),
            ..more
        }
    }
}

/// What is kept of the turns of a scope, and for how long.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// The last this many turns of each scope are kept, whatever their age.
    pub keep_turns: usize,
    /// Anything younger than this many days is kept, whatever the count.
    pub keep_days: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { keep_turns: 50, keep_days: 7 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// There is no git on this computer.
    NoGit,
    /// The folder is not in a git repository with files in it.
    NotARepo(String),
    /// Too much to keep: `what` is the limit that was passed, in words that do not change from one turn to the next.
    TooBig { what: String, files: usize, bytes: u64 },
    /// A scope or a label that is not a plain word.
    BadName(String),
    /// There is no such checkpoint, or no such object.
    Missing(String),
    /// Git said no, or did not answer in time.
    Git(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoGit => f.write_str(crate::disk::GIT_NOT_INSTALLED),
            Error::NotARepo(why) => write!(f, "{why}"),
            Error::TooBig { what, files, bytes } => {
                write!(f, "no checkpoint: this folder has {what} ({files} files, {})", crate::figures::size_words(*bytes))
            }
            Error::BadName(name) => write!(f, "`{name}` is not a plain word (letters, digits, - _ . and at most 64)"),
            Error::Missing(what) => write!(f, "{what}"),
            // What git said is the line that says what went wrong (not the hints, the name of a hook that said more, the 64 KiB of one that said a lot).
            Error::Git(said) => write!(f, "git: {}", crate::gitops::gist(said)),
        }
    }
}

impl std::error::Error for Error {}

// ---- the values -------------------------------------------------------------------------------------------------

/// What a checkpoint is of: which end of a turn, or one of the two around an undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Start,
    End,
    BeforeUndo,
    AfterUndo,
    /// Any other label: a checkpoint that a person asked for (`cursio checkpoint save`).
    Other,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Start => "start",
            Kind::End => "end",
            Kind::BeforeUndo => "before-undo",
            Kind::AfterUndo => "after-undo",
            Kind::Other => "other",
        }
    }
}

/// One snapshot of the working tree, as `list` finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub scope: String,
    /// Counts up in the scope, over all kinds: the name of the ref.
    pub n: u32,
    /// `3-start`, `3-end`, `3-before-undo`, or what a person called it.
    pub label: String,
    pub kind: Kind,
    /// The turn it belongs to, when its label says (`3` for `3-end`).
    pub turn: Option<u32>,
    /// The commit that keeps it, and the tree of that commit (what is compared).
    pub commit: String,
    pub tree: String,
    /// When, in seconds since 1970.
    pub at: i64,
    /// The commit that HEAD stood at when it was made, which is the parent of its commit: none in a folder that has no commit yet and in one that is no repository. A turn whose two
    /// ends stood at different commits is one in which git moved files (a pull, a rebase, a checkout), and `turn_base` tells what git brought in from what the agent did.
    pub head: Option<String>,
    /// Paths that were not kept (too large, or not readable), by the note that is in the commit.
    pub left_out: Vec<String>,
    pub notes: Vec<String>,
}

impl Checkpoint {
    pub fn short(&self) -> &str {
        &self.commit[..self.commit.len().min(10)]
    }
}

/// A turn: the two checkpoints that bound it, as far as they were made. A turn that has no end was never finished
/// (the agent was killed, or the end was not heard).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub n: u32,
    pub start: Option<Checkpoint>,
    pub end: Option<Checkpoint>,
}

/// What a path was, in a tree: the mode git keeps (`100644`, `100755`, `120000` a link, `160000` a submodule) and the
/// object that has its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub mode: u32,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    /// A file that became a link, or the other way.
    TypeChanged,
}

impl ChangeKind {
    pub fn word(self) -> &'static str {
        match self {
            ChangeKind::Added => "added",
            ChangeKind::Modified => "modified",
            ChangeKind::Deleted => "deleted",
            ChangeKind::Renamed => "renamed",
            ChangeKind::TypeChanged => "type-changed",
        }
    }

    /// The letter that `git status` writes.
    pub fn letter(self) -> char {
        match self {
            ChangeKind::Added => 'A',
            ChangeKind::Modified => 'M',
            ChangeKind::Deleted => 'D',
            ChangeKind::Renamed => 'R',
            ChangeKind::TypeChanged => 'T',
        }
    }
}

/// One path that differs between two checkpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// By its path from the top of the project; the new path of a rename.
    pub path: String,
    /// Where a renamed file was.
    pub from: Option<String>,
    pub kind: ChangeKind,
    pub old: Option<Entry>,
    pub new: Option<Entry>,
    /// False when the path is not valid UTF-8: it is shown with replacement characters and never written.
    pub utf8: bool,
}

impl FileChange {
    pub fn old_mode(&self) -> Option<u32> {
        self.old.as_ref().map(|entry| entry.mode)
    }

    pub fn new_mode(&self) -> Option<u32> {
        self.new.as_ref().map(|entry| entry.mode)
    }

    /// Only the executable bit moved.
    pub fn mode_only(&self) -> bool {
        self.kind == ChangeKind::Modified
            && self.old.as_ref().zip(self.new.as_ref()).is_some_and(|(old, new)| old.id == new.id && old.mode != new.mode)
    }
}

/// Why a path was left as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// Somebody changed it after the turn ended.
    Changed,
    /// It is as it was before the turn already.
    AlreadyBack,
    /// A checkpoint did not keep it (too large, or not readable): there is nothing to compare or to put back.
    LeftOut,
    /// A submodule: git moves those.
    Submodule,
    /// A clean/smudge filter (LFS, say) would have to run: git does that.
    Filtered,
    /// A path that is not one to write: it climbs out of the project, names `.git`, or goes through a link.
    Unsafe,
    /// Its name is not valid UTF-8.
    NotUtf8,
    /// Writing it failed.
    Failed(String),
    /// Another agent worked in the folder during the turn and only the files that this agent edited itself were asked for: this one is not among them, and is left as it is.
    Shared,
}

impl Why {
    pub fn words(&self) -> String {
        match self {
            Why::Changed => "changed since the turn ended".to_string(),
            Why::AlreadyBack => "is as it was before the turn".to_string(),
            Why::LeftOut => "was not kept by a checkpoint (too large, or not readable)".to_string(),
            Why::Submodule => "is a submodule: git moves those".to_string(),
            Why::Filtered => "has a clean/smudge filter: git puts those back".to_string(),
            Why::Unsafe => "is not a path to write in the project".to_string(),
            Why::NotUtf8 => "has a name that is not valid UTF-8".to_string(),
            Why::Failed(said) => format!("could not be written: {said}"),
            Why::Shared => "was not edited by this agent, and another agent worked in the folder".to_string(),
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            Why::Changed => "changed",
            Why::AlreadyBack => "already-back",
            Why::LeftOut => "left-out",
            Why::Submodule => "submodule",
            Why::Filtered => "filtered",
            Why::Unsafe => "unsafe",
            Why::NotUtf8 => "not-utf8",
            Why::Failed(_) => "failed",
            Why::Shared => "shared",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: String,
    pub why: Why,
}

/// What an undo did, or, asked as a plan, what it would do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Put back as it was before the turn.
    pub restored: Vec<String>,
    /// What the agent made, taken away.
    pub deleted: Vec<String>,
    pub skipped: Vec<Skipped>,
    /// The links among what was put back that came back as what an account that may not make a link can make: a junction for a link to a folder, a copy for a link to a file
    /// (`os_fs::link_or_stand_in`), by their paths. A link that came back as a link is not here.
    pub stood_in: Vec<(String, crate::os_fs::Linked)>,
    /// The checkpoints around the undo (none for a plan, and none when there was nothing to write; `after` also none
    /// when it could not be made, the undo having been done all the same): to undo the undo, give these to `undo` as the
    /// start and the end.
    pub before: Option<Checkpoint>,
    pub after: Option<Checkpoint>,
    /// The files that git brought in while the turn went (a pull, a rebase, a checkout): they were not the agent's, and the undo leaves them where git put them.
    pub brought_in: Vec<String>,
    /// The tree that the agent's changes were counted from when it is not the tree the turn began with (`turn_base`): empty where the turn began with it.
    pub base: String,
}

impl Report {
    /// The paths that were left because somebody changed them: what the person is to be asked about forcing.
    pub fn conflicts(&self) -> Vec<String> {
        self.skipped.iter().filter(|one| one.why == Why::Changed).map(|one| one.path.clone()).collect()
    }
}

/// What `prune` did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pruned {
    pub scopes: usize,
    pub kept: usize,
    pub removed: usize,
}

// ---- running git ------------------------------------------------------------------------------------------------

/// What one run of git said.
struct Said {
    code: i32,
    /// The signal that ended it, where one did: it has no code then and `code` is -1, and what it said is often nothing.
    signal: Option<i32>,
    out: Vec<u8>,
    err: String,
}

/// How a run of git that was read as it printed ended, when its reader did not end it (`Git::listing`): what it printed went to the reader.
struct Listed {
    code: i32,
    /// The signal that ended it, where one did (see `Said`).
    signal: Option<i32>,
    err: String,
}

/// The words of a run of git that failed, for the line of an error: what git said. Where it said nothing (a signal ended it, or it ended with a code and no word) how it ended and what it was
/// asked, so that a failure is never an empty line that nobody can look into (an engine test once ended with `for-each-ref: ` and no more, and the person's "Undo off" says the first line).
fn failure_words(args: &[&str], code: i32, signal: Option<i32>, said: &str) -> String {
    if !said.is_empty() {
        return said.to_string();
    }
    let how = match signal {
        // The same words as every other program that a signal ended before it spoke (`gitops::Ran::said`).
        Some(signal) => crate::gitops::Ran { code: None, signal: Some(signal), stdout: Vec::new(), stderr: Vec::new(), cut: false }.said(),
        None => format!("it ended with exit code {code} and said nothing"),
    };
    // An argument that is empty or has a space in it is quoted, so that the call reads as it was made (`update-ref NAME COMMIT ""` asks for a ref that is not there yet).
    let asked = args.iter().map(|arg| if arg.is_empty() || arg.contains(char::is_whitespace) { format!("{arg:?}") } else { (*arg).to_string() }).collect::<Vec<_>>().join(" ");
    let shown = crate::graphemes::head(&asked, 160);
    format!("{how}; the call was git {shown}{}", if shown.len() < asked.len() { "\u{2026}" } else { "" })
}

/// The error of a run of git that failed: the call that failed, and its words (`failure_words`).
fn failure(args: &[&str], code: i32, signal: Option<i32>, said: &str) -> Error {
    Error::Git(format!("{}: {}", args.first().unwrap_or(&""), failure_words(args, code, signal, said)))
}

/// Whether `args` are a call of git that only looks and writes nothing, whichever times it is made (the first word that is not a `-c name=value` pair names it).
fn is_a_look(args: &[&str]) -> bool {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if *word != "-c" {
            return matches!(*word, "for-each-ref" | "rev-parse" | "ls-files" | "cat-file" | "diff-tree" | "diff" | "check-attr");
        }
        words.next();
    }
    false
}

/// What git was asked, for the tests that pin how many times a turn's checkpoint asks it: the word that names each call (`for-each-ref`, `add`), in the
/// order of the calls, by the folder git ran in. A test has a folder of its own, so the calls of one test are none of another's.
#[cfg(test)]
pub mod starts {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    fn book() -> &'static Mutex<HashMap<PathBuf, Vec<String>>> {
        static BOOK: OnceLock<Mutex<HashMap<PathBuf, Vec<String>>>> = OnceLock::new();
        BOOK.get_or_init(Mutex::default)
    }

    fn place(dir: &Path) -> PathBuf {
        std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
    }

    /// The call that is about to be made: its first word that is not a `-c name=value` pair.
    pub fn note(dir: &Path, args: &[&str]) {
        let mut words = args.iter();
        let mut named = "";
        while let Some(word) = words.next() {
            if *word == "-c" {
                words.next();
            } else {
                named = word;
                break;
            }
        }
        if let Ok(mut book) = book().lock() {
            book.entry(place(dir)).or_default().push(named.to_string());
        }
    }

    /// What was asked in this folder since the last time, which is forgotten.
    pub fn take(dir: &Path) -> Vec<String> {
        book().lock().ok().and_then(|mut book| book.remove(&place(dir))).unwrap_or_default()
    }
}

/// The most of what git prints that is held; the rest is read and let go, so that git is not left waiting to say it.
const OUT_MOST: usize = 256 << 20;

/// The name of the thread that writes what git is given to read.
pub const INPUT_FEED: &str = "input girnapo";

/// Where git is asked things: a folder, how long it has, and perhaps an index file that is not the person's.
#[derive(Clone)]
struct Git {
    dir: PathBuf,
    git_dir: Option<PathBuf>,
    work_tree: Option<PathBuf>,
    timeout: Duration,
    index: Option<PathBuf>,
}

impl Git {
    fn new(dir: &Path, timeout: Duration) -> Git {
        Git { dir: dir.to_path_buf(), git_dir: None, work_tree: None, timeout, index: None }
    }

    fn shadow(dir: &Path, git_dir: &Path, timeout: Duration) -> Git {
        Git {
            dir: dir.to_path_buf(),
            git_dir: Some(git_dir.to_path_buf()),
            work_tree: Some(dir.to_path_buf()),
            timeout,
            index: None,
        }
    }

    fn with_index(&self, index: &Path) -> Git {
        Git { index: Some(index.to_path_buf()), ..self.clone() }
    }

    fn command(&self, program: &Path, args: &[&str], piped_in: bool) -> Command {
        #[cfg(test)]
        call_count_tests::note(args);
        let mut command = crate::os_exec::command(program);
        command
            .args(["-c", "core.quotepath=false", "-c", "core.fsmonitor=false", "-c", "core.splitIndex=false"])
            // The hooks of a person (a `reference-transaction` that refuses a ref it does not know, a `post-index-change` that starts a scan) are for the commits they make: a hook that fails or
            // takes its time here would make the snapshot of a turn fail or late. The words of a snapshot are written and read as UTF-8, whatever encoding the person's git is set to.
            .args(["-c", &format!("core.hooksPath={}", crate::os_paths::null_device())])
            .args(["-c", "i18n.commitEncoding=UTF-8", "-c", "i18n.logOutputEncoding=UTF-8"])
            .args(args)
            .current_dir(&self.dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C")
            .env("GIT_AUTHOR_NAME", "Cursio")
            .env("GIT_AUTHOR_EMAIL", "checkpoints@cursio.invalid")
            .env("GIT_COMMITTER_NAME", "Cursio")
            .env("GIT_COMMITTER_EMAIL", "checkpoints@cursio.invalid")
            .stdin(if piped_in { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // The list that every place that starts git takes (`gitops::forget_repository`), and the key of the pane.
        crate::gitops::forget_repository(&mut command);
        command.env_remove(crate::chat::PANE_VARIABLE);
        if let Some(git_dir) = &self.git_dir {
            command.env("GIT_DIR", git_dir);
        }
        if let Some(work_tree) = &self.work_tree {
            command.env("GIT_WORK_TREE", work_tree);
        }
        if let Some(index) = &self.index {
            command.env("GIT_INDEX_FILE", index);
        }
        #[cfg(test)]
        warm_turn_calls_tests::note(args);
        command
    }

    /// Starts `command`, as every other program of the crate is started: a start that the system refuses for a moment (a program that was just written, a
    /// table of processes or of files that is full for the length of a burst of starts) is made again until a deadline, and only what stays refused is
    /// said. A bare `spawn` gave up at the first refusal, and a snapshot of a turn that git could not be started for is a snapshot that is never made, which
    /// is a turn with no way back.
    fn start(&self, command: &mut Command) -> Result<std::process::Child> {
        let until = Instant::now() + self.timeout.min(Duration::from_secs(30));
        crate::catalogue::spawn_until(command, until).map_err(|error| Error::Git(format!("git did not start: {}", crate::io_words::why(&error))))
    }

    /// Runs git with an argument list (never a shell string), nothing to read from a terminal, English messages,
    /// the paths as they are (no quoting), no file-system monitor, and none of the variables that would point git at
    /// another repository than the folder. What it said, when it said it in time.
    fn say(&self, args: &[&str], input: Option<Vec<u8>>) -> Result<Said> {
        #[cfg(test)]
        starts::note(&self.dir, args);
        let program = crate::disk::git().ok_or(Error::NoGit)?;
        let mut command = self.command(&program, args, input.is_some());
        // Its own group, so that a hook that never ends is ended with the git that was given up on.
        crate::gitops::lead_group(&mut command);
        let mut child = self.start(&mut command)?;
        let following = crate::gitops::follow_group(&child);
        if let Some(bytes) = input
            && let Some(mut stdin) = child.stdin.take()
        {
            // Written from a thread of its own, so that git, which writes as it reads, is never left waiting on both. A thread that
            // cannot be made drops the pipe with its closure, and git takes that for the end of what it was given.
            let _ = std::thread::Builder::new().name(INPUT_FEED.into()).spawn(move || {
                let _ = stdin.write_all(&bytes);
            });
        }
        // Read on threads of their own, and not joined: a hook or a filter that left something running keeps the pipes open
        // for as long as that runs, and a checkpoint does not wait for it (see `Drain::take`).
        let out = crate::gitops::drain(Some(child.stdout.take().ok_or_else(|| Error::Git("no output".into()))?), OUT_MOST);
        let err = crate::gitops::drain(Some(child.stderr.take().ok_or_else(|| Error::Git("no output".into()))?), 64 << 10);
        let deadline = Instant::now() + self.timeout;
        let mut nap = Duration::from_micros(200);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(nap);
                    nap = (nap * 2).min(Duration::from_millis(10));
                }
                _ => {
                    crate::gitops::end_group(&mut child);
                    return Err(Error::Git(format!("git {} did not answer in {:?}", args.first().unwrap_or(&""), self.timeout)));
                }
            }
        };
        following.stand_down();
        let until = Instant::now() + crate::gitops::GRACE;
        let (out, err) = (out.take(until), err.take(until));
        Ok(Said {
            code: status.code().unwrap_or(-1),
            signal: crate::os_process::signal_of(&status),
            out: out.bytes,
            err: String::from_utf8_lossy(&err.bytes).trim().to_string(),
        })
    }

    /// Runs git for a list that may be very long and gives `enough` each piece of what it prints as it comes, in order, on this thread. The first
    /// piece for which `enough` says yes ends git (its whole group, as a timeout does) and the call is over at once: the rest of the list is of no
    /// use to the one who asked, and is not waited for. `say` reads all of it. What git ended with when nothing ended it early: its code and its
    /// own words.
    fn listing(&self, args: &[&str], mut enough: impl FnMut(&[u8]) -> bool) -> Result<Listed> {
        #[cfg(test)]
        starts::note(&self.dir, args);
        let program = crate::disk::git().ok_or(Error::NoGit)?;
        let mut command = self.command(&program, args, false);
        crate::gitops::lead_group(&mut command);
        let mut child = self.start(&mut command)?;
        let mut out = child.stdout.take().ok_or_else(|| Error::Git("no output".into()))?;
        let err = crate::gitops::drain(Some(child.stderr.take().ok_or_else(|| Error::Git("no output".into()))?), 64 << 10);
        // Read on a thread of its own and not joined, as `say` reads: a hook or a filter that left something running keeps the pipe open for
        // as long as that runs, and a call does not wait for it. What it reads comes over a channel, so that the one who says when it is
        // enough is this thread, and git is ended from here.
        let (send, come) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut piece = vec![0u8; 64 << 10];
            loop {
                match out.read(&mut piece) {
                    Ok(0) => break,
                    Ok(read) => {
                        if send.send(piece[..read].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        });
        let deadline = Instant::now() + self.timeout;
        let mut ended = None;
        let mut open = true;
        let mut until = None;
        let status = loop {
            if ended.is_none() {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        ended = Some(status);
                        until = Some(Instant::now() + crate::gitops::GRACE);
                    }
                    Ok(None) if Instant::now() < deadline => {}
                    _ => {
                        crate::gitops::end_group(&mut child);
                        return Err(Error::Git(format!("git {} did not answer in {:?}", args.first().unwrap_or(&""), self.timeout)));
                    }
                }
            }
            // Git has ended: what is left in the pipe is read until the pipe is empty or for a moment more, never for as long as a program
            // that git started keeps it open.
            if let Some(status) = ended
                && (!open || until.is_some_and(|until| Instant::now() >= until))
            {
                break status;
            }
            if !open {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            match come.recv_timeout(Duration::from_millis(10)) {
                Ok(piece) => {
                    if enough(&piece) {
                        // A git that was waited for already is gone, and its number may be another's: only one that is running is ended.
                        if ended.is_none() {
                            crate::gitops::end_group(&mut child);
                        }
                        return Ok(Listed { code: 0, signal: None, err: String::new() });
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => open = false,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
        };
        let err = err.take(Instant::now() + crate::gitops::GRACE);
        Ok(Listed { code: status.code().unwrap_or(-1), signal: crate::os_process::signal_of(&status), err: String::from_utf8_lossy(&err.bytes).trim().to_string() })
    }

    /// What git printed, when it succeeded; its own words when it did not.
    fn ask(&self, args: &[&str]) -> Result<Vec<u8>> {
        self.ask_with(args, None)
    }

    fn ask_with(&self, args: &[&str], input: Option<Vec<u8>>) -> Result<Vec<u8>> {
        let spare = is_a_look(args).then(|| input.clone());
        let mut said = self.say(args, input)?;
        // A call that only looks, and that a signal ended before it said a word, is asked once more: nothing was changed by it, and the signal was not
        // from any call of ours (a program of the system ended it, as it ends one now and then under a load), so a second ask is what a person would make.
        if let Some(input) = spare
            && said.signal.is_some()
            && said.out.is_empty()
            && said.err.is_empty()
        {
            said = self.say(args, input)?;
        }
        if said.code != 0 {
            return Err(failure(args, said.code, said.signal, &said.err));
        }
        Ok(said.out)
    }

    fn text(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.ask(args)?).trim().to_string())
    }
}

/// A project as git has it: the top of its working tree, the folder of its git data, and how git is asked about it.
#[derive(Debug, Clone)]
pub struct Repo {
    top: PathBuf,
    git_dir: PathBuf,
    limits: Limits,
    shadow: bool,
    recreated: bool,
    /// The commit that HEAD was at when the repository was opened (it is asked with the rest, in one call of git: see `open`).
    head: Option<String>,
}

impl Repo {
    pub fn open(root: &Path, limits: &Limits) -> Result<Repo> {
        if !root.is_dir() {
            return Err(Error::NotARepo(format!("{} is not a folder", root.display())));
        }
        // Where HEAD is at is asked in the same call: a call of git is a third of a second to half a second on a PC, a snapshot is to be ready in `HOOK_WAIT`, and
        // `--verify --quiet` ends with 1 and says nothing when HEAD has no commit yet, which leaves the two lines of the other answers and is no failure.
        let asked = ["rev-parse", "--show-toplevel", "--absolute-git-dir", "--verify", "--quiet", "HEAD^{commit}"];
        let said = Git::new(root, limits.timeout).say(&asked, None)?;
        let text = String::from_utf8_lossy(&said.out);
        let mut lines = text.lines();
        let (top, git_dir, head) = (lines.next(), lines.next(), lines.next());
        let no_commit_yet = said.code == 1 && top.is_some() && git_dir.is_some() && head.is_none();
        if said.code != 0 && !no_commit_yet {
            return Err(if said.err.contains("work tree") {
                Error::NotARepo("a bare repository has no files to keep a checkpoint of".to_string())
            } else if said.err.contains("not a git repository") {
                Error::NotARepo(format!("{} is not in a git repository", root.display()))
            } else {
                // Git's own words as they are; where it said none, how it ended and what it was asked.
                Error::Git(failure_words(&asked, said.code, said.signal, &said.err))
            });
        }
        match (top, git_dir) {
            (Some(top), Some(git_dir)) => Ok(Repo {
                top: crate::os_fs::git_path(top),
                git_dir: crate::os_fs::git_path(git_dir),
                limits: limits.clone(),
                shadow: false,
                recreated: false,
                head: head.map(str::trim).filter(|id| is_id(id)).map(str::to_string),
            }),
            _ => Err(Error::Git("rev-parse said nothing".to_string())),
        }
    }

    /// Opens the git repository that `root` is in, or, when `root` is an ordinary folder outside any git repository,
    /// opens (and creates on first use) its bare shadow store under Cursio's data folder (`<data_dir>/shadows`).
    pub fn open_or_shadow(root: &Path, limits: &Limits) -> Result<Repo> {
        Self::open_or_shadow_in(root, &shadows_dir(), limits)
    }

    pub fn open_or_shadow_in(root: &Path, shadows: &Path, limits: &Limits) -> Result<Repo> {
        match Self::open(root, limits) {
            Ok(repo) => Ok(repo),
            Err(Error::NotARepo(why)) if why.ends_with("is not in a git repository") => Self::open_shadow(root, shadows, limits),
            Err(other) => Err(other),
        }
    }

    fn open_shadow(root: &Path, shadows: &Path, limits: &Limits) -> Result<Repo> {
        let top = crate::os_fs::canonical(root).map_err(|_| Error::NotARepo(format!("{} is not a folder", root.display())))?;
        if !top.is_dir() {
            return Err(Error::NotARepo(format!("{} is not a folder", root.display())));
        }
        let git_dir = shadow_git_dir_in(shadows, &top);
        let fresh = !git_dir.join("HEAD").is_file() || !git_dir.join("objects").is_dir();
        if fresh {
            let _ = prune_shadows_in(shadows);
            // The store holds a copy of the person's files: its own folder is 0700, whatever the folders above it are.
            crate::atomic_file::make_private_folders(&git_dir).map_err(|error| Error::Git(format!("shadow store: {}", crate::io_words::why(&error))))?;
            Git::new(&git_dir, limits.timeout).ask(&["init", "--bare", "--quiet", "."])?;
            let _ = Git::new(&git_dir, limits.timeout).say(&["config", "core.autocrlf", "false"], None);
        }
        let info = git_dir.join("info");
        let _ = std::fs::create_dir_all(&info);
        let exclude = info.join("exclude");
        if std::fs::read_to_string(&exclude).ok().as_deref() != Some(SHADOW_EXCLUDE) {
            let _ = std::fs::write(&exclude, SHADOW_EXCLUDE);
        }
        let root_marker = git_dir.join("cursio-root");
        if std::fs::read(&root_marker).ok().as_deref() != Some(top.as_os_str().as_bytes()) {
            let _ = std::fs::write(&root_marker, top.as_os_str().as_bytes());
        }
        let was_known = known_shadows().lock().map(|mut set| !set.insert(git_dir.clone())).unwrap_or(false);
        Ok(Repo { top, git_dir, limits: limits.clone(), shadow: true, recreated: fresh && was_known, head: None })
    }

    fn git(&self) -> Git {
        if self.shadow {
            Git::shadow(&self.top, &self.git_dir, self.limits.timeout)
        } else {
            Git::new(&self.top, self.limits.timeout)
        }
    }

    /// The commit that HEAD was at when this was opened; none in a repository that has no commit yet. What a snapshot makes its commit a child of
    /// is where HEAD was a moment ago, and a HEAD that moves meanwhile is no more than an older parent.
    fn head(&self) -> Option<String> {
        self.head.clone()
    }
}

/// An object name, as git writes one: only hexadecimal digits, so that it can never be taken for an option.
fn is_id(text: &str) -> bool {
    (4..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// A scope or a label: a word that can be a part of a ref name and of a line of text.
fn is_word(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= 64
        && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && !word.starts_with(['.', '-'])
        && !word.ends_with('.')
        && !word.ends_with(".lock")
        && !word.contains("..")
}

fn word(name: &str) -> Result<()> {
    if is_word(name) { Ok(()) } else { Err(Error::BadName(name.to_string())) }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// A scope for a pane of the window.
pub fn scope_of_pane(pane: u32) -> String {
    format!("pane-{pane}")
}

// ---- the snapshot -----------------------------------------------------------------------------------------------

/// What the working tree is: the tree git made of it, and what it did not take.
struct Tree {
    id: String,
    left_out: Vec<String>,
    notes: Vec<String>,
}

/// A temporary index file that is taken away when it goes out of scope, and its lock with it.
struct TempIndex {
    path: PathBuf,
}

impl TempIndex {
    fn empty(repo: &Repo) -> Result<TempIndex> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.subsec_nanos());
        let path = repo.git_dir.join(format!("cursio-index-{}-{}-{nanos}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_file(&path);
        Ok(TempIndex { path })
    }

    /// Begins from a copy of the person's own index, so that git knows which files have not changed (by their
    /// times and sizes) and reads only the ones that have. Where there is none, from what HEAD has.
    fn new(repo: &Repo) -> Result<TempIndex> {
        let index = Self::empty(repo)?;
        if copy_index(&repo.git_dir.join("index"), &index.path).is_err() {
            let _ = std::fs::remove_file(&index.path);
            if let Some(head) = repo.head() {
                repo.git().with_index(&index.path).ask(&["read-tree", &head])?;
            }
        }
        Ok(index)
    }

    fn keep_warm(&self, git_dir: &Path) {
        let _ = crate::os_fs::rename_over(&self.path, git_dir.join("index"));
    }
}

/// A copy of the index file that is as old as the index. Git trusts the size and the times that an entry holds only if the entry is older
/// than the index FILE that holds it: a file that is written again with as many bytes in the second of its entry cannot be told from an
/// untouched one by those, so an entry that is not older than the index is read again ("racily clean"). `std::fs::copy` gives the copy
/// the time of the copy on Linux (not on macOS, which copies the times with the file), and a snapshot that works on such a copy took a
/// rewrite of the same size in the entry's second for no change: the turn did not have the file and Undo All did not put it back (b235,
/// CI, 2026-10-26, once). The time is read before the copy, so that an index that is written meanwhile makes the copy look older than
/// its content, which only makes git read more.
fn copy_index(from: &Path, to: &Path) -> std::io::Result<()> {
    let written = std::fs::metadata(from).and_then(|meta| meta.modified());
    std::fs::copy(from, to)?;
    if let Ok(written) = written {
        // A copy that keeps no time is no reason to give up the snapshot: git then reads what it is not sure of.
        let _ = std::fs::File::options().write(true).open(to).and_then(|file| file.set_modified(written));
    }
    Ok(())
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let mut lock = self.path.clone().into_os_string();
        lock.push(".lock");
        let _ = std::fs::remove_file(lock);
    }
}

/// What a snapshot would be of: the paths git would keep (tracked ones, and untracked ones that are not ignored), too
/// many of them or too large and it is not made, and a file over the limit of a file is left out.
struct Survey {
    left_out: Vec<Vec<u8>>,
    /// The folders of the project that are links, as git prints a path (`Ways`): what is behind one is no file of the project, and `make_tree` keeps git from adding it.
    links: Vec<Vec<u8>>,
    /// What a shadow store kept from an earlier look and ignores now, as git printed it (`-z`), and nothing for a repository. `survey` asks for it, and `make_tree`
    /// takes those names out of the index it works on with this: git is not asked twice for what no file of the folder could have changed between.
    ignored: Vec<u8>,
    /// How the files looked (see `Looks`); none when they cannot be told apart from files that are written again.
    looks: Option<u128>,
    /// When the survey began (b2103): the index that a snapshot keeps warm is made as old as this, so that a file that is written while the snapshot reads is looked at by the next one
    /// (`restored_times::as_old_as`). Windows only: nothing else reads it.
    #[cfg(windows)]
    began: SystemTime,
    /// How many names git printed, before what is behind a link, an agent's own, or a name that the store ignores is taken out of them: what a walk of git cost in names. The tests of
    /// `links_to_skip` read it (on Windows, where a junction is walked into).
    #[cfg(all(test, windows))]
    walked: usize,
}

/// How the files of a snapshot looked when `survey` read them: their paths, sizes and times (and what the system has besides: the time of the file's own record and its
/// number), which is what git's index keeps to tell a file that is as it was from one that is not. The same number a second time says that the files are the files of the
/// first time, so that the tree that was made of them is the tree to be made again, and git is not asked to make it (`kept_trees`).
struct Looks {
    one: std::hash::DefaultHasher,
    two: std::hash::DefaultHasher,
    /// When the looking began. A file that was written within a tick of its file system's clock before that (a second or two where the times have no fraction) could be
    /// written again, with as many bytes, and look the same: git reads such a file again, and so does a snapshot (there is no number for it).
    began: SystemTime,
    /// A file like that, a folder (a repository inside this one is listed as a folder, and kept as the commit it is at, which its folder's times do not tell), or one that
    /// could not be looked at.
    unsure: bool,
    /// Where the paths that `add` is given are counted from, when the change time of a file is read too (Windows, for a folder of no more files than `restored_times` looks at, as there
    /// the stat has no time that a write moves once the write time is put back).
    #[cfg(windows)]
    changes_from: Option<PathBuf>,
}

impl Looks {
    fn new(repo: &Repo, own: &[PathBuf]) -> Looks {
        use std::hash::Hasher as _;
        let mut looks = Looks {
            one: std::hash::DefaultHasher::new(),
            two: std::hash::DefaultHasher::new(),
            began: SystemTime::now(),
            unsure: false,
            #[cfg(windows)]
            changes_from: None,
        };
        looks.two.write_u8(0x5a);
        // What decides the tree besides the files: the limit of a file (what is over it is left out), the places of the agents that are not kept, and the files that git reads
        // its settings from (the line ends it writes into a blob, what it ignores): where one of them is not there it says that, and it is no reason to be unsure.
        looks.bytes(&repo.limits.max_file.to_le_bytes());
        for place in own {
            looks.bytes(&git_spelling(place));
        }
        let home = crate::os_paths::home_dir();
        // Where git itself looks: a variable that is empty is no folder (`os_paths::xdg_folder`).
        let config = crate::os_paths::xdg_folder(std::env::var_os("XDG_CONFIG_HOME")).unwrap_or_else(|| home.join(".config"));
        for file in [
            repo.git_dir.join("config"),
            repo.git_dir.join("info").join("attributes"),
            repo.git_dir.join("info").join("exclude"),
            home.join(".gitconfig"),
            config.join("git").join("config"),
            config.join("git").join("attributes"),
            config.join("git").join("ignore"),
        ] {
            let meta = std::fs::metadata(&file);
            looks.add(&git_spelling(&file), meta.as_ref().ok(), false);
        }
        looks
    }

    fn bytes(&mut self, bytes: &[u8]) {
        use std::hash::Hasher as _;
        self.one.write(bytes);
        self.two.write(bytes);
    }

    /// One path, as the system says it is: not there (`meta` is none) is an answer for a file of the settings and a reason to be unsure for a file of the folder.
    fn add(&mut self, path: &[u8], meta: Option<&std::fs::Metadata>, listed: bool) {
        use crate::os_fs::MetadataExt as _;
        let mut record = path.to_vec();
        record.push(0);
        match meta {
            Some(meta) => {
                let created = meta.created().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos());
                let numbers = [u64::from(meta.mode()), meta.size(), meta.mtime() as u64, meta.mtime_nsec() as u64, meta.ctime() as u64, meta.ctime_nsec() as u64, meta.ino()];
                for number in numbers {
                    record.extend_from_slice(&number.to_le_bytes());
                }
                record.extend_from_slice(&created.to_le_bytes());
                // Where the stat has no time that a write moves once the write time is put back (`ctime` is the write time there, and `created` the day the file was made), the file's
                // change time, which NTFS moves with every write, tells the file from the one the kept tree was made of (`restored_times`).
                #[cfg(windows)]
                if let Some(looked) = self.changes_from.as_ref().and_then(|top| restored_times::looked_at(&top.join(crate::os_fs::os_str_from_bytes(path)))) {
                    let changed = looked.changed.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
                    record.extend_from_slice(&changed.to_le_bytes());
                }
                let tick = if meta.mtime_nsec() == 0 { Duration::from_secs(2) } else { Duration::from_millis(100) };
                match meta.modified() {
                    Ok(at) if at.checked_add(tick).is_some_and(|later| later < self.began) => {}
                    _ => self.unsure = true,
                }
                if listed && meta.is_dir() {
                    self.unsure = true;
                }
            }
            None => {
                record.push(0xff);
                if listed {
                    self.unsure = true;
                }
            }
        }
        self.bytes(&record);
    }

    fn finish(self) -> Option<u128> {
        use std::hash::Hasher as _;
        (!self.unsure).then(|| (u128::from(self.one.finish()) << 64) | u128::from(self.two.finish()))
    }
}

/// The folders of the project that are an agent's own home (`~/.claude` where the project is the home itself, b724), as paths under its top:
/// a plan, a note or a session that the agent keeps there is not the person's work, so a snapshot does not take it and a turn's undo can
/// never put it back or take it away.
fn agents_own(repo: &Repo) -> Vec<PathBuf> {
    crate::vendors::own_files::places_inside(&repo.top)
}

/// A path under the top as the bytes that git is told it by in a pathspec: what a Unix writes, byte for byte, and `/` between the folders
/// where Windows writes `\`, which git does not take for the same place.
fn git_spelling(place: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        place.as_os_str().as_bytes().to_vec()
    }
    #[cfg(windows)]
    {
        crate::os_fs::git_name(place).into_bytes()
    }
}

/// The folders of the project that are links (a junction, or a link to a folder), found from the paths that git lists. Git for Windows walks into a junction as into a folder, so what it lists
/// behind one is the files of another place, or the files of the project again and again where the junction leads back up: a snapshot would keep them, a turn would be told to
/// have changed them, and a folder that is a big place would be refused as too big. A path is behind a link when a folder on its way is one; each folder is asked of the disk once.
/// Where git lists a link to a folder as one entry, as it does elsewhere, no path is behind one and nothing is asked.
struct Ways {
    top: PathBuf,
    known: HashMap<Vec<u8>, bool>,
    /// The links that were found, the outermost of each way.
    links: Vec<Vec<u8>>,
}

impl Ways {
    fn of(top: &Path) -> Ways {
        Ways { top: top.to_path_buf(), known: HashMap::new(), links: Vec::new() }
    }

    /// Whether a folder on the way to `path` (`/` between the names, as git prints it) is a link; the outermost one of the way is noted.
    fn through_a_link(&mut self, path: &[u8]) -> bool {
        if !cfg!(windows) {
            return false;
        }
        for (at, _) in path.iter().enumerate().filter(|(_, byte)| **byte == b'/') {
            let folder = &path[..at];
            let is_a_link = match self.known.get(folder) {
                Some(&is_a_link) => is_a_link,
                None => {
                    let is_a_link = std::fs::symlink_metadata(self.top.join(crate::os_fs::os_str_from_bytes(folder))).is_ok_and(|meta| meta.file_type().is_symlink());
                    self.known.insert(folder.to_vec(), is_a_link);
                    if is_a_link {
                        self.links.push(folder.to_vec());
                    }
                    is_a_link
                }
            };
            if is_a_link {
                return true;
            }
        }
        false
    }

    /// Whether `path` is behind a link that was found already: nothing is asked of the disk.
    fn behind_a_link_found(&self, path: &[u8]) -> bool {
        self.links.iter().any(|link| path.len() > link.len() && path.starts_with(link) && path[link.len()] == b'/')
    }
}

/// What `survey` has of the list that git prints, and whether it is already more than a folder may have. The names are counted as they come, so that
/// a folder over the limit is known at the first name past it and git is ended there, instead of being read to the end of a list that is only to
/// be refused (a home folder is millions of names).
struct Tally<'a> {
    /// The most files a folder may have.
    most: usize,
    /// What is not a file of the folder: the places of agents (`agents_own`) and the names that a shadow store kept from an earlier look and now
    /// ignores (sorted, for a search). A name here is not counted, as `survey` leaves it out of the snapshot.
    own: &'a [PathBuf],
    ignored: &'a [&'a [u8]],
    /// The links of the folder that the names have come to, where the disk is asked (`watching_links`): a name behind one is not counted either.
    ways: Option<Ways>,
    /// All that came, as git printed it.
    bytes: Vec<u8>,
    /// Where the first name that has not been counted begins in `bytes`.
    at: usize,
    /// How many names were counted: a name that is listed twice (a path of a merge that is not settled has an entry for each side) is counted twice.
    seen: usize,
    /// The count of `seen` that has to be passed before the names are told apart again. A list rarely has a name twice, so it is the limit, and
    /// the names are told apart once, when it is passed; where they were not all different it is put far enough on that this is not done for
    /// each name that comes.
    due: usize,
    /// How many different names there were, once there were more than `most`.
    over: Option<usize>,
}

impl<'a> Tally<'a> {
    fn new(most: usize, own: &'a [PathBuf], ignored: &'a [&'a [u8]]) -> Tally<'a> {
        Tally { most, own, ignored, ways: None, bytes: Vec::new(), at: 0, seen: 0, due: most, over: None }
    }

    /// Has the disk asked, as the names come, for the links of the folder at `top` (`Ways`).
    fn watching_links(mut self, top: &Path) -> Tally<'a> {
        self.ways = Some(Ways::of(top));
        self
    }

    /// Whether a name is one of the folder's files: not empty, not an agent's own, not one that the store keeps and ignores now, and not behind a link that was found.
    fn counts(&self, name: &[u8]) -> bool {
        !name.is_empty()
            && self.ignored.binary_search(&name).is_err()
            && !self.own.iter().any(|place| Path::new(&*crate::os_fs::os_str_from_bytes(name)).starts_with(place))
            && !self.ways.as_ref().is_some_and(|ways| ways.behind_a_link_found(name))
    }

    /// How many different names there are, of those that count, in the first `end` bytes.
    fn different(&self, end: usize) -> usize {
        let mut names: Vec<&[u8]> = self.bytes[..end].split(|byte| *byte == 0).filter(|name| self.counts(name)).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    /// Takes the next piece of the list. True when the folder is already known to have more files than it may, and nothing more of the list
    /// is wanted. What is held is what `OUT_MOST` allows, as with `Git::say`: the rest is not kept.
    fn take(&mut self, piece: &[u8]) -> bool {
        if self.over.is_some() {
            return true;
        }
        let room = OUT_MOST.saturating_sub(self.bytes.len());
        self.bytes.extend_from_slice(&piece[..piece.len().min(room)]);
        while let Some(end) = self.bytes[self.at..].iter().position(|byte| *byte == 0).map(|length| self.at + length) {
            // A name that has a link on its way is asked of the disk before it is counted, so that `counts` knows the link for the names that come after it.
            let behind = self.ways.as_mut().is_some_and(|ways| ways.through_a_link(&self.bytes[self.at..end]));
            let counted = !behind && self.counts(&self.bytes[self.at..end]);
            self.at = end + 1;
            if !counted {
                continue;
            }
            self.seen += 1;
            if self.seen > self.due {
                let different = self.different(end);
                if different > self.most {
                    self.over = Some(different);
                    return true;
                }
                self.due = self.seen.saturating_add((self.most - different).max(self.most / 8 + 1));
            }
        }
        false
    }

    /// How many different files there were when the folder was found to have more than it may; none if it was not.
    fn over(&self) -> Option<usize> {
        self.over
    }

    /// All that came, as git printed it.
    fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

fn survey(repo: &Repo) -> Result<Survey> {
    #[cfg(windows)]
    let began = SystemTime::now();
    let limits = &repo.limits;
    let own = agents_own(repo);
    // What a shadow store kept from an earlier look and ignores now is not a file of the folder. It is asked first, for it is quick (the store's
    // own list, no folder is walked) and the walk below counts against the limit as the names come.
    let ignored = if repo.shadow { repo.git().ask(&["ls-files", "-z", "--cached", "-i", "--exclude-standard"])? } else { Vec::new() };
    let mut now_ignored: Vec<&[u8]> = ignored.split(|byte| *byte == 0).filter(|path| !path.is_empty()).collect();
    now_ignored.sort_unstable();
    let mut tally = Tally::new(limits.max_files, &own, &now_ignored).watching_links(&repo.top);
    // The links that an earlier survey of the folder found are not walked into again: git is told to leave them out of the list (`links_to_skip`).
    let skipped = links_to_skip(repo);
    let mut words: Vec<String> = ["ls-files", "-z", "--cached", "--others", "--exclude-standard"].map(String::from).into();
    words.extend(skip_words(&skipped));
    let asked: Vec<&str> = words.iter().map(String::as_str).collect();
    let ran = repo.git().listing(&asked, |piece| tally.take(piece))?;
    // Git was ended at the first name past the limit, and what it had still to say is not asked for.
    if let Some(files) = tally.over() {
        return Err(Error::TooBig { what: too_many_files(limits), files, bytes: 0 });
    }
    if ran.code != 0 {
        return Err(failure(&asked, ran.code, ran.signal, &ran.err));
    }
    let mut ways = tally.ways.take().unwrap_or_else(|| Ways::of(&repo.top));
    let listed = tally.into_bytes();
    let mut paths: Vec<&[u8]> = listed.split(|byte| *byte == 0).filter(|path| !path.is_empty()).collect();
    #[cfg(all(test, windows))]
    let walked = paths.len();
    paths.sort_unstable();
    paths.dedup();
    // What is behind a link is not a file of the folder (`Ways`).
    paths.retain(|path| !ways.through_a_link(path));
    if !own.is_empty() {
        paths.retain(|path| !own.iter().any(|place| Path::new(&*crate::os_fs::os_str_from_bytes(path)).starts_with(place)));
    }
    if !now_ignored.is_empty() {
        paths.retain(|path| now_ignored.binary_search(path).is_err());
    }
    if paths.len() > limits.max_files {
        return Err(Error::TooBig { what: too_many_files(limits), files: paths.len(), bytes: 0 });
    }
    let mut looks = Looks::new(repo, &own);
    #[cfg(windows)]
    {
        looks.changes_from = (paths.len() <= restored_times::MOST_LOOKED_AT).then(|| repo.top.clone());
    }
    let mut bytes = 0u64;
    let mut left_out = Vec::new();
    for path in &paths {
        // A repository inside this one is listed as a folder, and kept as the commit it is at.
        let meta = std::fs::symlink_metadata(repo.top.join(crate::os_fs::os_str_from_bytes(path)));
        looks.add(path, meta.as_ref().ok(), true);
        // On Windows the times above are the write time and the time the file was made, and a write that puts the write time back moves neither: the change time, which does move, is part of the look
        // (`restored_times`), so that a file written again with as many bytes is not a folder that looks as it did, whose kept tree would be given again. Not for a project of more files than are looked at there.
        #[cfg(windows)]
        if paths.len() <= restored_times::MOST_LOOKED_AT
            && meta.as_ref().is_ok_and(|meta| meta.is_file())
            && let Some(changed) = restored_times::change_nanos(&repo.top.join(crate::os_fs::os_str_from_bytes(path)))
        {
            looks.bytes(&changed.to_le_bytes());
        }
        let Ok(meta) = meta else { continue };
        if meta.is_file() && meta.len() > limits.max_file {
            left_out.push(path.to_vec());
        } else if !meta.is_dir() {
            bytes += meta.len();
        }
    }
    if bytes > limits.max_bytes {
        return Err(Error::TooBig { what: too_many_bytes(limits), files: paths.len(), bytes });
    }
    drop(now_ignored);
    let links = remember_links(repo, ways.links, skipped);
    Ok(Survey { left_out, links, ignored, looks: looks.finish(), #[cfg(windows)] began, #[cfg(all(test, windows))] walked })
}

/// The links that surveys found in a folder (`Ways`), by the folder's top, as git prints their paths. Git for Windows walks into a junction as into a folder, and one that leads back up is
/// walked until the paths are too long (more than a hundred names for each file of the folder, and a second or more of git's time for each snapshot), which only a survey that has
/// the link already can keep git from. The first survey of a folder in a run finds it; the ones after it are told to leave it out.
fn known_links() -> &'static std::sync::Mutex<HashMap<PathBuf, Vec<Vec<u8>>>> {
    static KNOWN: std::sync::OnceLock<std::sync::Mutex<HashMap<PathBuf, Vec<Vec<u8>>>>> = std::sync::OnceLock::new();
    KNOWN.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// What the links that a folder had when it was surveyed last are now: those that are still links. A folder that was a link and is a folder again is walked as one, and a link that is gone is
/// forgotten. Nothing is found on a system where git does not walk into a link (`Ways`), so there is nothing to ask of the disk.
fn links_to_skip(repo: &Repo) -> Vec<Vec<u8>> {
    let Ok(mut known) = known_links().lock() else { return Vec::new() };
    let Some(links) = known.get_mut(&repo.top) else { return Vec::new() };
    links.retain(|link| std::fs::symlink_metadata(repo.top.join(crate::os_fs::os_str_from_bytes(link))).is_ok_and(|meta| meta.file_type().is_symlink()));
    let links = links.clone();
    if links.is_empty() {
        known.remove(&repo.top);
    }
    links
}

/// The most that the names of links to leave out may come to in the line that asks git: a command line has 32 767 letters on Windows, and a folder with more links than this has the
/// first of them left out and git walks into the rest, as it did.
const SKIPPED_MOST: usize = 8 << 10;

/// What is added to the question to git for the list of the folder's files to leave out `links` (as git prints them): a pathspec of the whole folder and one `:(exclude,literal)` for each link, so
/// that git does not walk into it and nothing in a name is read as a pattern. A link whose name is not text, or that would take the line over `SKIPPED_MOST`, is not left out.
fn skip_words(links: &[Vec<u8>]) -> Vec<String> {
    let mut words = Vec::new();
    let mut size = 0;
    for link in links {
        let Ok(name) = std::str::from_utf8(link) else { continue };
        if size + name.len() > SKIPPED_MOST {
            break;
        }
        size += name.len();
        words.push(format!(":(exclude,literal){name}"));
    }
    if !words.is_empty() {
        words.insert(0, ".".to_string());
        words.insert(0, "--".to_string());
    }
    words
}

/// The links of a folder as the survey that has just been made has them, for `make_tree` and for the next survey: those it found as the names came, and those it left out of the list (git
/// does not walk into them, so it cannot find them again).
fn remember_links(repo: &Repo, found: Vec<Vec<u8>>, skipped: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut links = found;
    for link in skipped {
        if !links.contains(&link) {
            links.push(link);
        }
    }
    if let Ok(mut known) = known_links().lock() {
        if links.is_empty() {
            known.remove(&repo.top);
        } else {
            known.insert(repo.top.clone(), links.clone());
        }
    }
    links
}

/// How a refusal words why, for these limits: the note that says it once is only about what is said here.
fn too_many_files(limits: &Limits) -> String {
    format!("more than {} files", limits.max_files)
}

fn too_many_bytes(limits: &Limits) -> String {
    format!("more than {} of files", crate::figures::size_words(limits.max_bytes))
}

/// The file that a note of a checkpoint says was not read, in the words that git has for it (`unable to index file 'a.txt'`, `open("a.txt"): Permission
/// denied`); none for a note that is about no file.
fn unread_file(note: &str) -> Option<&str> {
    let note = note.strip_prefix("not read: ")?;
    if let Some(rest) = note.strip_prefix("unable to index file ") {
        return Some(rest.strip_prefix('\'').and_then(|quoted| quoted.strip_suffix('\'')).unwrap_or(rest));
    }
    let rest = note.strip_prefix("open(\"")?;
    Some(&rest[..rest.rfind("\")")?])
}

/// The tree of the working tree as it is now. Nothing of the person's is touched: git works on a copy of the index.
fn write_tree(repo: &Repo) -> Result<Tree> {
    make_tree(repo, survey(repo)?)
}

/// The trees that snapshots made of folders, by the folder's store (its git folder), with how the files looked then: a folder that looks as it did is the tree that was made of
/// it, and neither `add` nor `write-tree` is asked of git a second time (two calls of its seven, at a third of a second to half a second each on a PC).
struct Kept {
    looks: u128,
    tree: String,
    left_out: Vec<String>,
}

fn kept_trees() -> &'static std::sync::Mutex<HashMap<PathBuf, Kept>> {
    static KEPT: std::sync::OnceLock<std::sync::Mutex<HashMap<PathBuf, Kept>>> = std::sync::OnceLock::new();
    KEPT.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// The tree of the working tree for a snapshot, and whether it is one that was kept. A folder that looks as it did when a tree was made of it has that tree; any other is
/// made by git, and kept when nothing was left unread of it. A store that was made again has none of what was kept of the old one.
fn tree_for_snapshot(repo: &Repo) -> Result<(Tree, bool)> {
    let seen = survey(repo)?;
    let looks = seen.looks;
    if let Some(looks) = looks.filter(|_| !repo.recreated) {
        let kept = kept_trees().lock().ok().and_then(|map| map.get(&repo.git_dir).filter(|kept| kept.looks == looks).map(|kept| (kept.tree.clone(), kept.left_out.clone())));
        if let Some((id, left_out)) = kept.filter(|_| !written_unseen(repo, &seen)) {
            return Ok((Tree { id, left_out, notes: Vec::new() }, true));
        }
    }
    let tree = make_tree(repo, seen)?;
    if let (Some(looks), true, Ok(mut map)) = (looks, tree.notes.is_empty(), kept_trees().lock()) {
        map.insert(repo.git_dir.clone(), Kept { looks, tree: tree.id.clone(), left_out: tree.left_out.clone() });
    }
    Ok((tree, false))
}

/// The files of the index at `index` that a git on Windows cannot tell are changed, and are (b2103, `restored_times`), but for those that a snapshot does not keep.
#[cfg(windows)]
fn hidden_writes(repo: &Repo, index: &Path, left_out: &[Vec<u8>], own: &[PathBuf]) -> Vec<Vec<u8>> {
    let mut hidden = restored_times::hidden_writes(&repo.top, index);
    hidden.retain(|path| !left_out.contains(path) && !own.iter().any(|place| Path::new(&*crate::os_fs::os_str_from_bytes(path)).starts_with(place)));
    hidden
}

/// Whether a folder that looks as it did has a file that was written again with as many bytes and has its time put back. The looks of a file on Windows have no time that a write moves
/// (the `ctime` of its metadata is the write time), so such a folder looks as it did, and the tree that was kept of it would be the turn's end: a turn that wrote it has no change, and
/// Undo All leaves it as it is (b2103, `restored_times`, which the tree that git makes has but the one that is kept does not). Where a write moves the `ctime` there is nothing to look for.
fn written_unseen(repo: &Repo, seen: &Survey) -> bool {
    #[cfg(windows)]
    {
        !hidden_writes(repo, &repo.git_dir.join("index"), &seen.left_out, &agents_own(repo)).is_empty()
    }
    #[cfg(not(windows))]
    {
        let _ = (repo, seen);
        false
    }
}

/// What was kept of a folder's trees is not to be trusted any more (a commit was not made of it).
fn forget_tree(repo: &Repo) {
    if let Ok(mut map) = kept_trees().lock() {
        map.remove(&repo.git_dir);
    }
}

/// The tree that git makes of the files that `survey` looked at.
fn make_tree(repo: &Repo, mut seen: Survey) -> Result<Tree> {
    let index = TempIndex::new(repo)?;
    let git = repo.git().with_index(&index.path);
    // The index that git works on is a copy of the store's own, which `survey` has just been asked what it ignores: the same answer is taken, and no second `ls-files` is started for it.
    let ignored = std::mem::take(&mut seen.ignored);
    if !ignored.is_empty() {
        git.ask_with(&["update-index", "--force-remove", "-z", "--stdin"], Some(ignored))?;
    }
    let mut notes = Vec::new();
    let mut left_out = Vec::new();
    // An agent's own folder is not added either. It is not told as left out (it is not the person's and is nothing to look for), and a tracked
    // file in it stays as the index has it, the same at the start and at the end of a turn, so that a turn never has it among its changes.
    let own = agents_own(repo);
    // A file that was written again with as many bytes and has its time put back is the same file to a git that goes by the times that the index kept, which on Windows are not
    // moved by a write (b2103, `restored_times`): its entry is taken out of the copy of the index, so that `add` below has none to go by the stat of and reads the file. Nothing is asked of git for a turn that has none.
    #[cfg(windows)]
    {
        let hidden = hidden_writes(repo, &index.path, &seen.left_out, &own);
        if !hidden.is_empty() {
            let mut names = Vec::new();
            for path in &hidden {
                names.extend_from_slice(path);
                names.push(0);
            }
            // Where this is not done (git says no), the entry stays as the index has it: the snapshot is what it was.
            let _ = git.say(&["update-index", "--force-remove", "-z", "--stdin"], Some(names));
        }
    }
    let plain = seen.left_out.is_empty() && own.is_empty() && seen.links.is_empty();
    let asked: &[&str] = if plain { &["add", "-A", "--ignore-errors"] } else { &["add", "-A", "--ignore-errors", "--pathspec-from-file=-", "--pathspec-file-nul"] };
    let said = if plain {
        git.say(asked, None)?
    } else {
        // What is left out is taken out of the index too (it may be a tracked file), and kept out of what is added.
        let mut names = Vec::new();
        for path in &seen.left_out {
            names.extend_from_slice(path);
            names.push(0);
            left_out.push(String::from_utf8_lossy(path).into_owned());
        }
        if !names.is_empty() {
            git.ask_with(&["update-index", "--force-remove", "-z", "--stdin"], Some(names))?;
        }
        let mut specs = b".\0".to_vec();
        for path in &seen.left_out {
            specs.extend_from_slice(b":(exclude,literal)");
            specs.extend_from_slice(path);
            specs.push(0);
        }
        for place in &own {
            specs.extend_from_slice(b":(exclude,literal)");
            specs.extend_from_slice(&git_spelling(place));
            specs.push(0);
        }
        // A link is not walked into: what is behind it is not the project's, and git for Windows would add it.
        for link in &seen.links {
            specs.extend_from_slice(b":(exclude,literal)");
            specs.extend_from_slice(link);
            specs.push(0);
        }
        git.say(asked, Some(specs))?
    };
    if said.code != 0 {
        // `--ignore-errors` adds what it can and still fails: the files it could not read are not in the tree, and are
        // told. A failure that names no file is a real one.
        let unread: Vec<&str> = said
            .err
            .lines()
            .filter(|line| line.contains("unable to index") || line.contains("Permission denied") || line.contains("No such file"))
            .collect();
        if unread.is_empty() && !said.err.contains("adding files failed") {
            return Err(failure(asked, said.code, said.signal, &said.err));
        }
        for line in unread {
            notes.push(format!("not read: {}", line.trim_start_matches("error: ")));
        }
    }
    let id = git.text(&["write-tree"])?;
    if repo.shadow {
        index.keep_warm(&repo.git_dir);
        // As old as the snapshot began, so that a file that is written while it reads is looked at by the next one (`restored_times::as_old_as`).
        #[cfg(windows)]
        restored_times::as_old_as(&repo.git_dir.join("index"), seen.began);
    }
    Ok(Tree { id, left_out, notes })
}

/// The commit message: a line that says what it is, then what was not kept.
fn message_of(scope: &str, label: &str, tree: &Tree) -> String {
    let mut message = format!("cursio checkpoint {scope} {label}\n\n");
    let plain = |text: &str| !text.contains(|c: char| c.is_control());
    for path in tree.left_out.iter().filter(|path| plain(path)).take(200) {
        message.push_str(&format!("left-out: {path}\n"));
    }
    for note in tree.notes.iter().filter(|note| plain(note)).take(20) {
        message.push_str(&format!("note: {note}\n"));
    }
    message
}

/// What the next number is in a scope.
fn next_number(repo: &Repo, scope: &str) -> Result<u32> {
    let names = repo.git().text(&["for-each-ref", "--format=%(refname)", &format!("{NAMESPACE}{scope}")])?;
    Ok(names.lines().filter_map(|name| name.rsplit('/').next()?.parse::<u32>().ok()).max().unwrap_or(0) + 1)
}

/// The number that `next_number` says for the refs of one `for-each-ref` that was asked with the name first (`ledger_in`): the same names, the same
/// last piece of each, and every ref counts, also one that is no checkpoint of ours and so is not in the list.
fn next_after(text: &str) -> u32 {
    let names = text.split('\u{1e}').filter_map(|record| record.trim_start_matches('\n').split('\u{1f}').next());
    names.filter_map(|name| name.rsplit('/').next()?.parse::<u32>().ok()).max().unwrap_or(0) + 1
}

/// How the ref of a checkpoint is numbered.
#[derive(Clone, Copy)]
enum Number {
    /// By asking git for the highest number there is in the scope.
    Ask,
    /// By this number first, which the caller has from the list of the scope that it read a moment ago (so that git is not asked for it again); when that one is taken, by asking.
    Try(u32),
    /// By this number, which the caller has from the checkpoint that this process made last in the scope, and by none else: a number that is taken says that the scope has been
    /// worked in by another, and the caller is to read the list of it.
    Only(u32),
}

/// The error of a number that was always taken.
fn always_taken() -> Error {
    Error::Git("update-ref: the number was always taken".to_string())
}

/// Makes the commit of a tree and the ref that keeps it. `head` is what HEAD was at (the repository has it from when it was opened: no question of git is asked for it). `first`
/// is the number that the caller already knows to be the next, from the one `for-each-ref` it asked for the turns: the first try takes it and the ones after it (a ref made
/// meanwhile, which `update-ref` does not overwrite) ask again, so that two makers never take one number.
fn commit(repo: &Repo, scope: &str, label: &str, tree: &Tree, head: Option<String>, first: Option<u32>) -> Result<Checkpoint> {
    numbered(repo, scope, label, tree, head, first.map_or(Number::Ask, Number::Try))?.ok_or_else(always_taken)
}

/// Makes the commit of a tree and the ref that keeps it, numbered as `number` says: none when the number of `Only` is taken.
fn numbered(repo: &Repo, scope: &str, label: &str, tree: &Tree, head: Option<String>, number: Number) -> Result<Option<Checkpoint>> {
    let git = repo.git();
    let mut args = vec!["-c", "commit.gpgsign=false", "commit-tree", tree.id.as_str()];
    if let Some(head) = &head {
        args.extend(["-p", head.as_str()]);
    }
    args.extend(["-F", "-"]);
    let commit = String::from_utf8_lossy(&git.ask_with(&args, Some(message_of(scope, label, tree).into_bytes()))?)
        .trim()
        .to_string();
    for attempt in 0..8 {
        let n = match number {
            Number::Try(n) | Number::Only(n) if attempt == 0 => n,
            _ => next_number(repo, scope)?,
        };
        let name = format!("{NAMESPACE}{scope}/{n}");
        // An empty old value is "there is no such ref": two makers at once do not take one number.
        let asked = ["update-ref", name.as_str(), commit.as_str(), ""];
        let said = git.say(&asked, None)?;
        if said.code == 0 {
            let (turn, kind) = label_parts(label);
            let made = Checkpoint {
                scope: scope.to_string(),
                n,
                label: label.to_string(),
                kind,
                turn,
                commit,
                tree: tree.id.clone(),
                at: now(),
                head: head.clone(),
                left_out: tree.left_out.clone(),
                notes: tree.notes.clone(),
            };
            noted(repo, scope, &made);
            return Ok(Some(made));
        }
        // A number that is taken, or a lock that another maker holds, says `exists` or `lock`. A folder that cannot be made for the scope's name (Windows keeps `con` and the like for devices)
        // says `lock` as well, and no other try makes it: that is the failure, in git's words.
        let taken = (said.err.contains("exists") || said.err.contains("lock")) && !said.err.contains("unable to create directory");
        if !taken {
            return Err(failure(&asked, said.code, said.signal, &said.err));
        }
        if matches!(number, Number::Only(_)) {
            return Ok(None);
        }
    }
    Err(always_taken())
}

/// For each store (its git folder) and scope, the highest number of a ref and the highest turn.
type KnownNumbers = HashMap<(PathBuf, String), (u32, u32)>;

/// What this process knows of the numbers in the scopes that it has made checkpoints in, by the store and the scope: the highest number of a ref, and the highest turn. A
/// scope is the Thread's own, and the next turn of it goes on from where this process left it (`Number::Only`), so that its list is not read again.
fn numbers() -> &'static std::sync::Mutex<KnownNumbers> {
    static NUMBERS: std::sync::OnceLock<std::sync::Mutex<KnownNumbers>> = std::sync::OnceLock::new();
    NUMBERS.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// What a list of a scope says of its numbers: kept as what is known (`noted` goes on from it).
fn listed(repo: &Repo, scope: &str, list: &[Checkpoint]) -> (u32, u32) {
    let known = (list.iter().map(|one| one.n).max().unwrap_or(0), list.iter().filter_map(|one| one.turn).max().unwrap_or(0));
    if let Ok(mut map) = numbers().lock() {
        map.insert((repo.git_dir.clone(), scope.to_string()), known);
    }
    known
}

/// A checkpoint was made: the numbers of its scope, where they are known, are at least its own.
fn noted(repo: &Repo, scope: &str, made: &Checkpoint) {
    if let Ok(mut map) = numbers().lock()
        && let Some(known) = map.get_mut(&(repo.git_dir.clone(), scope.to_string()))
    {
        *known = (known.0.max(made.n), known.1.max(made.turn.unwrap_or(0)));
    }
}

/// The numbers of a scope as this process left them; none for a scope that it did not make a checkpoint in, and for a store that was made again.
fn recalled(repo: &Repo, scope: &str) -> Option<(u32, u32)> {
    if repo.recreated {
        return None;
    }
    numbers().lock().ok()?.get(&(repo.git_dir.clone(), scope.to_string())).copied()
}

/// What this process knows of a scope is not to be relied on any more.
fn forgotten(repo: &Repo, scope: &str) {
    if let Ok(mut map) = numbers().lock() {
        map.remove(&(repo.git_dir.clone(), scope.to_string()));
    }
}

/// The turn and the kind that a label says: `3-end` is the end of turn 3.
fn label_parts(label: &str) -> (Option<u32>, Kind) {
    let Some((turn, what)) = label.split_once('-') else { return (None, Kind::Other) };
    let Ok(turn) = turn.parse::<u32>() else { return (None, Kind::Other) };
    match what {
        "start" => (Some(turn), Kind::Start),
        "end" => (Some(turn), Kind::End),
        "before-undo" => (Some(turn), Kind::BeforeUndo),
        "after-undo" => (Some(turn), Kind::AfterUndo),
        _ => (None, Kind::Other),
    }
}

fn snapshot_in(repo: &Repo, scope: &str, label: &str) -> Result<Checkpoint> {
    snapshot_numbered(repo, scope, label, Number::Ask)?.ok_or_else(always_taken)
}

/// A snapshot of the folder, numbered as `number` says (none when the number of `Only` is taken). HEAD is what `repo` was opened at: no question of git, so none is
/// asked beside the tree. The tree of a folder that looks as it did is not made again (`tree_for_snapshot`).
fn snapshot_numbered(repo: &Repo, scope: &str, label: &str, number: Number) -> Result<Option<Checkpoint>> {
    word(scope)?;
    word(label)?;
    commit_made(repo, scope, label, tree_for_snapshot(repo)?, number)
}

/// The commit of a tree that `tree_for_snapshot` gave, numbered as `number` says (none when the number of `Only` is taken). Where a commit cannot be made of a tree that was
/// kept (git no longer has it: the store was cleaned, or made again) the folder is looked at and made a tree of anew.
fn commit_made(repo: &Repo, scope: &str, label: &str, (tree, kept): (Tree, bool), number: Number) -> Result<Option<Checkpoint>> {
    let head = repo.head();
    match numbered(repo, scope, label, &tree, head.clone(), number) {
        Err(_) if kept => {
            forget_tree(repo);
            numbered(repo, scope, label, &write_tree(repo)?, head, number)
        }
        made => made,
    }
}

/// Takes a checkpoint of the project that `root` is in (the whole of it, from the top of its working tree), with
/// the limits that are the default. Nothing in the working tree, the index or the branches changes by it.
pub fn snapshot(root: &Path, scope: &str, label: &str) -> Result<Checkpoint> {
    snapshot_with(root, scope, label, &Limits::default())
}

pub fn snapshot_with(root: &Path, scope: &str, label: &str, limits: &Limits) -> Result<Checkpoint> {
    word(scope)?;
    word(label)?;
    snapshot_in(&Repo::open_or_shadow(root, limits)?, scope, label)
}

// ---- listing ----------------------------------------------------------------------------------------------------

/// What one `for-each-ref` of a scope told: its checkpoints, and the number that would come after all of its refs.
struct Ledger {
    all: Vec<Checkpoint>,
    next: u32,
}

fn ledger_in(repo: &Repo, scope: &str) -> Result<Ledger> {
    word(scope)?;
    // The name comes first in each record: `next_after` reads the numbers out of the same answer that the list is read from.
    // The parent comes after the message, which is the one field that is of many lines: a record that lacks it is read as one with no head.
    let format = "--format=%(refname)%1f%(objectname)%1f%(tree)%1f%(committerdate:unix)%1f%(contents)%1f%(parent)%1e";
    let text = repo.git().text(&["for-each-ref", format, &format!("{NAMESPACE}{scope}")])?;
    Ok(Ledger { all: parse_list(&text), next: next_after(&text) })
}

fn list_in(repo: &Repo, scope: &str) -> Result<Vec<Checkpoint>> {
    ledger_in(repo, scope).map(|ledger| ledger.all)
}

/// The checkpoints that `for-each-ref` told, in the order they were made.
fn parse_list(text: &str) -> Vec<Checkpoint> {
    let mut found = Vec::new();
    for record in text.split('\u{1e}') {
        let mut field = record.trim_start_matches('\n').split('\u{1f}');
        let (Some(name), Some(commit), Some(tree), Some(at), Some(message)) =
            (field.next(), field.next(), field.next(), field.next(), field.next())
        else {
            continue;
        };
        let parent = field.next().unwrap_or("");
        let Some((scope, n)) = name.strip_prefix(NAMESPACE).and_then(|rest| rest.rsplit_once('/')) else { continue };
        let Ok(n) = n.parse::<u32>() else { continue };
        let mut lines = message.lines();
        let Some(label) = lines
            .next()
            .and_then(|head| head.strip_prefix("cursio checkpoint "))
            .and_then(|head| head.strip_prefix(scope))
            .and_then(|head| head.strip_prefix(' '))
        else {
            continue;
        };
        let (mut left_out, mut notes) = (Vec::new(), Vec::new());
        for line in lines {
            if let Some(path) = line.strip_prefix("left-out: ") {
                left_out.push(path.to_string());
            } else if let Some(note) = line.strip_prefix("note: ") {
                notes.push(note.to_string());
            }
        }
        let (turn, kind) = label_parts(label);
        found.push(Checkpoint {
            scope: scope.to_string(),
            n,
            label: label.to_string(),
            kind,
            turn,
            commit: commit.to_string(),
            tree: tree.to_string(),
            at: at.trim().parse().unwrap_or(0),
            head: parent.split_whitespace().next().filter(|id| is_id(id)).map(str::to_string),
            left_out,
            notes,
        });
    }
    found.sort_by(|a, b| (&a.scope, a.n).cmp(&(&b.scope, b.n)));
    found
}

/// The checkpoints of a scope, in the order they were made.
pub fn list(root: &Path, scope: &str) -> Result<Vec<Checkpoint>> {
    list_in(&Repo::open_or_shadow(root, &Limits::default())?, scope)
}

/// The scopes that have checkpoints in this project.
pub fn scopes(root: &Path) -> Result<Vec<String>> {
    scopes_in(&Repo::open_or_shadow(root, &Limits::default())?)
}

fn scopes_in(repo: &Repo) -> Result<Vec<String>> {
    let names = repo.git().text(&["for-each-ref", "--format=%(refname)", NAMESPACE.trim_end_matches('/')])?;
    let mut found: Vec<String> = names
        .lines()
        .filter_map(|name| name.strip_prefix(NAMESPACE)?.rsplit_once('/').map(|(scope, _)| scope.to_string()))
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// The turns of a scope, by their numbers, with the latest checkpoint of each kind.
pub fn turns(root: &Path, scope: &str) -> Result<Vec<Turn>> {
    Ok(turns_of(&list(root, scope)?))
}

fn turns_of(all: &[Checkpoint]) -> Vec<Turn> {
    let mut by_number: BTreeMap<u32, Turn> = BTreeMap::new();
    for one in all {
        let Some(n) = one.turn else { continue };
        let turn = by_number.entry(n).or_insert(Turn { n, start: None, end: None });
        match one.kind {
            Kind::Start => turn.start = Some(one.clone()),
            Kind::End => turn.end = Some(one.clone()),
            _ => {}
        }
    }
    by_number.into_values().collect()
}

/// The latest checkpoint of a scope with this label.
pub fn find(root: &Path, scope: &str, label: &str) -> Result<Checkpoint> {
    let all = list(root, scope)?;
    match all.iter().rev().find(|one| one.label == label) {
        Some(one) => Ok(one.clone()),
        None => Err(Error::Missing(no_checkpoint_words(scope, label, &all))),
    }
}

/// How many names a sentence about what a scope has gives before it says how many more there are.
const MOST_NAMED: usize = 5;

/// Items as a sentence names them: `a`, `a and b`, `a, b and c`. Of more than `most`, the latest `most` and `and 7 more (cursio checkpoint list)`:
/// a long-lived scope has hundreds, and what a person just did is at the end of them.
fn sentence_list(items: &[String], most: usize) -> String {
    let shown = items.len().min(most);
    let (hidden, shown) = (items.len() - shown, &items[items.len() - shown..]);
    if hidden > 0 {
        return format!("{} and {hidden} more (cursio checkpoint list)", shown.join(", "));
    }
    match shown {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The labels that a scope has, each once, in the order of their latest: `find` takes the latest of a label that was made again.
fn distinct_labels(all: &[Checkpoint]) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for one in all {
        labels.retain(|label| *label != one.label);
        labels.push(one.label.clone());
    }
    labels
}

/// What a verb says of a label that its scope does not have: what the scope has instead (F23: `diff 1 2` took the numbers of the list for names,
/// and said only that there was no such checkpoint).
fn no_checkpoint_words(scope: &str, label: &str, all: &[Checkpoint]) -> String {
    if all.is_empty() {
        return no_checkpoints_words(scope);
    }
    format!("no checkpoint called {label} in {scope}; its checkpoints are {}", sentence_list(&distinct_labels(all), MOST_NAMED))
}

fn no_checkpoints_words(scope: &str) -> String {
    format!("{scope} has no checkpoints (cursio checkpoint list shows what the project has)")
}

// ---- what changed -----------------------------------------------------------------------------------------------

/// `git diff-tree -z --raw` as it is read: `:100644 100755 OLD NEW M\0path\0`, and two paths for a rename.
fn parse_raw(bytes: &[u8]) -> Vec<FileChange> {
    let mut parts = bytes.split(|byte| *byte == 0);
    let mut found = Vec::new();
    let text = |bytes: &[u8]| (String::from_utf8_lossy(bytes).into_owned(), std::str::from_utf8(bytes).is_ok());
    while let Some(meta) = parts.next() {
        let Some(meta) = std::str::from_utf8(meta).ok().and_then(|meta| meta.strip_prefix(':')) else { continue };
        let mut field = meta.split(' ');
        let (Some(old_mode), Some(new_mode), Some(old_id), Some(new_id), Some(status)) =
            (field.next(), field.next(), field.next(), field.next(), field.next())
        else {
            continue;
        };
        let renamed = status.starts_with(['R', 'C']);
        let Some(first) = parts.next() else { break };
        let second = if renamed { parts.next() } else { None };
        let entry = |mode: &str, id: &str| {
            let mode = u32::from_str_radix(mode, 8).ok().filter(|mode| *mode != 0)?;
            Some(Entry { mode, id: id.to_string() })
        };
        let kind = match status.chars().next() {
            Some('A') => ChangeKind::Added,
            Some('D') => ChangeKind::Deleted,
            Some('M') => ChangeKind::Modified,
            Some('T') => ChangeKind::TypeChanged,
            Some('R') => ChangeKind::Renamed,
            Some('C') => ChangeKind::Added,
            _ => continue,
        };
        let (path, path_ok) = text(second.unwrap_or(first));
        let from = second.map(|_| text(first));
        found.push(FileChange {
            path,
            utf8: path_ok && from.as_ref().is_none_or(|(_, from_ok)| *from_ok),
            from: from.map(|(from, _)| from),
            kind,
            old: entry(old_mode, old_id),
            new: entry(new_mode, new_id),
        });
    }
    found
}

fn raw_diff(git: &Git, a: &str, b: &str, renames: bool) -> Result<Vec<FileChange>> {
    for id in [a, b] {
        if !is_id(id) {
            return Err(Error::Missing(format!("`{id}` is not an object name")));
        }
    }
    let how = if renames { "-M" } else { "--no-renames" };
    git.ask(&["diff-tree", "-r", "-z", "--raw", "--no-abbrev", "--no-commit-id", how, a, b]).map(|out| parse_raw(&out))
}

/// Paths that were in tree `a` and are missing from tree `b` only because an ignore rule in `b` covers them.
fn newly_ignored_between(repo: &Repo, a: &str, b: &str) -> Result<Vec<Vec<u8>>> {
    let changes = raw_diff(&repo.git(), a, b, false)?;
    newly_ignored_among(repo, &changes, a, b)
}

/// `newly_ignored_between` for a caller that has the diff of `a` and `b` read without renames already (`raw_diff` with `false`): git is not asked for it again.
fn newly_ignored_among(repo: &Repo, changes: &[FileChange], a: &str, b: &str) -> Result<Vec<Vec<u8>>> {
    if !changes.iter().any(|change| change.kind == ChangeKind::Deleted) {
        return Ok(Vec::new());
    }
    // New and for this person alone: a name that is taken (a folder or a link that someone made first in a temporary folder that is
    // anyone's) is never the one used, for `checkout-index -f` below puts the ignore files of the checkpoint into it.
    let scratch = crate::atomic_file::fresh_private_folder(&std::env::temp_dir(), "cursio-ignore")
        .map_err(|error| Error::Git(format!("ignore worktree: {}", crate::io_words::why(&error))))?;
    struct Clean(PathBuf);
    impl Drop for Clean {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _clean = Clean(scratch.clone());
    let index = TempIndex::empty(repo)?;
    let probe = Git {
        dir: scratch.clone(),
        git_dir: Some(repo.git_dir.clone()),
        work_tree: Some(scratch),
        timeout: repo.limits.timeout,
        index: Some(index.path.clone()),
    };
    probe.ask(&["read-tree", b])?;
    let ignore_files = probe.ask(&["ls-files", "-z", "--", ":(glob)**/.gitignore"])?;
    if !ignore_files.is_empty() {
        probe.ask_with(&["checkout-index", "-f", "-z", "--stdin"], Some(ignore_files))?;
    }
    probe.ask(&["read-tree", a])?;
    let ignored_in_b = probe.ask(&["ls-files", "-z", "--cached", "-i", "--exclude-standard"])?;
    if ignored_in_b.is_empty() {
        return Ok(Vec::new());
    }
    probe.ask(&["read-tree", b])?;
    let still_in_b = probe.ask(&["ls-files", "-z", "--cached"])?;
    let mut in_b: Vec<&[u8]> = still_in_b.split(|byte| *byte == 0).filter(|path| !path.is_empty()).collect();
    in_b.sort_unstable();
    let mut out: Vec<Vec<u8>> = ignored_in_b
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty() && in_b.binary_search(path).is_err())
        .map(<[u8]>::to_vec)
        .collect();
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// What `a` and `b` changed, leaving out paths that were in `a` only because `b`'s ignore rules had not yet covered them.
fn turn_raw_diff(repo: &Repo, a: &str, b: &str, renames: bool) -> Result<Vec<FileChange>> {
    let git = repo.git();
    // Read without renames first, which is how a path that is gone is seen as gone and not as one half of a rename.
    let plain = raw_diff(&git, a, b, false)?;
    let ignored = newly_ignored_among(repo, &plain, a, b)?;
    if ignored.is_empty() {
        // A rename is a path that is gone and one that is new, so where none is gone the diff that was read says what `-M` would say, and git is asked once and not twice.
        return if renames && plain.iter().any(|change| change.kind == ChangeKind::Deleted) { raw_diff(&git, a, b, true) } else { Ok(plain) };
    }
    let index = TempIndex::empty(repo)?;
    let trimmed = git.with_index(&index.path);
    trimmed.ask(&["read-tree", a])?;
    let mut names = Vec::new();
    for path in &ignored {
        names.extend_from_slice(path);
        names.push(0);
    }
    trimmed.ask_with(&["update-index", "--force-remove", "-z", "--stdin"], Some(names))?;
    let trimmed_a = trimmed.text(&["write-tree"])?;
    raw_diff(&git, &trimmed_a, b, renames)
}

/// The tree that what the agent did in a turn is counted from. It is the tree the turn began with, except where git itself moved files while the turn went (a pull, a merge, a rebase, a
/// checkout, a stash that came back): the two ends of the turn then stood on different commits (`Checkpoint::head`), and what the head's own change put in the folder is not the agent's
/// work. Those files are taken from the commit that the turn ended on, so that the list of the turn, its count, the diff that a reviewer is given and its undo hold the agent's changes
/// and not git's. What a commit made since the turn began changed is the agent's all the same, though a commit moved the head (it committed, or a rebase made its commits again), and a merge
/// commit is not read for what it changed: it holds what the other side did. A turn whose ends stood on one commit, or one of whose ends has none (no commit yet, no repository), is counted
/// from its own start, as it always was. Where git moved the head back (a reset, a checkout of an older commit) the files that it changed are taken for git's.
fn base_in(repo: &Repo, start: &Checkpoint, end: &Checkpoint) -> Result<String> {
    let (Some(from), Some(to)) = (start.head.as_deref(), end.head.as_deref()) else { return Ok(start.tree.clone()) };
    if from == to {
        return Ok(start.tree.clone());
    }
    let git = repo.git();
    // Read without renames: a path is moved by git or it is not.
    let moved = raw_diff(&git, from, to, false)?;
    if moved.is_empty() {
        return Ok(start.tree.clone());
    }
    let made = made_since(&git, from, to, start.at)?;
    let (mut gone, mut put) = (Vec::new(), Vec::new());
    for change in moved.iter().filter(|change| change.utf8 && !made.contains(change.path.as_bytes())) {
        match &change.new {
            Some(entry) => put.extend(format!("{:o} {}\t{}\0", entry.mode, entry.id, change.path).into_bytes()),
            None => gone.extend(format!("0 {}\t{}\0", "0".repeat(change.old.as_ref().map_or(40, |old| old.id.len())), change.path).into_bytes()),
        }
    }
    if gone.is_empty() && put.is_empty() {
        return Ok(start.tree.clone());
    }
    let index = TempIndex::empty(repo)?;
    let overlaid = git.with_index(&index.path);
    overlaid.ask(&["read-tree", start.tree.as_str()])?;
    // What is taken away goes first, so that a file that became a folder (or a folder that became a file) is replaced by what stands there now. `--index-info` reads standard input as soon as
    // it is met and must be the last of the arguments, so `-z` (the names end in NUL) comes before it.
    gone.extend(put);
    overlaid.ask_with(&["update-index", "-z", "--replace", "--index-info"], Some(gone))?;
    overlaid.text(&["write-tree"])
}

/// The paths that the commits between two heads changed, of those that were made no earlier than `since` (seconds since 1970), merges not counted: what the agent committed, or what a rebase wrote again.
fn made_since(git: &Git, from: &str, to: &str, since: i64) -> Result<std::collections::HashSet<Vec<u8>>> {
    for id in [from, to] {
        if !is_id(id) {
            return Err(Error::Missing(format!("`{id}` is not an object name")));
        }
    }
    let range = format!("{from}..{to}");
    let age = format!("--max-age={since}");
    let out = git.ask(&["log", "-z", "--no-merges", "--no-renames", "--name-only", "--format=", age.as_str(), range.as_str(), "--"])?;
    Ok(out.split(|byte| *byte == 0).filter(|path| !path.is_empty()).map(<[u8]>::to_vec).collect())
}

/// `base_in` for a reader that has the project's folder and no store open (the lists of a turn's files, the reviewer's diff): the tree to compare the end of the turn with. Where it cannot be
/// made (git does not answer) it is the tree the turn began with, which is what was compared before.
pub fn turn_base(root: &Path, start: &Checkpoint, end: &Checkpoint) -> String {
    if start.head.is_none() || end.head.is_none() || start.head == end.head {
        return start.tree.clone();
    }
    Repo::open_or_shadow(root, &Limits::default()).and_then(|repo| base_in(&repo, start, end)).unwrap_or_else(|_| start.tree.clone())
}

/// The files that git brought in during a turn, by their paths: what the two ends of the turn differ in, less what the agent changed (`agent`, read from the base).
fn brought_in_by(repo: &Repo, start: &Checkpoint, end: &Checkpoint, agent: &[FileChange]) -> Result<Vec<String>> {
    let plain = turn_raw_diff(repo, &start.tree, &end.tree, true)?;
    let own: std::collections::HashSet<&str> = agent.iter().flat_map(|change| [Some(change.path.as_str()), change.from.as_deref()]).flatten().collect();
    let mut brought: Vec<String> = plain
        .iter()
        .filter(|change| change.utf8 && !own.contains(change.path.as_str()) && !change.from.as_deref().is_some_and(|from| own.contains(from)))
        .map(|change| change.path.clone())
        .collect();
    brought.sort();
    brought.dedup();
    Ok(brought)
}

/// Whether `rel` on disk right now has the same mode and blob content as `entry` in `repo`.
fn matches_disk(repo: &Repo, git: &Git, path: &str, rel: &Path, entry: &Entry) -> bool {
    let full = repo.top.join(rel);
    let Ok(meta) = std::fs::symlink_metadata(&full) else {
        return false;
    };
    if entry.mode == 0o120000 {
        if !meta.file_type().is_symlink() {
            return false;
        }
        let Ok(target) = std::fs::read_link(&full) else {
            return false;
        };
        let Ok(said) = git.say(&["hash-object", "-t", "blob", "--stdin"], Some(target.as_os_str().as_bytes().to_vec())) else {
            return false;
        };
        return said.code == 0 && String::from_utf8_lossy(&said.out).trim() == entry.id;
    }
    if !meta.is_file() {
        return false;
    }
    let exec = meta.permissions().mode() & 0o111 != 0;
    let entry_exec = entry.mode & 0o111 != 0;
    if exec != entry_exec {
        return false;
    }
    let Some(full_str) = full.to_str() else {
        return false;
    };
    let Ok(said) = git.say(&["hash-object", &format!("--path={path}"), "--", full_str], None) else {
        return false;
    };
    said.code == 0 && String::from_utf8_lossy(&said.out).trim() == entry.id
}

/// What differs between two checkpoints (by their commit or tree names): the files that the agent changed in a
/// turn, when they are its start and its end. Renames are told as renames.
pub fn turn_diff(root: &Path, a: &str, b: &str) -> Result<Vec<FileChange>> {
    let repo = Repo::open_or_shadow(root, &Limits::default())?;
    turn_raw_diff(&repo, a, b, true)
}

/// The text of one file's change between two checkpoints, as `git diff` writes it: asked for when a person opens the
/// file, not for every file of every turn.
pub fn patch(root: &Path, a: &str, b: &str, change: &FileChange) -> Result<String> {
    for id in [a, b] {
        if !is_id(id) {
            return Err(Error::Missing(format!("`{id}` is not an object name")));
        }
    }
    let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-textconv", "-M", "--src-prefix=a/", "--dst-prefix=b/", a, b, "--"];
    if let Some(from) = &change.from {
        args.push(from);
    }
    args.push(&change.path);
    let out = Repo::open_or_shadow(root, &Limits::default())?.git().ask(&args)?;
    const MOST: usize = 4 << 20;
    let mut text = String::from_utf8_lossy(&out[..out.len().min(MOST)]).into_owned();
    if out.len() > MOST {
        text.push_str("\n... the rest of the change is not shown\n");
    }
    Ok(text)
}

/// The `--numstat -z` diff between two trees or commits in the project's or shadow store.
pub fn numstat(root: &Path, a: &str, b: &str) -> Result<Vec<u8>> {
    for id in [a, b] {
        if !is_id(id) {
            return Err(Error::Missing(format!("`{id}` is not an object name")));
        }
    }
    Repo::open_or_shadow(root, &Limits::default())?
        .git()
        .ask(&["diff", "--numstat", "-z", "--no-renames", "--no-ext-diff", "--no-textconv", a, b, "--"])
}

/// The tree that the working tree is now, for comparing with, without a checkpoint of it.
pub fn tree_now(root: &Path) -> Result<String> {
    write_tree(&Repo::open_or_shadow(root, &Limits::default())?).map(|tree| tree.id)
}

// ---- undo -------------------------------------------------------------------------------------------------------

/// A path as it is written in a tree, made into one that is safe to join to the top of the project: plain names all
/// along, none of them `.git` (in any case: a Mac does not tell them apart), and written exactly as it came.
fn safe_path(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.contains('\0') {
        return None;
    }
    #[cfg(windows)]
    if !names_that_windows_reads_as_they_are(path) {
        return None;
    }
    let mut clean = PathBuf::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(name) if !name.as_bytes().eq_ignore_ascii_case(b".git") => clean.push(name),
            _ => return None,
        }
    }
    #[cfg(unix)]
    {
        (clean.to_str() == Some(path)).then_some(clean)
    }
    // A tree tells its folders with `/` and the path that is built of them has the separator of the system: it is the same path where
    // it says the same names.
    #[cfg(windows)]
    {
        (crate::os_fs::git_name(&clean) == path).then_some(clean)
    }
}

/// Whether every name in a path of a tree (`/` between them) is one that Windows takes to be what it says. It reads a backslash as a
/// separator and a colon as the start of a stream (`a:b` is a stream of the file `a`), drops the dots and the spaces at the end of a name
/// (`.git.` is `.git`), and names the folder `.git` also `GIT~1`: a tree from a Unix may have any of them, and none is written.
#[cfg(windows)]
fn names_that_windows_reads_as_they_are(path: &str) -> bool {
    !path.contains(['\\', ':']) && path.split('/').all(|name| !name.ends_with(['.', ' ']) && !name.eq_ignore_ascii_case("git~1"))
}

/// Whether every folder on the way to `rel` is a folder and not a link, making the ones that are not there when
/// `make` says so. A link on the way is not followed: what is behind it may be anywhere.
fn way_is_plain(top: &Path, rel: &Path, make: bool) -> std::io::Result<bool> {
    let mut at = top.to_path_buf();
    for part in rel.parent().into_iter().flat_map(Path::components) {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Ok(false),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && make => std::fs::create_dir(&at)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

/// How the name of the piece that `put` makes beside a file begins; the number of the process and the piece's number in it follow.
const UNDO_PIECE: &str = ".cursio-undo-";

/// What an Undo that was cut off with its process (`kill -9`, a power cut) leaves in the person's own folder: the piece that `put` had made beside a file and not yet moved into its place. It
/// shows in Changes as a file that nobody made, and a commit of everything takes it. Its name carries the number of the process that made it, so no write that comes makes the same name and
/// nothing else would take it away: the first `put` into a folder in each process takes away the pieces of processes that are gone (`atomic_file::clear_pieces_of_dead`).
fn clear_pieces_of_crashes(folder: &Path) {
    use std::collections::BTreeSet;
    use std::sync::Mutex;
    static LOOKED_AT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    if LOOKED_AT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(crate::os_fs::plain(folder)) {
        crate::atomic_file::clear_pieces_of_dead(folder, UNDO_PIECE);
    }
}

/// Writes a path as an entry says: made beside it and moved into place, so that a reader never sees half of it, and
/// a link that is in the way is replaced and not written through. A file that is replaced keeps the permissions it has (a
/// `secrets.json` that is 600 is not made readable by an undo), except that its executable bits are what git recorded; a file
/// that is new has what git records, which is executable or not. A link is put back as the link, and where the account may not make one (Windows without Developer Mode, for an account
/// that is no administrator) as what stands in for it (`os_fs::link_or_stand_in`): a junction for a link to a folder, a copy of the file for a link to one; the answer says which, and
/// is none for a file.
fn put(top: &Path, rel: &Path, mode: u32, content: &[u8]) -> std::io::Result<Option<crate::os_fs::Linked>> {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let full = top.join(rel);
    let there = std::fs::symlink_metadata(&full).ok();
    if there.as_ref().is_some_and(|meta| meta.is_dir()) {
        return Err(std::io::Error::other("it is a folder now"));
    }
    if let Some(folder) = full.parent() {
        clear_pieces_of_crashes(folder);
    }
    let temporary = full.with_file_name(format!("{UNDO_PIECE}{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
    let in_the_way = there.is_some();
    let mut how = None;
    let made = if mode == 0o120000 {
        let target = crate::os_fs::os_str_from_bytes(content);
        // A target that is a relative path is read from the folder of the link, and a file is copied only from within the project: what lies outside it is no file of the project.
        crate::os_fs::link_or_stand_in(Path::new(&*target), &temporary, full.parent().unwrap_or(top), Some(top)).map(|made| how = Some(made))
    } else {
        let executable = mode & 0o111 != 0;
        // Only a file that is a file: a link that is in the way has no permissions that are anyone's.
        let kept = there.filter(|meta| meta.is_file()).map(|meta| meta.permissions().mode() & 0o666);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            // What is kept is made private first, and given its permissions when it is written: it is never more open than it was.
            .mode(if kept.is_some() { 0o600 } else if executable { 0o777 } else { 0o666 })
            .open(&temporary)
            .and_then(|mut file| file.write_all(content))
            .and_then(|()| match kept {
                // The executable bit goes where the read bit is, as git's own 644 and 755 do.
                Some(bits) => crate::os_fs::set_mode(&temporary, bits | if executable { (bits & 0o444) >> 2 } else { 0 }),
                None => Ok(()),
            })
    };
    made.and_then(|()| {
        // A link to a folder (a junction, or a symbolic link) is a folder to a rename on Windows, which puts nothing over a file or a link that is there: that is taken away first.
        if cfg!(windows) && in_the_way && how.is_some() && std::fs::metadata(&temporary).is_ok_and(|meta| meta.is_dir()) {
            crate::os_fs::remove_link(&full)?;
        }
        crate::os_fs::rename_over(&temporary, &full)
    })
    .map(|()| how)
    .inspect_err(|_| {
        // What was made beside it is taken away: a file, a link, or a junction, which is taken away as a link and never with what it leads to.
        let _ = crate::os_fs::remove_link(&temporary);
    })
}

/// Takes a file away, and the folders that this leaves empty (up to the top of the project, no further).
fn take_away(top: &Path, rel: &Path) -> std::io::Result<()> {
    let full = top.join(rel);
    match std::fs::symlink_metadata(&full) {
        Ok(meta) if meta.is_dir() => return Err(std::io::Error::other("it is a folder now")),
        Ok(_) => std::fs::remove_file(&full)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut up = rel.parent();
    while let Some(folder) = up.filter(|folder| !folder.as_os_str().is_empty()) {
        if std::fs::remove_dir(top.join(folder)).is_err() {
            break;
        }
        up = folder.parent();
    }
    Ok(())
}

/// The content of objects, by their names: a batch at a time, so that a few large files are not all in memory at once.
fn blobs(git: &Git, ids: &[String]) -> Result<HashMap<String, Vec<u8>>> {
    const BATCH: u64 = 64 << 20;
    let mut wanted: Vec<&String> = ids.iter().collect();
    wanted.sort();
    wanted.dedup();
    let mut found = HashMap::new();
    if wanted.is_empty() {
        return Ok(found);
    }
    let lines = |ids: &[&String]| ids.iter().map(|id| format!("{id}\n")).collect::<String>().into_bytes();
    let sizes = git.ask_with(&["cat-file", "--batch-check"], Some(lines(&wanted)))?;
    let mut batch: Vec<&String> = Vec::new();
    let mut sized = 0u64;
    let fetch = |batch: &mut Vec<&String>, found: &mut HashMap<String, Vec<u8>>| -> Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        let bytes = git.ask_with(&["cat-file", "--batch"], Some(lines(batch)))?;
        let mut at = 0;
        for id in batch.iter() {
            let end = bytes[at..].iter().position(|byte| *byte == b'\n').map(|end| at + end);
            let size = end
                .and_then(|end| std::str::from_utf8(&bytes[at..end]).ok())
                .and_then(|header| header.rsplit(' ').next())
                .and_then(|size| size.parse::<usize>().ok())
                .ok_or_else(|| Error::Git(format!("cat-file: no content for {id}")))?;
            let start = end.unwrap_or(at) + 1;
            let content = bytes.get(start..start + size).ok_or_else(|| Error::Git(format!("cat-file: short content for {id}")))?;
            found.insert((*id).clone(), content.to_vec());
            at = start + size + 1;
        }
        batch.clear();
        Ok(())
    };
    for (id, line) in wanted.iter().zip(String::from_utf8_lossy(&sizes).lines()) {
        let mut field = line.split(' ');
        let size = match (field.next(), field.next(), field.next().and_then(|size| size.parse::<u64>().ok())) {
            (_, Some("blob"), Some(size)) => size,
            _ => return Err(Error::Missing(format!("{id} is not in the repository"))),
        };
        if !batch.is_empty() && sized + size > BATCH {
            fetch(&mut batch, &mut found)?;
            sized = 0;
        }
        batch.push(id);
        sized += size;
    }
    fetch(&mut batch, &mut found)?;
    Ok(found)
}

/// What git does to a path when it writes the file out of its blob, when it does something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Convert {
    /// A clean/smudge filter, which is a program: git runs it when it writes one, and an undo does not run programs. Left to git.
    Filter,
    /// What git does by itself besides the line ends: `$Id$` (`ident`) and the encoding (`working-tree-encoding`), with the line ends too where the path has those. What goes back is what
    /// `git cat-file --filters` makes of the blob, which is what a checkout writes.
    Own,
    /// The line ends alone: `core.autocrlf`, or an attribute that says no more of the path than its line ends (`text`, `eol`). Git writes CR LF where the blob has LF, whatever the file was before
    /// (`core.autocrlf=input` writes LF whatever it was), and a blob has LF whichever the file had (it is what git keeps of both): a file that had LF only (an agent's, a script's, one that a Mac
    /// wrote) came back longer than it was, 46 bytes as 49 (b1903), and one that had CR LF came back with LF where git is told to write that. It is written with the line ends that the file had
    /// when the checkpoint was made where the index can say them (`crlf_at_start`: the size that the file had when git last looked at it, against the length of its blob), so that a file the
    /// agent rewrote with LF, or took away, comes back as it was, byte for byte; and where it cannot, as the file that stands there now is written (`has_crlf_now`): with CR LF where that one
    /// has them, and as the blob is where it has not.
    LineEnds,
}

/// Whether `core.autocrlf` is set to anything but false: git then converts the line ends of every file it writes.
fn autocrlf_is_on(git: &Git) -> Result<bool> {
    // `config --get` ends with 1 when the key is not set, which is an answer and not a failure.
    let said = git.say(&["config", "--get", "core.autocrlf"], None)?;
    let value = String::from_utf8_lossy(&said.out).trim().to_ascii_lowercase();
    Ok(said.code == 0 && !matches!(value.as_str(), "" | "false" | "no" | "off" | "0"))
}

/// What git does to each of these paths when it writes one. A path that is not in the answer is written as its blob is.
fn conversions(git: &Git, paths: &[&str]) -> Result<HashMap<String, Convert>> {
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let mut input = Vec::new();
    for path in paths {
        input.extend_from_slice(path.as_bytes());
        input.push(0);
    }
    let out = git.ask_with(&["check-attr", "-z", "--stdin", "filter", "text", "eol", "ident", "working-tree-encoding"], Some(input))?;
    let mut parts = out.split(|byte| *byte == 0);
    let mut found: HashMap<String, Convert> = HashMap::new();
    while let (Some(path), Some(attribute), Some(value)) = (parts.next(), parts.next(), parts.next()) {
        if value == b"unspecified" || value == b"unset" {
            continue;
        }
        let path = String::from_utf8_lossy(path).into_owned();
        if attribute == b"filter" {
            // A program wins over what git does by itself.
            found.insert(path, Convert::Filter);
        } else {
            // What says no more than the line ends of a path is told from what changes its content (`$Id$`, an encoding): the first is put back as the file was.
            let wider = !matches!(attribute, b"text" | b"eol");
            let one = found.entry(path).or_insert(if wider { Convert::Own } else { Convert::LineEnds });
            if wider && *one == Convert::LineEnds {
                *one = Convert::Own;
            }
        }
    }
    if autocrlf_is_on(git)? {
        for path in paths {
            found.entry((*path).to_string()).or_insert(Convert::LineEnds);
        }
    }
    Ok(found)
}

/// Whether the file that stands at `rel` now has a CR LF in its first 64 KiB. What the agent left there is the best sign that a checkpoint has of the line ends that the file had (it keeps
/// LF for both), and git writes CR LF into a file that has them. A path that is not there, or is not a plain file, or has none is not one.
fn has_crlf_now(top: &Path, rel: &Path) -> bool {
    let path = top.join(rel);
    if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let mut head = Vec::new();
    std::fs::File::open(&path).and_then(|file| file.take(64 * 1024).read_to_end(&mut head)).is_ok() && head.windows(2).any(|pair| pair == b"\r\n")
}

/// What the index says of the files it lists: the blob of each, and the size that the file had when git last looked at it (`ls-files --debug`). The index is the one place where git keeps
/// the size of the file that a blob came from, and a file with CR LF is longer than its blob, which has LF, by a byte for each line.
fn index_sizes(git: &Git) -> Result<HashMap<String, (String, u64)>> {
    let out = git.ask(&["ls-files", "--stage", "--debug", "-z", "--full-name"])?;
    let mut found = HashMap::new();
    let mut at = 0;
    while at < out.len() {
        // `<mode> <blob> <stage>\t<path>` ends with a NUL, and `--debug` follows it with five lines, of which the last has the size.
        let Some(end) = out[at..].iter().position(|byte| *byte == 0).map(|end| at + end) else { break };
        let head = String::from_utf8_lossy(&out[at..end]).into_owned();
        at = end + 1;
        let mut size = None;
        for _ in 0..5 {
            let stop = out[at..].iter().position(|byte| *byte == b'\n').map_or(out.len(), |stop| at + stop);
            if let Some(rest) = String::from_utf8_lossy(&out[at..stop]).trim_start().strip_prefix("size:") {
                size = rest.split_whitespace().next().and_then(|size| size.parse::<u64>().ok());
            }
            at = (stop + 1).min(out.len());
        }
        let Some((fields, path)) = head.split_once('\t') else { continue };
        let mut fields = fields.split(' ');
        if let (Some(_mode), Some(blob), Some("0"), Some(size)) = (fields.next(), fields.next(), fields.next(), size) {
            found.insert(path.to_string(), (blob.to_string(), size));
        }
    }
    Ok(found)
}

/// How long each of these objects is, in bytes: an object that is not a blob is not in the answer.
fn blob_sizes(git: &Git, ids: &[String]) -> Result<HashMap<String, u64>> {
    let mut wanted: Vec<&String> = ids.iter().collect();
    wanted.sort();
    wanted.dedup();
    if wanted.is_empty() {
        return Ok(HashMap::new());
    }
    let lines = wanted.iter().map(|id| format!("{id}\n")).collect::<String>().into_bytes();
    let said = git.ask_with(&["cat-file", "--batch-check"], Some(lines))?;
    let mut found = HashMap::new();
    for (id, line) in wanted.iter().zip(String::from_utf8_lossy(&said).lines()) {
        let mut field = line.split(' ');
        if let (_, Some("blob"), Some(size)) = (field.next(), field.next(), field.next().and_then(|size| size.parse::<u64>().ok())) {
            found.insert((*id).clone(), size);
        }
    }
    Ok(found)
}

/// For each of these paths, whether the file had CR LF when the checkpoint was made, where the index can say: the file is longer in the index than its blob (a byte for each line) when it had,
/// and as long when it had LF only. `content` has the blobs that the paths go back to. A path that the index does not list (a file that was not tracked, a path that was taken out of it) or
/// lists with a size that says nothing is not in the answer, and `has_crlf_now` is all there is for it. An entry that is not the blob the file goes back to is a file that was edited since it was
/// added (the person's edits are in the work tree and not in the index, and keep the line ends of the file): it is read as well, by the length of its own blob.
fn crlf_at_start(git: &Git, wanted: &[&str], content: &HashMap<String, Vec<u8>>) -> HashMap<String, bool> {
    if wanted.is_empty() {
        return HashMap::new();
    }
    let Ok(index) = index_sizes(git) else { return HashMap::new() };
    let others: Vec<String> = wanted.iter().filter_map(|path| index.get(*path)).map(|(blob, _)| blob).filter(|blob| !content.contains_key(blob.as_str())).cloned().collect();
    let lengths = blob_sizes(git, &others).unwrap_or_default();
    let mut found = HashMap::new();
    for path in wanted {
        let Some((blob, size)) = index.get(*path) else { continue };
        let length = content.get(blob.as_str()).map(|bytes| bytes.len() as u64).or_else(|| lengths.get(blob).copied());
        match length {
            Some(length) if *size > length => found.insert((*path).to_string(), true),
            Some(length) if *size == length => found.insert((*path).to_string(), false),
            _ => None,
        };
    }
    found
}

/// The content that git writes to the work tree for a path whose blob is `id`.
fn converted(git: &Git, path: &str, id: &str) -> Result<Vec<u8>> {
    git.ask(&["cat-file", "--filters", &format!("--path={path}"), id])
}

/// Whether a blob is text that a file with CR LF was made of: git leaves a file alone that has a NUL in it (a file that is not text) or a CR on its own, and so does the undo.
fn crlf_can_be_put_back(blob: &[u8]) -> bool {
    blob.iter().enumerate().all(|(at, byte)| match byte {
        0 => false,
        b'\r' => blob.get(at + 1) == Some(&b'\n'),
        _ => true,
    })
}

/// The blob with CR LF where it has an LF on its own: the file that git took them out of when it was added, as it was (`crlf_can_be_put_back` says whether it may be), and what git writes where it
/// is told to write them. Unlike git's own `--filters` it does so for `core.autocrlf=input` and for `eol=lf` too, where the file had them.
fn with_crlf(blob: &[u8]) -> Vec<u8> {
    let mut whole = Vec::with_capacity(blob.len() + blob.len() / 16);
    let mut last = 0u8;
    for &byte in blob {
        if byte == b'\n' && last != b'\r' {
            whole.push(b'\r');
        }
        whole.push(byte);
        last = byte;
    }
    whole
}

/// The paths that differ between two trees, with what the second has there (none: it has not).
fn differing(git: &Git, a: &str, b: &str) -> Result<HashMap<String, Option<Entry>>> {
    Ok(raw_diff(git, a, b, false)?.into_iter().map(|change| (change.path, change.new)).collect())
}

/// What undo is to do to one path.
enum Act {
    /// Write the entry it had.
    Put(Entry),
    /// Take away what the agent made.
    Remove,
}

/// Takes back what a turn did: every path that differs between `start` and `end` goes back to its version in `start`,
/// as long as it is still as `end` had it. A path that is not (somebody changed it) is reported and left, unless it is
/// one of `force`. The files of the agent that the person has not touched are the whole of what changes; the person's
/// own edits are not touched.
///
/// A checkpoint is made before anything is written, and another after (see `Report::before` and `after`): they are the
/// start and the end of the undo, and undo of them is undo of this.
pub fn undo(root: &Path, start: &Checkpoint, end: &Checkpoint, force: &[String]) -> Result<Report> {
    undo_with(root, start, end, force, true, &Limits::default())
}

/// What `undo` would do, and writes nothing, makes no checkpoint.
pub fn undo_plan(root: &Path, start: &Checkpoint, end: &Checkpoint, force: &[String]) -> Result<Report> {
    undo_with(root, start, end, force, false, &Limits::default())
}

pub fn undo_with(root: &Path, start: &Checkpoint, end: &Checkpoint, force: &[String], apply: bool, limits: &Limits) -> Result<Report> {
    undo_in(root, start, end, force, None, apply, limits)
}

/// `undo`, for the files in `only` alone (by their paths): a file of the turn that is not among them is left as it is, and says so (`Why::Shared`). It is what is asked for where another agent worked in
/// the folder during the turn, and the files that the turn holds are not all this agent's: the person puts back the files that it edited itself and leaves the rest. A file renamed is its two
/// paths, and either one of them in `only` is both.
pub fn undo_only(root: &Path, start: &Checkpoint, end: &Checkpoint, only: &[String]) -> Result<Report> {
    undo_in(root, start, end, &[], Some(only), true, &Limits::default())
}

fn undo_in(root: &Path, start: &Checkpoint, end: &Checkpoint, force: &[String], only: Option<&[String]>, apply: bool, limits: &Limits) -> Result<Report> {
    let repo = Repo::open_or_shadow(root, limits)?;
    let git = repo.git();
    // What the agent changed is counted from the tree that the turn began with, but for the files that git brought in (`base_in`): those are not put back.
    let base = base_in(&repo, start, end).unwrap_or_else(|_| start.tree.clone());
    let agent = turn_raw_diff(&repo, &base, &end.tree, true)?;
    let brought_in = if base == start.tree { Vec::new() } else { brought_in_by(&repo, start, end, &agent)? };
    let current = write_tree(&repo)?;
    let since_end = differing(&git, &end.tree, &current.id)?;
    let since_start = differing(&git, &base, &current.id)?;
    let newly_ignored_at_start: Vec<Vec<u8>> = newly_ignored_between(&repo, &current.id, &base)?;
    let ignored_at_start = |path: &str| newly_ignored_at_start.binary_search_by(|cand| cand.as_slice().cmp(path.as_bytes())).is_ok();
    // A file that git could not read when one of the three was made (another program held it) is not in that tree as it was, so what differs
    // there is not what the turn did: a new file of the person's would be taken for the agent's, and the edit of a tracked one would be put back to
    // what the index had.
    let left_out = |path: &str| {
        [start, end].iter().any(|one| one.left_out.iter().any(|left| left == path) || one.notes.iter().any(|note| unread_file(note) == Some(path)))
            || current.left_out.iter().any(|left| left == path)
            || current.notes.iter().any(|note| unread_file(note) == Some(path))
    };

    // A rename is two things: the old path comes back and the new one goes.
    let mut paths: Vec<(String, Option<Entry>, Option<Entry>, bool, bool)> = Vec::new();
    for change in agent {
        // The files that were asked for (`undo_only`), or all of them.
        let wanted = only.is_none_or(|only| only.iter().any(|one| *one == change.path || change.from.as_ref() == Some(one)));
        match (&change.from, change.kind) {
            (Some(from), ChangeKind::Renamed) => {
                paths.push((from.clone(), change.old.clone(), None, change.utf8, wanted));
                paths.push((change.path.clone(), None, change.new.clone(), change.utf8, wanted));
            }
            _ => paths.push((change.path.clone(), change.old.clone(), change.new.clone(), change.utf8, wanted)),
        }
    }

    let mut report = Report { brought_in, base: if base == start.tree { String::new() } else { base }, ..Report::default() };
    let mut planned: Vec<(String, PathBuf, Act)> = Vec::new();
    for (path, old, new, utf8, wanted) in paths {
        let mut skip = |why: Why| report.skipped.push(Skipped { path: path.clone(), why });
        let gitlink = |entry: &Option<Entry>| entry.as_ref().is_some_and(|entry| entry.mode == 0o160000);
        if !utf8 {
            skip(Why::NotUtf8);
        } else if gitlink(&old) || gitlink(&new) {
            skip(Why::Submodule);
        } else if left_out(&path) {
            skip(Why::LeftOut);
        } else if !wanted {
            skip(Why::Shared);
        } else if ignored_at_start(&path) && !since_end.contains_key(&path) {
            continue;
        } else if !since_start.contains_key(&path) {
            skip(Why::AlreadyBack);
        } else if since_end.contains_key(&path) && !force.contains(&path) {
            skip(Why::Changed);
        } else if let Some(rel) = safe_path(&path) {
            let now_entry = since_start.get(&path).and_then(Clone::clone);
            if new.is_none()
                && (now_entry.is_some() || std::fs::symlink_metadata(repo.top.join(&rel)).is_ok())
                && match (&old, &now_entry) {
                    (Some(entry), Some(now)) => {
                        if now == entry {
                            skip(Why::AlreadyBack);
                            continue;
                        }
                        true
                    }
                    (Some(entry), None) => {
                        if matches_disk(&repo, &git, &path, &rel, entry) {
                            skip(Why::AlreadyBack);
                            continue;
                        }
                        true
                    }
                    (None, _) => true,
                }
                && !force.contains(&path)
            {
                skip(Why::Changed);
            } else {
                match old {
                    Some(entry) => planned.push((path, rel, Act::Put(entry))),
                    None => planned.push((path, rel, Act::Remove)),
                }
            }
        } else {
            skip(Why::Unsafe);
        }
    }

    // A path that a filter would change is left to git. What git converts by itself is written as git writes it (below).
    let names: Vec<&str> = planned.iter().filter(|(_, _, act)| matches!(act, Act::Put(_))).map(|(path, _, _)| path.as_str()).collect();
    let conversion = conversions(&git, &names)?;
    let mut doing = Vec::new();
    for one in planned {
        if conversion.get(&one.0) == Some(&Convert::Filter) {
            report.skipped.push(Skipped { path: one.0, why: Why::Filtered });
        } else {
            doing.push(one);
        }
    }

    if !apply {
        // What would be done, said as if it were.
        for (path, _, act) in doing {
            match act {
                Act::Put(_) => report.restored.push(path),
                Act::Remove => report.deleted.push(path),
            }
        }
        return Ok(report);
    }
    if doing.is_empty() {
        return Ok(report);
    }

    let scope = start.scope.as_str();
    let turn = start.turn.unwrap_or(0);
    report.before = Some(commit(&repo, scope, &format!("{turn}-before-undo"), &current, repo.head(), None)?);

    // What the agent made goes first, the deepest first, so that a folder that it made is empty when its turn comes;
    // then what it took away comes back, the shallowest first.
    doing.sort_by(|a, b| match (&a.2, &b.2) {
        (Act::Remove, Act::Put(_)) => std::cmp::Ordering::Less,
        (Act::Put(_), Act::Remove) => std::cmp::Ordering::Greater,
        (Act::Remove, Act::Remove) => b.0.cmp(&a.0),
        (Act::Put(_), Act::Put(_)) => a.0.cmp(&b.0),
    });
    let ids: Vec<String> = doing.iter().filter_map(|(_, _, act)| if let Act::Put(entry) = act { Some(entry.id.clone()) } else { None }).collect();
    let content = blobs(&git, &ids)?;
    // The line ends that a file had at the start, for the files that only the line ends are decided of (`core.autocrlf`, `text`, `eol`): what the index knows of them; a file that stands now
    // with the other line ends than it had, or does not stand, is the reason to ask.
    let plain: Vec<&str> = doing
        .iter()
        .filter(|(path, _, act)| matches!(act, Act::Put(entry) if entry.mode != 0o120000) && conversion.get(path) == Some(&Convert::LineEnds))
        .map(|(path, _, _)| path.as_str())
        .collect();
    let crlf_then = crlf_at_start(&git, &plain, &content);
    for (path, rel, act) in doing {
        let done = match way_is_plain(&repo.top, &rel, matches!(act, Act::Put(_))) {
            Ok(true) => match &act {
                // (`blobs` fails for an object that git does not have, so this is never the case: but a file is never
                // written empty for want of its content.)
                Act::Put(entry) => match content.get(&entry.id) {
                    // A link is its target and is never converted. A file whose line ends are all that git changes is written as it was: the blob where it had LF only, and the blob with
                    // CR LF where it had them (git's own writing would give it the other line ends, where it is told to write LF or CR LF for every file). The rest, when git converts it,
                    // is as git writes it.
                    Some(bytes)
                        if entry.mode != 0o120000
                            && conversion.get(&path) == Some(&Convert::LineEnds)
                            && !crlf_then.get(&path).copied().unwrap_or_else(|| has_crlf_now(&repo.top, &rel)) =>
                    {
                        put(&repo.top, &rel, entry.mode, bytes)
                    }
                    Some(bytes) if entry.mode != 0o120000 && conversion.get(&path) == Some(&Convert::LineEnds) && crlf_can_be_put_back(bytes) => {
                        put(&repo.top, &rel, entry.mode, &with_crlf(bytes))
                    }
                    Some(_) if entry.mode != 0o120000 && matches!(conversion.get(&path), Some(Convert::Own | Convert::LineEnds)) => match converted(&git, &path, &entry.id) {
                        Ok(bytes) => put(&repo.top, &rel, entry.mode, &bytes),
                        Err(error) => Err(std::io::Error::other(format!("git could not convert it: {error}"))),
                    },
                    Some(bytes) => put(&repo.top, &rel, entry.mode, bytes),
                    None => Err(std::io::Error::other("its content is not in git")),
                },
                Act::Remove => take_away(&repo.top, &rel).map(|()| None),
            },
            Ok(false) => {
                report.skipped.push(Skipped { path, why: Why::Unsafe });
                continue;
            }
            Err(error) => Err(error),
        };
        match (done, act) {
            (Ok(how), Act::Put(_)) => {
                // A link that came back as a junction or as a copy is said: it is what the account could make, and not what was there.
                if let Some(how) = how.filter(|how| *how != crate::os_fs::Linked::Symbolic) {
                    report.stood_in.push((path.clone(), how));
                }
                report.restored.push(path);
            }
            (Ok(_), Act::Remove) => report.deleted.push(path),
            (Err(error), _) => report.skipped.push(Skipped { path, why: Why::Failed(crate::io_words::why(&error)) }),
        }
    }
    report.restored.sort();
    report.deleted.sort();
    // The undo is done: a checkpoint of it that cannot be made is no reason to say that it did not happen (the report
    // then has no `after`, and the undo cannot be taken back with a command, though `before` still has what was there).
    report.after = snapshot_in(&repo, scope, &format!("{turn}-after-undo")).ok();
    Ok(report)
}

// ---- keeping them down ------------------------------------------------------------------------------------------

/// Removes the checkpoints that are not among the last `keep_turns` turns of their scope and are older than
/// `keep_days`; a turn goes whole, so that a start is never kept without its end. Then asks git to tidy up, if it
/// thinks it should (`gc --auto`: never `--prune=now`, which could take an object from a git that is at work).
pub fn prune(root: &Path, policy: &Policy) -> Result<Pruned> {
    prune_at(root, policy, now(), &Limits::default())
}

/// When a folder's store has more than `cap` turns across its sessions, drops the oldest sessions' turns first
/// (and within a session that straddles the cap, its oldest turns first), returning the dropped turns.
/// Each session is `(scope, last_at, turns_newest_first)`.
pub fn drop_oldest_sessions<T: Clone>(sessions: &[(String, i64, Vec<T>)], cap: usize) -> Vec<T> {
    let total: usize = sessions.iter().map(|(_, _, turns)| turns.len()).sum();
    if total <= cap {
        return Vec::new();
    }
    let mut order: Vec<&(String, i64, Vec<T>)> = sessions.iter().collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    let mut kept = 0usize;
    let mut dropped = Vec::new();
    for (_, _, turns) in order {
        for turn in turns {
            if kept < cap {
                kept += 1;
            } else {
                dropped.push(turn.clone());
            }
        }
    }
    dropped
}

/// Removes the shadow stores whose project folder is gone, and those that hold no checkpoint and that nothing has written in for a day: a store of a folder that is still
/// there kept the objects of every snapshot that came to nothing, with no ref to say they were wanted (one held 183 MB).
pub fn prune_shadows() -> usize {
    let shadows = shadows_dir();
    prune_shadows_in(&shadows) + shadow_prune::take_empty_in(&shadows, SystemTime::now())
}

/// Whether the folder of a store is gone for good: there is nothing at its path, in a place that is there. A folder on a drive that is not plugged in or a share that is not mounted,
/// behind a link whose target is away, or in a place that this program may not look into, is out of sight and not gone, and the checkpoints kept for it are what a person would want back
/// with it.
fn folder_is_gone(root: &Path) -> bool {
    match std::fs::symlink_metadata(root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => root.parent().is_some_and(Path::is_dir),
        _ => false,
    }
}

/// Removes every shadow store in `shadows` whose project folder (`cursio-root`) is gone from disk (`folder_is_gone`).
pub fn prune_shadows_in(shadows: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(shadows) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "git") || !path.is_dir() {
            continue;
        }
        let Ok(bytes) = std::fs::read(path.join("cursio-root")) else { continue };
        let root = crate::os_fs::os_str_from_bytes(&bytes);
        let root = Path::new(&*root);
        if folder_is_gone(root) && std::fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// What `prune` would do, as the refs it would remove and what it says of them.
fn prune_plan(repo: &Repo, policy: &Policy, now: i64) -> Result<(Pruned, Vec<String>)> {
    let mut pruned = Pruned::default();
    let cutoff = now - i64::from(policy.keep_days) * 86_400;
    let mut doomed: Vec<String> = Vec::new();
    let mut surviving_sessions: Vec<(String, i64, Vec<Vec<String>>)> = Vec::new();
    for scope in scopes_in(repo)? {
        let all = list_in(repo, &scope)?;
        pruned.scopes += 1;
        let last_at = all.iter().map(|one| one.at).max().unwrap_or(0);
        // A group is a turn (all that has its number) or a checkpoint that has no turn; the newest groups are kept.
        let mut groups: BTreeMap<(u32, u32), Vec<&Checkpoint>> = BTreeMap::new();
        for one in &all {
            groups.entry(one.turn.map_or((1, one.n), |turn| (0, turn))).or_default().push(one);
        }
        let mut order: Vec<(u32, &Vec<&Checkpoint>)> =
            groups.values().map(|group| (group.iter().map(|one| one.n).max().unwrap_or(0), group)).collect();
        order.sort_by_key(|(newest, _)| std::cmp::Reverse(*newest));
        let mut kept_groups: Vec<Vec<String>> = Vec::new();
        for (rank, (_, group)) in order.into_iter().enumerate() {
            let refs: Vec<String> = group.iter().map(|one| format!("{NAMESPACE}{}/{}", one.scope, one.n)).collect();
            if rank < policy.keep_turns || group.iter().any(|one| one.at >= cutoff) {
                pruned.kept += refs.len();
                kept_groups.push(refs);
            } else {
                pruned.removed += refs.len();
                doomed.extend(refs);
            }
        }
        if !kept_groups.is_empty() {
            surviving_sessions.push((scope, last_at, kept_groups));
        }
    }
    for group_refs in drop_oldest_sessions(&surviving_sessions, MAX_STORE_TURNS) {
        pruned.kept = pruned.kept.saturating_sub(group_refs.len());
        pruned.removed += group_refs.len();
        doomed.extend(group_refs);
    }
    Ok((pruned, doomed))
}

/// What `prune` would remove, and removes nothing.
pub fn prune_plan_of(root: &Path, policy: &Policy) -> Result<Pruned> {
    prune_plan(&Repo::open_or_shadow(root, &Limits::default())?, policy, now()).map(|(pruned, _)| pruned)
}

fn prune_at(root: &Path, policy: &Policy, now: i64, limits: &Limits) -> Result<Pruned> {
    prune_in(&Repo::open_or_shadow(root, limits)?, policy, now)
}

fn prune_in(repo: &Repo, policy: &Policy, now: i64) -> Result<Pruned> {
    let _ = prune_shadows();
    let git = repo.git();
    let (pruned, doomed) = prune_plan(repo, policy, now)?;
    if !doomed.is_empty() {
        let mut commands = Vec::new();
        for name in &doomed {
            commands.extend_from_slice(format!("delete {name}\0\0").as_bytes());
        }
        git.ask_with(&["update-ref", "--stdin", "-z"], Some(commands))?;
        // Politely: git decides whether there is enough loose to be worth it, and what is not old enough stays.
        let _ = git.say(&["gc", "--auto", "--quiet"], None);
    }
    // Index files that a run that died left behind.
    if let Ok(entries) = std::fs::read_dir(&repo.git_dir) {
        for entry in entries.flatten() {
            let old = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|time| time.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(3600));
            if old && entry.file_name().to_string_lossy().starts_with("cursio-index-") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(pruned)
}

/// Keeps the checkpoints down as a turn ends, so that a project that makes them need not be tidied by hand: when a scope
/// has more than twice the turns that are kept, what `prune` would remove is removed (so once in `keep_turns` turns, and
/// the turns between cost nothing). A failure is nobody's concern: the next turn that ends tries again.
fn tidy(repo: &Repo, policy: &Policy, turns: usize, now: i64) {
    let many_scopes = turns == 1
        && std::fs::read_dir(repo.git_dir.join("refs").join("cursio").join("checkpoints"))
            .map(|entries| entries.count() > 8)
            .unwrap_or(false);
    if turns > policy.keep_turns.saturating_mul(2) || many_scopes {
        let _ = prune_in(repo, policy, now);
    }
}

// ---- a turn begins, a turn ends ---------------------------------------------------------------------------------

/// What an agent's report is the edge of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// The name of the note of a refusal: it is in the folder of the store that keeps the checkpoints of the project.
const REFUSED: &str = "cursio-checkpoints-off";

/// A refusal for being too big is said once: a note that stays in the project's git folder says it, and a project that
/// said so within the hour is not walked again.
fn refused(repo: &Repo) -> PathBuf {
    repo.git_dir.join(REFUSED)
}

/// The real folder of `root` when it is a place that is refused for what it is, whatever is counted in it: `home`, the home folder of the person,
/// and the root of a disk. Everything the person has is "in" one of them, git reads all of it for most of a minute before it says how many files
/// there are, and the answer is always too many (a Thread in a home of 50,000 files and more held the first turn of every hour for 40 to 50
/// seconds); and what an agent changed there is mixed with what the browser, the mail and the system changed meanwhile, so no undo of it would
/// be one to trust. A link to the folder and any other spelling of it are the folder.
fn refused_place(root: &Path, home: &Path) -> Option<PathBuf> {
    let top = crate::os_fs::canonical(root).ok()?;
    let is_root = top.has_root() && top.parent().is_none();
    let is_home = crate::os_fs::canonical(home).is_ok_and(|home| crate::os_fs::same_place(&home, &top));
    (is_root || is_home).then_some(top)
}

/// Where the note of a refusal by place is kept: in the folder that the store of this folder would have if it had no repository of its own
/// (`open_shadow` makes it there when a checkpoint is asked of the folder by name). The folder of a place that is refused by what it is is not
/// opened, which asks git, so the note is not looked for where git says the repository is.
fn place_note(top: &Path) -> PathBuf {
    shadow_git_dir_in(&shadows_dir(), top).join(REFUSED)
}

/// Why checkpoints are not being made in this project, when they are not: it is too big, and was said so.
pub fn why_off(root: &Path) -> Option<String> {
    let note = match refused_place(root, &crate::os_paths::home_dir()) {
        Some(top) => place_note(&top),
        None => refused(&Repo::open_or_shadow(root, &Limits::default()).ok()?),
    };
    let text = std::fs::read_to_string(note).ok()?;
    text.split_once('\n').map(|(_, why)| why.trim().to_string()).filter(|why| !why.is_empty())
}

/// Runs a turn's checkpoint, for a caller that wants the refusal said once and the rest quiet: a project that is too
/// big says so the first time, and answers `Ok(None)` for the hour after, without looking at it.
fn automatically(root: &Path, limits: &Limits, make: impl FnOnce(&Repo) -> Result<Option<Checkpoint>>) -> Result<Option<Checkpoint>> {
    // The home folder and the root of a disk are refused for what they are, before git is asked anything: not if the folder is a repository,
    // and not for the list of its files. It is the words of a folder over the limit, as the folder was told so on every hour's first turn.
    if let Some(top) = refused_place(root, &crate::os_paths::home_dir()) {
        let files = limits.max_files.saturating_add(1);
        return said_once(&place_note(&top), limits, || Err(Error::TooBig { what: too_many_files(limits), files, bytes: 0 }));
    }
    let repo = Repo::open_or_shadow(root, limits)?;
    said_once(&refused(&repo), limits, || make(&repo))
}

/// The refusal of `automatically`, said once: `make` is run unless the note says that it was refused within the hour for these limits; a
/// refusal is noted, and the checkpoint that follows it takes the note away.
fn said_once(note: &Path, limits: &Limits, make: impl FnOnce() -> Result<Option<Checkpoint>>) -> Result<Option<Checkpoint>> {
    let said = std::fs::read_to_string(note).ok().and_then(|text| {
        let (when, why) = text.split_once('\n')?;
        Some((when.trim().parse::<i64>().ok()?, why.trim().to_string()))
    });
    // A note about other limits than these is old news (the person raised them to be heard): the project is looked at again.
    let current = |why: &str| why == too_many_files(limits) || why == too_many_bytes(limits);
    if said.as_ref().is_some_and(|(when, why)| now() - when < REFUSAL_FRESH && current(why)) {
        return Ok(None);
    }
    match make() {
        Err(Error::TooBig { what, files, bytes }) => {
            let again = said.as_ref().is_some_and(|(_, why)| *why == what);
            // A place that is refused by what it is has no store, and so no folder for the note yet.
            if let Some(folder) = note.parent() {
                let _ = crate::atomic_file::make_private_folders(folder);
            }
            let _ = std::fs::write(note, format!("{}\n{what}\n", now()));
            if again { Ok(None) } else { Err(Error::TooBig { what, files, bytes }) }
        }
        made => {
            if made.as_ref().is_ok_and(Option::is_some) && said.is_some() {
                let _ = std::fs::remove_file(note);
            }
            made
        }
    }
}

/// How long the snapshots of a scripted run wait before they read the folder, so that a script can show what a person sees while the folder is slow
/// to read without depending on how busy the machine is (`thread_echo_slow_snapshot_gui.sh`): `CURSIO_TEST_SNAPSHOT_MS` is a number of milliseconds (at
/// most a minute) and is read at each snapshot, on the snapshot's own thread. It is asked ONLY in the `offscreen` build, which is the scripted app, and in
/// the tests (`flavour::scripted`); a build that people run, and the headless one, return at once and read no variable.
fn test_pause() {
    if !crate::flavour::scripted() {
        return;
    }
    let wanted = std::env::var("CURSIO_TEST_SNAPSHOT_MS").ok().and_then(|text| text.trim().parse::<u64>().ok()).unwrap_or(0);
    if wanted > 0 {
        std::thread::sleep(Duration::from_millis(wanted.min(60_000)));
    }
}


/// The person sent a prompt: the checkpoint `N-start` of the next turn of the scope. For whoever knows a turn begins
/// (the hook of an agent in a pane; a chat's engine): call it off the window's thread, it reads the whole project.
/// The hook of a pane gives its own limits (`on_turn_start_with`); a chat's engine is to call this one, which is not
/// yet, so that until then only the tests do.
#[cfg(any(test, test_support))]
pub fn on_turn_start(scope: &str, root: &Path) -> Result<Option<Checkpoint>> {
    on_turn_start_with(scope, root, &Limits::default())
}

pub fn on_turn_start_with(scope: &str, root: &Path, limits: &Limits) -> Result<Option<Checkpoint>> {
    word(scope)?;
    test_pause();
    wait_for_warm(root, limits);
    automatically(root, limits, |repo| {
        // What this process made last in the scope is where the numbers go on from, and the list of the scope is not asked of git for it (a call is a third of a second to half a
        // second on a PC, and a later turn has `HOOK_WAIT`). A number that is taken says that another has been in the scope: its list is read then.
        if let Some((top, turn)) = recalled(repo, scope)
            && let Some(made) = snapshot_numbered(repo, scope, &format!("{}-start", turn + 1), Number::Only(top + 1))?
        {
            return Ok(Some(made));
        }
        forgotten(repo, scope);
        // What the scope has already (for the number of the turn and the number of the ref) is asked while the folder is read: neither waits for the other,
        // and one `for-each-ref` serves both. Where the list cannot be had its words come first, as they did when it was asked before the folder was read.
        let (ledger, made) = std::thread::scope(|threads| {
            let asking = std::thread::Builder::new().name(LEDGER_READER.into()).spawn_scoped(threads, || ledger_in(repo, scope)).ok();
            let made = tree_for_snapshot(repo);
            (asking.map_or_else(|| ledger_in(repo, scope), |asking| asking.join().unwrap_or_else(|_| ledger_in(repo, scope))), made)
        });
        let ledger = ledger?;
        let (_, turn) = listed(repo, scope, &ledger.all);
        commit_made(repo, scope, &format!("{}-start", turn + 1), made?, Number::Try(ledger.next))?.ok_or_else(always_taken).map(Some)
    })
}

/// The name of the thread that asks git for the refs of a scope while the tree is being written.
const LEDGER_READER: &str = "checkpoint refs";

// ---- the first turn's store, made before the first prompt -------------------------------------------------------------------------

/// The folders whose store is being warmed (`warm`), and what a first turn waits on while its folder is among them.
struct Warming {
    places: std::sync::Mutex<std::collections::HashSet<PathBuf>>,
    ended: std::sync::Condvar,
}

fn warming() -> &'static Warming {
    static WARMING: std::sync::OnceLock<Warming> = std::sync::OnceLock::new();
    WARMING.get_or_init(|| Warming { places: std::sync::Mutex::new(std::collections::HashSet::new()), ended: std::sync::Condvar::new() })
}

/// A folder that is being warmed: when this goes (the thread ended, failed, or was never made) the folder is taken out of the set and the turns that wait for it are woken.
struct WarmEnd {
    place: PathBuf,
}

impl Drop for WarmEnd {
    fn drop(&mut self) {
        let warming = warming();
        if let Ok(mut places) = warming.places.lock() {
            places.remove(&self.place);
        }
        warming.ended.notify_all();
    }
}

/// Puts `place` among the folders being warmed; none when it is among them already (another thread is on it).
fn begin_warming(place: &Path) -> Option<WarmEnd> {
    let mut places = warming().places.lock().ok()?;
    places.insert(place.to_path_buf()).then(|| WarmEnd { place: place.to_path_buf() })
}

/// A turn that begins while the store of its folder is being warmed waits for that to end, for no longer than git is given for one question: what the warm reads
/// is what the turn would read, and reading it twice at once is what the warm is to save.
fn wait_for_warm(root: &Path, limits: &Limits) {
    let Ok(place) = crate::os_fs::canonical(root) else { return };
    let warming = warming();
    let Ok(places) = warming.places.lock() else { return };
    let _ = warming.ended.wait_timeout_while(places, limits.timeout, |places| places.contains(&place));
}

/// Whether `place` is a repository or in one: a `.git` in it or in a folder above it. Git then keeps an index of its own that every turn copies, and there is no
/// store of Cursio's to make.
fn has_git_above(place: &Path) -> bool {
    place.ancestors().any(|folder| folder.join(".git").exists())
}

/// Whether a note of a refusal says that this project was too big for these limits within the hour: what `said_once` reads as "not asked again".
fn refusal_is_fresh(note: &Path, limits: &Limits) -> bool {
    let Ok(text) = std::fs::read_to_string(note) else { return false };
    let Some((when, why)) = text.split_once('\n') else { return false };
    let Ok(when) = when.trim().parse::<i64>() else { return false };
    now() - when < REFUSAL_FRESH && (why.trim() == too_many_files(limits) || why.trim() == too_many_bytes(limits))
}

/// What `warm` does on its thread: opens the store of the folder (makes it where the folder has none) and reads the files into it, so that the index of the store
/// is known to git when the first turn comes. A folder that was too big a moment ago has a note that says so and is not walked again. Nothing is said of what goes
/// wrong here: the first turn asks the same and says it.
fn warm_in(root: &Path, shadows: &Path, limits: &Limits) {
    let Ok(repo) = Repo::open_or_shadow_in(root, shadows, limits) else { return };
    if !repo.shadow || refusal_is_fresh(&refused(&repo), limits) {
        return;
    }
    let _ = write_tree(&repo);
}

/// The store of a folder that is in no repository is made, and every file is read into it, when the agent of a Thread is up and before anything is said to it:
/// the first turn would do that while the first tool of its agent waited (seconds in a folder of thousands of files, up to `FIRST_WAIT`), and the person was
/// reading or typing meanwhile. No checkpoint is made (no ref, no number). The first turn then finds the index of the store known to git and reads only what changed, and a first
/// turn that comes while this goes on waits for it (`wait_for_warm`). It returns at once: the work is on a thread of its own. The home folder and the root of a
/// disk are refused for what they are, as a turn refuses them, and a repository has nothing to warm.
pub fn warm(root: &Path, limits: &Limits) {
    let Ok(place) = crate::os_fs::canonical(root) else { return };
    if refused_place(&place, &crate::os_paths::home_dir()).is_some() || has_git_above(&place) {
        return;
    }
    let Some(end) = begin_warming(&place) else { return };
    let limits = limits.clone();
    // A thread that cannot be made drops what it was to carry, and with it the folder's place in the set.
    let _ = std::thread::Builder::new().name(WARMER.into()).spawn(move || {
        let _end = end;
        warm_in(&place, &shadows_dir(), &limits);
    });
}

/// The name of the thread that warms the store of a folder.
const WARMER: &str = "checkpoint warm";

/// Removes the ref of a checkpoint that was not kept (for instance, one that finished after its caller stopped waiting).
pub fn discard(root: &Path, checkpoint: &Checkpoint) {
    if let Ok(repo) = Repo::open_or_shadow(root, &Limits::default()) {
        let name = format!("{NAMESPACE}{}/{}", checkpoint.scope, checkpoint.n);
        let _ = repo.git().say(&["update-ref", "-d", &name, &checkpoint.commit], None);
        // The numbers of its scope that this process has are of a scope that has it.
        forgotten(&repo, &checkpoint.scope);
    }
}

/// The agent stopped: the checkpoint `N-end` of the latest turn that began and did not end. None when there is no
/// such turn (a stop that came after the checkpoints were switched on, or one that is said twice). A scope that has
/// grown to more than twice the turns that are kept is pruned as its turn ends (`tidy`).
#[cfg(any(test, test_support))]
pub fn on_turn_end(scope: &str, root: &Path) -> Result<Option<Checkpoint>> {
    on_turn_end_with(scope, root, &Limits::default())
}

pub fn on_turn_end_with(scope: &str, root: &Path, limits: &Limits) -> Result<Option<Checkpoint>> {
    word(scope)?;
    test_pause();
    automatically(root, limits, |repo| end_in(repo, scope))
}

/// The end of the turn that `start` began, and how many files the turn changed (what `turn_diff` of the two trees lists) when what was made is the end of that turn: none when it is the
/// end of another. The diff is read with the folder that the end has open. `turn_diff` after the end opens the folder again, which is a git started for nothing, and reads the diff
/// without and with renames where `turn_raw_diff` reads it once if no file is gone. What the end makes, and when it is refused, is as for `on_turn_end_with`; a diff that cannot be
/// read fails the call and the end stays made, as it did when the diff was asked for apart from it.
pub fn on_turn_end_counting(scope: &str, root: &Path, limits: &Limits, start: &Checkpoint) -> Result<Option<(Checkpoint, Option<usize>)>> {
    word(scope)?;
    test_pause();
    let mut changed = None;
    let made = automatically(root, limits, |repo| {
        let end = end_in(repo, scope)?;
        if let Some(end) = &end
            && end.turn == start.turn
        {
            // What git brought in while the turn went is not counted (`base_in`).
            let base = base_in(repo, start, end).unwrap_or_else(|_| start.tree.clone());
            changed = Some(turn_raw_diff(repo, &base, &end.tree, true).map(|changes| changes.len()));
        }
        Ok(end)
    })?;
    match (made, changed) {
        (Some(end), Some(changed)) => Ok(Some((end, Some(changed?)))),
        (Some(end), None) => Ok(Some((end, None))),
        (None, _) => Ok(None),
    }
}

/// The checkpoint `N-end` of the latest turn of `scope` that began and did not end, made in `repo`; none when there is no such turn.
fn end_in(repo: &Repo, scope: &str) -> Result<Option<Checkpoint>> {
    if repo.recreated {
        return Err(Error::Missing("the checkpoint store was removed during the turn".to_string()));
    }
    let ledger = ledger_in(repo, scope)?;
    // What this process knows of the numbers of the scope goes on from this list, so that the next turn does not ask for it again.
    listed(repo, scope, &ledger.all);
    let turns = turns_of(&ledger.all);
    let open = turns.iter().rev().find(|turn| turn.start.is_some() && turn.end.is_none());
    match open {
        Some(turn) => {
            let made = commit_made(repo, scope, &format!("{}-end", turn.n), tree_for_snapshot(repo)?, Number::Try(ledger.next))?.ok_or_else(always_taken)?;
            tidy(repo, &Policy::default(), turns.len(), now());
            Ok(Some(made))
        }
        None => Ok(None),
    }
}

/// What a hook of an agent in a pane does when it hears a turn begin or end: nothing, unless the config says
/// `checkpoints = true` (for the folder the agent is in: a project may say its own). The hook is a process of its own and never the
/// window's thread; it is given `HOOK_WAIT` for
/// the checkpoint, and what takes longer is lost, for the agent is not to be held up by it. The first refusal for a
/// project that is too big is said on standard error, once.
pub fn hook(pane: u32, cwd: Option<&str>, edge: Edge) {
    let (config, _) = Config::load();
    hook_with(&config, pane, cwd, edge, HOOK_WAIT);
}

fn hook_with(config: &Config, pane: u32, cwd: Option<&str>, edge: Edge, wait: Duration) -> Option<Result<Option<Checkpoint>>> {
    let root = cwd.map(PathBuf::from).or_else(|| std::env::current_dir().ok())?;
    if !config.for_folder(&root).checkpoints_in_hooks() {
        return None;
    }
    let limits = Limits::from_config(config);
    let scope = scope_of_pane(pane);
    let (done, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(match edge {
            Edge::Start => on_turn_start_with(&scope, &root, &limits),
            Edge::End => on_turn_end_with(&scope, &root, &limits),
        });
    });
    let made = heard.recv_timeout(wait).ok()?;
    if let Err(error) = &made
        && (matches!(error, Error::TooBig { .. }) || std::env::var_os("CURSIO_DEBUG").is_some())
    {
        eprintln!("cursio: checkpoint: {error}");
    }
    Some(made)
}

// ---- the command line -------------------------------------------------------------------------------------------

const USAGE: &str = "\
usage: cursio checkpoint save    [--label WORD] [--scope S] [--root DIR] [--machine NAME] [--json]
       cursio checkpoint list    [--scope S] [--root DIR] [--machine NAME] [--json]
       cursio checkpoint diff    [TURN | A B] [--patch] [--scope S] [--root DIR] [--machine NAME] [--json]
       cursio checkpoint undo    [TURN] [--force PATH]... [--force-all] [--dry-run] [--scope S] [--root DIR] [--machine NAME] [--json]
       cursio checkpoint prune   [--keep TURNS] [--days DAYS] [--dry-run] [--root DIR] [--machine NAME] [--json]

A checkpoint is a snapshot of the project's files (what git would add: tracked files, and files that are not
ignored), kept as a git commit that no branch has, under refs/cursio/checkpoints/SCOPE/N in the project's .git
(or in Cursio's own shadow store when the folder is not in git). Making one changes nothing in the working tree,
the index or the branches. An agent's turn has two, `N-start` and `N-end` (in a pane they are made by its hooks,
when `checkpoints = true` is in the config), and the turn's own change is the difference between them.

  save     make one now (the label is `manual` unless given)
  list     the checkpoints of a scope, or of every scope there is when none is named
  diff     what a turn changed (TURN is its number); A and B are labels, such as `3-end 4-start` for what was
           done between two turns, or `now`; --patch adds the text of each change
  undo     take a turn back: each file goes back to its version before the turn, unless somebody has changed
           it since (then it is told, and left; --force PATH, or --force-all, overwrite it). A checkpoint is
           made before and after, so that an undo can be undone with `undo` of those (`3-before-undo`,
           `3-after-undo`: `undo 3-before-undo 3-after-undo`). --dry-run says what it would do and does nothing
  prune    remove all but the last 50 turns of each scope and what is under 7 days old (--keep, --days); a turn
           that ends does it too, when its scope has more than 100 turns

  --scope S      what the turns are counted in. By default the pane this runs in (`pane-N`), or the one scope the
                 project has
  --root DIR     a folder in the project (by default this one)
  --machine NAME run on another computer where the folder and its store live
  --json         say it as JSON

A project with more than 50,000 files or 2 GiB makes none (a note says so once); a file over 50 MiB is left out.
This is not a checkpoint of the agent's conversation: that is the agent's own. Exit: 0 done, 1 failed, 2 not
understood, 3 done but some files were left (see what it says).
";

#[derive(Debug, Default)]
struct Cli {
    scope: Option<String>,
    root: Option<PathBuf>,
    label: Option<String>,
    json: bool,
    patch: bool,
    dry_run: bool,
    force_all: bool,
    force: Vec<String>,
    keep: Option<usize>,
    days: Option<u32>,
    words: Vec<String>,
}

fn parse_cli(args: &[String]) -> std::result::Result<Cli, String> {
    let mut cli = Cli::default();
    let mut items = args.iter();
    while let Some(item) = items.next() {
        let (name, inline) = match item.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (item.as_str(), None),
        };
        let mut value = |what: &str| inline.clone().or_else(|| items.next().cloned()).ok_or_else(|| format!("{what} wants a value"));
        match name {
            "--json" => cli.json = true,
            "--patch" => cli.patch = true,
            "--dry-run" => cli.dry_run = true,
            "--force-all" => cli.force_all = true,
            "--scope" => cli.scope = Some(value("--scope")?),
            "--root" => cli.root = Some(PathBuf::from(value("--root")?)),
            "--label" => cli.label = Some(value("--label")?),
            "--force" => cli.force.push(value("--force")?),
            "--keep" => cli.keep = Some(value("--keep")?.parse().map_err(|_| "--keep wants a number".to_string())?),
            "--days" => cli.days = Some(value("--days")?.parse().map_err(|_| "--days wants a number".to_string())?),
            _ if item.starts_with("--") => return Err(format!("{item} is not an option of this command")),
            _ => cli.words.push(item.clone()),
        }
    }
    Ok(cli)
}

/// `save`, `list` and `prune` get what they need by options, and a word after them was dropped: `save before-refactor` made a checkpoint called `manual` and `prune 5` pruned
/// by the usual numbers. Such a word is refused, with the option that it may have been meant for.
fn takes_no_word(sub: &str, cli: &Cli) -> std::result::Result<(), String> {
    let Some(word) = cli.words.first() else {
        return Ok(());
    };
    let option = match sub {
        "save" => format!("the label is given with `--label {word}`"),
        "list" => format!("a scope is given with `--scope {word}`"),
        "prune" => "the numbers are given with `--keep TURNS` and `--days DAYS`".to_string(),
        _ => return Ok(()),
    };
    Err(format!("{sub} takes no word, and {word} is not wanted here ({option})"))
}

fn json_of_checkpoint(one: &Checkpoint) -> serde_json::Value {
    serde_json::json!({
        "scope": one.scope, "n": one.n, "label": one.label, "kind": one.kind.word(), "turn": one.turn,
        "commit": one.commit, "tree": one.tree, "at": one.at, "left_out": one.left_out, "notes": one.notes,
    })
}

/// The changes of a diff as JSON, each with its text when `with_patch` is asked. A text that could not be had fails the diff, as it does for a person: an empty one would say that
/// the change has no text to show.
fn changes_json(changes: &[FileChange], with_patch: bool, text_of: impl Fn(&FileChange) -> Result<String>) -> Result<Vec<serde_json::Value>> {
    changes
        .iter()
        .map(|change| {
            let mut one = json_of_change(change);
            if with_patch {
                one["patch"] = text_of(change)?.into();
            }
            Ok(one)
        })
        .collect()
}

fn json_of_change(change: &FileChange) -> serde_json::Value {
    let mode = |mode: Option<u32>| mode.map(|mode| format!("{mode:o}"));
    serde_json::json!({
        "path": change.path, "from": change.from, "kind": change.kind.word(),
        "old_mode": mode(change.old_mode()), "new_mode": mode(change.new_mode()), "mode_only": change.mode_only(),
    })
}

fn json_of_report(report: &Report) -> serde_json::Value {
    serde_json::json!({
        "restored": report.restored,
        "deleted": report.deleted,
        "stood_in": report.stood_in.iter().map(|(path, how)| serde_json::json!({"path": path, "as": how.word()})).collect::<Vec<_>>(),
        "skipped": report.skipped.iter().map(|one| serde_json::json!({"path": one.path, "why": one.why.word(), "words": one.why.words()})).collect::<Vec<_>>(),
        "before": report.before.as_ref().map(json_of_checkpoint),
        "after": report.after.as_ref().map(json_of_checkpoint),
    })
}

/// How long ago, as the window says it everywhere (`crate::elapsed`).
fn ago(then: i64) -> String {
    crate::elapsed::ago((now() - then).max(0) as u64)
}

/// The scope a command is about: the one it was given; or the pane it runs in; or, when the project has just one, that one.
fn scope_for(root: &Path, given: Option<&str>) -> Result<String> {
    if let Some(scope) = given {
        word(scope)?;
        return Ok(scope.to_string());
    }
    if let Some(pane) = std::env::var("CURSIO_PANE").ok().and_then(|pane| pane.trim().parse::<u32>().ok()) {
        return Ok(scope_of_pane(pane));
    }
    match scopes(root)?.as_slice() {
        [only] => Ok(only.clone()),
        [] => Err(Error::Missing("this project has no checkpoints yet".to_string())),
        several => Err(Error::Missing(format!("which scope? --scope one of: {}", several.join(", ")))),
    }
}

/// `A` or `B` of `diff`: a label of the scope, or `now`.
fn tree_of(root: &Path, scope: &str, label: &str) -> Result<(String, String)> {
    if label == "now" {
        let tree = tree_now(root)?;
        return Ok((tree.clone(), tree));
    }
    let one = find(root, scope, label)?;
    Ok((one.tree, one.commit))
}

/// The turn that a word names: a number, or `last` for the latest that has an end. `verb` is `diff` or `undo`, for what the words say to do instead.
fn turn_named(root: &Path, scope: &str, word: Option<&str>, verb: &str) -> Result<Turn> {
    let checkpoints = list(root, scope)?;
    let all = turns_of(&checkpoints);
    let found = match word {
        None | Some("last") => all.into_iter().rev().find(|turn| turn.end.is_some()),
        Some(word) => match word.parse::<u32>() {
            Ok(number) => all.into_iter().find(|turn| turn.n == number),
            Err(_) => return Err(Error::Missing(not_a_turn_words(scope, word, verb, &checkpoints))),
        },
    };
    found.ok_or_else(|| Error::Missing(no_turn_words(scope, word, verb, &checkpoints)))
}

/// What a verb that wants a turn says when the scope has none, or not the one that was named (F23: `manual has no such turn` said nothing of
/// what `manual` has, and the person who had saved by hand did not know that a turn is made by an agent's turn).
fn no_turn_words(scope: &str, word: Option<&str>, verb: &str, all: &[Checkpoint]) -> String {
    if all.is_empty() {
        return no_checkpoints_words(scope);
    }
    let turns = turns_of(all);
    if turns.is_empty() {
        let instead = if verb == "diff" { "use diff A B, or diff A now" } else { "use undo A B" };
        return format!(
            "{scope} has no turn (a turn is made by an agent's turn); its checkpoints are {}: {instead}",
            sentence_list(&distinct_labels(all), MOST_NAMED)
        );
    }
    let numbers: Vec<String> = turns.iter().map(|turn| turn.n.to_string()).collect();
    let numbers = sentence_list(&numbers, MOST_NAMED);
    match word {
        None | Some("last") => format!("{scope} has no turn that has ended yet; its turns are {numbers}"),
        Some(number) => format!("{scope} has no turn {number}; its turns are {numbers}"),
    }
}

/// What a verb says of a word that is no turn number: a label of the scope is a checkpoint, and what to type for one is said; a word that is
/// neither says what the scope has.
fn not_a_turn_words(scope: &str, word: &str, verb: &str, all: &[Checkpoint]) -> String {
    if all.iter().any(|one| one.label == word) {
        let instead = if verb == "diff" { format!("use diff {word} now, or diff {word} B") } else { "use undo A B".to_string() };
        return format!("`{word}` is a checkpoint and not a turn number: {instead}");
    }
    if all.is_empty() {
        return format!("`{word}` is not a turn number, and {scope} has no checkpoints (cursio checkpoint list shows what the project has)");
    }
    format!("`{word}` is not a turn number or a checkpoint of {scope}; its checkpoints are {}", sentence_list(&distinct_labels(all), MOST_NAMED))
}

/// A path of the project as git spells it (`src/a.txt`), from the one a person typed: with `/` between its names where Windows has `\`, and without the `./` that a
/// prompt puts in front of a file that it completes (`.\` on Windows). The paths that a checkpoint knows are git's, and a `--force` that names one another way forced nothing.
fn as_git_path(typed: &str) -> String {
    let named = crate::os_fs::git_name(Path::new(typed));
    let mut path: &str = &named;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path.to_string()
}

/// `cursio checkpoint ...`.
pub fn command(args: &[String]) -> i32 {
    let Some((sub, rest)) = args.split_first() else {
        eprint!("{USAGE}");
        return 2;
    };
    if matches!(sub.as_str(), "--help" | "-h" | "help") {
        print!("{USAGE}");
        return 0;
    }
    let cli = match parse_cli(rest).and_then(|cli| takes_no_word(sub, &cli).map(|()| cli)) {
        Ok(cli) => cli,
        Err(message) => {
            eprint!("cursio: checkpoint: {message}\n\n{USAGE}");
            return 2;
        }
    };
    let root = cli.root.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    match run_command(sub, &cli, &root) {
        Ok(code) => code,
        Err(Error::BadName(name)) => {
            eprintln!("cursio: checkpoint: `{name}` is not a plain word (letters, digits, - _ . and at most 64)");
            2
        }
        Err(error) => {
            eprintln!("cursio: checkpoint: {error}");
            1
        }
    }
}

fn run_command(sub: &str, cli: &Cli, root: &Path) -> Result<i32> {
    let say = |value: serde_json::Value| println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
    match sub {
        "save" => {
            let scope = match &cli.scope {
                Some(scope) => scope.clone(),
                None => std::env::var("CURSIO_PANE")
                    .ok()
                    .and_then(|pane| pane.trim().parse::<u32>().ok())
                    .map_or_else(|| "manual".to_string(), scope_of_pane),
            };
            let made = snapshot(root, &scope, cli.label.as_deref().unwrap_or("manual"))?;
            if cli.json {
                say(json_of_checkpoint(&made));
            } else {
                println!("{}/{} {} {}", made.scope, made.n, made.label, made.short());
                for note in made.left_out.iter().map(|path| format!("left out (too large): {path}")).chain(made.notes.iter().cloned()) {
                    println!("  {note}");
                }
            }
            Ok(0)
        }
        "list" => {
            let wanted = match &cli.scope {
                Some(scope) => vec![scope.clone()],
                None => scopes(root)?,
            };
            let mut all = Vec::new();
            for scope in &wanted {
                all.extend(list(root, scope)?);
            }
            if cli.json {
                say(serde_json::json!({
                    "checkpoints": all.iter().map(json_of_checkpoint).collect::<Vec<_>>(),
                    "off": why_off(root),
                }));
            } else {
                if all.is_empty() {
                    println!("no checkpoints");
                }
                for one in &all {
                    println!("{:<12} {:>4}  {:<14} {}  {}", one.scope, one.n, one.label, one.short(), ago(one.at));
                }
                if let Some(why) = why_off(root) {
                    println!("not being made: {why}");
                }
            }
            Ok(0)
        }
        "diff" => {
            let scope = scope_for(root, cli.scope.as_deref())?;
            let (a, b, title) = match cli.words.as_slice() {
                [a, b] => (tree_of(root, &scope, a)?, tree_of(root, &scope, b)?, format!("{a} to {b} of {scope}")),
                words if words.len() <= 1 => {
                    let turn = turn_named(root, &scope, words.first().map(String::as_str), "diff")?;
                    let start = turn.start.clone().ok_or_else(|| Error::Missing(format!("turn {} has no start", turn.n)))?;
                    let end = match &turn.end {
                        Some(end) => (end.tree.clone(), end.commit.clone()),
                        None => tree_of(root, &scope, "now")?,
                    };
                    let open = if turn.end.is_none() { " (not ended: against the files now)" } else { "" };
                    // A turn that ended is shown without what git brought in meanwhile (a pull, a rebase, a checkout).
                    let base = turn.end.as_ref().map_or_else(|| start.tree.clone(), |ended| turn_base(root, &start, ended));
                    ((base, start.commit), end, format!("turn {} of {scope}{open}", turn.n))
                }
                _ => return Err(Error::Missing("diff wants a turn, or two labels".to_string())),
            };
            let changes = turn_diff(root, &a.0, &b.0)?;
            if cli.json {
                let patches = changes_json(&changes, cli.patch, |change| patch(root, &a.0, &b.0, change))?;
                say(serde_json::json!({ "title": title, "changes": patches }));
            } else {
                println!("{title}: {}", crate::figures::counted_en(changes.len(), "file", "files"));
                for change in &changes {
                    let only = if change.mode_only() { " (mode only)" } else { "" };
                    match &change.from {
                        Some(from) => println!("{} {from} -> {}{only}", change.kind.letter(), change.path),
                        None => println!("{} {}{only}", change.kind.letter(), change.path),
                    }
                    if cli.patch {
                        print!("{}", patch(root, &a.0, &b.0, change)?);
                    }
                }
            }
            Ok(0)
        }
        "undo" => {
            let scope = scope_for(root, cli.scope.as_deref())?;
            let (start, end) = match cli.words.as_slice() {
                // The pair of an undo, to take it back: `undo 3-before-undo 3-after-undo`.
                [a, b] => (find(root, &scope, a)?, find(root, &scope, b)?),
                words if words.len() <= 1 => {
                    let turn = turn_named(root, &scope, words.first().map(String::as_str), "undo")?;
                    match (turn.start, turn.end) {
                        (Some(start), Some(end)) => (start, end),
                        _ => return Err(Error::Missing(format!("turn {} has not ended: there is nothing to take back yet", turn.n))),
                    }
                }
                _ => return Err(Error::Missing("undo wants a turn, or two labels".to_string())),
            };
            let mut force: Vec<String> = cli.force.iter().map(|typed| as_git_path(typed)).collect();
            if cli.force_all {
                force.extend(undo_plan(root, &start, &end, &[])?.conflicts());
            }
            let report =
                if cli.dry_run { undo_plan(root, &start, &end, &force)? } else { undo(root, &start, &end, &force)? };
            if cli.json {
                say(json_of_report(&report));
            } else {
                let would = if cli.dry_run { "would be " } else { "" };
                for path in &report.restored {
                    match report.stood_in.iter().find(|(stood, _)| stood == path) {
                        Some((_, how)) => println!("{would}restored  {path} (as a {}, for this account may not make links)", how.word()),
                        None => println!("{would}restored  {path}"),
                    }
                }
                for path in &report.deleted {
                    println!("{would}deleted   {path}");
                }
                for one in &report.skipped {
                    println!("left      {}: {}", one.path, one.why.words());
                }
                if report.restored.is_empty() && report.deleted.is_empty() && report.skipped.is_empty() {
                    println!("nothing to take back");
                }
                if let (Some(before), Some(after)) = (&report.before, &report.after) {
                    println!("to take it back: cursio checkpoint undo {} {} --scope {}", before.label, after.label, before.scope);
                }
            }
            let left = report.skipped.iter().any(|one| one.why != Why::AlreadyBack);
            Ok(if left { 3 } else { 0 })
        }
        "prune" => {
            let defaults = Policy::default();
            let policy = Policy { keep_turns: cli.keep.unwrap_or(defaults.keep_turns), keep_days: cli.days.unwrap_or(defaults.keep_days) };
            let pruned = if cli.dry_run { prune_plan_of(root, &policy)? } else { prune(root, &policy)? };
            if cli.json {
                say(serde_json::json!({"scopes": pruned.scopes, "kept": pruned.kept, "removed": pruned.removed, "dry_run": cli.dry_run}));
            } else {
                let would = if cli.dry_run { "would remove" } else { "removed" };
                println!("{would} {} checkpoints, kept {}, in {} scopes", pruned.removed, pruned.kept, pruned.scopes);
            }
            Ok(0)
        }
        other => {
            eprint!("cursio: checkpoint: `{other}` is not a command\n\n{USAGE}");
            Ok(2)
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod silent_git_tests;
#[cfg(test)]
mod warm_turn_calls_tests;
#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod own_work_tests;
#[cfg(test)]
mod gone_folder_tests;
#[cfg(test)]
mod scope_words_tests;
#[cfg(test)]
mod visible_tests;
#[cfg(test)]
mod home_walk_tests;
#[cfg(test)]
mod line_ends_back_tests;
#[cfg(test)]
mod gate_starts_tests;
#[cfg(test)]
mod warm_tests;
#[cfg(test)]
mod line_ends_kept_tests;
#[cfg(test)]
mod line_ends_decided_tests;
#[cfg(test)]
mod link_stand_in_tests;
#[cfg(all(test, unix))]
mod crash_pieces_tests;
#[cfg(test)]
mod call_count_tests;
#[cfg(test)]
mod restored_time_tests;
#[cfg(test)]
mod restored_looks_tests;
#[cfg(all(test, windows))]
mod restored_index_tests;
#[cfg(test)]
mod odd_names_tests;
#[cfg(all(test, windows))]
mod junction_tests;
#[cfg(all(test, windows))]
mod long_path_tests;
#[cfg(test)]
mod link_memory_tests;
#[cfg(test)]
mod spawn_tests;
#[cfg(test)]
mod force_spelling_tests;
#[cfg(test)]
mod device_scope_tests;
#[cfg(test)]
mod signalled_look_tests;
#[cfg(test)]
mod standing_env_tests;
#[cfg(test)]
mod extra_word_tests;
#[cfg(test)]
mod patch_failure_tests;
