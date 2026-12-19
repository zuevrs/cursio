//! Where a helper works. Two agents that change files in one Folder at the same time overwrite each other, and the Manager that starts its
//! helpers one after the other does not see it. So a helper that MAY WRITE, started by a Manager in a Folder that is a git repository, is
//! given a Worktree of its own (the owner's pick `helpers_apart` of 2026-10-25): the checkout a Task works in, made by the backend of
//! `worktree.rs`, so that it is a Task on the Board with its own diff and is archived as one. Everything else works where it did: a helper that
//! only reads shares the Folder harmlessly, a person's own start is the person's, and where no Worktree can be made the helper shares the
//! Folder and the answer says why in one line.
//!
//! This file is the DECISION and its facts, with no window and no server, so that a test says each cell of it: `decide` takes what the start
//! says (the caller, what the line's words allow, `--same-folder`, another Computer) and, only when those leave it open, what git says of the
//! Folder (`look_repo`), and answers `Verdict::Worktree`, `Verdict::Shares` with the reason in words, or `Verdict::Refused`. A helper is
//! never started in the shared Folder silently when its Worktree could not be made: that is a refusal with the reason (`refusal`).
//!
//! The Worktree starts from the commit that is checked out (`HEAD`): what is not committed in the Folder is not in it, and the answer says
//! how many files that is. The names are a Task's (`worktree::name`) and its branch is `cursio/<name>`.
//!
//! The sentences here are the command line's own answers (`agent start`, `spawn`, `worktree new`): an agent reads them, and the first word of a refusal,
//! `refused:`, is what makes the command end with the code of a refusal. They are written in English whatever language the window speaks, and are
//! not asked of `i18n`.

use crate::config::Config;
use crate::vendors::power::{self, Level};
use crate::worktree::{self, Project};
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Who started the helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// A person at a prompt of their own: outside any pane, or in a pane that is no agent's. What a person starts is theirs to place, so
    /// nothing changes for them.
    Person,
    /// An agent, in a pane or by Cursio's own tools (`CURSIO_CALLER=agent`): the helper is the agent's, and the agent does not see who else is
    /// working in the Folder.
    Manager,
}

/// Who started it, from the three facts a command line has: whether the environment says that Cursio's tools run for an agent, the pane the
/// command runs in, and whether that pane holds an agent (asked only for a pane that there is). No pane and no mark is a person's.
pub fn caller_of(marked_agent: bool, pane: Option<u32>, pane_is_agent: impl FnOnce(u32) -> bool) -> Caller {
    if marked_agent {
        return Caller::Manager;
    }
    match pane {
        Some(pane) if pane_is_agent(pane) => Caller::Manager,
        _ => Caller::Person,
    }
}

/// Whether a helper started with this much power may change files without asking, which is the whole reason for a Worktree of its own: the
/// one place that says where the line is. `Edits` and `Full` write; `Safe` plans, reads or asks for every change, and `Unknown` is an agent of
/// which our code says nothing, or a program that is no agent. (A helper at `Safe` still shares a Folder with a sibling, and the note of
/// `control::shared_folder_note` says so.)
pub fn may_write(power: Level) -> bool {
    power.above(Level::Safe)
}

/// What a start says before anyone looks at the Folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub caller: Caller,
    /// What the words of the start line let the helper do (`power::level_by`).
    pub power: Level,
    /// `--same-folder`: the helper is to work in the Folder itself, as it did before.
    pub same_folder: bool,
    /// The start is for another Computer (`--machine`): its Folders are not ours to make a Worktree in.
    pub other_computer: bool,
}

impl Ask {
    /// The ask of a start line (what the pane is typed to run the helper), for a caller.
    pub fn of_line(line: &str, caller: Caller, same_folder: bool, other_computer: bool) -> Ask {
        Ask { caller, power: power::level_by(line), same_folder, other_computer }
    }
}

/// What git says of the Folder, as far as a Worktree is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Repo {
    /// It is in no git repository (the reason, as `worktree::look` says it in the window's language: `/x is not in a git repository`), or git is not there to ask, or the
    /// Folder is a bare repository, which has no files of its own to make a Worktree from.
    No(String),
    /// A repository where no commit is checked out yet: a Worktree starts from a commit.
    NoCommit,
    /// A Worktree can be made from it.
    Ready(Ready),
    /// Git could not be asked (it did not answer, or said something of its own): not a reason to guess.
    Unreadable(String),
}

/// What a Worktree is made from, and what it will not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The branch that is checked out; none where `HEAD` is detached (the Worktree is made from the commit it points at).
    pub branch: Option<String>,
    /// How many files of the Folder have changes that are not committed, new files too: the Worktree starts from the last commit and has
    /// none of them. None where git did not say in time, so that nothing is claimed.
    pub changed: Option<usize>,
}

/// Why a helper works in the Folder itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is a person's own start.
    Person,
    /// The start line says nothing that writes: the helper only reads, or nothing is known of what it does.
    ReadsOnly,
    /// `--same-folder` was said.
    Asked,
    /// It runs on another Computer.
    OtherComputer,
    /// The Folder is in no git repository (git's words for it).
    NoRepository(String),
    /// No commit is checked out in the Folder.
    NoCommit,
}

impl Why {
    /// What to tell whoever started the helper, in a few plain words, when it shares the Folder, and the reason is news to them: a helper that
    /// may write, started by a Manager, that could not be given a Worktree. None for the others, which are what was asked (`--same-folder`, a
    /// person's own start) or change nothing (a helper that only reads).
    pub fn words(&self) -> Option<String> {
        const SHARES: &str = "this worker shares the Folder, as no Worktree can be made";
        match self {
            Why::Person | Why::ReadsOnly | Why::Asked => None,
            Why::OtherComputer => Some("this worker shares the Folder: a Worktree is not made for a worker on another Computer".to_string()),
            Why::NoRepository(why) => Some(format!("{SHARES}: {}", one_line(why))),
            Why::NoCommit => Some(format!("{SHARES}: no commit is checked out in it yet")),
        }
    }

    /// The reason as a word for a program to read (`--json`).
    pub fn key(&self) -> &'static str {
        match self {
            Why::Person => "person",
            Why::ReadsOnly => "reads_only",
            Why::Asked => "same_folder",
            Why::OtherComputer => "other_computer",
            Why::NoRepository(_) => "no_repository",
            Why::NoCommit => "no_commit",
        }
    }
}

/// What a start comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A Worktree of its own, made from what the Folder has checked out.
    Worktree(Ready),
    /// The Folder itself, and why.
    Shares(Why),
    /// Not started, with the reason, as a command line says it (`refused: ...`, exit 5).
    Refused(String),
}

/// The words of a refusal for a helper whose Worktree could not be made: it is not started in the shared Folder in its place, for that is
/// what the Worktree is for. It begins `refused:` so that the command ends with the code of a refusal (exit 5) and an agent tells the person
/// instead of going around it, as it does for the caps and for the power of a Manager. `why` is git's or the disk's reason, in words.
pub fn refusal(why: &str) -> String {
    format!(
        "refused: no Worktree could be made for this worker, so it was not started: {}; nothing was made. Tell the user: a worker that is to work in the Folder itself says --same-folder",
        one_line(why)
    )
}

/// What a reason is, on one line and not longer than a line of the answer should be: git can say a page. The cut is at a whole character.
fn one_line(why: &str) -> String {
    let first = why.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it did not say why");
    let head = crate::graphemes::head(first, 240);
    if head.len() < first.len() { format!("{head}...") } else { head.to_string() }
}

/// Whether a helper gets a Worktree, shares the Folder or is refused. The cells, in the order they are asked:
///
/// 1. a person's own start shares (nothing changes for a person);
/// 2. `--same-folder` shares (the Manager asked);
/// 3. a helper that does not write shares (it only reads, or nothing is known of it);
/// 4. a helper for another Computer shares, and says so;
/// 5. otherwise the Folder is looked at, and only now (`repo` is not called for the four above, which read nothing): a repository with a
///    commit gives a Worktree; no repository or no commit shares and says so; a Folder that git could not be asked about is refused.
pub fn decide(ask: &Ask, repo: impl FnOnce() -> Repo) -> Verdict {
    if ask.caller == Caller::Person {
        return Verdict::Shares(Why::Person);
    }
    if ask.same_folder {
        return Verdict::Shares(Why::Asked);
    }
    if !may_write(ask.power) {
        return Verdict::Shares(Why::ReadsOnly);
    }
    if ask.other_computer {
        return Verdict::Shares(Why::OtherComputer);
    }
    match repo() {
        Repo::Ready(ready) => Verdict::Worktree(ready),
        Repo::No(why) => Verdict::Shares(Why::NoRepository(why)),
        Repo::NoCommit => Verdict::Shares(Why::NoCommit),
        Repo::Unreadable(why) => Verdict::Refused(refusal(&why)),
    }
}

/// How long git has to count the files with changes: a courtesy for the answer, and a big project is not made to wait for it.
const COUNT_PATIENCE: Duration = Duration::from_secs(4);

/// How long git has to say whether a Folder is a bare repository, which it answers at once.
const QUICK: Duration = Duration::from_secs(5);

/// What git says of a Folder, and the project it is when a Worktree can be made from it (`worktree::look`, which is what a Task is made from,
/// so that this and a Task never disagree about what a Folder is).
#[derive(Clone, Debug)]
pub struct Looked {
    pub repo: Repo,
    pub project: Option<Project>,
}

/// Looks at the Folder a helper would start in. Nothing is changed. The hostile cases, each by what git says: a folder that is not there or is
/// no repository, a bare repository (no files of its own), a repository with nothing committed, a detached `HEAD`, a Folder that is a
/// Worktree itself (the new one is made next to the project it belongs to, from the commit that Folder has checked out), and a Folder with
/// changes (the count of them goes in the answer).
pub fn look_repo(folder: &Path) -> Looked {
    let no = |repo: Repo| Looked { repo, project: None };
    if !folder.is_dir() {
        return no(Repo::No(format!("{} is not a folder", folder.display())));
    }
    let project = match worktree::look(folder) {
        Ok(project) => project,
        Err(error) => {
            // `look` words a folder that is in no repository, and a machine with no git, by themselves; a bare repository is told apart by asking.
            if worktree::is_no_repository(&error) || worktree::is_no_git(&error) {
                return no(Repo::No(error));
            }
            if worktree::ask_within(folder, &["rev-parse", "--is-bare-repository"], QUICK).is_ok_and(|said| said == "true") {
                return no(Repo::No(format!("{} is a bare git repository, which has no files of its own", folder.display())));
            }
            return no(Repo::Unreadable(error));
        }
    };
    if project.unborn {
        return Looked { repo: Repo::NoCommit, project: Some(project) };
    }
    // The new files are counted as the window counts them (`--untracked-files=normal`): a person who has `status.showUntrackedFiles` as `no` would have none of them counted, and as
    // `all` each file of a new folder.
    let changed = worktree::ask_within(&project.top, &["status", "--porcelain=v1", "--untracked-files=normal"], COUNT_PATIENCE)
        .ok()
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count());
    let ready = Ready { branch: project.branch.clone(), changed };
    Looked { repo: Repo::Ready(ready), project: Some(project) }
}

/// What a helper is called when its Worktree is made. The first of these that has a letter or a digit in it makes the name, as a Task is
/// named from its prompt (`worktree::name_from_prompt`: the first words, lower case, joined by dashes, cut at a whole character).
#[derive(Clone, Copy, Debug, Default)]
pub struct Called<'a> {
    /// `--name`: what the Manager called the helper.
    pub name: Option<&'a str>,
    /// `--prompt`: the work it was given.
    pub task: Option<&'a str>,
    /// The name of the tab it is started in (`tab new --name`).
    pub tab: Option<&'a str>,
    /// The agent it is (`claude`), as `agent_word` says it.
    pub agent: Option<&'a str>,
}

/// What a helper is called when nothing says: it is a helper, and not a task of a person's.
pub const UNNAMED: &str = "helper";

impl Called<'_> {
    /// The name before a number is put after it for a name that is taken: always one that `worktree::tidy_name` takes.
    pub fn base(&self) -> String {
        let named = |text: Option<&str>| text.and_then(worktree::name_from_prompt);
        named(self.name)
            .or_else(|| named(self.task))
            .or_else(|| match (self.tab, self.agent) {
                (Some(tab), Some(agent)) => worktree::name_from_prompt(&format!("{tab} {agent}")),
                _ => None,
            })
            .or_else(|| named(self.agent))
            .unwrap_or_else(|| UNNAMED.to_string())
    }
}

/// Whether a name is in use for a Worktree of this project: a branch of that name after `cursio/` is there, or a folder of that name is where
/// the Worktree would go (`dir` is the config's `worktree_dir`). Two helpers that are started at once with one name find it free both, and
/// the backend refuses the second (`make` goes round again): this is the check that the start makes first.
pub fn is_taken(project: &Project, dir: Option<&Path>, name: &str) -> bool {
    let branch = format!("refs/heads/{}{name}", worktree::BRANCH_PREFIX);
    worktree::yes(&project.top, &["show-ref", "--verify", "--quiet", &branch])
        || worktree::place(&project.main, name, dir).is_some_and(|path| std::fs::symlink_metadata(path).is_ok())
}

/// The name of a helper's Worktree among the names in use: what it is called, and a number after it when that is taken.
pub fn name_in(project: &Project, dir: Option<&Path>, called: &Called) -> String {
    worktree::unique_name(&called.base(), |candidate| is_taken(project, dir, candidate))
}

// ---- making it ---------------------------------------------------------------------------------------------------------------------------

/// A Worktree that was made for a helper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// Its name: the folder's, the Task's on the Board, and the branch's after `cursio/`.
    pub name: String,
    pub branch: String,
    /// The Worktree's own folder (its top).
    pub path: PathBuf,
    /// Where the helper starts: the folder of the Worktree that the Folder it was started in is of the project (a subfolder of the project is
    /// a subfolder of the Worktree), or the Worktree's top where that folder is not in it.
    pub cwd: PathBuf,
    /// What it was made from, as the answer says it: `main at abc123456`, or the checked-out commit where `HEAD` is detached.
    pub from: String,
    /// The commit it began at, as the answer says it: the first nine characters of its name.
    pub commit: String,
    /// The whole name of the commit it began at, as git gave it. It is what is kept to read the Worktree against later, and never `commit`: the start of a
    /// name can come to name two objects, and what reads a Worktree takes a whole name only.
    pub base: String,
    /// How many files with changes that are not committed the Folder has, which the Worktree does not: none said where git did not say.
    pub left_behind: Option<usize>,
    /// The files that were carried over from the project for it to run (`.env`).
    pub copied: Vec<String>,
    /// What is not as it should be, though it is made.
    pub notes: Vec<String>,
}

impl Made {
    /// What the answer says of it, for the pane it is in: where it is, what it came from, and what it does not have.
    pub fn words(&self, pane: u32) -> Vec<String> {
        let mut said = vec![format!(
            "pane {pane} works in a Worktree of its own, {} (branch {}, from {}): {}",
            self.name,
            self.branch,
            self.from,
            self.path.display()
        )];
        if let Some(files) = self.left_behind.filter(|files| *files > 0) {
            let (noun, verb) = if files == 1 { ("file", "stays") } else { ("files", "stay") };
            said.push(format!("{files} {noun} with changes that {} committed {verb} in this Folder: a Worktree starts from the last commit", if files == 1 { "is not" } else { "are not" }));
        }
        said.extend(self.notes.iter().cloned());
        said
    }
}

/// How many times a start looks for a name when the one it chose is found taken at the last moment: two helpers that are started at once
/// (an agent's tool calls run side by side) choose one name and both find it free.
const TRIES: usize = 4;

/// Whether the backend refused for a reason that another try mends: a name found taken at the last moment, or a lock that another start made at
/// the same moment still holds (git keeps its refs, its config and its list of worktrees one writer at a time).
fn mends_by_trying_again(error: &str) -> bool {
    worktree::is_name_taken(error) || error.contains("already exists") || error.contains("lock") || error.contains("File exists")
}

/// How long the start waits before it goes round again: a few starts that began together do not meet at the same moment once more.
fn pause(round: usize) -> Duration {
    Duration::from_millis(30 * (round as u64 + 1) + u64::from(std::process::id() % 7) * 9)
}

/// The folder that holds the Worktree, made before git is asked for it: a folder that cannot be made (the config's `worktree_dir` is a file or
/// is not writable, the disk is full) is said in the words of the disk, as a first line of git's does not, and nothing of git's is begun, which
/// would leave a branch of the new name behind.
fn make_room(path: &Path) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    std::fs::create_dir_all(parent).map_err(|error| format!("the folder for Worktrees ({}) cannot be made: {}", parent.display(), crate::io_words::why(&error)))
}

/// The folder of the Worktree where a helper starts: the same place in it as the Folder is in the project.
fn start_in(top: &Path, folder: &Path, new: &Path) -> (PathBuf, Option<String>) {
    let folder = crate::os_fs::canonical(folder).unwrap_or_else(|_| folder.to_path_buf());
    match folder.strip_prefix(top) {
        Ok(inside) if !inside.as_os_str().is_empty() => {
            let there = new.join(inside);
            if there.is_dir() {
                (there, None)
            } else {
                (new.to_path_buf(), Some(format!("{} is not in the Worktree (git does not have it), so the worker starts at its top", inside.display())))
            }
        }
        _ => (new.to_path_buf(), None),
    }
}

/// Makes the Worktree: the backend of a Task (`worktree::plan` and `make_files`), named from the helper, beside the project or where the config's
/// `worktree_dir` says, with the files that a Task is given (`.env`, the caches). The project's setup command is NOT run: it is the repository's
/// own, and a person sees it before it runs (the window shows it; the command line runs it only with `--setup`), and a helper's start asks nobody.
/// Nothing is made twice: a failed start is an error and no Worktree, and a name found taken at the last moment gets another.
pub fn make(project: &Project, ready: &Ready, folder: &Path, called: &Called, config: &Config) -> Result<Made, String> {
    let home = crate::procinfo::home();
    let dir = config.worktree_dir.as_deref().map(|setting| worktree::resolve_dir(setting, home.as_deref())).transpose()?;
    let cow = if config.worktree_cow { project.cow.or(Some(true)) } else { Some(false) };
    // A helper's branch is `cursio/NAME` whatever prefix the person chose for the branches of Tasks (`is_taken` looks for that one).
    let options = worktree::Options { branch: None, dir: dir.clone(), cow, prefix: None };
    let mut why = String::from("no name was free");
    for round in 0..TRIES {
        let name = name_in(project, dir.as_deref(), called);
        let made = worktree::plan(project, &name, None, &options).and_then(|plan| {
            make_room(&plan.path)?;
            worktree::make_files(&plan).map(|made| (plan, made))
        });
        let (plan, made) = match made {
            Ok(both) => both,
            Err(error) => {
                let again = mends_by_trying_again(&error);
                why = error;
                if again {
                    std::thread::sleep(pause(round));
                    continue;
                }
                break;
            }
        };
        let mut notes = made.notes.clone();
        if let Some(trouble) = &project.trouble {
            notes.push(trouble.clone());
        }
        if project.setup.is_some() {
            notes.push("the project's setup command was not run in it".to_string());
        }
        for (copy, reason) in &made.carried.skipped {
            notes.push(format!("{copy} was not copied: {reason}"));
        }
        let (cwd, off) = start_in(&project.top, folder, &made.path);
        notes.extend(off);
        let commit: String = plan.base_commit.chars().take(9).collect();
        let from = match &ready.branch {
            Some(branch) => format!("{branch} at {commit}"),
            None => format!("the checked-out commit {commit}"),
        };
        let base = plan.base_commit;
        return Ok(Made { name: plan.name, branch: made.branch, path: made.path, cwd, from, commit, base, left_behind: ready.changed, copied: made.carried.copied, notes });
    }
    Err(why)
}

/// Takes away a Worktree that was made for a helper that did not start (the server refused it, a key was used before, the server went away): a
/// helper that is refused leaves nothing behind. It is the one thing this code ever takes away, it is what this command made a moment ago, and
/// the backend's own look comes first (`Mode::Remove`: a Worktree with anything in it stays). None when it is gone; else a note that says where it stays.
pub fn put_away(made: &Made) -> Option<String> {
    let stays = |why: String| Some(format!("the Worktree {} that was made for it is still there ({}): {}", made.name, made.path.display(), one_line(&why)));
    match worktree::archive(&made.path, &made.path, worktree::Mode::Remove) {
        Ok(done) if done.removed => None,
        Ok(done) => stays(done.kept.unwrap_or_else(|| "it was not taken away".to_string())),
        Err(why) => stays(why),
    }
}

/// Where a helper works, as the start says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placed {
    /// A Worktree of its own.
    Own(Made),
    /// The Folder it was started in.
    Shares(Why),
}

impl Placed {
    /// The folder the helper is started in instead of the one it was given: its Worktree's, none where it works in the Folder.
    pub fn start_in(&self) -> Option<&Path> {
        match self {
            Placed::Own(made) => Some(&made.cwd),
            Placed::Shares(_) => None,
        }
    }

    /// What a helper that was given no name of its own is called in the window, the Manager's bar and the Board: its Worktree's name (a Task is
    /// named by its Worktree as well). None for a helper that shares the Folder, which keeps what it is called today.
    pub fn name(&self) -> Option<&str> {
        match self {
            Placed::Own(made) => Some(&made.name),
            Placed::Shares(_) => None,
        }
    }

    /// The name the start gives the pane: the one the Manager gave it, else its Worktree's.
    pub fn named(&self, given: Option<String>) -> Option<String> {
        given.or_else(|| self.name().map(str::to_string))
    }

    /// What the answer says of the helper in pane `pane`, as notes: where its Worktree is, or why it shares the Folder when that is news.
    pub fn words(&self, pane: u32) -> Vec<String> {
        match self {
            Placed::Own(made) => made.words(pane),
            Placed::Shares(why) => why.words().into_iter().collect(),
        }
    }

    /// `words` as notes on the error stream.
    pub fn lines(&self, pane: u32) -> Vec<String> {
        self.words(pane).into_iter().map(|words| format!("note: {words}")).collect()
    }

    /// The same for a program to read (`--json`): the pane, the folder it works in, its Worktree (name, branch, path, what it came from, how many
    /// files were left behind) or none, whether it shares the Folder and why, and the notes.
    pub fn json(&self, pane: u32, folder: &str) -> Value {
        match self {
            Placed::Own(made) => json!({
                "pane": pane,
                "folder": made.cwd.to_string_lossy(),
                "worktree": {
                    "name": made.name,
                    "branch": made.branch,
                    "path": made.path.to_string_lossy(),
                    "from": made.from,
                    "commit": made.commit,
                    "left_behind": made.left_behind,
                    "copied": made.copied,
                },
                "shares_folder": false,
                "why": Value::Null,
                "notes": self.words(pane).into_iter().skip(1).collect::<Vec<_>>(),
            }),
            Placed::Shares(why) => json!({
                "pane": pane,
                "folder": folder,
                "worktree": Value::Null,
                "shares_folder": true,
                "why": why.key(),
                "notes": self.words(pane),
            }),
        }
    }
}

/// What a command looks at before it wants a Worktree for a helper: the start line goes in, and the words of a refusal come out.
type Before<'a> = Box<dyn Fn(&str) -> Result<(), String> + 'a>;

/// What a command that starts helpers knows when it asks where they go: who started them, `--same-folder`, whether they are for another
/// Computer, the Folder they are started in, and what to look at before anything is made (`before`: the caps and the power of the Manager,
/// which a command line asks of the server's own rules, so that a refused helper leaves no Worktree). The Folder is looked at once, however many
/// helpers there are.
pub struct Placer<'a> {
    pub caller: Caller,
    pub same_folder: bool,
    pub other_computer: bool,
    folder: PathBuf,
    looked: OnceCell<Looked>,
    config: &'a Config,
    before: Before<'a>,
}

impl<'a> Placer<'a> {
    /// `folder` is the Folder as the start gives it (`~` stands for the home folder, as the server takes it; a relative one is the command's own).
    pub fn new(
        config: &'a Config,
        caller: Caller,
        same_folder: bool,
        other_computer: bool,
        folder: &str,
        before: impl Fn(&str) -> Result<(), String> + 'a,
    ) -> Self {
        let expanded = PathBuf::from(worktree::expand(folder, crate::procinfo::home().as_deref()));
        let folder = if expanded.is_relative() { std::env::current_dir().map(|here| here.join(&expanded)).unwrap_or(expanded) } else { expanded };
        Placer { caller, same_folder, other_computer, folder, looked: OnceCell::new(), config, before: Box::new(before) }
    }

    /// Where the helper started by this line goes, judged and not yet made (nothing is touched): a refusal is a start that does not happen, with
    /// its words (`refused:`, exit 5), and the caps and the power of its Manager (`before`) are looked at before a Worktree is wanted. A command
    /// that starts several helpers judges every one first and makes them after, so that one refused leaves none of the others behind.
    pub fn judge(&self, line: &str) -> Result<Decided, String> {
        let ask = Ask::of_line(line, self.caller, self.same_folder, self.other_computer);
        let verdict = decide(&ask, || self.looked.get_or_init(|| look_repo(&self.folder)).repo.clone());
        match verdict {
            Verdict::Shares(why) => Ok(Decided::Shares(why)),
            Verdict::Refused(words) => Err(words),
            Verdict::Worktree(ready) => {
                (self.before)(line)?;
                Ok(Decided::Worktree(ready))
            }
        }
    }

    /// What `judge` said, made: a Worktree for the helper (a failure to make one is a refusal too, and never a start in the Folder), or the Folder.
    pub fn make(&self, decided: Decided, called: &Called) -> Result<Placed, String> {
        match decided {
            Decided::Shares(why) => Ok(Placed::Shares(why)),
            Decided::Worktree(ready) => {
                let project = self.looked.get().and_then(|looked| looked.project.as_ref()).ok_or_else(|| refusal("the project was not looked at"))?;
                make(project, &ready, &self.folder, called, self.config).map(Placed::Own).map_err(|why| refusal(&why))
            }
        }
    }

    /// `judge` and `make` for one helper.
    pub fn place(&self, line: &str, called: &Called) -> Result<Placed, String> {
        let decided = self.judge(line)?;
        self.make(decided, called)
    }
}

/// What `Placer::judge` came to for one helper: it shares the Folder (and why), or it is to have a Worktree of its own made from the Folder.
#[derive(Clone, Debug)]
pub enum Decided {
    Shares(Why),
    Worktree(Ready),
}

/// The agent a start line names, as the word its card calls it (`claude` for `npx -y @agentclientprotocol/claude-agent-acp`), else the program
/// the line begins with; none for a line that has no word in it.
pub fn agent_word(line: &str) -> Option<String> {
    let words = crate::catalogue::split_command_line(line).ok()?;
    let by_card = words.iter().find_map(|word| crate::vendors::by_binary(word)).map(|vendor| vendor.spec().key.to_string());
    by_card.or_else(|| {
        let program = words.iter().find(|word| !word.contains('='))?;
        let word = crate::os_paths::last_part(program).to_string();
        // Windows runs a file by its ending, which is no part of what the program is called: `aider.exe` is the helper `aider`, as the tabs and the rail say it (`procinfo::program_name`),
        // and its Worktree is `aider-1`, not `aider-exe-1`. Another system has no such endings.
        #[cfg(windows)]
        let word = crate::procinfo::program_name(&word);
        Some(word).filter(|word| !word.is_empty())
    })
}

#[cfg(test)]
#[path = "helper_worktree_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "helper_worktree_make_tests.rs"]
mod make_tests;
#[cfg(all(test, windows))]
#[path = "helper_worktree_windows_tests.rs"]
mod windows_tests;
#[cfg(test)]
#[path = "helper_worktree_word_tests.rs"]
mod word_tests;
#[cfg(test)]
#[path = "helper_worktree_odd_path_tests.rs"]
mod odd_path_tests;
