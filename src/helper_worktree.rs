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

use crate::vendors::power::{self, Level};
use crate::worktree::{self, Project};
use std::path::Path;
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
    /// It is in no git repository (the reason, in git's own words: `/x is not in a git repository`), or git is not there to ask, or the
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
    /// The one plain line that tells whoever started the helper that it shares the Folder, and why, for the reasons that are news to them: a
    /// helper that may write, started by a Manager, that could not be given a Worktree. None for the others, which are what was asked
    /// (`--same-folder`, a person's own start) or change nothing (a helper that only reads). It is a note on the error stream, where the
    /// pane's number stays alone on the output.
    pub fn line(&self) -> Option<String> {
        const SHARES: &str = "note: this helper shares the Folder, as no Worktree can be made";
        match self {
            Why::Person | Why::ReadsOnly | Why::Asked => None,
            Why::OtherComputer => Some("note: this helper shares the Folder: a Worktree is not made for a helper on another Computer".to_string()),
            Why::NoRepository(why) => Some(format!("{SHARES}: {}", one_line(why))),
            Why::NoCommit => Some(format!("{SHARES}: no commit is checked out in it yet")),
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
        "refused: no Worktree could be made for this helper, so it was not started: {}; nothing was made. Tell the user: a helper that is to work in the Folder itself says --same-folder",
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
            if error.contains("is not in a git repository") || error.contains("git is not installed") {
                return no(Repo::No(error));
            }
            if worktree::ask_within(folder, &["rev-parse", "--is-bare-repository"], QUICK).is_ok_and(|said| said == "true") {
                return no(Repo::No(format!("{} is a bare repository, which has no files of its own", folder.display())));
            }
            return no(Repo::Unreadable(error));
        }
    };
    if project.unborn {
        return Looked { repo: Repo::NoCommit, project: Some(project) };
    }
    let changed = worktree::ask_within(&project.top, &["status", "--porcelain=v1"], COUNT_PATIENCE)
        .ok()
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count());
    let ready = Ready { branch: project.branch.clone(), changed };
    Looked { repo: Repo::Ready(ready), project: Some(project) }
}

/// What a start comes to, and the project it is made from when it is a Worktree.
#[derive(Clone, Debug)]
pub struct Judged {
    pub verdict: Verdict,
    pub project: Option<Project>,
}

/// `decide` for the Folder a helper would start in: the Folder is looked at only when the other cells leave it open.
pub fn judge(ask: &Ask, folder: &Path) -> Judged {
    let mut project = None;
    let verdict = decide(ask, || {
        let looked = look_repo(folder);
        project = looked.project;
        looked.repo
    });
    Judged { verdict, project }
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

/// The agent a start line names, as the word its card calls it (`claude` for `npx -y @agentclientprotocol/claude-agent-acp`), else the program
/// the line begins with; none for a line that has no word in it.
pub fn agent_word(line: &str) -> Option<String> {
    let words = crate::catalogue::split_command_line(line).ok()?;
    let by_card = words.iter().find_map(|word| crate::vendors::by_binary(word)).map(|vendor| vendor.spec().key.to_string());
    by_card.or_else(|| {
        let program = words.iter().find(|word| !word.contains('='))?;
        program.rsplit('/').next().filter(|word| !word.is_empty()).map(str::to_string)
    })
}

#[cfg(test)]
#[path = "helper_worktree_tests.rs"]
mod tests;
