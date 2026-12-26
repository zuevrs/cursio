//! What a person does with git before the work leaves the machine: see what changed, stage it (a file, or one hunk
//! of it), commit, push, pull, switch branch; and beside it the same for GitHub through `gh` (see `gh`).
//!
//! None of it is for a window. A computer with no screen runs it for a window on another one (`cursio git ...
//! --machine NAME`, see `cli`), and a window runs it on its own disk the same way, so everything that is said back is
//! plain data that can be written as JSON.
//!
//! Every call is a program run with its arguments as a list (no shell), with no prompt that could wait for a
//! person, a time it has, and a bound on what it may say. A program that is not answered in time is ended with
//! everything it started. What git says when it refuses is kept and given back as an `Error`, in words that say what
//! to do; nothing is ever forced: a hook that stops a commit stops it, and a push is not a forced one unless
//! `push_force_with_lease` is called on purpose.

#[cfg(test)]
use crate::diff;
use crate::disk;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use crate::os_fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
#[cfg(any(windows, test))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The local branches that are of no use any more, and taking them away in one batch that one call brings back (`Clean up branches`).
pub mod branches;
pub(crate) mod return_edits;
#[cfg(test)]
mod branches_tests;
/// What the name of a base branch is to git, whole, so that a tag of the same name is not read for it (b439).
mod base_ref;
#[cfg(test)]
mod base_tag_tests;
#[cfg(test)]
mod base_tip_tests;
mod cli;
/// What one commit changed, for the Branch view's page of a commit (`cursio git diff --commit`).
mod commit;
/// How one commit differs from another, whichever two a person picked: the change between their two trees, with nothing checked out (`cursio git diff --from A --to B`).
mod compare;
/// A repository brought to this computer by its address, and what the address may be (`Open repository...`, b873).
pub mod clone;
#[cfg(test)]
mod clone_tests;
/// The unchanged lines around the changes of a file (`Show 20 more lines`): the stretches between the pieces of a diff and what is opened.
pub mod context;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod drain_tests;
mod gh;
mod graph;
/// A branch switch that a hook of the person's stopped halfway: said so, with the one command that puts the files back (b381).
mod halfway;
#[cfg(test)]
mod merge_tests;
/// The one reader of `gh pr list` that the two below call: the command line, the way what `gh` printed is read, and what a `gh` that is missing, signed out or
/// without a GitHub remote is told as are in it, once (b3871).
mod pr_list;
/// The pull requests that GitHub merged, with the branch, the commit and the time of each, for the clean-up of a merged Task's Worktree (b872).
/// The window alone asks them: the headless server has no window to clean from.
mod merged;
pub use merged::{Merged, merged_of, merged_pulls};
/// The state of the pull request of each branch of a project (open, draft, merged, closed), for the list of sessions. The window alone asks it.
mod pulls;
#[allow(unused_imports)]
pub use pulls::{Pull, PullState, project_pulls, pull_of};
/// What happens to the pull requests of a project on GitHub, for the Automations that wait for it (`on github pr_opened`): asked through `gh` now and then, and what is new since the last look is
/// the event. The session server asks it as the window asks the two above.
mod pr_events;
pub use pr_events::{LookTrouble, PrEvent, Said, Seen, ask_here};
#[cfg(test)]
pub use pr_events::said_in_tests;
/// What `gh` says when the network, GitHub's servers or its rate limit are the cause, told as the kind of trouble it is (fix132 r5).
mod network;
#[cfg(test)]
mod network_tests;
mod probe;
#[cfg(test)]
mod branch_changes_tests;
#[cfg(test)]
mod branch_renames_tests;
#[cfg(test)]
mod check_words_cut_tests;
/// A `gh` of a test's own for the tests of the window, which are outside this module (`Place::fake_gh` does the same for the tests in it): the
/// calls of the test's thread run it in the place of the first `gh` on the path, and `None` says there is none. A merge (`pr_merge`) is
/// never run by a test that names none, so the real `gh` is not asked to merge.
#[cfg(test)]
pub(crate) fn use_gh_in_tests(program: Option<std::path::PathBuf>) {
    tests::set_gh(Some(program));
}
/// The usual lookup again, after `use_gh_in_tests`.
#[cfg(test)]
pub(crate) fn forget_gh_in_tests() {
    tests::set_gh(None);
}
mod report;
pub mod watcher;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod long_lists_tests;
#[cfg(test)]
mod added_then_deleted_tests;
#[cfg(test)]
mod stage_steps_tests;
/// Who owns a file, by the CODEOWNERS file of the repository: only a window narrows a list by it.
#[cfg(feature = "gui")]
pub mod owners;
/// Whether two helpers' Worktrees changed the same file (b28).
pub mod overlap;
#[cfg(test)]
mod overlap_tests;
#[cfg(test)]
mod places_tests;
/// Waiting for the checks of a pull request to end (`cursio git checks --wait`); the tool `checks` of an agent takes its numbers from here.
pub mod wait;
#[cfg(test)]
mod wait_tests;
#[cfg(test)]
mod program_doors_tests;
/// What a branch adds to the one it goes into, for the window's "Write it for me" (a window is what asks; the headless server has no use for it).
mod range;
/// What GitHub says of a failing check, line by line (a file, a line, a message): the list under a failing check in the Branch view (b3396). A window is what asks; the headless server has no view to show it in.
pub mod annotations;
#[cfg(test)]
mod unhappy_repos_tests;
#[cfg(test)]
mod halfway_tests;
#[cfg(test)]
mod revert_line_ends_tests;
#[cfg(test)]
mod legacy_text_tests;
#[cfg(test)]
mod legacy_encodings_tests;
/// What a window is shown of a diff in GBK, Shift-JIS, Windows-1251 or Latin-1: the letters, where the lines of the file say which encoding it is, and no patch of it is made of that text.
mod shown;
#[cfg(test)]
mod shown_tests;
#[cfg(test)]
mod shown_ends_tests;
#[cfg(test)]
mod shown_both_sides_tests;
#[cfg(test)]
mod legacy_repo_tests;
#[cfg(test)]
mod head_file_tests;
#[cfg(test)]
mod unhappy_repos2_tests;
#[cfg(test)]
mod damaged_tests;
#[cfg(test)]
mod odd_files_tests;
pub use cli::command;
pub use commit::{commit_changes, commit_patch};
/// The two commits of a comparison and the files that differ between them, as the window draws the page of a comparison (`cursio git diff --from A --to B` says them
/// through the command line, which names no type of them).
#[allow(unused_imports)]
pub use compare::{Compare, Standing, compare_changes, compare_patch};
/// The files of a commit as the window draws its page (`cursio git diff --commit` says them through the command line, which names no type of them).
#[allow(unused_imports)]
pub use commit::{Changed, Changes};
pub use graph::{Graph, Lane, graph};
pub use halfway::{halfway, way_back, words as halfway_words};
pub use network::Unreachable;
pub use probe::{Probe, probe};
/// What the window asks of the command line in this process; the headless server has no window to ask.
#[allow(unused_imports)]
pub use cli::answer;
pub use gh::{Check, CheckState, Checks, ItemKind, Mergeable, Pr, PrState, Review, Summary, checks, issue_view, named, pr_create, pr_edit, pr_for_branch, pr_merge, pr_ready, pull_view};
/// A merge that leaves the agent's line out of its message (the key `merge_drop_agent_line`): what the merges of a window ask for. `cursio git pr merge` has no config to read the key from, and keeps the message as it is.
#[allow(unused_imports)]
pub use gh::{MergeAs, pr_merge_with};
/// The GitHub repositories that the remotes of a folder are: what the window reads to tell which links of a Thread are of its own project (the
/// chips of `chat_ui::issue_chip`). The headless server has no Thread to look at.
#[allow(unused_imports)]
pub use gh::github_repos;
/// The remotes of a folder and the GitHub repository each is (`cursio git remotes`): what the window of a project on another computer asks of the
/// Cursio there, where it cannot read the folder's config itself.
#[allow(unused_imports)]
pub use gh::{RemoteRepo, remotes};
/// What the window hands over: an issue or a pull request that somebody wrote, and a person's words for one. The headless server reads them
/// through `cursio git` and has no window to name them in.
#[allow(unused_imports)]
pub use gh::{Hold, Item, Named};
/// What a pull request has to say to an agent: the checks that failed and the words of reviewers (see `report`).
pub use report::{failed_ci_report, pr_review_comments};
/// The same, as what a window puts on the line of an agent: the headless server has no window to do that. A project on another
/// computer is read by the Cursio there, and what it printed is `CiReport` and `ReviewReport` again (`received` makes them safe).
#[allow(unused_imports)]
pub use report::{CiReport, ReviewReport, Told, failed_ci_told, pr_review_told, told_ci, told_review};
#[allow(unused_imports)]
pub use range::{base_subjects, branch_commits, branch_diff};
/// A file as a revision of the project has it (`git show REV:path`) and the revisions it is offered at: what the window's view of a file `at` a
/// commit reads (`build100_g3`, t5). The headless server has no window to show it in.
mod show;
#[cfg(all(test, feature = "gui"))]
mod show_tests;
#[allow(unused_imports)]
pub use show::{Held, MOST_SHOWN, Revision, file_at, revisions_of};
// A commit and a branch as the text that an agent is given (`@git:` in the field of a Thread).
mod mention;
#[cfg(all(test, feature = "gui"))]
mod mention_tests;
#[allow(unused_imports)]
pub use mention::{Beyond, MOST_BRANCH_COMMITS, branch_beyond, commit_text};
/// Who wrote each line of a file (`git blame`): the column that the window's view of a file can show beside its lines (`Show git blame`). The headless server has no window to show it in.
mod blame;
#[cfg(all(test, feature = "gui"))]
mod blame_tests;
#[allow(unused_imports)]
pub use blame::{Facts, blame_of};
/// The link to a file on the page of the host that keeps the project's remote (`Copy remote URL`). The headless server has no window to copy it in.
mod remote_link;
#[cfg(all(test, feature = "gui"))]
mod remote_link_tests;
#[allow(unused_imports)]
pub use remote_link::file_link;
// The window only names what stopped a link in its tests; the words of it are said by the method `words`.
#[cfg(all(test, feature = "gui"))]
pub use remote_link::NoLink;
/// The stashes of a project: changes put aside, put back and thrown away (`cursio git stash`; the quiet row of the Changes panel).
pub mod stash;
#[cfg(test)]
mod stash_tests;
// The window names `Stash`, `Tag` and `FileCommit`; the headless server only runs the verbs, and its tests name them through `super::*`.
#[allow(unused_imports)]
pub use stash::{Stash, stashes};
/// The tags of a project: names on commits, made at the commit the folder is on and taken away (`cursio git tag`; the menu behind the three dots).
pub mod tags;
#[cfg(test)]
mod tags_tests;
#[allow(unused_imports)]
pub use tags::{Tag, tags};
/// The history of one file: the commits that touched it, renames followed (`cursio git log FILE`; the line `File history` of the menu of a file).
pub mod history;
#[cfg(test)]
mod history_tests;
#[allow(unused_imports)]
pub use history::{FileCommit, file_log};
/// What the commits that a turn made are, read from HEAD's own log after the turn: the card of what a turn did in git (`b2072`, N17).
pub mod turn;
#[cfg(test)]
mod turn_tests;
/// What git says of a Worktree that another program works in, read once, bounded in time and in bytes, and without a lock: the files of an assistant's task and the lines of each. Only the engine's own
/// reading of a task's result asks it, and the window's build does not carry that yet.
#[cfg_attr(not(test), expect(dead_code, reason = "only the reading of an assistant's task asks for it, and the window does not carry that yet"))]
pub(crate) mod look;
#[cfg(test)]
mod look_tests;
/// What a person's own git configuration and environment put into what is read through the shared wrapper: a signature's check, another encoding, the lines of `GIT_TRACE`.
#[cfg(test)]
mod config_leak_tests;
/// The rest of what a person's git configuration changes: the words of a commit, the names in the graph, the files of a folder of a bigger repository, the first commit of a file, a branch that a tag has the name of.
#[cfg(test)]
mod config_leak_more_tests;
/// The listings that only read (`log`, `branches`) take a person's words, which may hold the characters that their formats end a field and a record with.
#[cfg(test)]
mod framing_tests;
/// Taking a pull request out of draft and back (`pr_ready`, `cursio git pr ready`), against a stand-in `gh`.
#[cfg(test)]
mod ready_tests;
/// Changing the title and the description of the pull request of the branch (`pr_edit`, `cursio git pr edit`), against a stand-in `gh`.
#[cfg(all(test, unix))]
mod edit_tests;
/// The files of a branch read against a branch that a person picked in place of the usual base (`branch_changes_against`, `cursio git branch-status --against`).
#[cfg(test)]
mod against_tests;
/// The address of a file on the site of its project's remote (`Copy remote URL` in the menu of a file): GitHub, GitLab and Bitbucket, built from what git keeps and no more.
mod remote_url;
#[cfg(all(test, feature = "gui"))]
mod remote_url_tests;
#[allow(unused_imports)]
pub use remote_url::{NoUrl, remote_url_of};
/// Starting a repository in a folder that has none: only the `.git` folder is made, and a folder that has one is left as it is (b3402).
#[cfg(all(test, feature = "gui"))]
mod init_tests;
/// How long a stage has before git is ended (`STAGE`).
#[cfg(test)]
mod stage_time_tests;
/// A project that is a folder of a bigger repository: the names that `status` gives are the names that the calls that take paths read (b3921).
#[cfg(test)]
mod subfolder_tests;
/// The `status` of the window is timed for the line of Settings about a slow git (`git_pace`): what is a sample and what is not.
#[cfg(all(test, feature = "gui"))]
mod pace_tests;
/// Where a push goes when the project pulls from one remote and pushes to another (`branch.NAME.pushRemote`, `remote.pushDefault`), on real repositories.
#[cfg(test)]
mod push_remote_tests;
/// A diff that is longer than a read of git's words is given comes as its first part, and is known for it.
#[cfg(test)]
mod cut_diff_tests;
/// Telling git who the person is, in a home of the test's own.
#[cfg(test)]
mod author_tests;
/// What name a branch is sent under, and what it follows after: its own, whatever it followed (`git switch -c fix origin/main` is sent as `fix`), on real repositories.
#[cfg(test)]
mod push_name_tests;
/// A call that only looks is ended where what it says is more than a call keeps.
#[cfg(test)]
mod at_the_bound_tests;
/// What every call is told whatever the shell has: the variables that change a patch are taken away, and what keeps a program from asking a person is set.
#[cfg(test)]
mod standing_env_tests;
#[cfg(test)]
mod extra_word_tests;
/// A clone rooted in the person's home says what it tracks, and not what the person keeps beside it.
#[cfg(test)]
mod home_top_tests;
/// The line ends that a file keeps when a hunk is taken back from it: `git apply` writes every line as git writes a file, and a file of another kind comes back changed in every line.
mod line_ends;
/// The top of the working tree that a project's folder is in: where the files that `status` names are found (b4014). The window alone asks it.
mod top;
#[allow(unused_imports)]
pub use top::{top_asked, top_of};

/// A commit's name: its hash, in full.
pub type Oid = String;

// ---- what goes wrong -------------------------------------------------------------

/// Why a call did not do what it was asked, as a window or a script can tell it from another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Error {
    /// There is no git on this computer.
    NoGit,
    /// The folder is not in a git repository.
    NotARepo,
    /// A path that is not a file of the project, or could be taken for something else.
    BadPath { path: String },
    /// Nothing has changed at a path that was to be thrown away.
    NoChange { path: String },
    /// A name that cannot be a branch.
    BadName { name: String },
    EmptyMessage,
    /// Git has no name and email to put on the commit.
    NoIdentity,
    /// Nothing is staged, so there is nothing to commit.
    NothingStaged,
    /// Files are in conflict, and are to be settled first.
    Conflicts,
    /// Another git is at work in the project (it holds `index.lock`).
    Busy,
    /// A hook of the person's stopped it, and said why.
    Hook { output: String },
    /// The branch has nothing it follows, so there is nowhere to push to or pull from.
    NoUpstream,
    /// HEAD is on a commit, not on a branch.
    Detached,
    /// The project has no remote to push to.
    NoRemote,
    /// The remote has commits that the branch has not: the push was refused.
    Rejected { output: String },
    /// The branch and what it follows have each moved, so it cannot be pulled without a merge or a rebase.
    NotFastForward { output: String },
    /// What is changed would be overwritten.
    Dirty { output: String },
    /// The remote did not accept who git is.
    Auth { output: String },
    /// The remote cannot be reached.
    Offline { output: String },
    /// It took longer than it was given.
    Timeout { secs: u64 },
    /// The change that was asked for is not in the file any more: the file has changed since it was looked at.
    Stale,
    /// What cannot be taken back was asked for without a yes.
    NotConfirmed,
    /// Anything else that git refused, in its own words.
    Failed { code: Option<i32>, output: String },
    // What `gh` says (see `gh`).
    /// `gh` is not on this computer.
    GhMissing,
    /// `gh` is there, and nobody is signed in.
    GhNotSignedIn,
    /// None of the project's remotes is on GitHub.
    NoGithubRemote,
    /// A pull request needs a title.
    EmptyTitle,
    /// The branch is not on the remote yet, and a pull request is of what is there.
    NotPushed,
    /// The branch has a pull request already.
    PrExists { url: String },
    /// Anything else that `gh` refused, in its own words.
    GhFailed { code: Option<i32>, output: String },
    /// GitHub could not be used just now, and what `gh` said is the network (a reset, a timeout, a name that did not resolve), a gateway that is
    /// down, a rate limit or a certificate that is not accepted: `why` says which, and `output` keeps `gh`'s own words for the details.
    GhUnreachable { why: Unreachable, output: String },
    // What taking a commit back refuses (see `undo_last_commit`).
    /// There is no commit before the last one (or no commit at all), so none can be taken off.
    NothingToUndo,
    /// The last commit is a merge, which is not taken off in one step.
    MergeCommit,
    /// GitHub has no issue or pull request of that number for the project (or at the address that was given).
    NoSuchItem { number: u64 },
    /// A merge was asked of a pull request that is not the one of this folder's branch: only that one is merged from here.
    NotItsOwn { number: u64 },
    /// A merge was asked of a pull request that something holds back, and why in a sentence (see `Hold`).
    NotReady { why: String },
    /// A batch of deleted branches was asked to be brought back and none is kept (see `branches::restore`): it was brought back
    /// already, or it is more than seven days old, or there was none.
    NothingToRestore,
    /// A switch of branch that a hook of the person's stopped halfway: the folder holds the files of `new` and the branch is still `old` (b381, see
    /// `halfway`). Nothing was put back.
    Halfway { old: String, new: String },
    /// A merge was asked of the commit that a person was shown, and the pull request has a newer one now (b857): nothing was merged.
    HeadMoved,
    /// A clone was asked into a folder that is there already: nothing is written over it, an empty one too (b873).
    Exists { path: String },
    /// A clone that was stopped by the one who asked for it (b873).
    Cancelled,
    /// An address that cannot be given to git as an address to clone from: empty, a dash in front, a line break in it (b873).
    BadAddress { address: String },
    // What the stashes and the tags refuse (see `stash` and `tags`).
    /// Something was to be put aside and nothing in the folder has changed (a new file counts, unless it was left out).
    NothingToStash,
    /// A stash that is not in the list: it was dropped, or the list has changed since it was looked at.
    NoSuchStash { name: String },
    /// A name that cannot be a tag.
    BadTag { name: String },
    /// A tag of that name is there already: it is not moved and nothing is written over it.
    TagExists { name: String },
    /// A tag that is not there.
    NoSuchTag { name: String },
    /// A pull request was to be taken out of draft, or put back in one, and it cannot be: it is not the one of this folder's branch, or it is not
    /// open any more. `why` says which in a sentence; nothing was asked of GitHub (see `gh::pr_ready`).
    NotChanged { why: String },
    /// A commit that the project does not have, or words that are no hash of one: what was to be shown of a commit is not shown.
    NoSuchCommit { name: String },
    /// Git could not make its lock file in the project's `.git` folder, and the system's reason is not "File exists": the folder is shut to this
    /// person, on a disk that is read-only or full. `why` is that reason in the words of `io_words`, for a sentence that goes after a colon.
    NotWritable { why: String },
    /// Files that git could not read when they were to be staged (a file whose mode shuts it to this person): they are left out and everything else
    /// is staged, so `paths` are the ones that are still to be dealt with.
    Unreadable { paths: Vec<String> },
    /// The lock file of the index is there, nothing says that another git is at work, and it is old: a git that was ended by a crash or a power cut left it, and
    /// "try again in a moment" would be said for ever. `path` is the file; it is not deleted from here, for a git that waits in an editor holds the same lock.
    LeftBehind { path: String },
    /// Git could not be started at all: the system had no room for one more program (the limit of programs that a person may run is spent, or the memory is) or would not run it.
    /// `why` is the cause in the words of `io_words::why_not_started`, for a sentence that goes after a colon. It is told as this, and never as a folder with nothing changed in it or
    /// as something that git said.
    NotStarted { why: String },
    /// The folder holds a repository that git cannot use, or the index of its repository is broken: what is shown of the folder cannot be trusted, and no new repository is offered over
    /// it. `said` is the line that says what is the matter (git's own, or what was found in the index).
    Damaged { part: Damage, said: String },
}

/// What of a repository is damaged (`Error::Damaged`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Damage {
    /// The repository as a whole: a `.git` that leads to a repository that is gone, a `HEAD` that is no reference, the folder of objects taken away. Git says that the folder is no repository.
    Repository,
    /// The index, the list of what is staged: a file cut short, a file of another kind put in its place.
    Index,
}

impl Error {
    /// What the program said, for the kinds of failure that keep it.
    pub fn output(&self) -> Option<&str> {
        match self {
            Error::Hook { output }
            | Error::Rejected { output }
            | Error::NotFastForward { output }
            | Error::Dirty { output }
            | Error::Auth { output }
            | Error::Offline { output }
            | Error::Failed { output, .. }
            | Error::GhFailed { output, .. }
            | Error::GhUnreachable { output, .. } => Some(output),
            _ => None,
        }
    }
}

/// The line of a program's words that says what went wrong: the first that git or `gh` marks as an error, and else the
/// first there is. Not more than a line of a window.
pub(crate) fn gist(output: &str) -> String {
    let lines = || output.lines().map(str::trim).filter(|line| !line.is_empty());
    // Git ends every push that failed with a line that says no more than that it did (`error: failed to push some refs to 'URL'`): what a hook or a remote said
    // is above it, and is what a person has to read.
    let bare = |line: &&str| !line.starts_with("error: failed to push some refs");
    let line = lines()
        .filter(bare)
        .find_map(|line| line.strip_prefix("fatal:").or_else(|| line.strip_prefix("error:")))
        // What the other end's hook or service said, which git passes on as `remote: ...` (a push says it after what it did, and its first line is only `To URL`).
        .or_else(|| lines().find_map(|line| line.strip_prefix("remote:").map(|said| said.trim_start().trim_start_matches("error:"))))
        .or_else(|| lines().find(bare))
        .or_else(|| lines().next())
        .unwrap_or("it said nothing");
    crate::graphemes::head(line.trim(), 200).to_string()
}

/// A name of the person's put in a line of words: what is not text (a line break, a tab, the escape that starts a colour, a mark that turns the text round)
/// is one mark that says something was there, so that the words stay the one line they are.
fn one_line(name: &str) -> String {
    name.chars().map(|ch| if ch.is_control() || crate::graphemes::is_unseen(ch) { '\u{fffd}' } else { ch }).collect()
}

impl std::fmt::Display for Error {
    /// The sentence of the failure, in the language of the window that shows it (b1898: a push that failed or a branch with no upstream was said in English inside a Russian line). Where nothing
    /// speaks Russian (a test, the session server, a scripted run) the table is not asked and the words are these.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoGit => f.write_str(tr!("git is not installed")),
            Error::NotARepo => f.write_str(tr!("this folder is not a git repository")),
            Error::BadPath { path } => f.write_str(&tr_f!("not a path inside the project: {}", one_line(path))),
            Error::NoChange { path } => f.write_str(&tr_f!("nothing has changed at {}", one_line(path))),
            Error::BadName { name } => f.write_str(&tr_f!("not a branch name: {}", one_line(name))),
            Error::EmptyMessage => f.write_str(tr!("the commit message is empty")),
            Error::NoIdentity => f.write_str(tr!(
                "git does not know who you are: run `git config --global user.name \"Your Name\"` and `git config --global user.email you@example.com`"
            )),
            Error::NothingStaged => f.write_str(tr!("nothing is staged, so there is nothing to commit")),
            Error::Conflicts => f.write_str(tr!("files are in conflict: settle them first")),
            Error::Busy => f.write_str(tr!("another git is at work in this project: try again in a moment")),
            Error::Hook { output } => f.write_str(&tr_f!("a git hook stopped it: {}", gist(output))),
            Error::NoUpstream => f.write_str(tr!("this branch has no upstream yet: publish it first")),
            Error::Detached => f.write_str(tr!("HEAD is not on a branch")),
            Error::NoRemote => f.write_str(tr!("this project has no remote to push to (add one with `git remote add origin URL`)")),
            Error::Rejected { .. } => f.write_str(tr!("the remote has commits that this branch does not: pull first")),
            Error::NotFastForward { .. } => f.write_str(tr!("cannot fast-forward: this branch and its upstream have each moved, so merge or rebase in a terminal")),
            Error::Dirty { .. } => f.write_str(tr!("your changes would be overwritten: commit or discard them first")),
            Error::Auth { .. } => f.write_str(tr!("the remote did not accept who git is: check its credentials (ssh key or credential helper)")),
            Error::Offline { .. } => f.write_str(tr!("cannot reach the remote: is there a network?")),
            Error::Timeout { secs } => f.write_str(&tr_f!("it did not answer in {}: try again", crate::elapsed::span(*secs))),
            Error::Stale => f.write_str(tr!("the file has changed since you looked at it: look again")),
            Error::NotConfirmed => f.write_str(tr!("that cannot be taken back, and was not confirmed")),
            Error::Failed { output, .. } if output.trim().is_empty() => f.write_str(tr!("git failed without saying why")),
            Error::Failed { output, .. } => f.write_str(&tr_f!("git said: {}", gist(output))),
            Error::GhMissing => f.write_str(tr!("gh is not installed")),
            Error::GhNotSignedIn => f.write_str(tr!("gh is not signed in: run gh auth login")),
            Error::NoGithubRemote => f.write_str(tr!("this folder has no GitHub remote")),
            Error::EmptyTitle => f.write_str(tr!("the pull request needs a title")),
            Error::NotPushed => f.write_str(tr!("the branch is not on the remote yet: push it first")),
            Error::PrExists { url } => f.write_str(&tr_f!("this branch has a pull request already: {url}", url = url)),
            Error::GhFailed { output, .. } if output.trim().is_empty() => f.write_str(tr!("gh failed without saying why")),
            Error::GhFailed { output, .. } => f.write_str(&tr_f!("gh said: {}", gist(output))),
            // The sentence first and `gh`'s own line behind it: the line is what to look up, and not what a person reads first.
            Error::GhUnreachable { why, output } if output.trim().is_empty() => f.write_str(&why.words()),
            Error::GhUnreachable { why, output } => f.write_str(&tr_f!("{} (gh said: {})", why.words(), one_line(&gist(output)))),
            Error::NothingToUndo => f.write_str(tr!("there is no earlier commit to go back to")),
            Error::MergeCommit => f.write_str(tr!("the last commit is a merge: take it back in a terminal, where its two sides can be told apart")),
            Error::NoSuchItem { number } => f.write_str(&tr_f!("GitHub has no issue or pull request #{number} for this project", number = number)),
            Error::NotItsOwn { number } => {
                // The number is a hole with its `#`: a row of the table that begins with `#` is a comment.
                f.write_str(&tr_f!("{pull} is not the pull request of this branch, and only that one is merged from here", pull = format!("#{number}")))
            }
            Error::NotReady { why } => f.write_str(&tr_f!("it is not ready to merge: {why}", why = why)),
            Error::NothingToRestore => {
                f.write_str(tr!("there is no deleted branch to bring back: it was brought back already, or it was deleted more than 7 days ago"))
            }
            Error::Halfway { old, new } => f.write_str(&halfway::words(old, new)),
            Error::HeadMoved => f.write_str(tr!("A new commit landed after you looked. Look again, then merge.")),
            Error::Exists { path } => f.write_str(&tr_f!("{} is there already: give a folder that is not, and nothing is written over it", one_line(path))),
            Error::Cancelled => f.write_str(tr!("it was stopped")),
            Error::BadAddress { address } => f.write_str(&tr_f!("not an address to clone from: {}", one_line(address))),
            Error::NothingToStash => f.write_str(tr!("nothing has changed, so there is nothing to stash")),
            Error::NoSuchStash { name } => f.write_str(&tr_f!("there is no stash {}: it was dropped, or the list has changed", one_line(name))),
            Error::BadTag { name } => f.write_str(&tr_f!("not a tag name: {}", one_line(name))),
            Error::TagExists { name } => f.write_str(&tr_f!("there is a tag {} already", one_line(name))),
            Error::NoSuchTag { name } => f.write_str(&tr_f!("there is no tag {}", one_line(name))),
            Error::NotChanged { why } => f.write_str(&tr_f!("the pull request was not changed: {why}", why = why)),
            Error::NoSuchCommit { name } => f.write_str(&tr_f!("there is no commit {}", one_line(name))),
            Error::NotWritable { why } => f.write_str(&tr_f!("git cannot write in this project: {why}", why = why)),
            Error::Unreadable { paths } => match paths.as_slice() {
                [one] => f.write_str(&tr_f!("{} cannot be read, so it was left out; everything else is staged", one_line(one))),
                _ => f.write_str(&tr_f!("{count} files cannot be read, so they were left out; everything else is staged", count = paths.len())),
            },
            Error::LeftBehind { path } => f.write_str(&tr_f!("git is stopped by a lock file that was left behind: delete {path} if no other git is running", path = one_line(path))),
            Error::NotStarted { why } => f.write_str(&tr_f!("git could not be started: {why}", why = why)),
            Error::Damaged { part: Damage::Repository, said } => f.write_str(&tr_f!("this folder's git repository is damaged: {said}", said = one_line(said))),
            Error::Damaged { part: Damage::Index, said } => f.write_str(&tr_f!("the index of this git repository is damaged: {said}", said = one_line(said))),
        }
    }
}

impl std::error::Error for Error {}

/// The reason that git gives for a lock file it could not make (`fatal: Unable to create '/p/.git/index.lock': Permission denied` gives
/// `Permission denied`), or nothing when the lock is there already (`File exists`, the sign of another git) or the line is not that one.
fn lock_refusal(said: &str) -> Option<&str> {
    let line = said.lines().find(|line| line.contains("index.lock'"))?;
    let why = line.rsplit_once("': ")?.1.trim().trim_end_matches('.');
    (!why.is_empty() && !why.eq_ignore_ascii_case("file exists")).then_some(why)
}

/// What the system said (`strerror`, in git's words) as the sentence part that `io_words` would give for it: `Permission denied` is `permission
/// was denied`. A reason that is not one of the three that a person can mend is kept as it was said, in lower case. It is not `os_words::system_words`
/// (a line of the settings in a Mac's or a PC's words, whose literal calls the Windows table reads): the words here are the program's own on every system, and
/// the name is kept apart from that one so that a line given to this is not taken for a line that needs a Windows form.
fn reason_words(why: &str) -> String {
    let kind = match why.to_ascii_lowercase().as_str() {
        "permission denied" | "operation not permitted" => Some(io::ErrorKind::PermissionDenied),
        "read-only file system" => Some(io::ErrorKind::ReadOnlyFilesystem),
        "no space left on device" | "disk quota exceeded" => Some(io::ErrorKind::StorageFull),
        _ => None,
    };
    match kind {
        Some(kind) => crate::io_words::why(&io::Error::from(kind)),
        None => {
            let mut chars = why.chars();
            chars.next().map(|first| first.to_lowercase().chain(chars).collect()).unwrap_or_default()
        }
    }
}

/// How old a lock file of the index is before "another git is at work" is no longer the likely word for it: the longest that a git of ordinary work holds it is the
/// time of a commit message written in an editor, and the sentence that is said then still says "if no other git is running".
const LEFT_BEHIND_AFTER: std::time::Duration = std::time::Duration::from_secs(120);

/// The lock file that git named (`Unable to create '/p/.git/index.lock': File exists`) when it is older than `LEFT_BEHIND_AFTER`; nothing for a young one, for a line
/// that names none, or for a file that is not there to be looked at.
fn left_behind(said: &str) -> Option<String> {
    let line = said.lines().find(|line| line.contains("index.lock': File exists"))?;
    let path = line.split_once("Unable to create '")?.1.split_once("': ")?.0;
    let age = std::fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()?;
    (age >= LEFT_BEHIND_AFTER).then(|| path.to_string())
}

/// Whether one of git's own lines (not one that the far end of a push sent, `remote: ...`: that disk is not this one) has one of `words`.
fn says_itself(said: &str, words: &[&str]) -> bool {
    said.lines().filter(|line| !line.trim_start().starts_with("remote:")).any(|line| {
        let low = line.to_lowercase();
        words.iter().any(|word| low.contains(word))
    })
}

/// What git says (`LC_ALL=C`) when it opens an index that is broken, as `read-cache.c` words it: `index file smaller than expected`, `index file corrupt` (with `bad signature` or
/// `bad index version` before it), `bad index file sha1 signature`, `unknown index entry format`, `malformed name field in the index`. A file that cannot be mapped is not here: that is
/// a disk or a memory that failed as often as a file that is wrong.
const INDEX_DAMAGE: &[&str] =
    &["index file smaller than expected", "index file corrupt", "bad index file sha1 signature", "bad index version", "unknown index entry format", "malformed name field in the index"];

/// What a failing git said, as the kind of failure it is when it is one that is known (the words are git's with
/// `LC_ALL=C`, which every call sets).
fn known(said: &str, code: Option<i32>) -> Option<Error> {
    let low = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    let output = || said.to_string();
    Some(if has(&["not a git repository", "gitfile does not point to a valid repository"]) {
        Error::NotARepo
    } else if says_itself(said, INDEX_DAMAGE) {
        // The words of git for an index that it cannot read: the file is cut short, its checksum is not its own, it is of a kind that this git does not know.
        Error::Damaged { part: Damage::Index, said: gist(said) }
    } else if has(&[
        "author identity unknown",
        "unable to auto-detect email address",
        "no email was given",
        "no name was given",
        "empty ident name",
    ]) {
        Error::NoIdentity
    } else if has(&["nothing to commit", "no changes added to commit", "nothing added to commit"]) {
        Error::NothingStaged
    } else if has(&["index.lock", "another git process seems to be running"]) {
        // Only "File exists" says that another git holds the lock; any other reason is the project's own (a folder this person may not write
        // in, a disk that is read-only or full), and "try again in a moment" would be false for it.
        match lock_refusal(said) {
            Some(why) if !has(&["another git process seems to be running"]) => Error::NotWritable { why: reason_words(why) },
            _ => left_behind(said).map_or(Error::Busy, |path| Error::LeftBehind { path }),
        }
    } else if says_itself(said, &["no space left on device", "disk quota exceeded"]) {
        // A write that failed for want of room says it in the system's words, without a lock file in the line.
        Error::NotWritable { why: reason_words("no space left on device") }
    } else if says_itself(said, &["read-only file system"]) {
        Error::NotWritable { why: reason_words("read-only file system") }
    } else if has(&["unmerged files", "unmerged paths", "resolve your current index first", "you have not concluded your merge"]) {
        Error::Conflicts
    } else if has(&["would be overwritten by", "please commit your changes or stash them"]) {
        Error::Dirty { output: output() }
    } else if has(&["no tracking information for the current branch", "has no upstream branch", "no upstream configured"]) {
        Error::NoUpstream
    } else if has(&["not possible to fast-forward", "diverging branches can't be fast-forwarded"]) {
        Error::NotFastForward { output: output() }
    } else if has(&["[rejected]", "non-fast-forward", "stale info"]) {
        Error::Rejected { output: output() }
    } else if has(&[
        "authentication failed",
        "could not read username",
        "could not read password",
        "permission denied (publickey)",
        "terminal prompts disabled",
    ]) {
        Error::Auth { output: output() }
    } else if has(&["could not resolve host", "network is unreachable", "connection timed out", "could not connect to server"]) || network::git_could_not_connect(said) {
        Error::Offline { output: output() }
    } else {
        let _ = code;
        return None;
    })
}

fn failure(ran: &Ran) -> Error {
    let said = ran.said();
    known(&said, ran.code).unwrap_or(Error::Failed { code: ran.code, output: said })
}

// ---- running a program -----------------------------------------------------------

/// How long a call has, by what it does: looking, changing, a commit (the person's hooks may run a test suite), and
/// what goes over a network.
const QUICK: Duration = Duration::from_secs(15);
const WRITE: Duration = Duration::from_secs(60);
const HOOKS: Duration = Duration::from_secs(300);
const NETWORK: Duration = Duration::from_secs(120);
/// How long a stage has. Its cost is the files, and the names it is given do not count them: a folder holds files that are not listed, and everything holds them all. Five thousand files took 48
/// seconds on a machine that was busy, and a call that is ended halfway leaves `index.lock` behind, so that every call after it says that another git is at work. So a stage has what a
/// commit has, and not what a write of one line has: a filter of the person's, such as git-lfs, reads each file too.
const STAGE: Duration = HOOKS;

/// The most that is kept of what a program says; what is more is read and let go, so that the program is not left
/// waiting to say it.
const MOST: usize = 4 * 1024 * 1024;

/// How long to wait for the end of what a program said, once it has ended: a hook that left something running keeps
/// the pipe open for as long as that runs.
pub(crate) const GRACE: Duration = Duration::from_millis(1500);

/// What a program said and how it ended.
#[derive(Debug)]
pub(crate) struct Ran {
    /// None when a signal ended it.
    pub code: Option<i32>,
    /// The signal that ended it, when one did.
    pub signal: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// It said more than is kept.
    pub cut: bool,
}

impl Ran {
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    pub fn out(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// All of it, for a person: what it printed, then what it complained of. A program that a signal ended before it
    /// said anything says which signal, so that the error is not an empty one that no one can look into.
    pub fn said(&self) -> String {
        let mut said = String::from_utf8_lossy(&self.stdout).trim().to_string();
        let err = String::from_utf8_lossy(&self.stderr);
        let err = err.trim();
        if !said.is_empty() && !err.is_empty() {
            said.push('\n');
        }
        said.push_str(err);
        match self.signal {
            Some(signal) if said.is_empty() => format!("it was ended by signal {signal}{} before it said anything", signal_name(signal)),
            _ => said,
        }
    }
}

/// The name of a signal that is likely to end a program, in brackets after its number.
#[cfg(unix)]
fn signal_name(signal: i32) -> &'static str {
    match signal {
        libc::SIGHUP => " (SIGHUP)",
        libc::SIGINT => " (SIGINT)",
        libc::SIGABRT => " (SIGABRT)",
        libc::SIGBUS => " (SIGBUS)",
        libc::SIGKILL => " (SIGKILL)",
        libc::SIGSEGV => " (SIGSEGV)",
        libc::SIGPIPE => " (SIGPIPE)",
        libc::SIGTERM => " (SIGTERM)",
        _ => "",
    }
}

/// No program ends by a signal on Windows (`os_process::signal_of` finds none there), so there is no name to give one.
#[cfg(windows)]
fn signal_name(signal: i32) -> &'static str {
    let _ = signal;
    ""
}

/// Why a program was not run to its end.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// There is no such program.
    Missing,
    Io(String),
    Timeout,
}

/// What a pipe said: the bytes that are kept, and whether it said more than that.
pub(crate) struct Taken {
    pub bytes: Vec<u8>,
    pub cut: bool,
}

/// What the reader of a pipe has so far. `let_go` is said when what was kept has been taken: a reader that goes on after
/// that (the pipe is still open) reads and drops.
struct Buffer {
    source: Option<Box<dyn Read + Send>>,
    most: usize,
    taken: Taken,
    let_go: bool,
    eof: bool,
}

impl Buffer {
    /// Reads all bytes currently available on the non-blocking pipe without waiting. Returns `true` when the pipe has
    /// reached EOF (or an unrecoverable read error) and no more bytes can ever arrive.
    fn drain_ready(&mut self) -> bool {
        let Some(source) = self.source.as_mut() else {
            self.eof = true;
            return true;
        };
        let mut chunk = [0u8; 16 * 1024];
        loop {
            match source.read(&mut chunk) {
                Ok(0) => {
                    self.eof = true;
                    self.source = None;
                    return true;
                }
                Ok(count) => {
                    let room = if self.let_go { 0 } else { self.most.saturating_sub(self.taken.bytes.len()) };
                    self.taken.bytes.extend_from_slice(&chunk[..count.min(room)]);
                    self.taken.cut |= count > room;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return false,
                Err(_) => {
                    self.eof = true;
                    self.source = None;
                    return true;
                }
            }
        }
    }
}

/// A pipe that is read on a thread of its own into a bounded buffer: the buffer, and a bell that rings when the pipe is at
/// its end. For every program that is run and waited for, and whose children may keep its pipes open after it has ended
/// (a hook that started a server): its end is waited for a little, with `take`, and never joined.
pub(crate) struct Drain {
    buffer: Arc<Mutex<Buffer>>,
    done: Receiver<()>,
}

impl Drain {
    /// Drains any bytes currently buffered in the kernel pipe on the caller's thread without blocking.
    pub(crate) fn poll_once(&self) {
        if let Ok(mut buffer) = self.buffer.try_lock() {
            let _ = buffer.drain_ready();
        }
    }

    /// Whether the pipe has said more than is kept so far. Asked without waiting: where the reader holds the buffer just now it is asked again at the next look.
    pub(crate) fn said_more(&self) -> bool {
        self.buffer.try_lock().is_ok_and(|buffer| buffer.taken.cut)
    }

    /// What the pipe said by `until`: if it is not at its end yet it is waited for till then and no longer, and what is in the
    /// buffer is taken. The caller thread drains the non-blocking pipe directly as well, so output already written by a child
    /// that has exited is never lost when the OS scheduler delays the background reader thread under heavy test concurrency.
    pub(crate) fn take(self, until: Instant) -> Taken {
        loop {
            {
                let mut buffer = self.buffer.lock().unwrap_or_else(PoisonError::into_inner);
                if buffer.drain_ready() || Instant::now() >= until {
                    buffer.let_go = true;
                    return Taken { bytes: std::mem::take(&mut buffer.taken.bytes), cut: buffer.taken.cut };
                }
            }
            let wait = until.saturating_duration_since(Instant::now()).min(Duration::from_millis(20));
            if self.done.recv_timeout(wait).is_ok() {
                let mut buffer = self.buffer.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = buffer.drain_ready();
                buffer.let_go = true;
                return Taken { bytes: std::mem::take(&mut buffer.taken.bytes), cut: buffer.taken.cut };
            }
        }
    }
}

/// Reads a pipe into a buffer of at most `most` bytes; what is more is read and let go, so that the
/// program is not left waiting to say it.
#[cfg(unix)]
pub(crate) fn drain(source: Option<impl Read + std::os::fd::AsRawFd + Send + 'static>, most: usize) -> Drain {
    let (done, wait) = mpsc::channel();
    let fd = source.as_ref().map(std::os::fd::AsRawFd::as_raw_fd);
    if let Some(fd) = fd {
        // SAFETY: `fd` is the open pipe file descriptor owned by `source`. Setting `O_NONBLOCK` lets both the background
        // reader thread and `Drain::take` on the caller thread drain available bytes without holding the mutex across a
        // blocking `read` syscall.
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
        }
    }
    let buffer = Arc::new(Mutex::new(Buffer {
        source: source.map(|s| Box::new(s) as Box<dyn Read + Send>),
        most,
        taken: Taken { bytes: Vec::new(), cut: false },
        let_go: false,
        eof: fd.is_none(),
    }));
    match fd {
        Some(fd) => {
            let into = Arc::clone(&buffer);
            let _ = std::thread::Builder::new().spawn(move || {
                loop {
                    let reached_eof = {
                        let mut buffer = into.lock().unwrap_or_else(PoisonError::into_inner);
                        buffer.drain_ready()
                    };
                    if reached_eof {
                        break;
                    }
                    let mut pfd = libc::pollfd { fd, events: libc::POLLIN | libc::POLLHUP, revents: 0 };
                    // SAFETY: `pfd` is a valid single-element pollfd on the stack.
                    let rc = unsafe { libc::poll(&mut pfd, 1, 50) };
                    if rc < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                        break;
                    }
                }
                let _ = done.send(());
            });
        }
        None => {
            let _ = done.send(());
        }
    }
    Drain { buffer, done: wait }
}

/// `drain` for Windows, where a pipe has no non-blocking mode in the standard library (`PeekNamedPipe` would ask it: M4) and so is read by `drain_by_thread`.
#[cfg(windows)]
pub(crate) fn drain(source: Option<impl Read + Send + 'static>, most: usize) -> Drain {
    drain_by_thread(source, most)
}

/// What `drain_by_thread` puts in the buffer's place of a source: it has nothing to give (`WouldBlock`) until the thread that reads the pipe has come to its
/// end, and then it is at its end, so that `Buffer::drain_ready` and `Drain::take` need no other way of knowing.
#[cfg(any(windows, test))]
struct Ended(Arc<AtomicBool>);

#[cfg(any(windows, test))]
impl Read for Ended {
    fn read(&mut self, _into: &mut [u8]) -> io::Result<usize> {
        if self.0.load(Ordering::Acquire) { Ok(0) } else { Err(io::ErrorKind::WouldBlock.into()) }
    }
}

/// Reads a pipe on a thread of its own that blocks for as long as the pipe is open and keeps what it reads, up to `most` bytes, in the same buffer that `drain`
/// fills. `Drain::take` waits for the thread as it does for the other and gives up on it at its time, and what the thread reads after that is let go. A blocking
/// read cannot be taken back, so the thread is never joined: one that a program left a pipe to ends when the pipe does, as it does with `drain`.
#[cfg(any(windows, test))]
fn drain_by_thread(source: Option<impl Read + Send + 'static>, most: usize) -> Drain {
    let (done, wait) = mpsc::channel();
    let ended = Arc::new(AtomicBool::new(source.is_none()));
    let buffer = Arc::new(Mutex::new(Buffer {
        source: Some(Box::new(Ended(Arc::clone(&ended)))),
        most,
        taken: Taken { bytes: Vec::new(), cut: false },
        let_go: false,
        eof: false,
    }));
    match source {
        Some(mut pipe) => {
            let into = Arc::clone(&buffer);
            let _ = std::thread::Builder::new().spawn(move || {
                let mut chunk = vec![0u8; 16 * 1024];
                loop {
                    match pipe.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(count) => {
                            let mut buffer = into.lock().unwrap_or_else(PoisonError::into_inner);
                            let room = if buffer.let_go { 0 } else { buffer.most.saturating_sub(buffer.taken.bytes.len()) };
                            buffer.taken.bytes.extend_from_slice(&chunk[..count.min(room)]);
                            buffer.taken.cut |= count > room;
                        }
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => break,
                    }
                }
                ended.store(true, Ordering::Release);
                let _ = done.send(());
            });
        }
        None => {
            let _ = done.send(());
        }
    }
    Drain { buffer, done: wait }
}

/// Takes from a command the variables that would point git at another repository than the folder it is run in: a shell
/// that keeps the bare repository of its dotfiles in `GIT_DIR`, or a hook that started this program, has them, and `git -C`
/// does not override them. Without this, `discard` and `commit` of a project would act on that other one. `gh` has two of its
/// own: a shell of a person who works on one repository all day has `GH_REPO` in it, and every pull request that `gh` is asked
/// for in another folder would be that repository's; `GH_HOST` sends what `gh` asks outside a repository (a clone, the check of a login)
/// to another host than github.com, which is the one that these calls are for. The last two change how git writes a patch: a person
/// who keeps `GIT_EXTERNAL_DIFF` in a shell has a program of their own write it, and `GIT_DIFF_OPTS` sets its context, so that what a
/// call reads of a diff is not the diff that it parses. This is the one list: a place that starts git takes it from here.
pub(crate) fn forget_repository(command: &mut Command) {
    for variable in REPOSITORY_VARIABLES {
        command.env_remove(variable);
    }
}

/// The variables that point git, or `gh`, at another repository, other objects or another host than the folder it is run in, and the two that change how a patch is written.
const REPOSITORY_VARIABLES: [&str; 13] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
    "GIT_NAMESPACE",
    "GIT_QUARANTINE_PATH",
    "GH_REPO",
    "GH_HOST",
    "GIT_DIFF_OPTS",
    "GIT_EXTERNAL_DIFF",
];

/// What every call that must not wait for a person says to git, and to what git starts: no question on a terminal, no window of a credential manager (`GIT_TERMINAL_PROMPT` does not stop
/// it), no editor, no question of `gh`. `prepared` sets them, and a program that is started with an environment of its own (the install of a plugin) takes them from here.
pub(crate) const NO_ASKING: [(&str, &str); 5] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("GIT_EDITOR", "true"),
    ("GIT_SEQUENCE_EDITOR", "true"),
    ("GH_PROMPT_DISABLED", "1"),
];

/// Runs a program in a folder and says what it said. The program gets no terminal (it is the leader of a session of
/// its own, so that neither git nor ssh can ask a person for a password on one), no stdin but `input`, and a
/// time to end in: past it, it and everything it started are ended. Not a shell: `args` are the arguments.
pub(crate) fn run(
    program: &Path,
    dir: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    input: Option<&[u8]>,
    patience: Duration,
) -> Result<Ran, Trouble> {
    run_ending(program, dir, args, envs, input, patience, false)
}

/// `run`, and where `at_the_bound` is said a program that has said more than is kept (`MOST`, `Ran::cut`) is ended at that moment, with what it started: a call that only looks (a diff of
/// a file of hundreds of megabytes) has nothing more that anyone reads, and went on writing the rest into the void until its time was out, so that it ended as a call that did not answer. It
/// is told as one that ended well with its words cut: what it kept is all there is.
pub(crate) fn run_ending(
    program: &Path,
    dir: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    input: Option<&[u8]>,
    patience: Duration,
    at_the_bound: bool,
) -> Result<Ran, Trouble> {
    let overall_deadline = Instant::now() + patience;
    loop {
        let remaining = overall_deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(50));
        let ran = run_once(program, dir, args, envs, input, remaining, at_the_bound)?;
        if !ran.ok() && Instant::now() < overall_deadline && is_transient_fork_or_exec_error(&ran.stderr) {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        return Ok(ran);
    }
}

fn is_transient_fork_or_exec_error(stderr: &[u8]) -> bool {
    let text = String::from_utf8_lossy(stderr);
    text.contains("Text file busy")
        || text.contains("Resource temporarily unavailable")
        || text.contains("Cannot allocate memory")
        || text.contains("unable to create thread")
        || text.contains("cannot fork")
        || text.contains("fork:")
}

/// The path that `command` will run with: the one that was set for it, or else the one this program has. None when this program's own is not text.
fn path_of(command: &Command) -> Option<String> {
    if let Some((_, set)) = command.get_envs().find(|(key, _)| *key == std::ffi::OsStr::new("PATH")) {
        return Some(set.map(|set| set.to_string_lossy().into_owned()).unwrap_or_default());
    }
    match std::env::var("PATH") {
        Ok(path) => Some(path),
        Err(std::env::VarError::NotPresent) => Some(String::new()),
        Err(std::env::VarError::NotUnicode(_)) => None,
    }
}

/// Makes a program the leader of a session and a group of its own: nothing that it starts (git, and the hooks, filters and credential helpers that git
/// starts) can ask a person for anything on a terminal, and all of it can be ended with it (`end_group`). The git of `worktree` and `checkpoint` is
/// run the same way, so that a hook that never ends does not outlive the call that gave up on it.
pub(crate) fn lead_group(command: &mut Command) {
    crate::os_process::lead_session(command);
}

/// Keeps the group of a program that `lead_group` made, from the moment that it is started, so that `end_group` reaches all that it started even where
/// the system has no group to signal (`os_process::follow_group`: the programs that git's shell runs for a hook on Windows are not found by their
/// parents). The call tells it that it is over (`stand_down`) when git ended by itself, and what git left running then runs on, as it does on a Unix.
pub(crate) fn follow_group(child: &std::process::Child) -> crate::os_process::Followed {
    crate::os_process::follow_group(child.id() as crate::os_process::Pid)
}

/// Ends a program that `lead_group` made, and everything that it started, and waits for it.
pub(crate) fn end_group(child: &mut std::process::Child) {
    // A signal to the group that the child is the leader of; it is not waited for yet, so its number is not another's.
    let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
    let _ = child.kill();
    let _ = child.wait();
}

/// The program, ready to be run as every call of this module runs one: in `dir`, with no prompt that a person could be waited for, the
/// variables that name another repository taken away, the usual places after the path, and a session and a group of its own. What the
/// caller reads of its output is its own to pipe (`stdout` and `stderr` are piped; `input` says whether stdin is).
pub(crate) fn prepared(program: &Path, dir: &Path, args: &[&str], envs: &[(&str, &str)], input: bool) -> Command {
    let mut command = crate::os_exec::command(program);
    command
        .args(args)
        .current_dir(dir)
        .envs(NO_ASKING)
        .env("NO_COLOR", "1")
        .env("LC_ALL", "C")
        .stdin(if input { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    #[cfg(test)]
    for (key, value) in tests::env() {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    // After the test's own variables, so that a test can set one of these and see that it does not get through.
    forget_repository(&mut command);
    // What the caller names itself is meant, and goes through: `probe` gives git an object folder of its own to write into. It comes
    // after the strip, so that what a shell or a hook has set is still taken away.
    for (key, value) in envs.iter().filter(|(key, _)| REPOSITORY_VARIABLES.contains(key)) {
        command.env(key, value);
    }
    // A window that was started from the Dock has the path `/usr/bin:/bin`, and what git starts (a hook that runs `npx` or `cargo`, a filter, a
    // credential helper) is found where a terminal finds it: the usual places come after the person's own folders, as they do for `gh` (`b224`).
    if let Some(own) = path_of(&command) {
        command.env("PATH", gh::with_usual_places(&own));
    }
    // It is its own group, so that all it started can be ended with it.
    lead_group(&mut command);
    command
}

/// The name of the thread that writes a patch that is too big for the pipe.
pub(crate) const STDIN_FEED: &str = "pipe zonokfe";

fn run_once(
    program: &Path,
    dir: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    input: Option<&[u8]>,
    patience: Duration,
    at_the_bound: bool,
) -> Result<Ran, Trouble> {
    let mut command = prepared(program, dir, args, envs, input.is_some());
    let spawn_deadline = Instant::now() + patience.min(Duration::from_secs(30));
    let mut child = crate::catalogue::spawn_until(&mut command, spawn_deadline).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => Trouble::Missing,
        _ => Trouble::Io(crate::io_words::why_not_started(&error)),
    })?;
    let following = follow_group(&child);
    if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
        if bytes.len() <= 8 * 1024 {
            let _ = stdin.write_all(bytes);
            drop(stdin);
        } else {
            let bytes = bytes.to_vec();
            // A thread, so that a patch that fills the pipe does not wait for a program that is waiting to say something.
            let _ = std::thread::Builder::new().name(STDIN_FEED.into()).spawn(move || {
                let _ = stdin.write_all(&bytes);
            });
        }
    }
    let (out, err) = (drain(child.stdout.take(), MOST), drain(child.stderr.take(), MOST));
    let deadline = Instant::now() + patience;
    let mut ended_at_the_bound = false;
    let status = loop {
        out.poll_once();
        err.poll_once();
        if at_the_bound && out.said_more() {
            end_group(&mut child);
            ended_at_the_bound = true;
            break None;
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                end_group(&mut child);
                break None;
            }
        }
    };
    if ended_at_the_bound {
        // Not `stand_down`: what the program started goes with it.
        let until = Instant::now() + GRACE;
        let (out, err) = (out.take(until), err.take(until));
        return Ok(Ran { code: Some(0), signal: None, stdout: out.bytes, stderr: err.bytes, cut: true });
    }
    let Some(status) = status else { return Err(Trouble::Timeout) };
    following.stand_down();
    let until = Instant::now() + GRACE;
    let (out, err) = (out.take(until), err.take(until));
    Ok(Ran { code: status.code(), signal: crate::os_process::signal_of(&status), stdout: out.bytes, stderr: err.bytes, cut: out.cut || err.cut })
}

/// Why a program was not run, as the error a window is told.
pub(crate) fn trouble(trouble: Trouble, patience: Duration, missing: Error) -> Error {
    match trouble {
        Trouble::Missing => missing,
        Trouble::Timeout => Error::Timeout { secs: patience.as_secs() },
        // A git that could not be started has said nothing: the system had no room for it, or would not run it.
        Trouble::Io(why) if matches!(missing, Error::NoGit) => Error::NotStarted { why },
        Trouble::Io(error) => Error::Failed { code: None, output: error },
    }
}

/// What stands before the words of every call that `git` makes. What a person's own git configuration says of how git writes is theirs and no part of what this reads or
/// writes: the check of a signature that `log.showSignature` has git print into the words of a commit; another encoding for the log (`i18n.logOutputEncoding`) or for the
/// words of a commit (`i18n.commitEncoding`), which makes words that are written here as UTF-8 unreadable when they are read back; the escape codes that `color.ui` and
/// `color.diff` have git put into what it says where nobody looks at a terminal; and `diff.relative`, which makes a diff name its files from the folder it is run in and leave
/// out the rest, where a project is a folder of a bigger repository.
const STANDING: [&str; 16] = [
    "-c", "core.fsmonitor=false",
    "-c", "core.quotepath=off",
    "-c", "log.showSignature=false",
    "-c", "i18n.logOutputEncoding=UTF-8",
    "-c", "i18n.commitEncoding=UTF-8",
    "-c", "diff.relative=false",
    "-c", "color.ui=false",
    "-c", "color.diff=false",
];

/// Runs git in a project. A call that only looks takes no lock (a commit that an agent makes at the same time is not
/// made to fail by it); neither starts a daemon.
fn git(root: &Path, args: &[&str], patience: Duration, looking: bool, input: Option<&[u8]>) -> Result<Ran, Error> {
    if !root.is_dir() {
        return Err(Error::NotARepo);
    }
    let program = disk::git().ok_or(Error::NoGit)?;
    // A test can ask for more than a call is given (`tests::Place::new`): a machine that is busy is not what ends it.
    #[cfg(test)]
    let patience = patience.max(tests::patience());
    let mut all = STANDING.to_vec();
    if looking {
        all.insert(0, "--no-optional-locks");
    }
    all.extend_from_slice(args);
    let envs: &[(&str, &str)] = if looking { &[("GIT_OPTIONAL_LOCKS", "0")] } else { &[] };
    run_ending(&program, root, &all, envs, input, patience, looking).map_err(|problem| trouble(problem, patience, Error::NoGit))
}

/// The same, and a git that refused is the error it says.
fn git_ok(root: &Path, args: &[&str], patience: Duration, looking: bool, input: Option<&[u8]>) -> Result<Ran, Error> {
    let ran = git(root, args, patience, looking, input)?;
    if ran.ok() { Ok(ran) } else { Err(failure(&ran)) }
}

// ---- paths -----------------------------------------------------------------------

/// A path from the root of the project, cleaned of `./` and doubled slashes, and refused when it is empty, goes out of
/// the project, is absolute, or begins with `-` (a person who has a file of that name names it `./-name`).
pub fn clean(path: &str) -> Result<String, Error> {
    use std::path::Component;
    let bad = || Error::BadPath { path: crate::graphemes::head(path, 200).to_string() };
    if path.is_empty() || path.starts_with('-') || path.contains('\0') {
        return Err(bad());
    }
    let mut parts = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str().ok_or_else(bad)?),
            Component::CurDir => {}
            _ => return Err(bad()),
        }
    }
    if parts.is_empty() {
        return Err(bad());
    }
    let mut text = parts.join("/");
    if path.ends_with('/') {
        text.push('/');
    }
    Ok(text)
}

/// What git is told of a path: from the root of the project, whatever folder git is run in, and as a name and not a
/// pattern (a file called `*.rs` is not every Rust file).
fn spec(path: &str) -> Result<String, Error> {
    Ok(format!(":(top,literal){}", clean(path)?))
}

/// The paths as git is told of them, in the groups that fit an argument list: what the system takes as one command line, less what stands before the paths. Windows takes
/// 32,767 letters for the whole line (the quotes that it puts round a name with a space in it are letters too), and a Unix some hundred thousand bytes.
fn specs(paths: &[String]) -> Result<Vec<Vec<String>>, Error> {
    const GROUP: usize = if cfg!(windows) { 30_000 } else { 100_000 };
    let mut groups: Vec<Vec<String>> = vec![Vec::new()];
    let mut size = 0;
    for path in paths {
        let spec = spec(path)?;
        let quotes = if cfg!(windows) && spec.contains(char::is_whitespace) { 2 } else { 0 };
        if size + spec.len() + quotes > GROUP && !groups.last().is_some_and(Vec::is_empty) {
            groups.push(Vec::new());
            size = 0;
        }
        size += spec.len() + quotes + 1;
        groups.last_mut().expect("there is a group").push(spec);
    }
    groups.retain(|group| !group.is_empty());
    Ok(groups)
}

/// Runs git with `args`, then `--`, then each group of paths in turn.
fn with_paths(root: &Path, args: &[&str], paths: &[String], patience: Duration) -> Result<(), Error> {
    for group in specs(paths)? {
        let mut all: Vec<&str> = args.to_vec();
        all.push("--");
        all.extend(group.iter().map(String::as_str));
        git_ok(root, &all, patience, false, None)?;
    }
    Ok(())
}

// ---- what has changed ------------------------------------------------------------

/// How a file differs, in the index from the last commit or in the folder from the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Modified,
    /// A file that is a link now, or the other way round.
    TypeChanged,
    Added,
    Deleted,
    Renamed,
    Copied,
}

/// How the two sides of a merge left a file that is in conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Conflict {
    BothModified,
    BothAdded,
    BothDeleted,
    AddedByUs,
    AddedByThem,
    DeletedByUs,
    DeletedByThem,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A path from the root of the project in the one form that `clean` accepts when it begins with a dash.
fn undashed(path: &str) -> String {
    if path.starts_with('-') { format!("./{path}") } else { path.to_string() }
}

/// A file that is not as it was committed, by its path from the root of the project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// A folder that is all new is one file, and its path ends with `/` as git says it.
    pub path: String,
    /// Where a file that was renamed or copied was from. (No key of a file is left out when it has nothing to say: `--json` documents
    /// have one key set whatever the data, `null` or `false` for nothing, as `src/cli_contract_tests/shapes/` holds them to.)
    #[serde(default)]
    pub from: Option<String>,
    /// How the index differs from the last commit: what is staged.
    #[serde(default)]
    pub index: Option<Kind>,
    /// How the folder differs from the index: what is not staged.
    #[serde(default)]
    pub worktree: Option<Kind>,
    #[serde(default)]
    pub conflict: Option<Conflict>,
    /// Not known to git yet.
    #[serde(default)]
    pub untracked: bool,
}

impl File {
    pub fn is_staged(&self) -> bool {
        self.index.is_some() && self.conflict.is_none()
    }

    /// There is something to stage in it: a change in the folder, or a file that is new.
    pub fn is_unstaged(&self) -> bool {
        (self.worktree.is_some() || self.untracked) && self.conflict.is_none()
    }

    /// What to name to take this file out of the next commit (`unstage`): where it is now and, for a rename, where it
    /// was, so that the rename goes whole. A name that begins with a dash is given as `./name`, which is the one way to
    /// name it (see `clean`).
    pub fn paths(&self) -> Vec<String> {
        std::iter::once(&self.path).chain(self.from.as_ref()).map(|path| undashed(path)).collect()
    }

    /// What to name to stage this file or to throw its changes away (`stage`, `discard`): where it is now. The name that
    /// a rename left is in neither the folder nor the index, and git refuses a name that matches nothing there.
    pub fn here(&self) -> Vec<String> {
        vec![undashed(&self.path)]
    }
}

/// Which branch a project is on, and how it stands with the one it follows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Branch {
    /// None when HEAD is on a commit and not on a branch.
    pub name: Option<String>,
    /// The commit it is at: none before the first commit.
    pub oid: Option<Oid>,
    /// What it follows, as `origin/main`.
    pub upstream: Option<String>,
    /// How many commits it has that the upstream has not, and the other way round.
    pub ahead: usize,
    pub behind: usize,
}

impl Branch {
    pub fn detached(&self) -> bool {
        self.name.is_none() && self.oid.is_some()
    }

    /// Where a push of this branch goes, as a person reads it: the remote that it follows and the branch's own name there (`origin/fix`), which is what a push sends it as
    /// (`push`). None for a branch that follows nothing (the remote of its first push is chosen when it is pushed) and for a head that is on no branch. A remote that the project's
    /// settings name for pushes (`remote_of`) is not known here: this is what the status says, and the answer of a push names the one that it went to.
    pub fn push_target(&self) -> Option<String> {
        let name = self.name.as_deref()?;
        let (remote, _) = self.upstream.as_deref()?.split_once('/')?;
        Some(format!("{remote}/{name}"))
    }
}

/// What `git status` says of a project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub branch: Branch,
    /// In the order of the paths.
    pub files: Vec<File>,
    /// How many there were past the last that is kept.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: usize,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// The most files of a project that are kept: more than this is not a list to look at.
const MOST_FILES: usize = 3000;

impl Status {
    pub fn is_clean(&self) -> bool {
        self.files.is_empty()
    }

    pub fn staged(&self) -> impl Iterator<Item = &File> {
        self.files.iter().filter(|file| file.is_staged())
    }

    pub fn unstaged(&self) -> impl Iterator<Item = &File> {
        self.files.iter().filter(|file| file.is_unstaged())
    }

    pub fn conflicted(&self) -> impl Iterator<Item = &File> {
        self.files.iter().filter(|file| file.conflict.is_some())
    }
}

fn kind_of(letter: char) -> Option<Kind> {
    Some(match letter {
        'M' => Kind::Modified,
        'T' => Kind::TypeChanged,
        'A' => Kind::Added,
        'D' => Kind::Deleted,
        'R' => Kind::Renamed,
        'C' => Kind::Copied,
        _ => return None,
    })
}

fn conflict_of(x: char, y: char) -> Option<Conflict> {
    Some(match (x, y) {
        ('U', 'U') => Conflict::BothModified,
        ('A', 'A') => Conflict::BothAdded,
        ('D', 'D') => Conflict::BothDeleted,
        ('A', 'U') => Conflict::AddedByUs,
        ('U', 'A') => Conflict::AddedByThem,
        ('D', 'U') => Conflict::DeletedByUs,
        ('U', 'D') => Conflict::DeletedByThem,
        _ => return None,
    })
}

/// The first `N` words of a line, and the rest of it as the last (a path has spaces in it).
fn words<const N: usize>(line: &str) -> Option<[&str; N]> {
    let mut found = [""; N];
    let mut parts = line.splitn(N, ' ');
    for slot in &mut found {
        *slot = parts.next()?;
    }
    Some(found)
}

/// What `git status --porcelain=v2 --branch -z` said. Each entry ends at a zero; the entry of a rename is followed by
/// where it was from, as one of its own.
pub fn parse_status(said: &[u8]) -> Status {
    let text = String::from_utf8_lossy(said);
    let mut status = Status::default();
    let mut parts = text.split('\0');
    while let Some(entry) = parts.next() {
        let Some((what, rest)) = entry.split_once(' ') else { continue };
        let tracked = |xy: &str, path: &str, from: Option<&str>| {
            let mut letters = xy.chars();
            let (x, y) = (letters.next().unwrap_or('.'), letters.next().unwrap_or('.'));
            File {
                path: path.to_string(),
                from: from.map(str::to_string),
                index: kind_of(x),
                worktree: kind_of(y),
                conflict: conflict_of(x, y),
                untracked: false,
            }
        };
        match what {
            "#" => {
                let Some((key, value)) = rest.split_once(' ') else { continue };
                let branch = &mut status.branch;
                match key {
                    "branch.oid" if value != "(initial)" => branch.oid = Some(value.to_string()),
                    "branch.head" if value != "(detached)" => branch.name = Some(value.to_string()),
                    "branch.upstream" => branch.upstream = Some(value.to_string()),
                    "branch.ab" => {
                        let count = |word: Option<&str>, sign: char| {
                            word.and_then(|word| word.strip_prefix(sign)).and_then(|number| number.parse().ok()).unwrap_or(0)
                        };
                        let mut both = value.split(' ');
                        branch.ahead = count(both.next(), '+');
                        branch.behind = count(both.next(), '-');
                    }
                    _ => {}
                }
            }
            "1" => {
                if let Some(word) = words::<8>(rest) {
                    status.files.push(tracked(word[0], word[7], None));
                }
            }
            "2" => {
                if let Some(word) = words::<9>(rest) {
                    let from = parts.next();
                    status.files.push(tracked(word[0], word[8], from));
                }
            }
            "u" => {
                if let Some(word) = words::<10>(rest) {
                    status.files.push(tracked(word[0], word[9], None));
                }
            }
            "?" => status.files.push(File { path: rest.to_string(), untracked: true, ..File::default() }),
            _ => {}
        }
    }
    status.files.sort_by(|a, b| a.path.cmp(&b.path));
    status.more = status.files.len().saturating_sub(MOST_FILES);
    status.files.truncate(MOST_FILES);
    status
}

/// What has changed in a project, in the index and in the folder, and which branch it is on.
pub fn status(root: &Path) -> Result<Status, Error> {
    status_under(root, &crate::os_paths::home_dir())
}

/// `status` for a person whose home is `home`: a root that holds it is not asked for the files that git does not know (`disk::untracked_asked`).
fn status_under(root: &Path, home: &Path) -> Result<Status, Error> {
    let started = Instant::now();
    let ran = git(root, &["status", "--porcelain=v2", "--branch", "-z", disk::untracked_asked(root, home)], QUICK, true, None)?;
    if !ran.ok() {
        return Err(refused(root, &ran));
    }
    // How long it took is kept in memory for the one line of Settings that says git is slow (`git_pace`).
    crate::git_pace::seen(root, started.elapsed());
    let status = status_of(&ran.stdout, ran.cut);
    match unnamed(&status) {
        Some(damage) => Err(damage),
        None => Ok(status),
    }
}

/// The damage of an index that git read without a word: a file that is cut short, or is another file, is read into entries that have no names, and a list of files with empty names is no
/// list of what changed.
fn unnamed(status: &Status) -> Option<Error> {
    status.files.iter().any(|file| file.path.is_empty()).then(|| Error::Damaged { part: Damage::Index, said: tr!("an entry of it has no name").to_string() })
}

/// The error of a call that git refused in `root`. What git said is the kind of failure it is, except that `not a git repository` is the answer for two folders that are not alike: one that
/// has no repository, and one that holds the marker of a repository that git cannot use (a `.git` that leads to a repository that is gone, a `HEAD` that is no reference, the objects taken
/// away). The second is told as damaged, with the line git said, and no new repository is offered over it.
fn refused(root: &Path, ran: &Ran) -> Error {
    let error = failure(ran);
    if error == Error::NotARepo && !matches!(disk::git_project_of(root, crate::procinfo::home().as_deref()), disk::GitLookup::None) {
        return Error::Damaged { part: Damage::Repository, said: gist(&ran.said()) };
    }
    error
}

/// What `parse_status` makes of the output of git's status, which is `cut` when it was more than is kept. The entry that the cut
/// was in has lost its end, and a path with its end gone is another path (one that a stage or a discard would then name): it is
/// left out, with the from-path that a cut between a rename and its origin leaves it without, and is counted in `more`.
fn status_of(said: &[u8], cut: bool) -> Status {
    if !cut {
        return parse_status(said);
    }
    // Each entry ends at a zero: what is after the last one is the part that was cut.
    let whole = said.iter().rposition(|byte| *byte == 0).map_or(0, |at| at + 1);
    let mut whole = &said[..whole];
    // The entry of a rename is followed by where it was from: one that is last has lost it.
    if let Some(last) = whole.strip_suffix(b"\0").map(|rest| rest.rsplit(|byte| *byte == 0).next().unwrap_or(rest))
        && last.starts_with(b"2 ")
    {
        whole = &whole[..whole.len() - last.len() - 1];
    }
    let mut status = parse_status(whole);
    status.more += 1;
    status
}

// ---- staging ---------------------------------------------------------------------

/// Puts these paths, as they are now, in the next commit: a file, a folder, a file that was deleted. (A file that was
/// renamed is named by where it is now: `File::here`.) A file that was put in the index and then taken out of the folder
/// stays in the index as it was put (`added_then_deleted`).
pub fn stage(root: &Path, paths: &[String]) -> Result<(), Error> {
    let mut left_out = Vec::new();
    for group in specs(paths)? {
        let mut all: Vec<&str> = vec!["add", "-A", "--ignore-errors", "--"];
        all.extend(group.iter().map(String::as_str));
        let kept = leave_out(&added_then_deleted(root, &group));
        all.extend(kept.iter().map(String::as_str));
        match add(root, &all) {
            Err(Error::Unreadable { paths }) => left_out.extend(paths),
            other => other?,
        }
    }
    if left_out.is_empty() { Ok(()) } else { Err(Error::Unreadable { paths: left_out }) }
}

/// One `git add` that stages what it can read: a file that cannot be read (its mode shuts it to this person) is left out and git goes on with the others
/// (`--ignore-errors`, which still ends with a failure for the one it left out), so that one file does not keep the rest from being staged, and the
/// failure that comes of it is told as that and not in git's own lines.
fn add(root: &Path, args: &[&str]) -> Result<(), Error> {
    let ran = git(root, args, STAGE, false, None)?;
    if ran.ok() {
        return Ok(());
    }
    Err(match unreadable_files(&ran.said()) {
        Some(paths) => Error::Unreadable { paths },
        None => failure(&ran),
    })
}

/// The files that `git add --ignore-errors` left out because it could not read them, from what it said (`error: open("a/b"): Permission denied` and
/// `error: unable to index file 'a/b'`, for each); nothing when it said anything else too, which is then not this and is told as what it is. A folder that
/// is shut to this person is not looked into and git warns of it (`warning: could not open directory 'a/'`), which does not fail what it did read.
fn unreadable_files(said: &str) -> Option<Vec<String>> {
    let (mut opened, mut indexed) = (Vec::new(), Vec::new());
    for line in said.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(path) = line.strip_prefix("error: open(\"").and_then(|rest| rest.strip_suffix("\"): Permission denied")) {
            opened.push(path.to_string());
        } else if let Some(path) = line.strip_prefix("error: unable to index file '").and_then(|rest| rest.strip_suffix('\'')) {
            indexed.push(path.to_string());
        } else if line.starts_with("warning: could not open directory '") && line.ends_with("': Permission denied") {
            continue;
        } else {
            return None;
        }
    }
    indexed.sort();
    indexed.dedup();
    (!indexed.is_empty() && indexed.iter().all(|path| opened.contains(path))).then_some(indexed)
}

/// The files that were put in the index and then taken out of the folder (`AD`: added, then deleted), among these paths or, with none, in the whole project. No commit has
/// such a file, so `git add -A` takes it for a file that was deleted and drops it from the index: the only copy of what was added is gone, and the status does not say
/// so. A stage leaves each of them as it is. A look that fails is no list: the stage goes on as it did, and what git says of its own failure is told.
fn added_then_deleted(root: &Path, specs: &[String]) -> Vec<String> {
    let mut args = vec!["status", "--porcelain=v2", "-z", "--untracked-files=no"];
    if !specs.is_empty() {
        args.push("--");
        args.extend(specs.iter().map(String::as_str));
    }
    match git(root, &args, QUICK, true, None) {
        Ok(ran) if ran.ok() => added_then_deleted_in(&ran.stdout),
        _ => Vec::new(),
    }
}

/// The paths that `git status --porcelain=v2 -z` lists as added to the index and gone from the folder. Not `parse_status`: that keeps the first `MOST_FILES` by name,
/// and a stage of more files than that must not lose one of these to the cut.
fn added_then_deleted_in(said: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(said);
    let mut parts = text.split('\0');
    let mut found = Vec::new();
    while let Some(entry) = parts.next() {
        // The entry of a rename is followed by where it was from, as one of its own.
        if entry.starts_with("2 ") {
            parts.next();
        } else if let Some(rest) = entry.strip_prefix("1 AD ")
            && let Some(word) = words::<7>(rest)
        {
            found.push(word[6].to_string());
        }
    }
    found
}

/// What git is told to leave out of a stage: each file by itself, from the top of the project, as a name and not a pattern. The name is git's own, so it is not cleaned.
fn leave_out(paths: &[String]) -> Vec<String> {
    paths.iter().map(|path| format!(":(exclude,top,literal){path}")).collect()
}

/// Takes these paths out of the next commit; the files are as they were.
pub fn unstage(root: &Path, paths: &[String]) -> Result<(), Error> {
    with_paths(root, &["reset", "-q"], paths, WRITE)
}

/// Puts everything in the next commit, except that a file that was added and then deleted stays in the index as it was added (`added_then_deleted`).
pub fn stage_all(root: &Path) -> Result<(), Error> {
    let kept = leave_out(&added_then_deleted(root, &[]));
    if kept.is_empty() {
        return add(root, &["add", "-A", "--ignore-errors"]);
    }
    let mut all = vec!["add", "-A", "--ignore-errors", "--", ":/"];
    all.extend(kept.iter().map(String::as_str));
    add(root, &all)
}

/// Takes everything out of the next commit, and does no more than that to the index. Not `git reset` with no path: that moves HEAD as well (it writes
/// ORIG_HEAD and HEAD), which a lock left on a ref, or a hook of the person's that refuses a ref, stops after the index was reset (the call says no and has
/// done it), and it ends a merge, a cherry-pick or a revert that waits in the project (`MERGE_HEAD` is gone). With the path of the whole project git changes
/// the index and nothing else. Where files are in conflict the call is what it always was (`git reset`): what it is to do there is not decided (the audit
/// `night_git_unhappy_repos`, `For him`).
pub fn unstage_all(root: &Path) -> Result<(), Error> {
    if in_conflict(root)? {
        return git_ok(root, &["reset", "-q"], WRITE, false, None).map(|_| ());
    }
    git_ok(root, &["reset", "-q", "--", ":/"], WRITE, false, None).map(|_| ())
}

/// Whether the index has a file in conflict: a path that is at the stages 1 to 3.
fn in_conflict(root: &Path) -> Result<bool, Error> {
    Ok(!git_ok(root, &["ls-files", "--unmerged", "-z"], QUICK, true, None)?.stdout.is_empty())
}

// ---- starting a repository -----------------------------------------------------------

/// Starts a repository in a folder that has none (`git init`): a `.git` folder is made there and nothing else is written, no commit and no file of the person's.
/// The name of the first branch is the person's own (`init.defaultBranch`), never one that is chosen here. A folder that is a repository already is
/// left as it is (git says it reinitialized it), and a folder that is not there is `Error::NotARepo`, as it is for every call here. Whether a folder
/// should be offered one (it must not be inside a repository already, or the git of a nested folder would be made) is for the caller to ask. The window alone asks it:
/// the headless server has no window to start a repository from.
pub fn init(root: &Path) -> Result<(), Error> {
    git_ok(root, &["init", "--quiet"], WRITE, false, None).map(|_| ())
}

/// Which changes of a file a diff is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// What is in the folder and not in the index yet: the hunks that can be staged.
    Unstaged,
    /// What is in the index and not in the last commit: the hunks that can be unstaged.
    Staged,
    /// What differs in the working tree since the merge-base with the default/base branch (`git merge-base <base> HEAD`).
    BranchBase,
    /// What differs from the last commit, whether it is staged or not (`git diff HEAD`): the whole change of a file that is opened with no
    /// part of it asked for (`cursio git diff --head`). No piece of it can be staged alone, so the window holds no file by it.
    Head,
}

/// The files that changed between the branch's merge-base with the trunk/base branch and the working tree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchChanges {
    pub base: String,
    pub merge_base: Oid,
    pub files: Vec<File>,
    /// How many files there were past the end of the list (at most `MOST_FILES` are listed): the Branch view says `3,000+ files` then.
    /// None for a list that is whole, and for a server from before the field.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: usize,
    /// How many lines the branch put in and took out against the merge-base: what git counts for the files it knows, and the lines of the
    /// plain files it does not know yet. None where that is not the whole of it (a new folder, more new files than are read, a count that
    /// git did not give) and for a server from before the field: a number that is not the whole is not told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<crate::diff::Count>,
}

/// Finds the base branch (`main`/`master`, the same on the project's own remote, or the task's base branch) and its merge-base
/// commit with `HEAD`. The remote is the one the project has, whatever it is called (`primary_remote`).
pub fn base_merge_oid(root: &Path) -> Result<(String, Oid), Error> {
    let mut candidates = Vec::new();
    if let Some(task) = crate::worktree::made_in(root)
        && let Ok(entries) = crate::worktree::list(root)
        && let Some(entry) = entries.into_iter().find(|e| e.name == task.name)
        && let Some(base) = entry.base.filter(|b| !b.is_empty() && !b.starts_with('-') && plain_name(b))
    {
        candidates.push(base);
    }
    let remote = primary_remote(root).unwrap_or_else(|| "origin".to_string());
    for default in ["main".to_string(), "master".to_string(), format!("{remote}/main"), format!("{remote}/master"), "HEAD".to_string()] {
        if !candidates.contains(&default) {
            candidates.push(default);
        }
    }
    // Each is a branch, so git is given its whole name: a tag of the same name would be read first for a short one (`base_ref`).
    let names: Vec<&str> = candidates.iter().map(String::as_str).collect();
    let branches = base_ref::Branches::find(&names, |args| git(root, args, QUICK, true, None).ok().filter(Ran::ok).map(|ran| ran.out()));
    for cand in &candidates {
        if let Ok(ran) = git_ok(root, &["merge-base", &branches.full(cand), "HEAD"], QUICK, true, None) {
            let oid = ran.out().trim().to_string();
            if !oid.is_empty() && oid.chars().all(|c| c.is_ascii_hexdigit()) {
                return Ok((cand.clone(), oid));
            }
        }
    }
    let head = git_ok(root, &["rev-parse", "HEAD"], QUICK, true, None)?.out().trim().to_string();
    Ok(("HEAD".to_string(), head))
}

/// The branch that the one the project is on was cut from, and how far the project is behind it: what an ask of the Changes view says
/// when it says "the base", and whether the branch has fallen behind it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub name: String,
    /// How many commits the base has that HEAD has not.
    pub behind: usize,
}

/// The base that `base_merge_oid` finds and how many commits HEAD lacks of it. None when there is no branch of the usual names to
/// be the base (`base_merge_oid` then says HEAD itself, which is not a branch to ask about).
pub fn base_standing(root: &Path) -> Result<Option<Base>, Error> {
    let (name, _) = base_merge_oid(root)?;
    if name == "HEAD" {
        return Ok(None);
    }
    let range = format!("HEAD..{}", base_ref::full(root, &name));
    let behind = git_ok(root, &["rev-list", "--count", &range], QUICK, true, None)?.out().trim().parse().unwrap_or(0);
    Ok(Some(Base { name, behind }))
}

/// How many new files (that git does not know yet) have their lines counted for the Branch view, and how much of each is read for it: the
/// numbers that the Changes list counts its new files with.
const BRANCH_NEW_COUNTED: usize = 200;
const BRANCH_NEW_BYTES: u64 = 256 * 1024;

/// Lists the files that changed since `git merge-base <base> HEAD` (plus any untracked files in the working tree).
pub fn branch_changes(root: &Path) -> Result<BranchChanges, Error> {
    branch_changes_within(root, MOST_FILES)
}

/// `branch_changes` with the most files it lists given: `MOST_FILES` for the window, a few for a test of the cut.
fn branch_changes_within(root: &Path, most: usize) -> Result<BranchChanges, Error> {
    let (base, merge_base) = base_merge_oid(root)?;
    branch_changes_since(root, base, merge_base, most)
}

/// `branch_changes` against a branch that a person picked in place of the usual base (`cursio git branch-status --against NAME`): from where that branch and
/// this one parted. A name that is no branch of the project is `BadName`, and so is one that could be an option or a path.
pub fn branch_changes_against(root: &Path, base: &str) -> Result<BranchChanges, Error> {
    let merge_base = merge_base_against(root, base)?;
    branch_changes_since(root, base.to_string(), merge_base, MOST_FILES)
}

/// The commit where the branch that a person picked as the base and this one parted: what the files of the Branch scope are read from, in the list of them
/// (`branch_changes_against`) and in the diff of each (`diff_against`). A name that is no branch of the project is `BadName`, and so is one that could be an option or a path.
fn merge_base_against(root: &Path, base: &str) -> Result<Oid, Error> {
    let refused = || Error::BadName { name: crate::graphemes::head(base, 200).to_string() };
    if base.is_empty() || base.starts_with('-') || !plain_name(base) {
        return Err(refused());
    }
    // Each is a branch, so git is given its whole name (`base_ref`).
    let ran = git(root, &["merge-base", &base_ref::full(root, base), "HEAD"], QUICK, true, None)?;
    let merge_base = ran.out().trim().to_string();
    if !ran.ok() || merge_base.is_empty() || !merge_base.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(refused());
    }
    Ok(merge_base)
}

/// The files that changed since `merge_base`, with the base's name as the answer says it.
fn branch_changes_since(root: &Path, base: String, merge_base: Oid, most: usize) -> Result<BranchChanges, Error> {
    // Renames are looked for (`-M`, which a person's `diff.renames` does not decide): a file that the branch moved is ONE row, with the name it had and the name it has, as on the page of a commit
    // (`commit::parse_said`), and not a deleted file and a new one.
    let ran = git_ok(root, &["diff", "--name-status", "-z", "-M", &merge_base], QUICK, true, None)?;
    let said = commit::parse_said(&ran.out());
    let mut files: Vec<File> = said.iter().take(most).map(|(path, kind, from)| File { path: path.clone(), index: None, worktree: Some(*kind), from: from.clone(), conflict: None, untracked: false }).collect();
    // What the list was cut short of: the files git named that were not read, and the new ones that did not fit.
    let mut more = said.len().saturating_sub(most);
    // Whether every new file is in the list (git's own answer about them was whole, and none was left out): the lines are told only then.
    let mut all_new = false;
    if let Ok(st) = status(root) {
        more += st.more;
        all_new = st.more == 0;
        for file in st.files {
            if file.untracked && !files.iter().any(|existing| existing.path == file.path) {
                if files.len() >= most {
                    more += 1;
                    all_new = false;
                } else {
                    files.push(file);
                }
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.truncate(most);
    let counts = if all_new { branch_counts(root, &merge_base, &files) } else { None };
    Ok(BranchChanges { base, merge_base, files, more, counts })
}

/// How many lines the branch put in and took out: what `git diff --numstat` says of the working tree against the merge-base (every file it
/// knows, not only those that are listed), and the lines of the plain files that git does not know yet. None where that cannot be the
/// whole of it: git did not say, said more than is kept, a new file is a folder (its files are not read), or there are more new files
/// than are read.
fn branch_counts(root: &Path, merge_base: &str, files: &[File]) -> Option<crate::diff::Count> {
    // A file that was moved is counted once, under the name it has (`diff::parse_numstat`), by the lines that changed in it: the list says it as one row (`-M`).
    let args = ["diff", "--numstat", "-z", "-M", "--no-ext-diff", "--no-textconv", merge_base];
    let ran = git_ok(root, &args, QUICK, true, None).ok().filter(|ran| !ran.cut)?;
    let mut total = crate::diff::Count::default();
    for count in crate::diff::parse_numstat(&ran.stdout).values() {
        total.added += count.added;
        total.removed += count.removed;
    }
    let new: Vec<&File> = files.iter().filter(|file| file.untracked).collect();
    if new.len() > BRANCH_NEW_COUNTED || new.iter().any(|file| file.path.ends_with('/')) {
        return None;
    }
    for file in new {
        if let Some((_, lines)) = disk::new_file(root, &file.path, BRANCH_NEW_BYTES) {
            total.added += lines;
        }
    }
    Some(total)
}

/// How a diff names its files, whatever the person has in their git config (`diff.noprefix`, `diff.mnemonicPrefix`, `diff.srcPrefix`): `a/` before the old
/// name and `b/` before the new. The readers of a diff (`git apply`, the guard that keeps a secret file's lines from an agent by the file's name) take the
/// first part of a name off, and with another prefix, or none, they read the name of a file wrong.
const PREFIXES: [&str; 2] = ["--src-prefix=a/", "--dst-prefix=b/"];

/// What git writes for one file in a scope, to be read with `diff::parse`. A hunk of it is staged or unstaged by its
/// head (`diff::Hunk::head`).
pub fn diff_text(root: &Path, path: &str, scope: Scope) -> Result<String, Error> {
    diff_all(root, Some(path), scope)
}

/// `diff_text` as git wrote it, in bytes: what a patch of one hunk is made of (`patch_bytes_for`).
fn diff_bytes(root: &Path, path: &str, scope: Scope) -> Result<Vec<u8>, Error> {
    diff_ran(root, Some(path), scope, context::USUAL, None).map(|ran| ran.stdout)
}

/// What git writes for the whole project, or with a `path` for that one, in a scope: for a person or an agent to read.
/// A file that git does not track yet is not in a diff (`status` lists it).
pub fn diff_all(root: &Path, path: Option<&str>, scope: Scope) -> Result<String, Error> {
    diff_in(root, path, scope, context::USUAL)
}

/// `diff_all` with `lines` of context on each side of a change in place of git's three: `cursio git diff --context N`. With as many lines as the
/// file has, the whole file is one piece (see `context`).
pub fn diff_in(root: &Path, path: Option<&str>, scope: Scope, lines: usize) -> Result<String, Error> {
    diff_from(root, path, scope, lines, None)
}

/// `diff_in` for the part that differs from the base, read against a branch that a person picked in place of the usual base (`cursio git diff --against NAME`): from where that
/// branch and this one parted, as `branch_changes_against` lists the files from. A name that is no branch of the project is `BadName`.
pub fn diff_against(root: &Path, path: Option<&str>, base: &str, lines: usize) -> Result<String, Error> {
    diff_from(root, path, Scope::BranchBase, lines, Some(base))
}

/// `diff_in`, with the branch that a person picked as the base for the part that differs from the base (none: the usual one).
fn diff_from(root: &Path, path: Option<&str>, scope: Scope, lines: usize, picked: Option<&str>) -> Result<String, Error> {
    diff_ran(root, path, scope, lines, picked).map(|ran| shown::diff(&ran.stdout))
}

/// What git said for `diff_from`, as it said it. A letter of a file that is not UTF-8 (Windows-1251, Windows-1252, Shift-JIS) is its bytes in it, where the text of `diff_from` has the letter that the
/// encoding of the file says (`shown`), and U+FFFD for each of its bytes where the lines of the file do not say: a patch is made of the bytes.
fn diff_ran(root: &Path, path: Option<&str>, scope: Scope, lines: usize, picked: Option<&str>) -> Result<Ran, Error> {
    let spec = path.map(spec).transpose()?;
    let base_oid = match (scope, picked) {
        (Scope::BranchBase, Some(picked)) => Some(merge_base_against(root, picked)?),
        (Scope::BranchBase, None) => Some(base_merge_oid(root)?.1),
        _ => None,
    };
    let unified = format!("--unified={lines}");
    // The part that differs from the base looks for renames, as the list of the Branch view does (`branch_changes_since`): a file that the branch moved is its move and the lines that changed in it, read with
    // the name it had as well as the name it has (git sees a rename only where it is shown both ends of it). Every other scope has none.
    let before = match (&base_oid, path) {
        (Some(oid), Some(path)) => name_in_base(root, oid, &clean(path)?)?.map(|before| format!(":(top,literal){before}")),
        _ => None,
    };
    let renames = if base_oid.is_some() { "-M" } else { "--no-renames" };
    let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-textconv", renames, PREFIXES[0], PREFIXES[1], unified.as_str()];
    if scope == Scope::Staged {
        args.push("--cached");
    } else if scope == Scope::Head {
        args.push("HEAD");
    } else if let Some(oid) = &base_oid {
        args.push(oid);
    }
    // Where no path is asked for the `--` still ends the revisions: a file or a folder called `HEAD` at the top of the project makes a bare `HEAD` a name that is a revision and a path, which git refuses.
    args.push("--");
    if let Some(spec) = &spec {
        args.push(spec);
        args.extend(before.as_deref());
    }
    git_ok(root, &args, QUICK, true, None)
}

/// The name that the file `path` had at `base` when the branch renamed it to `path`: none for a file that was not renamed.
fn name_in_base(root: &Path, base: &str, path: &str) -> Result<Option<String>, Error> {
    let ran = git_ok(root, &["diff", "--name-status", "-z", "-M", base], QUICK, true, None)?;
    Ok(commit::parse_said(&ran.out()).into_iter().find(|(now, _, _)| now == path).and_then(|(_, _, from)| from))
}

/// The numbers of a hunk's head, `@@ -10,6 +12,8 @@ fn foo()`: where it starts in the file that was and in the file that is, and what
/// follows (`" fn foo()"`).
fn head_starts(head: &str) -> Option<(usize, usize, &str)> {
    let rest = head.trim_end_matches('\r').strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(' ')?;
    let (new, rest) = rest.strip_prefix('+')?.split_once(" @@")?;
    let first = |text: &str| text.split(',').next().and_then(|number| number.parse().ok());
    Some((first(old)?, first(new)?, rest))
}

/// Where a hunk of this many lines starts in the file it is applied to, given where it starts in the one that was: a
/// hunk that puts lines in (and takes none out) is said by the line before them, and one that takes lines out (and
/// puts none in) by the line before them too, in the file that is.
fn starts_new(start: usize, old: usize, new: usize) -> usize {
    match (old, new) {
        (0, _) => start + 1,
        (_, 0) => start.saturating_sub(1),
        _ => start,
    }
}

/// The patch that puts the one hunk of `path` whose head is `head` in the index (or, with `undo`, takes it out of
/// it), made from `text`, what `git diff` wrote of the file (`Scope::Unstaged` for putting in, `Scope::Staged` for
/// taking out). The patch has that hunk and no other, so it is made to be applied to the index as it is: the lines are
/// counted again and the place is where the hunk is in the index and not where it was among the hunks before it, so
/// that a hunk that is staged alone is not put where the same lines are elsewhere. What a line ends with (a
/// carriage return too) is as it was, and so is every byte of a line: a file that is not UTF-8 (Windows-1251, Windows-1252, Shift-JIS) has its letters in the patch as it has them, and no
/// letter of it is the replacement character of a text that was read from it. The head is the text of that line, as `diff::Hunk::head` has it (the words after its numbers, which git does not read
/// in a patch, are written as that text too). None when the file has no hunk with that head.
pub fn patch_bytes_for(path: &str, text: &[u8], head: &str, undo: bool) -> Option<Vec<u8>> {
    let same = |line: &[u8]| String::from_utf8_lossy(line).trim_end_matches('\r') == head.trim_end_matches('\r');
    let lines: Vec<&[u8]> = text.strip_suffix(b"\n").unwrap_or(text).split(|byte| *byte == b'\n').collect();
    let first = lines.iter().position(|line| line.starts_with(b"@@ ") && same(line))?;
    let body: Vec<&[u8]> = lines[first + 1..].iter().copied().take_while(|line| !line.starts_with(b"@") && !line.starts_with(b"diff --git ")).collect();
    let head_line = String::from_utf8_lossy(lines[first]);
    let (old_start, new_start, rest) = head_starts(&head_line)?;
    // What the patch that is made takes out of the file it is applied to (the index), and what it puts there.
    let (mut taken, mut put) = (0, 0);
    let mut out: Vec<u8> = Vec::new();
    for line in &body {
        match line.first() {
            Some(sign @ (b'+' | b'-')) => {
                // A line that the hunk puts in is, when the hunk is taken out instead, a line that is taken out.
                let puts = (*sign == b'+') != undo;
                if puts {
                    put += 1;
                } else {
                    taken += 1;
                }
                out.push(if puts { b'+' } else { b'-' });
                out.extend_from_slice(&line[1..]);
            }
            Some(b'\\') => out.extend_from_slice(line),
            first => {
                taken += 1;
                put += 1;
                // A blank line of context that an editor took the space from (`""`, or `"\r"` in a file with
                // carriage returns) is given it back.
                if first != Some(&b' ') {
                    out.push(b' ');
                }
                out.extend_from_slice(line);
            }
        }
        out.push(b'\n');
    }
    // It begins where the hunk is in the index: the index is the file that was for putting in, and the file that is
    // for taking out.
    let at = if undo { new_start } else { old_start };
    let place = starts_new(at, taken, put);
    let file_header = if at == 0 && taken == 0 {
        format!("new file mode 100644\n--- /dev/null\n+++ b/{path}")
    } else if place == 0 && put == 0 {
        format!("deleted file mode 100644\n--- a/{path}\n+++ /dev/null")
    } else {
        format!("--- a/{path}\n+++ b/{path}")
    };
    let mut patch = format!("diff --git a/{path} b/{path}\n{file_header}\n@@ -{at},{taken} +{place},{put} @@{rest}\n").into_bytes();
    patch.extend_from_slice(&out);
    Some(patch)
}

/// `patch_bytes_for` of a diff that is text, with the patch as text: for the tests that read a patch.
#[cfg(test)]
pub fn patch_for(path: &str, text: &str, head: &str, undo: bool) -> Option<String> {
    patch_bytes_for(path, text.as_bytes(), head, undo).and_then(|patch| String::from_utf8(patch).ok())
}

/// A path that a patch can name as it is, with no quoting: a file that has a tab, a quote, a backslash or a line
/// break in its name is staged whole.
fn plain_name(path: &str) -> bool {
    !path.chars().any(|ch| ch.is_control() || ch == '"' || ch == '\\')
}

fn hunk_apply(root: &Path, path: &str, head: &str, undo: bool) -> Result<(), Error> {
    let path = clean(path)?;
    if path.ends_with('/') || !plain_name(&path) {
        return Err(Error::BadPath { path });
    }
    let text = diff_bytes(root, &undashed(&path), if undo { Scope::Staged } else { Scope::Unstaged })?;
    let patch = patch_bytes_for(&path, &text, head, undo).ok_or(Error::Stale)?;
    // Not `--reverse`, and not `--recount`: the patch says exactly where it goes and how long it is. The index only:
    // the folder is as it is.
    git_ok(root, &["apply", "--cached", "--whitespace=nowarn", "-"], WRITE, false, Some(patch.as_slice())).map(|_| ())
}

/// Puts one hunk of a file in the next commit: the one whose head is `head` in the diff of `Scope::Unstaged`.
/// `Error::Stale` when the file has no such hunk now.
pub fn stage_hunk(root: &Path, path: &str, head: &str) -> Result<(), Error> {
    hunk_apply(root, path, head, false)
}

/// Takes one hunk of a file out of the next commit: the one whose head is `head` in the diff of `Scope::Staged`.
pub fn unstage_hunk(root: &Path, path: &str, head: &str) -> Result<(), Error> {
    hunk_apply(root, path, head, true)
}

/// Reverts one unstaged hunk of a file in the working tree: the one whose head is `head` in `Scope::Unstaged`. The lines that the hunk does not touch end as they did: `git apply` writes the
/// whole file as git writes a file (`core.autocrlf`, the attributes), and the file is given its line ends back (`line_ends`).
pub fn revert_hunk(root: &Path, path: &str, head: &str) -> Result<(), Error> {
    let path = clean(path)?;
    if path.ends_with('/') || !plain_name(&path) {
        return Err(Error::BadPath { path });
    }
    let text = diff_bytes(root, &undashed(&path), Scope::Unstaged)?;
    let patch = patch_bytes_for(&path, &text, head, true).ok_or(Error::Stale)?;
    // Git names the file from the top of the tree, whatever folder `root` is in.
    let file = top::top_of(root).join(&path);
    let before = line_ends::read(&file);
    git_ok(root, &["apply", "--whitespace=nowarn", "-"], WRITE, false, Some(patch.as_slice()))?;
    if let Some(before) = before {
        line_ends::put_back(&file, &before);
    }
    Ok(())
}

/// Every hunk of a file in a scope, to choose from: what `diff` says, read.
#[cfg(test)]
pub fn hunks(root: &Path, path: &str, scope: Scope) -> Result<Vec<diff::Hunk>, Error> {
    Ok(diff::parse(&diff_text(root, path, scope)?).hunks)
}

/// Whether a folder on the way to the path, below the project, is a link (a symbolic link, or a junction of Windows). The path itself may be one: a link
/// that is thrown away is the link, and not what it leads to.
fn behind_a_link(root: &Path, path: &str) -> bool {
    let mut at = root.to_path_buf();
    let names: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    names[..names.len() - 1].iter().any(|name| {
        at.push(name);
        std::fs::symlink_metadata(&at).is_ok_and(|meta| meta.file_type().is_symlink())
    })
}

/// Throws away what has not been staged, and cannot be had back: a changed file is as the index has it, and a file
/// that is not known to git is deleted (a folder, with what is in it, when it is all new; a file that git has by its name only, from `git add -N`,
/// is deleted too; what the ignore files leave out is not touched). What is staged is left as it is: it is unstaged first, when it is to go too. Only with
/// `confirmed`, which a window passes once the person has said yes; without it, nothing is done. A file in conflict is
/// not touched.
pub fn discard(root: &Path, paths: &[String], confirmed: bool) -> Result<(), Error> {
    if !confirmed {
        return Err(Error::NotConfirmed);
    }
    let paths: Vec<String> = paths.iter().map(|path| clean(path)).collect::<Result<_, _>>()?;
    let status = status(root)?;
    let (mut restore, mut remove, mut forget) = (Vec::new(), Vec::new(), Vec::new());
    for path in &paths {
        let folder = path.trim_end_matches('/');
        let inside = |file: &&File| file.path.trim_end_matches('/') == folder || file.path.starts_with(&format!("{folder}/"));
        let found: Vec<&File> = status.files.iter().filter(inside).collect();
        if found.is_empty() {
            return Err(Error::NoChange { path: path.clone() });
        }
        if found.iter().any(|file| file.conflict.is_some()) {
            return Err(Error::Conflicts);
        }
        // Git for Windows reads through a junction as through a folder, and lists a file that is behind one as a file of the project: `checkout` and
        // `clean` would put it back, or delete it, where it really is, which is not in the project.
        if found.iter().any(|file| behind_a_link(root, &file.path)) {
            return Err(Error::BadPath { path: path.clone() });
        }
        // As `File::here` says them: a name that begins with a dash is given as `./name`, the one way that `clean` takes it again.
        for file in found {
            if file.untracked {
                remove.push(undashed(&file.path));
            } else if file.index.is_none() && file.worktree == Some(Kind::Added) {
                // A new file that git knows by its name only (`git add -N`, which agents use to make a new file show in a diff): the index holds
                // nothing of it to go back to, so `checkout` would empty the file and leave it listed, and `clean` leaves a name that the index has.
                forget.push(undashed(&file.path));
            } else if file.worktree.is_some() {
                restore.push(undashed(&file.path));
            }
        }
    }
    if !restore.is_empty() {
        with_paths(root, &["checkout"], &restore, WRITE)?;
    }
    if !remove.is_empty() {
        with_paths(root, &["clean", "-f", "-d", "-q"], &remove, WRITE)?;
    }
    if !forget.is_empty() {
        with_paths(root, &["rm", "-f", "-q"], &forget, WRITE)?;
    }
    Ok(())
}

// ---- committing ------------------------------------------------------------------

/// Whether the person has a hook of one of these names that could have stopped what git was doing. A hook is a file that is executable; git for
/// Windows takes any file of the name (a file there has no executable mode, and it runs the file by the `#!` on its first line).
fn has_hook(root: &Path, names: &[&str]) -> bool {
    let Ok(ran) = git(root, &["rev-parse", "--git-path", "hooks"], QUICK, true, None) else { return false };
    let dir = root.join(ran.out().trim());
    names.iter().any(|name| dir.join(name).metadata().is_ok_and(|meta| meta.is_file() && (cfg!(windows) || meta.permissions().mode() & 0o111 != 0)))
}

/// Whether git knows who to put on a commit: a name and an email that are in its config (or in what the environment
/// says), and not what it would make of the user name and the host name.
fn knows_who(root: &Path) -> Result<(), Error> {
    for who in ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"] {
        let ran = git(root, &["-c", "user.useConfigOnly=true", "var", who], QUICK, true, None)?;
        if !ran.ok() {
            return Err(failure(&ran));
        }
    }
    Ok(())
}

/// Who a commit would be by, as git knows it from the person's config: `Ada <ada@example.com>`. `Error::NoIdentity` where
/// there is no name and email (nothing is made up from the computer's name, as `commit` does not either).
pub fn author(root: &Path) -> Result<String, Error> {
    let ran = git(root, &["-c", "user.useConfigOnly=true", "var", "GIT_AUTHOR_IDENT"], QUICK, true, None)?;
    if !ran.ok() {
        // Git's words for no name or no email are `NoIdentity`; a repository that git cannot enter is not blamed on who the person is.
        return Err(failure(&ran));
    }
    // `Ada <ada@example.com> 1700000000 +0300`: what is before the date.
    let said = ran.out();
    let said = said.trim();
    Ok(said.rfind('>').map_or(said, |end| &said[..=end]).to_string())
}

/// Tells git who the person is, for every project of this computer (`git config --global user.name` and `user.email`): what a first commit needs and a new person has not set.
/// The two are written one after the other; where the second fails the first stays, and `author` says what is still missing. What is given goes to git as a value and never as
/// an option: a name or an email that is empty, begins with a dash, or has a control letter in it (a line break would write a second line into the file) is refused.
pub fn set_author(root: &Path, name: &str, email: &str) -> Result<(), Error> {
    let (name, email) = (name.trim(), email.trim());
    let fit = |word: &str| !word.is_empty() && !word.starts_with('-') && !word.chars().any(char::is_control);
    if !fit(name) || !fit(email) {
        return Err(Error::Failed { code: None, output: "That name or email cannot be written to git's config.".to_string() });
    }
    for (key, value) in [("user.name", name), ("user.email", email)] {
        git_ok(root, &["config", "--global", key, value], QUICK, false, None)?;
    }
    Ok(())
}

/// The commit that the history of HEAD begins with, the least of them where it begins with more than one: what tells one project from another that is called the same, whatever each clone
/// is called and wherever it lies.
pub fn first_commit(root: &Path) -> Result<Oid, Error> {
    let ran = git_ok(root, &["rev-list", "--max-parents=0", "HEAD"], QUICK, true, None)?;
    ran.out().lines().map(str::trim).filter(|line| graph::is_oid(line)).min().map(str::to_string).ok_or(Error::NotARepo)
}

/// The branch that `git symbolic-ref -q HEAD` said HEAD is on (`refs/heads/main`), by its name (`main`). `--short` is not asked for: where a tag has the name of the
/// branch git tells them apart by writing `heads/main`, which is no name that a branch can be gone to by.
pub(crate) fn branch_said(said: &str) -> Option<String> {
    said.trim().strip_prefix("refs/heads/").filter(|name| !name.is_empty()).map(str::to_string)
}

/// The commit that HEAD is at.
pub fn head_oid(root: &Path) -> Result<Oid, Error> {
    git_ok(root, &["rev-parse", "--verify", "HEAD"], QUICK, true, None).map(|ran| ran.out().trim().to_string())
}

/// The commit that the base of a pull request stands at in this folder, as of the last time the folder fetched: the remote's branch of that name (a
/// pull request goes into the remote's) before the project's own. None where there is neither, or the name is not a branch's, or git said nothing.
/// The loop of a pull request tells a conflict with its base by this commit and the pull request's own head: a base that moved is a conflict that is
/// new to the agent, and one that did not is the one it was told of (build143).
pub fn base_tip(root: &Path, base: &str) -> Option<Oid> {
    if !branch_name(base) {
        return None;
    }
    // Each is given whole, so that a tag of the same name is never read for the branch (`base_ref`). The remote is the project's own, whatever it is called (`primary_remote`).
    let remote = primary_remote(root).unwrap_or_else(|| "origin".to_string());
    [format!("refs/remotes/{remote}/{base}"), format!("refs/heads/{base}")].into_iter().find_map(|full| {
        let ran = git(root, &["rev-parse", "--verify", "--quiet", &format!("{full}^{{commit}}")], QUICK, true, None).ok().filter(Ran::ok)?;
        Some(ran.out().trim().to_string()).filter(|oid| graph::is_oid(oid))
    })
}

/// What the last commit said, to be written again when it is amended.
pub fn head_message(root: &Path) -> Result<String, Error> {
    git_ok(root, &["log", "-1", "--format=%B"], QUICK, true, None).map(|ran| ran.out().trim_end().to_string())
}

/// Commits what is staged, or with `amend` puts it (and the message) in the last commit instead of making a new one.
/// The hooks of the project run as they would for the person (`pre-commit`, `commit-msg`), with what they say kept;
/// one that fails stops the commit, and nothing goes round it. Who it is by is the person's git config: where there is
/// none, an error that says what to run. The hash of the commit.
pub fn commit(root: &Path, message: &str, amend: bool) -> Result<Oid, Error> {
    let message = message.trim();
    if message.is_empty() {
        return Err(Error::EmptyMessage);
    }
    knows_who(root)?;
    // The message goes in on standard input: any length, and no argument that could be taken for an option. A line of it that begins with `#` is the person's (a heading, or
    // the number of an issue): `commit.cleanup` set to `strip` would cut it away from a message that is given whole, and the cleanup that is named here is the one that leaves it.
    let mut args = vec!["-c", "user.useConfigOnly=true", "commit", "--cleanup=whitespace", "-F", "-"];
    if amend {
        args.push("--amend");
    }
    let ran = git(root, &args, HOOKS, false, Some(format!("{message}\n").as_bytes()))?;
    if !ran.ok() {
        let said = ran.said();
        return Err(match known(&said, ran.code) {
            Some(error) => error,
            None if has_hook(root, &["pre-commit", "commit-msg", "prepare-commit-msg"]) => Error::Hook { output: said },
            None => Error::Failed { code: ran.code, output: said },
        });
    }
    head_oid(root)
}

/// Commits these paths as they are now and no other: they are put in the next commit first (a new file too, a deleted
/// one), and whatever else is staged stays staged and out of this commit. The hooks run, as for `commit`, and nothing
/// goes round them. The hash of the commit.
pub fn commit_paths(root: &Path, message: &str, paths: &[String]) -> Result<Oid, Error> {
    let message = message.trim();
    if message.is_empty() {
        return Err(Error::EmptyMessage);
    }
    knows_who(root)?;
    let [group]: [Vec<String>; 1] = specs(paths)?.try_into().map_err(|_| Error::BadPath { path: "(no paths, or too many)".to_string() })?;
    stage(root, paths)?;
    let mut args = vec!["-c", "user.useConfigOnly=true", "commit", "--cleanup=whitespace", "-F", "-", "--only", "--"];
    args.extend(group.iter().map(String::as_str));
    let ran = git(root, &args, HOOKS, false, Some(format!("{message}\n").as_bytes()))?;
    if !ran.ok() {
        let said = ran.said();
        return Err(match known(&said, ran.code) {
            Some(error) => error,
            None if has_hook(root, &["pre-commit", "commit-msg", "prepare-commit-msg"]) => Error::Hook { output: said },
            None => Error::Failed { code: ran.code, output: said },
        });
    }
    head_oid(root)
}

// ---- remotes ---------------------------------------------------------------------

/// What a push did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pushed {
    pub remote: String,
    /// The branch it went to, on the remote.
    pub branch: String,
    /// Nothing was new to it.
    pub up_to_date: bool,
    /// What git said.
    pub output: String,
    /// The branch follows what it was sent to from now on: after its first push, and after one that sent it under its own name while it followed another.
    #[serde(default, skip_serializing_if = "is_false")]
    pub follows_now: bool,
}

/// What a pull did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pulled {
    pub up_to_date: bool,
    pub output: String,
}

fn config_get(root: &Path, key: &str) -> Option<String> {
    let ran = git(root, &["config", "--get", key], QUICK, true, None).ok()?;
    Some(ran.out().trim().to_string()).filter(|value| ran.ok() && !value.is_empty())
}

/// Where the current branch is pushed to, in the order that git itself chooses: the remote that the branch's own settings name for pushes
/// (`branch.NAME.pushRemote`), the project's (`remote.pushDefault`), the remote it follows, or else `origin`, or else the only one there is.
/// A person who pulls from a project and pushes to a fork of it has the fork named in the first two; a push that went to the remote it
/// pulls from would send the work to the project itself.
fn remote_of(root: &Path, branch: &str) -> Result<String, Error> {
    let named = |key: String| config_get(root, &key).filter(|remote| remote != ".");
    if let Some(remote) =
        named(format!("branch.{branch}.pushRemote")).or_else(|| named("remote.pushDefault".to_string())).or_else(|| named(format!("branch.{branch}.remote")))
    {
        return Ok(remote);
    }
    let ran = git_ok(root, &["remote"], QUICK, true, None)?;
    pick_remote(&remote_names(&ran.out())).ok_or(Error::NoRemote)
}

/// The names of the remotes, as `git remote` lists them.
fn remote_names(said: &str) -> Vec<String> {
    said.lines().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect()
}

/// The one of these remotes that stands for the project's own when nothing names one: the only one there is, else `origin`; none where there are several and none is `origin`, or none at all.
fn pick_remote(remotes: &[String]) -> Option<String> {
    match remotes {
        [only] => Some(only.clone()),
        _ if remotes.iter().any(|remote| remote == "origin") => Some("origin".to_string()),
        _ => None,
    }
}

/// The remote that stands for the project's own, whatever it is called: the one a project has when it has one (a clone of a fork whose remote is `upstream` or `github`), else `origin`. What the
/// project's default branch is and what its branches are counted against is read from this one (`remote_of` ends the same way).
pub(crate) fn primary_remote(root: &Path) -> Option<String> {
    let ran = git_ok(root, &["remote"], QUICK, true, None).ok()?;
    pick_remote(&remote_names(&ran.out()))
}

/// The words of a push. The remote's name is the project's own config's (`branch.NAME.remote`), and a name that begins with a
/// dash is not a remote but a switch to git: after `--` it is a name, whatever it begins with, and git says that there is no such remote.
fn push_args<'a>(first: bool, lease: bool, remote: &'a str, refspec: &'a str) -> Vec<&'a str> {
    let mut args = vec!["push", "--porcelain"];
    if first {
        args.push("--set-upstream");
    }
    if lease {
        args.push("--force-with-lease");
    }
    args.push("--");
    args.extend([remote, refspec]);
    args
}

fn push_with(root: &Path, set_upstream: bool, lease: bool) -> Result<Pushed, Error> {
    let status = status(root)?;
    let name = status.branch.name.clone().ok_or(Error::Detached)?;
    // What a branch follows says that it can be pushed, and to which remote. One that follows a branch of
    // this project (`.`) follows nothing that can be pushed to.
    let followed = status
        .branch
        .upstream
        .as_ref()
        .and_then(|_| config_get(root, &format!("branch.{name}.merge")))
        .filter(|_| config_get(root, &format!("branch.{name}.remote")).is_none_or(|remote| remote != "."));
    // A branch that follows nothing is sent only to be made to follow, and only when that was asked for; and there is
    // nothing to hold a lease on.
    if followed.is_none() && (!set_upstream || lease) {
        return Err(Error::NoUpstream);
    }
    let first = followed.is_none();
    let remote = remote_of(root, &name)?;
    // A branch goes under its own name, as git's own push (`push.default = simple`) sends it, whatever it follows: one made from the project's `main` (`git switch -c fix origin/main`)
    // follows `main`, and is sent as `fix`, not into `main`. Where what it follows carries that same name, that is where it goes all the same.
    let target = format!("refs/heads/{name}");
    // A branch that follows another name on the remote that it is sent to is made to follow the one that it is sent to: it is published there, and its count of what is not pushed
    // would never go down if it went on following `main`. A fork (`pushRemote` or `pushDefault` names it) is no such remote: the branch keeps following what it did.
    let follows_that_remote = config_get(root, &format!("branch.{name}.remote")).is_some_and(|followed_on| followed_on == remote);
    let renamed = follows_that_remote && followed.as_deref().is_some_and(|followed| followed != target);
    let refspec = format!("HEAD:{target}");
    let args = push_args(first || renamed, lease, &remote, &refspec);
    let ran = git(root, &args, NETWORK, false, None)?;
    let said = ran.said();
    if !ran.ok() {
        return Err(match known(&said, ran.code) {
            Some(error) => error,
            None if has_hook(root, &["pre-push"]) => Error::Hook { output: said },
            None => Error::Failed { code: ran.code, output: said },
        });
    }
    // `--porcelain` says a line for each ref: a flag, a tab, `from:to`, a tab, and what happened to it; `=` is "up to date".
    let flags: Vec<char> = said.lines().filter(|line| line.contains('\t')).filter_map(|line| line.chars().next()).collect();
    let up_to_date = !flags.is_empty() && flags.iter().all(|flag| *flag == '=');
    Ok(Pushed { remote, branch: target.strip_prefix("refs/heads/").unwrap_or(&target).to_string(), up_to_date, output: said, follows_now: first || renamed })
}

/// Sends the branch under its own name to the remote that it follows: to the branch that it follows where that has the same name, and to a branch of its own where it does not (it is then made to
/// follow that one). Never forced: a remote that has commits this branch has not refuses
/// (`Error::Rejected`). A branch that follows nothing is an error (`Error::NoUpstream`), unless `set_upstream`: then it
/// is sent to a branch of its own name, on the remote it follows or `origin` or the only one there is, and follows it.
/// The remote is the one that the branch's settings name for pushes (`remote_of`); where that is not the remote that the branch follows, the
/// branch goes there under its own name and keeps following what it did.
pub fn push(root: &Path, set_upstream: bool) -> Result<Pushed, Error> {
    push_with(root, set_upstream, false)
}

/// Sends the branch over what the remote has, as long as the remote has only what this computer has last seen of it
/// (`--force-with-lease`): a branch that was amended or rebased, whose remote is not changed by someone else since. For
/// a window to call on purpose, after the person has said so; `push` never does it.
pub fn push_force_with_lease(root: &Path) -> Result<Pushed, Error> {
    push_with(root, false, true)
}

/// Brings in what the branch follows, when that is only a matter of moving forward: a branch that has commits of its
/// own that the other has not is not merged or rebased, and says so (`Error::NotFastForward`). What is changed in the
/// folder is kept, unless it is in the way (`Error::Dirty`).
pub fn pull_ff_only(root: &Path) -> Result<Pulled, Error> {
    let status = status(root)?;
    let Some(name) = &status.branch.name else {
        return Err(Error::Detached);
    };
    if status.branch.upstream.is_none() {
        return Err(Error::NoUpstream);
    }
    refuse_if_locked(root, &["HEAD", &format!("refs/heads/{name}")])?;
    let ran = git_ok(root, &["pull", "--ff-only", "--no-rebase", "--no-edit"], NETWORK, false, None)?;
    let output = ran.said();
    Ok(Pulled { up_to_date: output.contains("Already up to date"), output })
}

// ---- branches and history --------------------------------------------------------

/// A branch of the project, or one that a remote has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchRef {
    /// `feature`, or `origin/feature` for a remote's.
    pub name: String,
    /// It is the one that is checked out.
    pub current: bool,
    /// It is a remote's.
    pub remote: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    /// What the commit at its tip is, and when (seconds since 1970).
    pub oid: Oid,
    pub subject: String,
    pub time: i64,
    /// For a remote's, the name past the remote's own, cut by the names that `git remote` lists (`main` for `team/origin/main`, whose remote is called `team/origin`). None where the remotes were not asked
    /// (`parse_branches` alone), and in what a server from before this field sent: `switch_name` then cuts at the first slash, which is right for a remote whose name has none.
    #[serde(default)]
    pub past_remote: Option<String>,
}

impl BranchRef {
    /// What `switch` is told to go to this branch: its own name, and for a remote's, the name past the remote's.
    pub fn switch_name(&self) -> &str {
        if !self.remote {
            return &self.name;
        }
        self.past_remote.as_deref().unwrap_or_else(|| self.name.split_once('/').map_or(&self.name, |(_, name)| name))
    }
}

/// What a remote's branch is called past the remote's own name, where the name is one of `remotes` and a slash is after it: the longest of them wins, since a remote may have a slash in its name
/// (`team/origin`) and another be a part of it (`team`).
fn past_remote(name: &str, remotes: &[String]) -> Option<String> {
    remotes
        .iter()
        .filter(|remote| name.strip_prefix(remote.as_str()).is_some_and(|rest| rest.starts_with('/')))
        .max_by_key(|remote| remote.len())
        .map(|remote| name[remote.len() + 1..].to_string())
}

/// How far a branch is from what it follows, as git's `%(upstream:track)` says it: `ahead 2, behind 1`.
fn track(said: &str) -> (usize, usize) {
    let count = |word: &str| {
        said.split(',').filter_map(|part| part.trim().strip_prefix(word)).filter_map(|number| number.trim().parse::<usize>().ok()).next().unwrap_or(0)
    };
    (count("ahead"), count("behind"))
}

/// Whether a ref of a remote, as it is named past `refs/remotes/`, is the `HEAD` of that remote (`origin/HEAD`): the symbolic ref that points at the branch the remote has checked out (that
/// branch is listed under its own name). A branch that is only called `HEAD` at the end of a longer name (`origin/team/HEAD`) is a branch like any other.
pub(crate) fn is_remote_head(past_remotes: &str) -> bool {
    past_remotes.strip_suffix("/HEAD").is_some_and(|remote| !remote.is_empty() && !remote.contains('/'))
}

/// What `git for-each-ref` said, in the format that `branches` asks for.
pub fn parse_branches(said: &str) -> Vec<BranchRef> {
    let mut found = Vec::new();
    // A record ends with the mark and a line break, which git writes after every one: a subject has no line break, so a mark in one ends nothing. A list that was
    // cut may end on the mark alone.
    for record in said.split_inclusive("\x1e\n") {
        // The end of the record is the mark and the line break; a mark before it is the subject's own.
        let record = record.strip_suffix("\x1e\n").or_else(|| record.strip_suffix('\x1e')).unwrap_or(record);
        // The subject is a commit's words and may hold the mark that ends a field: it is all that is left of the record after the other seven (the name of a ref
        // has none: git refuses a control character in one).
        let mut fields = record.trim_start_matches('\n').splitn(8, '\x1f');
        let (Some(head), Some(full), Some(short), Some(upstream), Some(tracked), Some(oid), Some(time), Some(subject)) =
            (fields.next(), fields.next(), fields.next(), fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        // The one that a remote's `HEAD` points at is not a branch of its own; a branch that is called `HEAD` at the end of a longer name (`team/HEAD`) is.
        if full.strip_prefix("refs/remotes/").is_some_and(is_remote_head) {
            continue;
        }
        let (ahead, behind) = track(tracked);
        // The name is cut from the whole name: where a tag has the name of a branch, the short one is written `heads/v1`, and going to that name leaves HEAD on no branch.
        let name = full.strip_prefix("refs/heads/").or_else(|| full.strip_prefix("refs/remotes/")).unwrap_or(short);
        found.push(BranchRef {
            name: name.to_string(),
            current: head == "*",
            remote: full.starts_with("refs/remotes/"),
            upstream: Some(upstream.to_string()).filter(|upstream| !upstream.is_empty()),
            ahead,
            behind,
            oid: oid.to_string(),
            subject: subject.to_string(),
            time: time.parse().unwrap_or(0),
            past_remote: None,
        });
    }
    found
}

/// The branches of the project, the newest first, and then those that remotes have. A remote's are cut by the names of the remotes that `git remote` lists, so that a remote with a slash in its name
/// (`team/origin`) is told from the branch `origin/main` of one called `team` (`past_remote`), and the `HEAD` of such a remote is no branch.
pub fn branches(root: &Path) -> Result<Vec<BranchRef>, Error> {
    let format = "--format=%(HEAD)%1f%(refname)%1f%(refname:short)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(objectname)%1f%(committerdate:unix)%1f%(contents:subject)%1e";
    let ran = git_ok(root, &["for-each-ref", "--sort=-committerdate", format, "refs/heads", "refs/remotes"], QUICK, true, None)?;
    let mut found = parse_branches(&ran.out());
    if found.iter().any(|branch| branch.remote) {
        // A failed ask leaves each name to be cut at its first slash, as it was.
        let remotes = git_ok(root, &["remote"], QUICK, true, None).map(|ran| remote_names(&ran.out())).unwrap_or_default();
        for branch in found.iter_mut().filter(|branch| branch.remote) {
            branch.past_remote = past_remote(&branch.name, &remotes);
        }
        // The `HEAD` of a remote whose name has a slash is told by its short name, which is the remote's own name (`team/origin`) or the branch `HEAD` past it: a branch has a name past the remote's.
        found.retain(|branch| !(branch.remote && (branch.past_remote.as_deref() == Some("HEAD") || remotes.contains(&branch.name))));
    }
    // Stable: those of the project first, each in the order of its dates.
    found.sort_by_key(|branch| branch.remote);
    Ok(found)
}

/// Whether a name can be handed to git as a branch: it is not empty, is not taken for an option, and has none of what
/// git does not allow in one.
fn branch_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.contains("..")
        && !name.contains("@{")
        && !name.ends_with('/')
        && !name.ends_with('.')
        && !name.chars().any(|ch| ch.is_control() || ch.is_whitespace() || "~^:?*[\\".contains(ch))
}

/// Goes to a branch. What is changed in the folder goes along when the branch can carry it, and when it cannot,
/// nothing is done and it is said (`Error::Dirty`): nothing is ever thrown away for it. A name that is a remote's
/// branch, and not the project's, makes one that follows it. A hook of the person's that stops it after the files were
/// written (git 2.50 and newer ask a `reference-transaction` hook for the move of HEAD too) is told as `Error::Halfway`,
/// and nothing is put back.
pub fn switch(root: &Path, branch: &str) -> Result<(), Error> {
    if !branch_name(branch) {
        return Err(Error::BadName { name: crate::graphemes::head(branch, 200).to_string() });
    }
    refuse_if_locked(root, &["HEAD"])?;
    // Where it was, so that a call that failed can be told from one that stopped halfway (`halfway`).
    let old = halfway::head_branch(root);
    // `--` after the name: it is a branch, whatever files are called.
    git_ok(root, &["checkout", branch, "--"], WRITE, false, None).map(|_| ()).map_err(|error| halfway::told(root, old.as_deref(), branch, error))
}

/// Refuses, before anything is touched, when a lock stands on a ref that the call is about to write. `git checkout` and `git pull` write the index and the
/// files of the folder first and the ref last: a lock left on HEAD or on the branch (by a git that was ended in the middle, or one that is at work) stops them at
/// the end, with the folder moved half way, and the call that says that git is busy has done most of what it was asked. Where git cannot say where a file lies
/// (it is no repository, and the call itself says so) nothing is refused here.
fn refuse_if_locked(root: &Path, refs: &[&str]) -> Result<(), Error> {
    let locks: Vec<String> = refs.iter().map(|name| format!("{name}.lock")).collect();
    let mut args = vec!["rev-parse"];
    for lock in &locks {
        args.extend(["--git-path", lock.as_str()]);
    }
    let ran = git(root, &args, QUICK, true, None)?;
    if ran.ok() && ran.out().lines().any(|line| !line.is_empty() && root.join(line).symlink_metadata().is_ok()) {
        return Err(Error::Busy);
    }
    Ok(())
}

/// Makes a branch of that name where HEAD is and goes to it (`git checkout -b`): what is changed in the folder and what is staged
/// stay as they are. A name that is a branch already is refused by git in its own words, and nothing is done.
pub fn create_branch(root: &Path, name: &str) -> Result<(), Error> {
    if !branch_name(name) {
        return Err(Error::BadName { name: crate::graphemes::head(name, 200).to_string() });
    }
    refuse_if_locked(root, &["HEAD", &format!("refs/heads/{name}")])?;
    git_ok(root, &["checkout", "-b", name, "--"], WRITE, false, None).map(|_| ())
}

/// A commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commit {
    pub oid: Oid,
    pub short: String,
    pub subject: String,
    pub author: String,
    /// Seconds since 1970, or 0 where a server from before the field did not say (the Branch view then has no age to write).
    #[serde(default)]
    pub time: i64,
}

/// What `git log` said, in the format that `log` asks for.
pub fn parse_log(said: &str) -> Vec<Commit> {
    let mut found = Vec::new();
    // A record ends with the mark and a line break, which git writes after every one: a subject and a name have no line break, so a mark in one ends nothing. A log
    // that was cut may end on the mark alone.
    for record in said.split_inclusive("\x1e\n") {
        // The end of the record is the mark and the line break; a mark before it is the words' own.
        let record = record.strip_suffix("\x1e\n").or_else(|| record.strip_suffix('\x1e')).unwrap_or(record);
        let Some((oid, rest)) = record.trim_start_matches('\n').split_once('\x1f') else { continue };
        let Some((short, rest)) = rest.split_once('\x1f') else { continue };
        let Some((author, time, subject)) = author_time_subject(rest) else { continue };
        found.push(Commit {
            oid: oid.to_string(),
            short: short.to_string(),
            subject: subject.to_string(),
            author: author.to_string(),
            time: time.parse().unwrap_or(0),
        });
    }
    found
}

/// The author, the time and the subject of a record of `log`, from what stands after the short hash. The author is followed by a `<` and not by the mark that ends a field: a
/// person may have put that mark in a name, and git's name never has a `<` (it ends where the address begins). The subject is last, so a mark in it stays. A record that
/// the older way wrote (the three apart by the mark, which is how the tests of other parts write one) is read as it was.
fn author_time_subject(rest: &str) -> Option<(&str, &str, &str)> {
    let a_time = |time: &str| {
        let digits = time.strip_prefix('-').unwrap_or(time);
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    };
    if let Some((author, after)) = rest.split_once('<')
        && let Some((time, subject)) = after.split_once('\x1f')
        && a_time(time)
    {
        return Some((author, time, subject));
    }
    let mut fields = rest.splitn(3, '\x1f');
    Some((fields.next()?, fields.next()?, fields.next()?))
}

/// The most commits that `log` gives.
const MOST_LOG: usize = 500;

/// The last `n` commits of the branch, the newest first. A branch with no commits has none.
pub fn log(root: &Path, n: usize) -> Result<Vec<Commit>, Error> {
    let count = format!("-n{}", n.clamp(1, MOST_LOG));
    // The author is followed by a `<` and not by a 0x1f (`author_time_subject`).
    let ran = git(root, &["log", &count, "--no-color", "--format=%H%x1f%h%x1f%an%x3c%at%x1f%s%x1e"], QUICK, true, None)?;
    if !ran.ok() {
        // `fatal: your current branch 'main' does not have any commits yet`.
        return if ran.said().contains("does not have any commits yet") { Ok(Vec::new()) } else { Err(failure(&ran)) };
    }
    Ok(parse_log(&ran.out()))
}

/// A commit that `undo_last_commit` took off the branch: what it was, and everything it said, which is what the box for the next
/// commit is given back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undone {
    pub oid: Oid,
    pub short: String,
    pub message: String,
}

/// Takes the last commit off the branch and leaves what it changed staged, as it was just before the commit was made
/// (`git reset --soft HEAD~1`): nothing in the folder is touched, and the commit stays in the reflog. A commit with nothing before
/// it is refused (`Error::NothingToUndo`), and so is a merge (`Error::MergeCommit`): a soft reset would not put its two sides back.
/// Whether the commit was pushed is not asked here: the window offers this only for what is ahead of the remote.
pub fn undo_last_commit(root: &Path) -> Result<Undone, Error> {
    // A soft reset needs no work tree, so in a bare repository or inside the git folder it would take the commit off the branch (and where there is no reflog,
    // as in a bare one, lose it) for a window that has no files to show; git says so in its own words, as it does to every other call there.
    git_ok(root, &["rev-parse", "--show-toplevel"], QUICK, true, None)?;
    // `OID PARENT...`: the commit alone has nothing before it, with three words it is a merge.
    // The `--` ends the revisions: a file or a folder called `HEAD` at the top of the project makes a bare `HEAD` a name that is a revision and a path, which git refuses.
    let ran = git(root, &["rev-list", "--parents", "-n", "1", "HEAD", "--"], QUICK, true, None)?;
    if !ran.ok() {
        let said = ran.said();
        // `fatal: bad revision 'HEAD'` (`fatal: ambiguous argument 'HEAD': unknown revision` where a path may be meant): a project with no commit at all.
        return Err(match known(&said, ran.code) {
            Some(error) => error,
            None if said.contains("unknown revision") || said.contains("bad revision") => Error::NothingToUndo,
            None => Error::Failed { code: ran.code, output: said },
        });
    }
    let said = ran.out();
    let mut words = said.split_whitespace();
    let oid = words.next().unwrap_or_default().to_string();
    match words.count() {
        0 => return Err(Error::NothingToUndo),
        1 => {}
        _ => return Err(Error::MergeCommit),
    }
    let message = head_message(root)?;
    git_ok(root, &["reset", "--soft", "HEAD~1"], WRITE, false, None)?;
    Ok(Undone { short: oid.chars().take(7).collect(), oid, message })
}

// ---- what a failed check said --------------------------------------------------------

/// How much of a failed check's log is kept: the end of it, which is where a run says what broke.
const MOST_LOG_LINES: usize = 120;
const MOST_LOG_BYTES: usize = 16 * 1024;
/// How much of what `gh pr checks` says of a check is kept for each thing it says.
const MOST_SAID_OF_CHECK: usize = 300;

/// Where the address of a check says its run is, when it is one of GitHub Actions: `https://HOST/OWNER/REPO/actions/runs/RUN`, and
/// `/job/JOB` after it for a check that is one job of the run.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ActionsRun {
    /// What `gh --repo` takes: `OWNER/REPO`, with the host before it for one that is not github.com.
    repo: String,
    run: String,
    job: Option<String>,
}

fn actions_run(link: &str) -> Option<ActionsRun> {
    let link = link.trim().split(['?', '#']).next()?;
    let rest = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://"))?;
    let mut parts = rest.split('/');
    let (host, owner, repo) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next()? != "actions" || parts.next()? != "runs" {
        return None;
    }
    // A name that is handed to `gh --repo` is plain: no option, no path out of it.
    let name = |word: &str| {
        !word.is_empty() && !word.starts_with('-') && word != "." && word != ".." && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    };
    let number = |word: &str| !word.is_empty() && word.len() <= 20 && word.bytes().all(|byte| byte.is_ascii_digit());
    if !(name(host) && name(owner) && name(repo)) {
        return None;
    }
    let run = parts.next().filter(|word| number(word))?.to_string();
    let job = if parts.next() == Some("job") { parts.next().filter(|word| number(word)).map(str::to_string) } else { None };
    let repo = if host.eq_ignore_ascii_case("github.com") { format!("{owner}/{repo}") } else { format!("{host}/{owner}/{repo}") };
    Some(ActionsRun { repo, run, job })
}

/// A stranger's words made safe to put on a person's screen or on the line of an agent: what a terminal would act on (an escape
/// sequence, whole, and the other control characters, but for line breaks and tabs) is left out. A CI log has colours in it. The sequences are
/// found by the grammar of `escapes`, which the other places that clean a stranger's text read by too: a cut-off one ends where it is cut and
/// never takes the words after it.
fn inert(text: &str) -> String {
    crate::escapes::without_escapes(text).chars().filter(|ch| matches!(ch, '\n' | '\t') || !ch.is_control()).collect()
}

/// The end of a log: not more than `MOST_LOG_LINES` lines and `MOST_LOG_BYTES` bytes, from the start of a line (a single line that is
/// longer than that is cut at its start), safe to put on the line of an agent (see `inert`). A first line says how many lines before
/// them were left out.
fn log_tail(log: &str) -> String {
    let clean = inert(log);
    let lines: Vec<&str> = clean.lines().collect();
    let mut from = lines.len().saturating_sub(MOST_LOG_LINES);
    let mut size: usize = lines[from..].iter().map(|line| line.len() + 1).sum();
    while size > MOST_LOG_BYTES && from + 1 < lines.len() {
        size -= lines[from].len() + 1;
        from += 1;
    }
    let mut kept = lines[from..].join("\n");
    if kept.len() > MOST_LOG_BYTES {
        let mut at = kept.len() - MOST_LOG_BYTES;
        // The start of what is kept is the start of a whole cluster, not of a family of emoji with its first member gone. A cluster that is longer than a family is
        // nobody's text, and the walk to its end is cut short, so that a hostile line of marks is not a long one.
        let limit = at + 64;
        while at < limit && !crate::graphemes::is_edge(&kept, at) {
            at += 1;
        }
        while !kept.is_char_boundary(at) {
            at += 1;
        }
        kept = kept[at..].to_string();
    }
    match from {
        0 => kept,
        1 => format!("[1 earlier line left out]\n{kept}"),
        many => format!("[{many} earlier lines left out]\n{kept}"),
    }
}

/// What `gh pr checks --json ...` printed of the checks called `name`, as lines of `field: words`; none when it printed no such
/// check (or not what was asked for). It is what there is to say of a check that has no log of GitHub Actions to read: a service's.
fn checks_summary(printed: &str, name: &str, link: Option<&str>) -> Option<String> {
    let all: Vec<serde_json::Value> = serde_json::from_str(printed.trim()).ok()?;
    let said = |item: &serde_json::Value, key: &str| {
        let words = inert(item.get(key)?.as_str()?);
        let joined = words.split_whitespace().collect::<Vec<_>>().join(" ");
        // A stranger's words are cut between whole clusters: a family of emoji that does not fit is left out, not given as one of its members.
        let words = crate::graphemes::head(&joined, MOST_SAID_OF_CHECK);
        (!words.is_empty()).then(|| words.to_string())
    };
    let mut found = Vec::new();
    for item in all.iter().filter(|item| item.get("name").and_then(|check| check.as_str()) == Some(name)) {
        let mut lines = vec![format!("check: {}", said(item, "name").unwrap_or_default())];
        for (label, key) in [("workflow", "workflow"), ("state", "state"), ("bucket", "bucket"), ("description", "description")] {
            lines.extend(said(item, key).map(|words| format!("{label}: {words}")));
        }
        lines.extend(said(item, "link").or_else(|| link.map(str::to_string)).map(|words| format!("link: {words}")));
        for (label, key) in [("started", "startedAt"), ("completed", "completedAt")] {
            lines.extend(said(item, key).map(|words| format!("{label}: {words}")));
        }
        found.push(lines.join("\n"));
    }
    (!found.is_empty()).then(|| found.join("\n\n"))
}

/// What a failed check of the pull request of the branch said, to be put before an agent: the end of the log of what failed
/// (`gh run view --log-failed`, when the address of the check says which run of GitHub Actions it is, and which job), and for a
/// check that has none to read (a service's, a run still going, a log GitHub has cleared) what `gh pr checks` says of it. At most
/// the last 120 lines and 16 KB, with what a terminal would act on left out. Every program is run by `run`, which takes from it
/// the variables that point git at another repository (`forget_repository`).
pub fn check_failure_log(root: &Path, check_name: &str, link: Option<&str>) -> Result<String, Error> {
    if let Some(run) = link.and_then(actions_run) {
        let mut args = vec!["run", "view", run.run.as_str(), "--repo", run.repo.as_str(), "--log-failed"];
        if let Some(job) = run.job.as_deref() {
            args.extend(["--job", job]);
        }
        let ran = gh::gh(root, &args, None, NETWORK)?;
        if ran.ok() {
            let said = ran.out();
            if !said.trim().is_empty() {
                return Ok(log_tail(&said));
            }
        } else {
            // A run that is still going, or whose log was cleared, is told from the pull request instead; what no waiting or
            // choosing mends (no sign-in, no network, no repository) is told as it is.
            if let error @ (Error::GhNotSignedIn | Error::Offline { .. } | Error::GhUnreachable { .. } | Error::NotARepo) = gh::failure(&ran) {
                return Err(error);
            }
        }
    }
    let fields = "name,state,bucket,link,workflow,description,startedAt,completedAt";
    let ran = gh::gh(root, &["pr", "checks", "--json", fields], None, NETWORK)?;
    // `gh pr checks` ends with a status that says how the checks stand: what it printed is read first.
    match checks_summary(&ran.out(), check_name, link) {
        Some(summary) => Ok(summary),
        None if ran.ok() => Err(Error::GhFailed { code: ran.code, output: format!("the pull request lists no check called {check_name}") }),
        None => Err(gh::failure(&ran)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::fs;
    use std::path::PathBuf;

    thread_local! {
        /// What the programs that a test of this thread runs are told in their environment (`None`: not told at all),
        /// so that none of them reads the home of whoever runs the tests.
        static ENV: RefCell<Vec<(String, Option<String>)>> = const { RefCell::new(Vec::new()) };
        /// The least that a call of git by a test of this thread is given to end in. The times of the program are for a
        /// person at a quiet machine (15 s to look, 60 s to change); a gate that runs several builds beside the tests is
        /// not a person's machine, and what a test checks is what git said, not how fast it was started.
        static PATIENCE: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    pub(super) fn env() -> Vec<(String, Option<String>)> {
        ENV.with(|env| env.borrow().clone())
    }

    pub(super) fn patience() -> Duration {
        PATIENCE.with(Cell::get)
    }

    thread_local! {
        /// The `gh` that the calls of a test of this thread run: `None` is the one that is first on the path, and
        /// `Some(None)` is that there is no `gh`.
        static GH: RefCell<Option<Option<PathBuf>>> = const { RefCell::new(None) };
    }

    pub(super) fn gh() -> Option<Option<PathBuf>> {
        GH.with(|gh| gh.borrow().clone())
    }

    pub(super) fn set_gh(program: Option<Option<PathBuf>>) {
        GH.with(|gh| *gh.borrow_mut() = program);
    }

    thread_local! {
        /// The usual places that the programs of a test of this thread are given after the path they have (`gh::usual_places`): `None` is the machine's
        /// own, and a test that wants a program found in one says which places there are, a folder it made.
        static PLACES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    pub(super) fn places() -> Option<Vec<String>> {
        PLACES.with(|places| places.borrow().clone())
    }

    pub(super) fn set_places(places: Option<Vec<String>>) {
        PLACES.with(|slot| *slot.borrow_mut() = places);
    }

    fn test_name() -> String {
        std::thread::current().name().unwrap_or("a test").to_string()
    }

    /// The text of the stand-in `gh` of a Windows (`Place::fake_gh`): it keeps each call as the arguments one on a line and `---` after them, copies what it is given to read to
    /// `gh-stdin`, and says what the files `gh-out`, `gh-err` and `gh-code` of the folder above it say. A file named for the verb that was asked (`gh-out-pr-view`, and `gh-out-api` for
    /// any `api`) is read in the place of the general one where there is such a file.
    #[cfg(windows)]
    const FAKE_GH_SOURCE: &str = r#"
    use std::io::{Read, Write};

    fn main() {
        let args: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap().parent().unwrap().to_path_buf();
        let mut kept = String::new();
        for arg in &args {
            kept.push_str(arg);
            kept.push('\n');
        }
        kept.push_str("---\n");
        std::fs::OpenOptions::new().create(true).append(true).open(dir.join("gh-args")).unwrap().write_all(kept.as_bytes()).unwrap();
        let mut input = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut input);
        std::fs::write(dir.join("gh-stdin"), &input).unwrap();
        let first = args.first().cloned().unwrap_or_default();
        let verb = if first == "api" { first } else { format!("{}-{}", first, args.get(1).cloned().unwrap_or_default()) };
        let pick = |what: &str| {
            let own = dir.join(format!("gh-{what}-{verb}"));
            if own.is_file() { own } else { dir.join(format!("gh-{what}")) }
        };
        if let Ok(out) = std::fs::read(pick("out")) {
            let _ = std::io::stdout().write_all(&out);
        }
        if let Ok(err) = std::fs::read(pick("err")) {
            let _ = std::io::stderr().write_all(&err);
        }
        let code = std::fs::read_to_string(pick("code")).ok().and_then(|text| text.trim().parse::<i32>().ok()).unwrap_or(0);
        std::process::exit(code);
    }
"#;

    /// The program that the tests of `run` start on Windows, in the place of the shell and of `yes`, `printf` and `cat` that the tests of a Unix start. The first word it is given says what
    /// it does: `flood` says ten million bytes, `show` says its next word and no other, `cat` says what it is given as it is given it, `says` says a word on each line and ends with 3,
    /// `env` says two of the variables it has, `tree` starts the copy of itself that stands beside it as `child.exe` and writes the file that it is told when that has started, and `idle` waits.
    #[cfg(windows)]
    const RUN_PROBE_SOURCE: &str = r#"
    use std::io::{Read, Write};

    fn main() {
        let args: Vec<String> = std::env::args().collect();
        match args.get(1).map(String::as_str).unwrap_or("") {
            "flood" => {
                let chunk = b"y\n".repeat(8192);
                let mut out = std::io::stdout().lock();
                let mut left = 10_000_000usize;
                while left > 0 {
                    let count = left.min(chunk.len());
                    if out.write_all(&chunk[..count]).is_err() {
                        break;
                    }
                    left -= count;
                }
            }
            "show" => {
                std::io::stdout().write_all(args[2].as_bytes()).unwrap();
            }
            "cat" => {
                let mut input = std::io::stdin().lock();
                let mut out = std::io::stdout().lock();
                let mut chunk = vec![0u8; 65536];
                loop {
                    let count = input.read(&mut chunk).unwrap();
                    if count == 0 {
                        break;
                    }
                    out.write_all(&chunk[..count]).unwrap();
                    out.flush().unwrap();
                }
            }
            "says" => {
                println!("out");
                eprintln!("err");
                std::process::exit(3);
            }
            "env" => {
                println!("{} {}", std::env::var("CURSIO_X").unwrap_or_default(), std::env::var("GIT_TERMINAL_PROMPT").unwrap_or_default());
            }
            "tree" => {
                let child = std::env::current_exe().unwrap().with_file_name("child.exe");
                let mut child = std::process::Command::new(child).arg("idle").spawn().unwrap();
                std::fs::write(&args[2], "started").unwrap();
                let _ = child.wait();
            }
            "idle" => std::thread::sleep(std::time::Duration::from_secs(60)),
            _ => std::process::exit(2),
        }
    }
"#;

    /// A place of a test's own: a folder with a home in it (a git config of a person, and hooks), and the repositories
    /// the test makes. Nothing of the real home is read.
    pub(super) struct Place {
        pub(super) dir: PathBuf,
    }

    impl Place {
        /// None, with the reason said, where there is no git or it is refused its folders.
        pub(super) fn new(name: &str) -> Option<Place> {
            if disk::git().is_none() {
                println!("SKIPPED: {}: git is not installed here", test_name());
                return None;
            }
            let dir = std::env::temp_dir().join(format!("cursio-gitops-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            for folder in ["home/xdg", "hooks", "template"] {
                fs::create_dir_all(dir.join(folder)).unwrap();
            }
            let place = Place { dir };
            place.identify(true);
            let home = place.dir.join("home");
            let told = |key: &str, value: &Path| (key.to_string(), Some(value.display().to_string()));
            let mut env = vec![
                told("HOME", &home),
                told("GIT_CONFIG_GLOBAL", &home.join("gitconfig")),
                told("XDG_CONFIG_HOME", &home.join("xdg")),
                told("GH_CONFIG_DIR", &home.join("gh")),
                ("GIT_CONFIG_SYSTEM".to_string(), Some(crate::os_paths::null_device().to_string())),
                ("GIT_CONFIG_NOSYSTEM".to_string(), Some("1".to_string())),
            ];
            for name in [
                "GIT_AUTHOR_NAME",
                "GIT_AUTHOR_EMAIL",
                "GIT_COMMITTER_NAME",
                "GIT_COMMITTER_EMAIL",
                "EMAIL",
                "GIT_DIR",
                "GIT_WORK_TREE",
                "GIT_INDEX_FILE",
                "GIT_CONFIG_COUNT",
                "GIT_CONFIG_PARAMETERS",
                "GH_TOKEN",
                "GITHUB_TOKEN",
            ] {
                env.push((name.to_string(), None));
            }
            ENV.with(|slot| *slot.borrow_mut() = env);
            PATIENCE.with(|slot| slot.set(Duration::from_secs(180)));
            let probe = place.dir.join("probe");
            fs::create_dir_all(&probe).unwrap();
            let said = place.raw(&probe, &["init", "-q"]);
            if !said.status.success() && String::from_utf8_lossy(&said.stderr).contains("Operation not permitted") {
                println!("SKIPPED: {}: git is refused its folders here (Operation not permitted)", test_name());
                return None;
            }
            assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
            Some(place)
        }

        /// The git config of the person: with who they are, or without.
        pub(super) fn identify(&self, who: bool) {
            let mut text = String::new();
            if who {
                text.push_str("[user]\n\tname = Test Person\n\temail = test@example.com\n");
            }
            text.push_str(&format!(
                "[core]\n\thooksPath = {}\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n[pull]\n\trebase = false\n[gc]\n\tauto = 0\n",
                // A config file reads a backslash as the start of an escape, and git on Windows reads a path with slashes as well.
                self.dir.join("hooks").display().to_string().replace('\\', "/")
            ));
            fs::write(self.dir.join("home/gitconfig"), text).unwrap();
        }

        /// A hook of the person's, for every project. Git runs it through a shell and reads the line that names it, so the text is the same on every system:
        /// a Unix stages it as a program, and on Windows, where git brings a shell of its own and a file is no program by its mode, it is written whole as it is.
        pub(super) fn hook(&self, name: &str, script: &str) {
            let path = self.dir.join("hooks").join(name);
            let text = format!("#!/bin/sh\n{script}\n");
            #[cfg(unix)]
            crate::testkit::stage::executable(&path, text);
            #[cfg(windows)]
            crate::testkit::stage_windows::shell_script(&path, text);
        }

        /// The path that the programs of this test are run with, as a window that was started from the Dock has one: `/usr/bin:/bin`.
        #[cfg(unix)]
        pub(super) fn path_is(&self, path: &str) {
            ENV.with(|env| {
                let mut env = env.borrow_mut();
                env.retain(|(key, _)| key != "PATH");
                env.push(("PATH".to_string(), Some(path.to_string())));
            });
        }

        /// A variable that the programs of this test are run with, as the shell of a person would have set it (`GIT_TRACE`, `GH_REPO`, the name of an author): it is
        /// theirs, and a program of this crate that must not be moved by it takes it away itself.
        pub(super) fn env_is(&self, key: &str, value: &str) {
            ENV.with(|env| {
                let mut env = env.borrow_mut();
                env.retain(|(name, _)| name != key);
                env.push((key.to_string(), Some(value.to_string())));
            });
        }

        pub(super) fn raw(&self, dir: &Path, args: &[&str]) -> std::process::Output {
            let program = disk::git().unwrap();
            let ran = super::run(&program, dir, args, &[], None, Duration::from_secs(180)).unwrap();
            #[cfg(unix)]
            let raw_status = match (ran.code, ran.signal) {
                (Some(code), _) => (code & 0xff) << 8,
                (None, Some(sig)) => sig & 0x7f,
                (None, None) => 1 << 8,
            };
            std::process::Output {
                #[cfg(unix)]
                status: std::os::unix::process::ExitStatusExt::from_raw(raw_status),
                // Windows has no wait status to take apart: the exit code is the status.
                #[cfg(windows)]
                status: std::os::windows::process::ExitStatusExt::from_raw(ran.code.map_or(1, |code| code as u32)),
                stdout: ran.stdout,
                stderr: ran.stderr,
            }
        }

        /// Runs git for the test's own setup, and says what it printed.
        pub(super) fn git(&self, dir: &Path, args: &[&str]) -> String {
            let said = self.raw(dir, args);
            assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
            String::from_utf8_lossy(&said.stdout).trim_end().to_string()
        }

        pub(super) fn init(&self, name: &str, bare: bool) -> PathBuf {
            let path = self.dir.join(name);
            fs::create_dir_all(&path).unwrap();
            let template = format!("--template={}", self.dir.join("template").display());
            self.git(&path, &["init", "-q", &template, if bare { "--bare" } else { "." }]);
            self.git(&path, &["symbolic-ref", "HEAD", "refs/heads/main"]);
            path
        }

        pub(super) fn repo(&self, name: &str) -> PathBuf {
            self.init(name, false)
        }

        /// A `gh` of the test's own in the place of the real one. It says what `gh_says` set, and keeps the arguments
        /// it was run with and what was written to it.
        #[cfg(unix)]
        pub(super) fn fake_gh(&self) {
            let bin = self.dir.join("bin");
            fs::create_dir_all(&bin).unwrap();
            let script = [
                "#!/bin/sh",
                "D=\"$(dirname \"$0\")/..\"",
                "{ for a in \"$@\"; do printf '%s\\n' \"$a\"; done; echo ---; } >> \"$D/gh-args\"",
                "cat > \"$D/gh-stdin\"",
                "cat \"$D/gh-out\" 2>/dev/null",
                "cat \"$D/gh-err\" >&2 2>/dev/null",
                "exit \"$(cat \"$D/gh-code\" 2>/dev/null || echo 0)\"",
                "",
            ]
            .join("\n");
            let path = crate::testkit::stage::executable(&bin.join("gh"), script);
            GH.with(|gh| *gh.borrow_mut() = Some(Some(path)));
        }

        /// The stand-in of a Windows, where a script is no program and a batch file reads `=` and `,` as the end of a word (a list of fields has commas, and a
        /// title is given as `--title=...`): a small program of the test's own that does what the script above does, with the arguments as they were given.
        #[cfg(windows)]
        pub(super) fn fake_gh(&self) {
            let bin = self.dir.join("bin");
            let path = crate::testkit::stage_windows::built(&bin, "gh.exe", "gitops-fake-gh", FAKE_GH_SOURCE).expect("a compiler to build the stand-in gh with");
            GH.with(|gh| *gh.borrow_mut() = Some(Some(path)));
        }

        /// What the stand-in `gh` prints, what it complains of, and how it ends, from now on.
        pub(super) fn gh_says(&self, out: &str, err: &str, code: i32) {
            fs::write(self.dir.join("gh-out"), out).unwrap();
            fs::write(self.dir.join("gh-err"), err).unwrap();
            fs::write(self.dir.join("gh-code"), code.to_string()).unwrap();
        }

        /// The arguments of each time the stand-in was run, since `gh_forget`. The stand-in of a Windows ends its lines with `\r\n`.
        pub(super) fn gh_args(&self) -> Vec<Vec<String>> {
            let text = fs::read_to_string(self.dir.join("gh-args")).unwrap_or_default().replace("\r\n", "\n");
            text.split("---\n").filter(|call| !call.is_empty()).map(|call| call.lines().map(str::to_string).collect()).collect()
        }

        pub(super) fn gh_forget(&self) {
            let _ = fs::remove_file(self.dir.join("gh-args"));
        }

        /// What was written to the stand-in the last time.
        pub(super) fn gh_stdin(&self) -> String {
            fs::read_to_string(self.dir.join("gh-stdin")).unwrap_or_default()
        }

        /// There is no `gh` at all.
        pub(super) fn no_gh(&self) {
            GH.with(|gh| *gh.borrow_mut() = Some(None));
        }

        pub(super) fn bare(&self, name: &str) -> PathBuf {
            self.init(name, true)
        }

        pub(super) fn clone_of(&self, remote: &Path, name: &str) -> PathBuf {
            let path = self.dir.join(name);
            let template = format!("--template={}", self.dir.join("template").display());
            self.git(&self.dir, &["clone", "-q", &template, &remote.display().to_string(), name]);
            path
        }

        pub(super) fn write(&self, repo: &Path, file: &str, text: &str) {
            let path = repo.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        pub(super) fn save(&self, repo: &Path, message: &str) -> Oid {
            self.git(repo, &["add", "-A"]);
            self.git(repo, &["commit", "-q", "-m", message]);
            self.git(repo, &["rev-parse", "HEAD"])
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            ENV.with(|slot| slot.borrow_mut().clear());
            GH.with(|gh| *gh.borrow_mut() = None);
            PLACES.with(|places| *places.borrow_mut() = None);
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn strings(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| path.to_string()).collect()
    }

    /// A place as git writes it in the files that name a folder (`gitdir`, `.git`, `commondir`), and as the shell that git brings on a Windows reads it in a script of a hook:
    /// with `/`, where a Windows place is spelled with `\` (which that shell reads as the start of an escape).
    #[cfg(windows)]
    pub(super) fn slashed(path: &Path) -> String {
        path.display().to_string().replace('\\', "/")
    }

    /// A place as git writes it in a value of its config that was given with `\` (`git remote add origin C:\folder` keeps `C:\\folder`): a config file reads a backslash as the start
    /// of an escape, so each is written twice.
    #[cfg(windows)]
    pub(super) fn escaped(path: &Path) -> String {
        path.display().to_string().replace('\\', "\\\\")
    }

    fn file<'a>(status: &'a Status, path: &str) -> &'a File {
        status.files.iter().find(|file| file.path == path).unwrap_or_else(|| panic!("{path} is not in {:?}", status.files))
    }

    // ---- what is read ------------------------------------------------------------

    #[test]
    fn what_git_status_says_is_read_with_the_branch_the_renames_the_conflicts_and_the_new() {
        let said = [
            "# branch.oid eeffcdb15a52068e0973c428b73bc55be52b7932",
            "# branch.head main",
            "# branch.upstream origin/main",
            "# branch.ab +2 -1",
            "1 .D N... 100644 100644 000000 5626abf 5626abf a.txt",
            "2 R. N... 100644 100644 100644 df967b9 df967b9 R100 renamed x.txt\0x.txt",
            "1 .M N... 100644 100644 100644 2fa992c 2fa992c y.txt",
            "1 MM N... 100644 100644 100644 aaaaaaa bbbbbbb both.txt",
            "1 A. N... 000000 100644 100644 0000000 abcdef0 with space.txt",
            "u UU N... 100644 100644 100644 100644 fe58 ba29 2299 clash.txt",
            "u DU N... 100644 000000 100644 100644 fe58 0000 2299 gone.txt",
            "? untracked file.txt",
            "? dir/",
            "! ignored.log",
            "",
        ]
        .join("\0");
        let status = parse_status(said.as_bytes());
        assert_eq!(
            status.branch,
            Branch {
                name: Some("main".into()),
                oid: Some("eeffcdb15a52068e0973c428b73bc55be52b7932".into()),
                upstream: Some("origin/main".into()),
                ahead: 2,
                behind: 1
            }
        );
        let paths: Vec<&str> = status.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            paths,
            ["a.txt", "both.txt", "clash.txt", "dir/", "gone.txt", "renamed x.txt", "untracked file.txt", "with space.txt", "y.txt"],
            "in the order of the paths, and what is ignored is not there"
        );
        let deleted = file(&status, "a.txt");
        assert_eq!((deleted.index, deleted.worktree), (None, Some(Kind::Deleted)));
        assert!(deleted.is_unstaged() && !deleted.is_staged());
        let renamed = file(&status, "renamed x.txt");
        assert_eq!((renamed.index, renamed.from.as_deref()), (Some(Kind::Renamed), Some("x.txt")));
        assert_eq!(renamed.paths(), ["renamed x.txt", "x.txt"], "a rename is two paths to stage");
        let dashed = File { path: "-odd.txt".into(), ..File::default() };
        assert_eq!(dashed.paths(), ["./-odd.txt"], "a name with a dash first is given in the one way it is accepted");
        assert!(clean(&dashed.paths()[0]).is_ok());
        let both = file(&status, "both.txt");
        assert!(both.is_staged() && both.is_unstaged(), "staged, and changed again");
        assert_eq!(file(&status, "with space.txt").index, Some(Kind::Added));
        assert_eq!(file(&status, "clash.txt").conflict, Some(Conflict::BothModified));
        assert_eq!(file(&status, "gone.txt").conflict, Some(Conflict::DeletedByUs));
        assert!(!file(&status, "clash.txt").is_staged() && !file(&status, "clash.txt").is_unstaged());
        assert!(file(&status, "dir/").untracked && file(&status, "untracked file.txt").untracked);
        assert_eq!(status.conflicted().count(), 2);
        assert_eq!(status.staged().count(), 3);
        assert!(!status.is_clean());

        // Before the first commit, and on a commit that is no branch.
        let first = parse_status(b"# branch.oid (initial)\0# branch.head main\0");
        assert_eq!((first.branch.oid.clone(), first.branch.name.as_deref(), first.branch.detached()), (None, Some("main"), false));
        assert!(first.is_clean());
        let detached = parse_status(b"# branch.oid 5566d59580ad46dc3ed474dce0aff7d5763bb3e4\0# branch.head (detached)\0");
        assert!(detached.branch.detached() && detached.branch.name.is_none());
        assert_eq!(parse_status(b"").files, []);
        assert_eq!(parse_status(b"1 short\0u x\0nonsense\0").files, [], "what is not an entry is not read");

        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(serde_json::from_str::<Status>(&json).unwrap(), status, "it goes as JSON and comes back");
    }

    #[test]
    fn a_path_is_cleaned_and_refused_when_it_could_be_more_than_a_path_of_the_project() {
        assert_eq!(clean("src/a.rs").unwrap(), "src/a.rs");
        assert_eq!(clean("./src//a.rs").unwrap(), "src/a.rs");
        assert_eq!(clean("dir/").unwrap(), "dir/", "a folder says so");
        assert_eq!(clean("./-odd").unwrap(), "-odd", "a file with a dash first is named with ./");
        assert_eq!(spec("a b/c.txt").unwrap(), ":(top,literal)a b/c.txt");
        for bad in ["", ".", "./", "..", "a/../b", "../a", "/etc/hosts", "-rf", "--force", "a\0b"] {
            assert!(matches!(clean(bad), Err(Error::BadPath { .. })), "{bad:?}");
            assert!(spec(bad).is_err(), "{bad:?}");
        }
        assert!(plain_name("a b.txt") && !plain_name("a\"b") && !plain_name("a\tb") && !plain_name("a\\b"));
        // Many paths go in several groups, and each of them is under what an argument list can hold.
        let many: Vec<String> = (0..4000).map(|number| format!("some/deep/folder/with/a/file-{number:05}.txt")).collect();
        let groups = specs(&many).unwrap();
        assert!(groups.len() > 1 && groups.iter().all(|group| group.iter().map(|path| path.len() + 1).sum::<usize>() <= 100_000));
        assert_eq!(groups.concat().len(), 4000);
        assert!(specs(&[]).unwrap().is_empty());
    }

    #[test]
    fn a_lock_that_git_could_not_make_is_the_projects_and_not_another_git_at_work() {
        let kind = |said: &str| known(said, Some(128));
        for (said, why) in [
            ("Permission denied", "permission was denied"),
            ("Read-only file system", "the disk is read-only"),
            ("No space left on device", "the disk is full"),
            ("No such file or directory", "no such file or directory"),
        ] {
            let error = kind(&format!("fatal: Unable to create '/p/.git/index.lock': {said}")).expect("a known failure");
            assert_eq!(error, Error::NotWritable { why: why.to_string() }, "{said}");
            assert_eq!(error.to_string(), format!("git cannot write in this project: {why}"));
        }
        assert_eq!(kind("fatal: Unable to create '/p/.git/index.lock': Permission denied.\n"), Some(Error::NotWritable { why: "permission was denied".to_string() }));
        assert_eq!(kind("fatal: Unable to create '/p/.git/index.lock': Operation not permitted"), Some(Error::NotWritable { why: "permission was denied".to_string() }));
        // A reason cannot be told from the line (git's wording changed): the old answer stands, as it did before.
        assert_eq!(kind("error: could not lock index.lock"), Some(Error::Busy));
    }

    #[test]
    fn a_write_that_found_no_room_or_a_read_only_disk_is_the_projects_and_says_so() {
        let kind = |said: &str| known(said, Some(128));
        let full = Some(Error::NotWritable { why: "the disk is full".to_string() });
        assert_eq!(kind("error: unable to write file src/a.rs\nfatal: unable to write new index file: No space left on device"), full);
        assert_eq!(kind("fatal: write error: Disk quota exceeded"), full);
        assert_eq!(
            kind("error: could not write to /p/.git/objects/ab/cd: Read-only file system"),
            Some(Error::NotWritable { why: "the disk is read-only".to_string() })
        );
        // What the far end of a push says is about the far end's disk, and is told as it was.
        assert_ne!(kind("remote: error: No space left on device\nTo origin\n ! [remote rejected] main -> main (failure)"), full);
        assert_eq!(kind("fatal: unable to write new index file: No space left on device").unwrap().to_string(), "git cannot write in this project: the disk is full");
    }

    #[test]
    fn a_lock_file_that_is_old_is_one_that_was_left_behind_and_a_young_one_is_a_git_at_work() {
        let dir = std::env::temp_dir().join(format!("cursio-gitops-left-behind-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("index.lock");
        let said = format!("fatal: Unable to create '{}': File exists.\n\nAnother git process seems to be running in this repository.", lock.display());
        // No file: there is nothing to say was left, and the old word stands.
        assert_eq!(known(&said, Some(128)), Some(Error::Busy));
        fs::write(&lock, "").unwrap();
        assert_eq!(known(&said, Some(128)), Some(Error::Busy), "a lock that was made a moment ago is a git at work");
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 3600);
        fs::File::options().write(true).open(&lock).unwrap().set_modified(long_ago).unwrap();
        let error = known(&said, Some(128)).expect("a known failure");
        assert_eq!(error, Error::LeftBehind { path: lock.display().to_string() });
        let words = error.to_string();
        assert!(words.starts_with("git is stopped by a lock file that was left behind: delete ") && words.ends_with(" if no other git is running"), "{words}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_git_says_when_it_refuses_is_told_by_kind_and_in_words_that_say_what_to_do() {
        let kind = |said: &str| known(said, Some(1));
        assert_eq!(kind("fatal: not a git repository (or any of the parent directories): .git"), Some(Error::NotARepo));
        // A `.git` file that leads to a repository that is gone, as a newer git words it (an older one says `not a git repository: PATH`).
        assert_eq!(kind("fatal: gitfile does not point to a valid repository: C:/p/task/.git"), Some(Error::NotARepo));
        assert_eq!(kind("Author identity unknown\n\n*** Please tell me who you are."), Some(Error::NoIdentity));
        assert_eq!(kind("fatal: no email was given and auto-detection is disabled"), Some(Error::NoIdentity));
        assert_eq!(kind("On branch main\nnothing to commit, working tree clean"), Some(Error::NothingStaged));
        assert_eq!(kind("no changes added to commit (use \"git add\")"), Some(Error::NothingStaged));
        assert_eq!(kind("fatal: Unable to create '/p/.git/index.lock': File exists."), Some(Error::Busy));
        assert_eq!(
            kind("fatal: Unable to create '/p/.git/index.lock': File exists.\n\nAnother git process seems to be running in this repository, e.g.\nan editor opened by 'git commit'."),
            Some(Error::Busy),
            "git's whole sentence for a lock that is held"
        );
        assert_eq!(kind("error: Committing is not possible because you have unmerged files."), Some(Error::Conflicts));
        assert!(matches!(
            kind("error: Your local changes to the following files would be overwritten by checkout:\n\ta.txt"),
            Some(Error::Dirty { .. })
        ));
        assert_eq!(kind("fatal: The current branch x has no upstream branch."), Some(Error::NoUpstream));
        assert!(matches!(kind("fatal: Not possible to fast-forward, aborting."), Some(Error::NotFastForward { .. })));
        assert!(matches!(kind(" ! [rejected]        main -> main (fetch first)"), Some(Error::Rejected { .. })));
        assert!(matches!(kind("fatal: could not read Username for 'https://github.com': terminal prompts disabled"), Some(Error::Auth { .. })));
        assert!(matches!(kind("fatal: unable to access 'https://x.y/z.git/': Could not resolve host: x.y"), Some(Error::Offline { .. })));
        assert_eq!(kind("fatal: something that is not known"), None);
        assert_eq!(
            kind(" ! [remote rejected] main -> main (protected branch hook declined)"),
            None,
            "a remote that declines for its own reasons is not taken for one that has more commits"
        );

        let hook = Error::Hook { output: "checking...\nlint failed: trailing space\n".into() };
        assert_eq!(hook.to_string(), "a git hook stopped it: checking...");
        assert_eq!(hook.output(), Some("checking...\nlint failed: trailing space\n"));
        assert_eq!(Error::Failed { code: Some(128), output: "hint: x\nfatal: bad thing\n".into() }.to_string(), "git said: bad thing");
        assert!(Error::NoIdentity.to_string().contains("git config --global user.email"));
        // Mended with the night's sweep of error words (2026-10-23): a timeout says the one thing to do, and a failure that said nothing says that.
        assert_eq!(Error::Timeout { secs: 15 }.to_string(), "it did not answer in 15s: try again");
        assert_eq!(Error::Failed { code: Some(1), output: "\n".into() }.to_string(), "git failed without saying why");
        assert_eq!(Error::GhFailed { code: Some(1), output: String::new() }.to_string(), "gh failed without saying why");
        assert_eq!(Error::NoGit.output(), None);
        let json = serde_json::to_string(&hook).unwrap();
        assert_eq!(json, r#"{"kind":"hook","output":"checking...\nlint failed: trailing space\n"}"#);
        assert_eq!(serde_json::from_str::<Error>(&json).unwrap(), hook);
        assert_eq!(serde_json::to_string(&Error::EmptyMessage).unwrap(), r#"{"kind":"empty_message"}"#);
    }

    /// What `git diff` writes of a file that changed in two places, the second at the end of a file that has no last
    /// line break.
    fn two_hunks() -> String {
        [
            "diff --git a/src/a.rs b/src/a.rs",
            "index 1111111..2222222 100644",
            "--- a/src/a.rs",
            "+++ b/src/a.rs",
            "@@ -3,4 +3,5 @@ fn first()",
            " keep one",
            "-old line",
            "+new line",
            "+one more",
            " keep two",
            " keep three",
            "@@ -20,2 +21,2 @@",
            "-x",
            "+y",
            " z",
            "\\ No newline at end of file",
        ]
        .join("\n")
            + "\n"
    }

    #[test]
    fn the_patch_of_a_hunk_is_that_hunk_alone_where_it_is_in_the_index_and_counted_again() {
        let text = two_hunks();
        let patch = patch_for("src/a.rs", &text, "@@ -20,2 +21,2 @@", false).unwrap();
        assert_eq!(
            patch,
            "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -20,2 +20,2 @@\n-x\n+y\n z\n\\ No newline at end of file\n",
            "the hunk before it is not staged, so it starts where it was in the index, not 1 line further down"
        );
        let first = patch_for("src/a.rs", &text, "@@ -3,4 +3,5 @@ fn first()", false).unwrap();
        assert!(first.contains("\n@@ -3,4 +3,5 @@ fn first()\n keep one\n-old line\n+new line\n+one more\n keep two\n keep three\n"), "{first}");
        assert!(!first.contains("-x"), "the other hunk is not in it");

        // Taken out: what was put in is taken out, in the file that is the index now.
        let undo = patch_for("src/a.rs", &text, "@@ -20,2 +21,2 @@", true).unwrap();
        assert_eq!(
            undo,
            "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -21,2 +21,2 @@\n+x\n-y\n z\n\\ No newline at end of file\n"
        );
        let undo_first = patch_for("src/a.rs", &text, "@@ -3,4 +3,5 @@ fn first()", true).unwrap();
        assert!(undo_first.contains("@@ -3,5 +3,4 @@ fn first()\n keep one\n+old line\n-new line\n-one more\n"), "{undo_first}");

        assert_eq!(patch_for("src/a.rs", &text, "@@ -99,2 +99,2 @@", false), None, "a hunk that is not there");
        assert_eq!(patch_for("src/a.rs", "", "@@ -1 +1 @@", false), None);
    }

    #[test]
    fn a_hunk_that_puts_lines_in_or_takes_them_out_is_placed_by_the_line_before_them() {
        let insertion = "@@ -5,0 +9,2 @@\n+N1\n+N2\n";
        assert_eq!(
            patch_for("f", insertion, "@@ -5,0 +9,2 @@", false).unwrap(),
            "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -5,0 +6,2 @@\n+N1\n+N2\n",
            "the line before is 5, and what is put in is from 6 when nothing before it is"
        );
        assert!(patch_for("f", insertion, "@@ -5,0 +9,2 @@", true).unwrap().contains("@@ -9,2 +8,0 @@\n-N1\n-N2\n"));
        let deletion = "@@ -8,2 +7,0 @@\n-a\n-b\n";
        assert!(patch_for("f", deletion, "@@ -8,2 +7,0 @@", false).unwrap().contains("@@ -8,2 +7,0 @@\n-a\n-b\n"));
        assert!(patch_for("f", deletion, "@@ -8,2 +7,0 @@", true).unwrap().contains("@@ -7,0 +8,2 @@\n+a\n+b\n"));
        // The lines are counted again: a head that says more than there is does not make a patch that does not fit.
        let lying = "@@ -3,9 +3,9 @@\n same\n-old\n+new\n";
        assert!(patch_for("f", lying, "@@ -3,9 +3,9 @@", false).unwrap().contains("@@ -3,2 +3,2 @@\n same\n-old\n+new\n"));
        // A blank line of context that an editor took the space from is context, and the line ends are as they were.
        let crlf = "@@ -1,4 +1,4 @@\r\n one\r\n\r\n \r\n-two\r\n+TWO\r\n";
        let patch = patch_for("f", crlf, "@@ -1,4 +1,4 @@", false).unwrap();
        assert!(patch.ends_with("@@ -1,4 +1,4 @@\n one\r\n \r\n \r\n-two\r\n+TWO\r\n"), "{patch:?}");
        assert!(!patch.contains("\n\n") && !patch.contains("\n\r\n"), "every line has its sign");
    }

    #[test]
    fn the_branches_and_the_log_are_read_from_what_git_says_in_the_format_asked_for() {
        let said = "*\x1frefs/heads/main\x1fmain\x1forigin/main\x1fahead 2, behind 1\x1faaa1\x1f1700000100\x1fthird\x1e\n\
                    \x1frefs/heads/old\x1fold\x1f\x1f\x1fbbb2\x1f1700000050\x1fsecond\x1e\n\
                    \x1frefs/remotes/origin/HEAD\x1forigin\x1f\x1f\x1fccc3\x1f1700000010\x1fx\x1e\n\
                    \x1frefs/remotes/origin/feature\x1forigin/feature\x1f\x1f\x1fddd4\x1f1700000020\x1ffeature work\x1e\n";
        let branches = parse_branches(said);
        assert_eq!(branches.len(), 3, "a remote's HEAD is no branch");
        assert!(branches[0].current && !branches[0].remote);
        assert_eq!((branches[0].name.as_str(), branches[0].upstream.as_deref(), branches[0].ahead, branches[0].behind), ("main", Some("origin/main"), 2, 1));
        assert_eq!((branches[1].name.as_str(), branches[1].upstream.clone(), branches[1].time), ("old", None, 1700000050));
        assert!(branches[2].remote && branches[2].subject == "feature work");
        assert_eq!(branches[2].switch_name(), "feature", "to go to a remote's branch is to go to the name past the remote's");
        assert_eq!(branches[0].switch_name(), "main");
        assert_eq!((track("ahead 3"), track("behind 4"), track("gone"), track("")), ((3, 0), (0, 4), (0, 0), (0, 0)));

        let log = parse_log("h1\x1fh1s\x1fAda\x1f1700000100\x1ffix the thing\x1e\nh2\x1fh2s\x1fBob\x1f1700000000\x1fstart\x1e\n");
        assert_eq!(log.len(), 2);
        assert_eq!((log[0].oid.as_str(), log[0].short.as_str(), log[0].author.as_str(), log[0].time), ("h1", "h1s", "Ada", 1700000100));
        assert_eq!(log[1].subject, "start");
        assert!(parse_log("").is_empty());

        for name in ["main", "feature/x", "v1.2", "ünï"] {
            assert!(branch_name(name), "{name}");
        }
        for name in ["", "-d", "--detach", "a..b", "a b", "a~1", "a^", "a:b", "a?", "a*", "a[", "a\\b", "x@{u}", "dir/", "end.", "a\nb"] {
            assert!(!branch_name(name), "{name:?}");
        }
    }

    #[test]
    fn a_branch_that_is_called_head_at_the_end_of_a_longer_name_is_a_branch_and_only_the_head_that_a_remote_points_with_is_not() {
        let said = "\x1frefs/heads/team/HEAD\x1fteam/HEAD\x1f\x1f\x1faaa1\x1f1700000100\x1fa branch of the project\x1e\n\
                    \x1frefs/remotes/origin/HEAD\x1forigin\x1f\x1f\x1fccc3\x1f1700000010\x1fx\x1e\n\
                    \x1frefs/remotes/origin/team/HEAD\x1forigin/team/HEAD\x1f\x1f\x1fddd4\x1f1700000020\x1fa branch of the remote\x1e\n";
        let branches = parse_branches(said);
        let names: Vec<(&str, bool)> = branches.iter().map(|branch| (branch.name.as_str(), branch.remote)).collect();
        assert_eq!(names, [("team/HEAD", false), ("origin/team/HEAD", true)], "the two that are called HEAD at the end of a name are branches, and the remote's own HEAD is none");
        assert_eq!(branches[1].switch_name(), "team/HEAD", "to go to the remote's branch is to go to the name past the remote's");
    }

    // ---- running a program -------------------------------------------------------

    #[cfg(unix)]
    #[test]
    fn a_program_that_does_not_end_is_ended_with_everything_it_started() {
        let dir = std::env::temp_dir().join(format!("cursio-gitops-run-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let pidfile = dir.join("pid");
        let _ = fs::remove_file(&pidfile);
        let pidfile_text = pidfile.display().to_string();
        let began = Instant::now();
        // The time is long enough for a busy machine to start a shell and let it write its file (it is ended at the end
        // of it, and what it did not do by then it never does); the program would take a minute.
        let ran = run(
            Path::new("/bin/sh"),
            &dir,
            &["-c", "sleep 60 & echo $! > \"$0\"; wait", &pidfile_text],
            &[],
            None,
            Duration::from_secs(4),
        );
        assert_eq!(ran.unwrap_err(), Trouble::Timeout);
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(40), Duration::from_secs(60)), "it was ended in its time and not waited for: {:?}", began.elapsed());
        let pid: i32 = fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
        let gone = (0..60).any(|_| {
            // SAFETY: signal 0 only asks whether there is such a process.
            let alive = unsafe { libc::kill(pid, 0) } == 0;
            if alive {
                std::thread::sleep(Duration::from_millis(50));
            }
            !alive
        });
        assert!(gone, "what the program started is ended with it");
        assert_eq!(trouble(Trouble::Timeout, Duration::from_secs(15), Error::NoGit), Error::Timeout { secs: 15 });
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows: the program starts a copy of itself that waits for a minute, says so in a file, and waits for it; the copy is told from one that has ended by its image
    /// (`stage_windows::runs`), for there is no process to ask by a number that a file could hold.
    #[cfg(windows)]
    #[test]
    fn a_program_that_does_not_end_is_ended_with_everything_it_started_on_windows() {
        let scratch = crate::testkit::scratch::Scratch::new("gitops-run-tree");
        let dir = scratch.create().to_path_buf();
        let probe = crate::testkit::stage_windows::built(&dir, "probe.exe", "gitops-run-probe", RUN_PROBE_SOURCE).expect("a compiler to build the probe with");
        let child = dir.join("child.exe");
        fs::copy(&probe, &child).unwrap();
        let started = dir.join("started");
        let began = Instant::now();
        let ran = run(&probe, &dir, &["tree", &started.display().to_string()], &[], None, Duration::from_secs(8));
        assert_eq!(ran.unwrap_err(), Trouble::Timeout);
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(40), Duration::from_secs(60)), "it was ended in its time and not waited for: {:?}", began.elapsed());
        assert_eq!(fs::read_to_string(&started).unwrap(), "started", "the copy had been started when the program was ended");
        let gone = (0..60).any(|_| {
            let alive = crate::testkit::stage_windows::runs(&child);
            if alive {
                std::thread::sleep(Duration::from_millis(50));
            }
            !alive
        });
        assert!(gone, "what the program started is ended with it");
        assert_eq!(trouble(Trouble::Timeout, Duration::from_secs(15), Error::NoGit), Error::Timeout { secs: 15 });
    }

    // Stays on Unix: a signal ends the program (`kill -KILL $$`), and a Windows program has none to be ended by (`signal_name` there has no name to give).
    #[cfg(unix)]
    #[test]
    fn a_program_that_a_signal_ended_before_it_said_anything_says_which_signal_and_is_not_an_empty_error() {
        let dir = std::env::temp_dir();
        let ended = |script: &str| run(Path::new("/bin/sh"), &dir, &["-c", script], &[], None, Duration::from_secs(30)).unwrap();
        let ran = ended("kill -KILL $$");
        assert_eq!((ran.code, ran.signal), (None, Some(libc::SIGKILL)));
        assert_eq!(ran.said(), "it was ended by signal 9 (SIGKILL) before it said anything");
        assert!(matches!(failure(&ran), Error::Failed { code: None, ref output } if output.contains("signal 9")), "{:?}", failure(&ran));
        // What it said before the signal is what is told.
        let ran = ended("echo partial >&2; kill -TERM $$");
        assert_eq!((ran.signal, ran.said().as_str()), (Some(libc::SIGTERM), "partial"));
        // An end that is no signal's is as it was.
        let ran = ended("exit 3");
        assert_eq!((ran.code, ran.signal, ran.said().as_str()), (Some(3), None, ""));
    }

    #[test]
    fn a_status_that_was_cut_does_not_keep_the_entry_the_cut_was_in() {
        let paths = |status: &Status| status.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>();
        let said = b"# branch.head main\0? a.txt\0? dir/a long name with spaces.txt\0";
        // Whole, it is all there.
        let whole = status_of(said, false);
        assert_eq!((paths(&whole), whole.more), (vec!["a.txt".to_string(), "dir/a long name with spaces.txt".to_string()], 0));
        // Cut in the middle of the last: a path with its end gone is another path, and is not one that a stage would be given.
        let cut = status_of(&said[..said.len() - 16], true);
        assert_eq!((paths(&cut), cut.more), (vec!["a.txt".to_string()], 1), "{cut:?}");
        // Cut where an entry ends: nothing of it is lost, and there is still more.
        let at_end = status_of(&said[..said.len() - "? dir/a long name with spaces.txt\0".len()], true);
        assert_eq!((paths(&at_end), at_end.more), (vec!["a.txt".to_string()], 1));
        // A rename whose origin is the part that is gone has lost it, and is not kept as a file that was not renamed.
        let renamed = b"# branch.head main\0? a.txt\x002 R. N... 100644 100644 100644 1111111 2222222 R100 new name.txt\0";
        let cut = status_of(renamed, true);
        assert_eq!((paths(&cut), cut.more), (vec!["a.txt".to_string()], 1), "{cut:?}");
        // A rename that came whole is kept.
        let whole = status_of(b"2 R. N... 100644 100644 100644 1111111 2222222 R100 new name.txt\0old name.txt\0? z", true);
        assert_eq!(whole.files.len(), 1);
        assert_eq!(whole.files[0].from.as_deref(), Some("old name.txt"));
    }

    #[test]
    fn a_status_of_more_paths_than_are_kept_says_how_many_there_were_in_all() {
        // The line over the list of changes says `3,000 of 20,000 files` from these two numbers (`ship_view::changes_count_words`).
        let said = |count: usize| {
            let mut text = String::from("# branch.head main\0");
            for ix in 0..count {
                text.push_str(&format!("? src/new_{ix:05}.rs\0"));
            }
            text
        };
        for (count, kept, more) in [
            (0, 0, 0),
            (MOST_FILES - 1, MOST_FILES - 1, 0),
            (MOST_FILES, MOST_FILES, 0),
            (MOST_FILES + 1, MOST_FILES, 1),
            (20_000, MOST_FILES, 20_000 - MOST_FILES),
        ] {
            let status = parse_status(said(count).as_bytes());
            assert_eq!((status.files.len(), status.more), (kept, more), "{count} paths");
            assert_eq!(status.files.len() + status.more, count, "the kept and the rest are all that git said");
        }
    }

    #[test]
    fn a_remote_that_begins_with_a_dash_is_a_name_and_not_a_switch_of_git() {
        // The name of a remote is read from the project's own config: after `--` it is a name, whatever it begins with.
        let args = push_args(true, true, "--some-switch=value", "HEAD:refs/heads/main");
        assert_eq!(args, ["push", "--porcelain", "--set-upstream", "--force-with-lease", "--", "--some-switch=value", "HEAD:refs/heads/main"]);
        let at = args.iter().position(|arg| *arg == "--").unwrap();
        assert_eq!(args.len() - at, 3, "only the remote and the refspec come after it");
        assert_eq!(push_args(false, false, "origin", "HEAD:refs/heads/x"), ["push", "--porcelain", "--", "origin", "HEAD:refs/heads/x"]);
    }

    #[cfg(unix)]
    #[test]
    fn what_a_program_says_is_bounded_it_is_not_left_waiting_and_its_words_are_not_a_shell_line() {
        let dir = std::env::temp_dir();
        let ran = run(Path::new("/bin/sh"), &dir, &["-c", "yes | head -c 10000000"], &[], None, Duration::from_secs(30)).unwrap();
        assert!(ran.ok() && ran.cut);
        assert_eq!(ran.stdout.len(), MOST, "the first part is kept and the rest was let go");

        let place = std::env::temp_dir().join(format!("cursio-gitops-argv-{}", std::process::id()));
        fs::create_dir_all(&place).unwrap();
        let ran = run(Path::new("/usr/bin/printf"), &place, &["%s", "a; touch pwned $(touch pwned2)"], &[], None, Duration::from_secs(10)).unwrap();
        assert_eq!(ran.out(), "a; touch pwned $(touch pwned2)");
        assert!(!place.join("pwned").exists() && !place.join("pwned2").exists(), "no shell reads the arguments");
        let _ = fs::remove_dir_all(&place);

        // Standard input is given in full, also when it is more than a pipe holds and the program answers as it reads.
        let big = vec![b'x'; 1 << 20];
        let ran = run(Path::new("/bin/cat"), &dir, &[], &[], Some(&big), Duration::from_secs(30)).unwrap();
        assert_eq!(ran.stdout.len(), big.len());
        let ran = run(Path::new("/bin/sh"), &dir, &["-c", "echo out; echo err >&2; exit 3"], &[], None, Duration::from_secs(10)).unwrap();
        assert_eq!((ran.code, ran.said().as_str()), (Some(3), "out\nerr"));
        let ran = run(Path::new("/bin/sh"), &dir, &["-c", "echo $CURSIO_X $GIT_TERMINAL_PROMPT"], &[("CURSIO_X", "set")], None, Duration::from_secs(10)).unwrap();
        assert_eq!(ran.out().trim(), "set 0", "what the call adds, and that nothing waits for a person");
        assert_eq!(run(Path::new("/no/such/program"), &dir, &[], &[], None, Duration::from_secs(1)).unwrap_err(), Trouble::Missing);
    }

    /// The same on Windows, with the probe in the place of the shell, `yes`, `printf` and `cat`: what it says is kept to `MOST` and the rest is let go, the arguments are not read by
    /// a shell (a Windows shell has `&`, `|`, `^` and `%name%` for what a Unix shell has `;`, `$(...)` for), what is given to it is given in full, and the status is the program's.
    #[cfg(windows)]
    #[test]
    fn what_a_program_says_is_bounded_it_is_not_left_waiting_and_its_words_are_not_a_shell_line_on_windows() {
        let scratch = crate::testkit::scratch::Scratch::new("gitops-run-bounds");
        let dir = scratch.create().to_path_buf();
        let probe = crate::testkit::stage_windows::built(&dir, "probe.exe", "gitops-run-probe", RUN_PROBE_SOURCE).expect("a compiler to build the probe with");
        let ran = run(&probe, &dir, &["flood"], &[], None, Duration::from_secs(60)).unwrap();
        assert!(ran.ok() && ran.cut);
        assert_eq!(ran.stdout.len(), MOST, "the first part is kept and the rest was let go");

        let line = "a & echo pwned > pwned & echo pwned2 > pwned2 | ^ < > %PATH% \"quoted\" a; touch pwned3 $(touch pwned4)";
        let ran = run(&probe, &dir, &["show", line], &[], None, Duration::from_secs(10)).unwrap();
        assert_eq!(ran.out(), line);
        for made in ["pwned", "pwned2", "pwned3", "pwned4"] {
            assert!(!dir.join(made).exists(), "no shell reads the arguments: {made} was made");
        }

        // Standard input is given in full, also when it is more than a pipe holds and the program answers as it reads.
        let big = vec![b'x'; 1 << 20];
        let ran = run(&probe, &dir, &["cat"], &[], Some(&big), Duration::from_secs(30)).unwrap();
        assert_eq!(ran.stdout.len(), big.len());
        let ran = run(&probe, &dir, &["says"], &[], None, Duration::from_secs(10)).unwrap();
        assert_eq!((ran.code, ran.said().replace("\r\n", "\n").as_str()), (Some(3), "out\nerr"));
        let ran = run(&probe, &dir, &["env"], &[("CURSIO_X", "set")], None, Duration::from_secs(10)).unwrap();
        assert_eq!(ran.out().trim(), "set 0", "what the call adds, and that nothing waits for a person");
        assert_eq!(run(&dir.join("no-such-program.exe"), &dir, &[], &[], None, Duration::from_secs(1)).unwrap_err(), Trouble::Missing);
    }

    #[test]
    fn a_folder_that_is_no_repository_or_is_not_there_says_so() {
        let Some(place) = Place::new("norepo") else { return };
        let plain = place.dir.join("plain");
        fs::create_dir_all(&plain).unwrap();
        assert_eq!(status(&plain), Err(Error::NotARepo));
        assert_eq!(status(&place.dir.join("not-here")), Err(Error::NotARepo));
        assert_eq!(stage(&plain, &strings(&["a"])), Err(Error::NotARepo));
        assert_eq!(log(&plain, 5), Err(Error::NotARepo));
    }

    // ---- a real repository -------------------------------------------------------

    #[test]
    fn a_real_repository_says_what_is_staged_what_is_not_and_what_is_new() {
        let Some(place) = Place::new("status") else { return };
        let repo = place.repo("r");
        let before = status(&repo).unwrap();
        assert_eq!((before.branch.name.as_deref(), before.branch.oid.clone(), before.is_clean()), (Some("main"), None, true));
        for name in ["a", "b", "c", "d", "e"] {
            place.write(&repo, &format!("{name}.txt"), &format!("{name}\n"));
        }
        place.write(&repo, ".gitignore", "*.log\n");
        let first = place.save(&repo, "first");
        assert_eq!(status(&repo).unwrap().branch.oid, Some(first.clone()));
        assert!(status(&repo).unwrap().is_clean());

        place.write(&repo, "a.txt", "a changed\n");
        place.write(&repo, "b.txt", "b staged\n");
        place.git(&repo, &["add", "b.txt"]);
        place.write(&repo, "c.txt", "c staged\n");
        place.git(&repo, &["add", "c.txt"]);
        place.write(&repo, "c.txt", "c staged and changed\n");
        fs::remove_file(repo.join("d.txt")).unwrap();
        place.git(&repo, &["mv", "e.txt", "e renamed.txt"]);
        place.write(&repo, "new.txt", "new\n");
        place.git(&repo, &["add", "new.txt"]);
        place.write(&repo, "fresh file.txt", "fresh\n");
        place.write(&repo, "folder/inside.txt", "x\n");
        place.write(&repo, "noise.log", "ignored\n");
        let index = fs::metadata(repo.join(".git/index")).unwrap().modified().unwrap();
        let found = status(&repo).unwrap();
        assert_eq!(fs::metadata(repo.join(".git/index")).unwrap().modified().unwrap(), index, "looking leaves the index alone");
        assert!(!repo.join(".git/index.lock").exists());
        let paths: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["a.txt", "b.txt", "c.txt", "d.txt", "e renamed.txt", "folder/", "fresh file.txt", "new.txt"]);
        assert_eq!((file(&found, "a.txt").index, file(&found, "a.txt").worktree), (None, Some(Kind::Modified)));
        assert_eq!((file(&found, "b.txt").index, file(&found, "b.txt").worktree), (Some(Kind::Modified), None));
        assert_eq!((file(&found, "c.txt").index, file(&found, "c.txt").worktree), (Some(Kind::Modified), Some(Kind::Modified)));
        assert_eq!(file(&found, "d.txt").worktree, Some(Kind::Deleted));
        assert_eq!((file(&found, "e renamed.txt").index, file(&found, "e renamed.txt").from.as_deref()), (Some(Kind::Renamed), Some("e.txt")));
        assert_eq!(file(&found, "new.txt").index, Some(Kind::Added));
        assert!(file(&found, "fresh file.txt").untracked && file(&found, "folder/").untracked);

        // A merge that is not settled: both sides changed one file.
        place.git(&repo, &["add", "-A"]);
        place.git(&repo, &["commit", "-q", "-m", "second"]);
        place.git(&repo, &["checkout", "-q", "-b", "side"]);
        place.write(&repo, "a.txt", "side\n");
        place.save(&repo, "side");
        place.git(&repo, &["checkout", "-q", "main"]);
        place.write(&repo, "a.txt", "main\n");
        place.save(&repo, "main");
        assert!(!place.raw(&repo, &["merge", "side"]).status.success());
        let merging = status(&repo).unwrap();
        assert_eq!(file(&merging, "a.txt").conflict, Some(Conflict::BothModified));
        assert_eq!(merging.conflicted().count(), 1);
        assert_eq!(commit(&repo, "settle", false), Err(Error::Conflicts), "a commit with files in conflict is refused in words");
        place.git(&repo, &["merge", "--abort"]);

        place.git(&repo, &["checkout", "-q", "--detach", "HEAD"]);
        assert!(status(&repo).unwrap().branch.detached());
        assert_eq!(push(&repo, true), Err(Error::Detached));
        assert_eq!(pull_ff_only(&repo), Err(Error::Detached));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_is_left_out_of_a_stage_and_the_rest_is_staged() {
        let Some(place) = Place::new("stage_unreadable") else { return };
        let repo = place.repo("r");
        place.write(&repo, "a.txt", "a\n");
        place.save(&repo, "base");
        place.write(&repo, "a.txt", "changed\n");
        place.write(&repo, "new.txt", "n\n");
        place.write(&repo, "secret.txt", "s\n");
        place.write(&repo, "dir/other.txt", "o\n");
        place.write(&repo, "closed/inside.txt", "c\n");
        fs::set_permissions(repo.join("secret.txt"), fs::Permissions::from_mode(0o000)).unwrap();
        // A program that runs as the owner of everything reads what is shut: there is nothing to leave out.
        if fs::read(repo.join("secret.txt")).is_ok() {
            fs::set_permissions(repo.join("secret.txt"), fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        // A folder that is shut to this person makes git warn as well, in a line of its own among the lines of the file it could not read.
        fs::set_permissions(repo.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();
        let error = stage_all(&repo).expect_err("one file could not be read");
        assert_eq!(error, Error::Unreadable { paths: vec!["secret.txt".to_string()] });
        assert_eq!(error.to_string(), "secret.txt cannot be read, so it was left out; everything else is staged");
        let after = status(&repo).unwrap();
        assert_eq!(file(&after, "a.txt").index, Some(Kind::Modified), "{:?}", after.files);
        assert_eq!(file(&after, "new.txt").index, Some(Kind::Added));
        assert_eq!(file(&after, "dir/other.txt").index, Some(Kind::Added));
        assert!(file(&after, "secret.txt").untracked, "the one that could not be read is still new");
        // The same for a stage of named files, and the count of two is said as a count.
        place.write(&repo, "secret2.txt", "s\n");
        fs::set_permissions(repo.join("secret2.txt"), fs::Permissions::from_mode(0o000)).unwrap();
        let named = stage(&repo, &strings(&["secret.txt", "secret2.txt", "a.txt"])).expect_err("two could not be read");
        assert_eq!(named, Error::Unreadable { paths: vec!["secret.txt".to_string(), "secret2.txt".to_string()] });
        assert_eq!(named.to_string(), "2 files cannot be read, so they were left out; everything else is staged");
        // Anything else that git says is not this: the lines of a lock that is there are told as the lock.
        assert_eq!(unreadable_files("error: open(\"x\"): Permission denied\nerror: unable to index file 'x'\nfatal: adding files failed"), None);
        assert_eq!(unreadable_files("error: unable to index file 'y'"), None, "a file that was not said to be unreadable");
        let warned = "warning: could not open directory 'closed/': Permission denied\nerror: open(\"x\"): Permission denied\nerror: unable to index file 'x'\n";
        assert_eq!(unreadable_files(warned), Some(vec!["x".to_string()]), "the warning of a shut folder is not a failure of the files that were read");
        assert_eq!(unreadable_files("warning: could not open directory 'closed/': Permission denied\n"), None, "and it names no file that was left out");
        for name in ["secret.txt", "secret2.txt"] {
            fs::set_permissions(repo.join(name), fs::Permissions::from_mode(0o644)).unwrap();
        }
        fs::set_permissions(repo.join("closed"), fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn stage_and_unstage_name_exactly_what_is_asked_and_nothing_a_pattern_could_catch() {
        let Some(place) = Place::new("stage") else { return };
        let repo = place.repo("r");
        // Before the first commit there is nothing to take a file back to, and a file is unstaged all the same.
        place.write(&repo, "one.txt", "1\n");
        stage(&repo, &strings(&["one.txt"])).unwrap();
        assert_eq!(file(&status(&repo).unwrap(), "one.txt").index, Some(Kind::Added));
        unstage(&repo, &strings(&["one.txt"])).unwrap();
        assert!(file(&status(&repo).unwrap(), "one.txt").untracked);

        place.write(&repo, "a b.txt", "x\n");
        place.write(&repo, "gone.txt", "g\n");
        place.write(&repo, "dir/inner.txt", "i\n");
        #[cfg(unix)]
        place.write(&repo, "*.txt", "star\n");
        // A name on Windows cannot hold a `*`: the file is called `[o]ther.txt`, which a pattern reads as `other.txt`, a file that is there too and is not to go with it.
        #[cfg(windows)]
        place.write(&repo, "[o]ther.txt", "star\n");
        place.write(&repo, "-dash.txt", "dash\n");
        let moving: String = (1..=10).map(|n| format!("line {n} of the file that is moved\n")).collect();
        place.write(&repo, "mv.txt", &moving);
        place.save(&repo, "base");
        place.write(&repo, "a b.txt", "y\n");
        fs::remove_file(repo.join("gone.txt")).unwrap();
        place.write(&repo, "dir/inner.txt", "changed\n");
        place.write(&repo, "dir/new.txt", "n\n");
        place.write(&repo, "other.txt", "o\n");

        stage(&repo, &strings(&["a b.txt", "gone.txt", "dir/"])).unwrap();
        let staged = status(&repo).unwrap();
        assert_eq!(file(&staged, "a b.txt").index, Some(Kind::Modified), "a name with a space");
        assert_eq!(file(&staged, "gone.txt").index, Some(Kind::Deleted), "a file that was deleted is staged as deleted");
        assert_eq!(file(&staged, "dir/inner.txt").index, Some(Kind::Modified), "a folder is what is in it");
        assert_eq!(file(&staged, "dir/new.txt").index, Some(Kind::Added));
        assert!(file(&staged, "other.txt").untracked, "nothing else is staged");

        unstage(&repo, &strings(&["gone.txt", "dir/"])).unwrap();
        let unstaged = status(&repo).unwrap();
        assert_eq!(file(&unstaged, "gone.txt").worktree, Some(Kind::Deleted), "the file is as it was");
        assert!(unstaged.staged().map(|file| file.path.as_str()).eq(["a b.txt"]));
        assert_eq!(fs::read_to_string(repo.join("dir/inner.txt")).unwrap(), "changed\n");

        // A path is a name and not a pattern: `*.txt` is the file called that, not every text file.
        #[cfg(unix)]
        place.write(&repo, "*.txt", "star changed\n");
        #[cfg(unix)]
        stage(&repo, &strings(&["*.txt"])).unwrap();
        #[cfg(unix)]
        let literal = status(&repo).unwrap();
        #[cfg(unix)]
        assert!(literal.staged().map(|file| file.path.as_str()).eq(["*.txt", "a b.txt"]), "{:?}", literal.files);
        #[cfg(windows)]
        place.write(&repo, "[o]ther.txt", "star changed\n");
        #[cfg(windows)]
        stage(&repo, &strings(&["[o]ther.txt"])).unwrap();
        #[cfg(windows)]
        let literal = status(&repo).unwrap();
        #[cfg(windows)]
        assert!(literal.staged().map(|file| file.path.as_str()).eq(["[o]ther.txt", "a b.txt"]), "{:?}", literal.files);
        // A path that begins with a dash is refused, and with `./` it is named.
        assert!(matches!(stage(&repo, &strings(&["-dash.txt"])), Err(Error::BadPath { .. })));
        place.write(&repo, "-dash.txt", "dash changed\n");
        stage(&repo, &strings(&["./-dash.txt"])).unwrap();
        assert_eq!(file(&status(&repo).unwrap(), "-dash.txt").index, Some(Kind::Modified));
        // What is outside the project, and what is nothing, is refused before git is asked.
        #[cfg(unix)]
        for bad in ["../x", "/etc/hosts", "a/../../x", ""] {
            assert!(matches!(stage(&repo, &strings(&[bad])), Err(Error::BadPath { .. })), "{bad:?}");
            assert!(matches!(unstage(&repo, &strings(&[bad])), Err(Error::BadPath { .. })), "{bad:?}");
        }
        // On Windows the ways out are also a disk (`C:\x`, `C:x`), a share, a path from the root of the disk, and a backslash that goes up.
        #[cfg(windows)]
        for bad in ["../x", "/etc/hosts", "C:\\x", "C:x", "\\\\server\\share\\x", "\\x", "a\\..\\..\\x", "a/../../x", ""] {
            assert!(matches!(stage(&repo, &strings(&[bad])), Err(Error::BadPath { .. })), "{bad:?}");
            assert!(matches!(unstage(&repo, &strings(&[bad])), Err(Error::BadPath { .. })), "{bad:?}");
        }
        assert_eq!(stage(&repo, &[]), Ok(()), "no paths is nothing to do");
        // Git's own refusal comes back in its words: a file that is not there.
        assert!(matches!(stage(&repo, &strings(&["missing.txt"])), Err(Error::Failed { .. })));
        // From a folder inside the project the paths are still from the root.
        let inside = repo.join("dir");
        place.write(&repo, "top.txt", "t\n");
        stage(&inside, &strings(&["top.txt"])).unwrap();
        assert!(file(&status(&inside).unwrap(), "top.txt").index.is_some());

        stage_all(&repo).unwrap();
        assert_eq!(status(&repo).unwrap().unstaged().count(), 0);
        unstage_all(&repo).unwrap();
        assert_eq!(status(&repo).unwrap().staged().count(), 0);
        // A renamed file is taken out of the next commit by both its names.
        place.git(&repo, &["mv", "mv.txt", "mv moved.txt"]);
        assert!(status(&repo).unwrap().files.iter().any(|file| file.from.as_deref() == Some("mv.txt")));
        unstage(&repo, &status(&repo).unwrap().files.iter().flat_map(File::paths).collect::<Vec<_>>()).unwrap();
        assert_eq!(status(&repo).unwrap().staged().count(), 0);
        // One that was edited as well is staged, and its edit thrown away, by where it is now: the name it left is in
        // neither the folder nor the index.
        place.git(&repo, &["checkout", "--", "mv.txt"]);
        fs::remove_file(repo.join("mv moved.txt")).unwrap();
        place.git(&repo, &["mv", "mv.txt", "mv moved.txt"]);
        place.write(&repo, "mv moved.txt", &format!("{moving}edited\n"));
        let moved = file(&status(&repo).unwrap(), "mv moved.txt").clone();
        assert_eq!((moved.index, moved.worktree, moved.from.as_deref()), (Some(Kind::Renamed), Some(Kind::Modified), Some("mv.txt")));
        assert_eq!(moved.here(), ["mv moved.txt"]);
        stage(&repo, &moved.here()).unwrap();
        let after = status(&repo).unwrap();
        assert_eq!((file(&after, "mv moved.txt").index, file(&after, "mv moved.txt").worktree), (Some(Kind::Renamed), None));
        assert!(place.git(&repo, &["diff", "--cached", "-M"]).contains("+edited"));
        place.write(&repo, "mv moved.txt", &format!("{moving}edited\nmore\n"));
        discard(&repo, &moved.here(), true).unwrap();
        assert_eq!(fs::read_to_string(repo.join("mv moved.txt")).unwrap(), format!("{moving}edited\n"), "back to what is staged");
        unstage(&repo, &moved.paths()).unwrap();
        assert_eq!(status(&repo).unwrap().staged().count(), 0);
    }

    /// The text of a file with a hunk of each kind: `a b c d` over and over, so that what a hunk is next to is the same
    /// everywhere and only where it is tells it apart.
    fn periodic() -> String {
        "a\nb\nc\nd\n".repeat(10)
    }

    fn changed() -> String {
        let mut lines: Vec<String> = periodic().lines().map(str::to_string).collect();
        lines[5] = "B".to_string();
        lines.splice(21..21, ["N1".to_string(), "N2".to_string()]);
        // Two lines taken out, further down (the numbers of the lines have moved by the two put in).
        lines.drain(38..40);
        lines.join("\n") + "\n"
    }

    /// The head of the hunk that is of a kind: a line that is changed, one that is put in, or lines that are taken out.
    fn head_of(hunks: &[diff::Hunk], kind: &str) -> String {
        let has = |hunk: &diff::Hunk, side: diff::Side, text: Option<&str>| {
            hunk.lines.iter().any(|line| line.side == side && text.is_none_or(|text| line.text == text))
        };
        hunks
            .iter()
            .find(|hunk| match kind {
                "changed" => has(hunk, diff::Side::Added, Some("B")),
                "inserted" => has(hunk, diff::Side::Added, Some("N1")),
                _ => has(hunk, diff::Side::Removed, None) && !has(hunk, diff::Side::Added, None),
            })
            .unwrap_or_else(|| panic!("no {kind} hunk in {hunks:?}"))
            .head
            .clone()
    }

    #[test]
    fn hunks_are_staged_one_at_a_time_in_any_order_to_the_same_whole_and_taken_out_again() {
        let Some(place) = Place::new("hunks") else { return };
        let repo = place.repo("r");
        place.write(&repo, "p.txt", &periodic());
        place.save(&repo, "base");
        place.write(&repo, "p.txt", &changed());
        let whole = place.git(&repo, &["diff", "--no-color", "--unified=3"]);
        let hunks = hunks(&repo, "p.txt", Scope::Unstaged).unwrap();
        assert_eq!(hunks.len(), 3, "{whole}");

        // Every hunk, in an order that is not the order of the file, each looked up again after the one before it.
        for kind in ["deleted", "inserted", "changed"] {
            let heads = hunks_of(&repo, Scope::Unstaged);
            stage_hunk(&repo, "p.txt", &head_of(&heads, kind)).unwrap();
            let cached = place.git(&repo, &["diff", "--cached", "--numstat"]);
            assert!(!cached.is_empty(), "{kind}");
        }
        assert_eq!(place.git(&repo, &["diff", "--no-color", "--cached", "--unified=3"]), whole, "all of it, and exactly as it was");
        assert_eq!(place.git(&repo, &["diff", "--no-color"]), "", "nothing is left that is not staged");

        for kind in ["changed", "deleted", "inserted"] {
            let heads = hunks_of(&repo, Scope::Staged);
            unstage_hunk(&repo, "p.txt", &head_of(&heads, kind)).unwrap();
        }
        assert_eq!(place.git(&repo, &["diff", "--cached"]), "", "all taken out");
        assert_eq!(place.git(&repo, &["diff", "--no-color", "--unified=3"]), whole, "and the file is as it was changed");
        assert_eq!(fs::read_to_string(repo.join("p.txt")).unwrap(), changed(), "the file itself was never touched");

        // One alone is only that one.
        let heads = hunks_of(&repo, Scope::Unstaged);
        stage_hunk(&repo, "p.txt", &head_of(&heads, "deleted")).unwrap();
        assert_eq!(place.git(&repo, &["diff", "--cached", "--numstat"]), "0\t2\tp.txt");
        // A hunk that is not there (the file has changed since it was looked at) is not guessed.
        assert_eq!(stage_hunk(&repo, "p.txt", "@@ -1,1 +1,1 @@"), Err(Error::Stale));
        assert_eq!(stage_hunk(&repo, "p.txt", &head_of(&heads, "deleted")), Err(Error::Stale), "it is staged already");
        assert_eq!(unstage_hunk(&repo, "p.txt", &head_of(&heads, "changed")), Err(Error::Stale), "and this was never staged");
        assert!(matches!(stage_hunk(&repo, "../p.txt", "@@ -1 +1 @@"), Err(Error::BadPath { .. })));
        assert!(matches!(stage_hunk(&repo, "dir/", "@@ -1 +1 @@"), Err(Error::BadPath { .. })));
        assert!(matches!(stage_hunk(&repo, "we\"ird.txt", "@@ -1 +1 @@"), Err(Error::BadPath { .. })));
    }

    fn hunks_of(repo: &Path, scope: Scope) -> Vec<diff::Hunk> {
        hunks(repo, "p.txt", scope).unwrap()
    }

    #[test]
    fn a_hunk_of_a_file_with_carriage_returns_and_a_name_with_a_space_is_staged_as_it_is() {
        let Some(place) = Place::new("crlf") else { return };
        let repo = place.repo("r");
        let lines: Vec<String> = (1..=14).map(|number| format!("line {number}")).collect();
        let crlf = |lines: &[String]| lines.iter().map(|line| format!("{line}\r\n")).collect::<String>();
        place.write(&repo, "with space.txt", &crlf(&lines));
        place.save(&repo, "base");
        let mut edited = lines.clone();
        edited[1] = "LINE 2".to_string();
        edited[10] = "LINE 11".to_string();
        place.write(&repo, "with space.txt", &crlf(&edited));
        let heads = hunks(&repo, "with space.txt", Scope::Unstaged).unwrap();
        assert_eq!(heads.len(), 2);
        assert_eq!(heads[1].lines.iter().find(|line| line.side == diff::Side::Added).unwrap().text, "LINE 11", "read without its carriage return");
        stage_hunk(&repo, "with space.txt", &heads[1].head).unwrap();
        let mut once = lines.clone();
        once[10] = "LINE 11".to_string();
        let blob = place.raw(&repo, &["show", ":with space.txt"]).stdout;
        assert_eq!(String::from_utf8(blob).unwrap(), crlf(&once), "line 11 is changed in the index, with its line ends as they were");
        assert_eq!(place.git(&repo, &["diff", "--cached", "--numstat"]), "1\t1\twith space.txt");
        unstage_hunk(&repo, "with space.txt", &heads_after(&repo)).unwrap();
        assert_eq!(place.git(&repo, &["diff", "--cached", "--numstat"]), "");
    }

    fn heads_after(repo: &Path) -> String {
        hunks(repo, "with space.txt", Scope::Staged).unwrap().remove(0).head
    }

    #[test]
    fn the_variables_that_name_another_repository_are_taken_from_a_command() {
        let mut command = Command::new("git");
        command.env("GIT_DIR", "/elsewhere/.git").env("GIT_INDEX_FILE", "/elsewhere/index").env("HOME", "/home/me");
        forget_repository(&mut command);
        let told: Vec<(String, bool)> =
            command.get_envs().map(|(key, value)| (key.to_string_lossy().into_owned(), value.is_some())).collect();
        assert!(told.contains(&("GIT_DIR".to_string(), false)) && told.contains(&("GIT_INDEX_FILE".to_string(), false)), "{told:?}");
        assert!(told.contains(&("GIT_WORK_TREE".to_string(), false)), "the ones that were never set are taken as well: {told:?}");
        assert!(told.contains(&("HOME".to_string(), true)), "and only those: {told:?}");
    }

    #[test]
    fn a_project_is_read_from_its_own_folder_when_the_environment_names_another_repository() {
        let Some(place) = Place::new("stray-git-dir") else { return };
        let (mine, other) = (place.repo("mine"), place.repo("other"));
        place.write(&mine, "a.txt", "a\n");
        place.save(&mine, "base");
        place.write(&other, "z.txt", "z\n");
        place.save(&other, "base");
        place.write(&mine, "a.txt", "a edited\n");
        // The shell that started this program keeps the other repository in `GIT_DIR` and `GIT_WORK_TREE`.
        ENV.with(|env| {
            let mut env = env.borrow_mut();
            env.push(("GIT_DIR".to_string(), Some(other.join(".git").display().to_string())));
            env.push(("GIT_WORK_TREE".to_string(), Some(other.display().to_string())));
        });
        let seen = status(&mine);
        ENV.with(|env| {
            let mut env = env.borrow_mut();
            let kept = env.len() - 2;
            env.truncate(kept);
        });
        let seen = seen.unwrap();
        assert!(seen.files.len() == 1 && seen.files[0].path == "a.txt", "the project's own change, and not the other's clean tree: {:?}", seen.files);
    }

    #[test]
    fn discard_needs_a_yes_and_throws_away_only_what_is_not_staged() {
        let Some(place) = Place::new("discard") else { return };
        let repo = place.repo("r");
        place.write(&repo, "a.txt", "a\n");
        place.write(&repo, "b.txt", "b\n");
        place.write(&repo, "c.txt", "c\n");
        place.write(&repo, ".gitignore", "*.log\n");
        place.save(&repo, "base");
        place.write(&repo, "a.txt", "a edited\n");
        place.write(&repo, "b.txt", "b staged\n");
        place.git(&repo, &["add", "b.txt"]);
        place.write(&repo, "b.txt", "b staged and edited\n");
        fs::remove_file(repo.join("c.txt")).unwrap();
        place.write(&repo, "new.txt", "new\n");
        place.write(&repo, "newdir/deep/x.txt", "x\n");
        place.write(&repo, "keep.log", "ignored\n");

        let all = strings(&["a.txt", "b.txt", "c.txt", "new.txt", "newdir/"]);
        assert_eq!(discard(&repo, &all, false), Err(Error::NotConfirmed));
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a edited\n", "nothing was done without the yes");
        assert!(repo.join("new.txt").exists());

        assert_eq!(discard(&repo, &strings(&["nothing-changed.txt"]), true), Err(Error::NoChange { path: "nothing-changed.txt".into() }));
        assert!(matches!(discard(&repo, &strings(&["../x"]), true), Err(Error::BadPath { .. })));
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a edited\n", "a path that is refused stops it all");
        discard(&repo, &all, true).unwrap();
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a\n", "a changed file is as it was");
        assert_eq!(fs::read_to_string(repo.join("b.txt")).unwrap(), "b staged\n", "as it is staged, which is kept");
        assert_eq!(fs::read_to_string(repo.join("c.txt")).unwrap(), "c\n", "a file that was deleted is back");
        assert!(!repo.join("new.txt").exists() && !repo.join("newdir").exists(), "what git does not know is deleted");
        assert!(repo.join("keep.log").exists(), "what the ignore files leave out is not touched");
        let left = status(&repo).unwrap();
        assert!(left.files.len() == 1 && left.files[0].path == "b.txt" && left.files[0].worktree.is_none());

        // A file in conflict is not touched.
        place.git(&repo, &["add", "-A"]);
        place.git(&repo, &["commit", "-q", "-m", "second"]);
        place.git(&repo, &["checkout", "-q", "-b", "side"]);
        place.write(&repo, "a.txt", "side\n");
        place.save(&repo, "side");
        place.git(&repo, &["checkout", "-q", "main"]);
        place.write(&repo, "a.txt", "main\n");
        place.save(&repo, "main");
        let _ = place.raw(&repo, &["merge", "side"]);
        assert_eq!(discard(&repo, &strings(&["a.txt"]), true), Err(Error::Conflicts));
        assert!(fs::read_to_string(repo.join("a.txt")).unwrap().contains("<<<<<<<"));
    }

    #[test]
    fn a_commit_runs_the_hooks_says_who_it_is_by_and_never_goes_round_what_stops_it() {
        let Some(place) = Place::new("commit") else { return };
        let repo = place.repo("r");
        place.write(&repo, "a.txt", "a\n");
        assert_eq!(commit(&repo, "  \n ", false), Err(Error::EmptyMessage));
        assert_eq!(commit(&repo, "first", false), Err(Error::NothingStaged), "nothing is staged: the first commit has no files");
        stage(&repo, &strings(&["a.txt"])).unwrap();

        // Without a name and an email in the git config there is no commit, and the error says what to run. What git would
        // guess from the user name and the host name is not taken.
        place.identify(false);
        let error = commit(&repo, "no one", false).unwrap_err();
        assert_eq!(error, Error::NoIdentity);
        assert!(error.to_string().contains("git config --global user.name"));
        assert!(head_oid(&repo).is_err(), "no commit was made");
        place.identify(true);

        // A hook of the person's that says no stops it, with what it said, and nothing goes round it.
        let marker = place.dir.join("marker");
        #[cfg(unix)]
        place.hook("pre-commit", &format!("echo ran >> {}\necho 'lint failed: trailing space' >&2\nexit 1", marker.display()));
        // The shell that git brings on a Windows reads a backslash as the start of an escape: the hook names the marker with slashes.
        #[cfg(windows)]
        place.hook("pre-commit", &format!("echo ran >> {}\necho 'lint failed: trailing space' >&2\nexit 1", slashed(&marker)));
        let stopped = commit(&repo, "stopped", false).unwrap_err();
        assert!(matches!(&stopped, Error::Hook { output } if output.contains("lint failed: trailing space")), "{stopped:?}");
        assert!(stopped.to_string().contains("lint failed"));
        assert_eq!(fs::read_to_string(&marker).unwrap(), "ran\n", "the hook ran, once");
        assert!(head_oid(&repo).is_err(), "and no commit was made");
        // The commit-msg hook has the message.
        fs::remove_file(place.dir.join("hooks/pre-commit")).unwrap();
        place.hook("commit-msg", "grep -q WIP \"$1\" && { echo 'no WIP commits' >&2; exit 1; }\nexit 0");
        assert!(matches!(commit(&repo, "WIP things", false), Err(Error::Hook { output }) if output.contains("no WIP commits")));
        fs::remove_file(place.dir.join("hooks/commit-msg")).unwrap();

        // A hook that passes runs, and the commit is made, with the name that the config has.
        #[cfg(unix)]
        place.hook("pre-commit", &format!("echo passed >> {}", marker.display()));
        #[cfg(windows)]
        place.hook("pre-commit", &format!("echo passed >> {}", slashed(&marker)));
        let first = commit(&repo, "  # first\n\nthe body\nof it  \n", false).unwrap();
        assert_eq!(first, place.git(&repo, &["rev-parse", "HEAD"]));
        assert!(fs::read_to_string(&marker).unwrap().ends_with("passed\n"));
        assert_eq!(head_message(&repo).unwrap(), "# first\n\nthe body\nof it", "a first line that begins with # is kept, as are the paragraphs");
        assert_eq!(place.git(&repo, &["log", "-1", "--format=%an <%ae>"]), "Test Person <test@example.com>");
        assert_eq!(head_oid(&repo).unwrap(), first);

        // Amended: the same place in the history, another commit.
        place.write(&repo, "b.txt", "b\n");
        stage(&repo, &strings(&["b.txt"])).unwrap();
        let amended = commit(&repo, "first, with b", true).unwrap();
        assert_ne!(amended, first);
        assert_eq!(place.git(&repo, &["rev-list", "--count", "HEAD"]), "1", "it replaced the commit and did not add one");
        assert_eq!(place.git(&repo, &["show", "--stat", "--format=%s", "HEAD"]).lines().next(), Some("first, with b"));
        assert!(place.git(&repo, &["show", "--stat", "HEAD"]).contains("b.txt"));
        assert_eq!(commit(&repo, "again", false), Err(Error::NothingStaged));
        let messages: Vec<String> = log(&repo, 10).unwrap().into_iter().map(|commit| commit.subject).collect();
        assert_eq!(messages, ["first, with b"]);
    }

    #[test]
    fn a_branch_is_pushed_to_where_it_follows_never_forced_and_pulled_only_forward() {
        // MENDED to the new fact (the choice b5873): a branch is sent under its OWN name, so "to where it follows" holds here only because the branch and what it follows are both `main`.
        // The branch that follows another name is read in `push_name_tests`.
        let Some(place) = Place::new("remote") else { return };
        let remote = place.bare("remote.git");
        // Not a clone: a clone of an empty repository already follows the branch that it is yet to make.
        let ann = place.repo("ann");
        place.git(&ann, &["remote", "add", "origin", &remote.display().to_string()]);
        place.write(&ann, "a.txt", "one\n");
        place.save(&ann, "one");

        // A branch that follows nothing is not pushed unless it is asked to follow.
        assert_eq!(push(&ann, false), Err(Error::NoUpstream));
        assert_eq!(pull_ff_only(&ann), Err(Error::NoUpstream));
        assert_eq!(push_force_with_lease(&ann), Err(Error::NoUpstream), "there is nothing to hold a lease on");
        let pushed = push(&ann, true).unwrap();
        assert_eq!((pushed.remote.as_str(), pushed.branch.as_str(), pushed.up_to_date), ("origin", "main", false));
        let branch = status(&ann).unwrap().branch;
        assert_eq!((branch.upstream.as_deref(), branch.ahead, branch.behind), (Some("origin/main"), 0, 0));
        assert_eq!(place.git(&remote, &["rev-parse", "main"]), place.git(&ann, &["rev-parse", "HEAD"]));
        assert!(push(&ann, false).unwrap().up_to_date, "nothing new is told so");
        assert!(pull_ff_only(&ann).unwrap().up_to_date);

        let bob = place.clone_of(&remote, "bob");
        let carl = place.clone_of(&remote, "carl");
        place.write(&ann, "a.txt", "one\ntwo\n");
        place.save(&ann, "two");
        assert_eq!(status(&ann).unwrap().branch.ahead, 1);
        let sent = push(&ann, false).unwrap();
        assert!(!sent.up_to_date && sent.output.contains("main"), "{sent:?}");
        assert_eq!(status(&ann).unwrap().branch.ahead, 0);

        // Bob has a commit of his own and has not seen Ann's: refused, whichever way, and nothing is forced.
        place.write(&bob, "b.txt", "bob\n");
        place.save(&bob, "bob");
        assert!(matches!(push(&bob, false), Err(Error::Rejected { .. })));
        assert!(matches!(push_force_with_lease(&bob), Err(Error::Rejected { .. })), "the lease is of what he has seen of the remote");
        assert_eq!(place.git(&remote, &["rev-parse", "main"]), place.git(&ann, &["rev-parse", "HEAD"]), "the remote is as Ann left it");
        // And he cannot pull it forward: each has moved.
        let error = pull_ff_only(&bob).unwrap_err();
        assert!(matches!(&error, Error::NotFastForward { .. }), "{error:?}");
        assert!(error.to_string().contains("merge or rebase"));
        // Now he has seen it. A lease on what he has seen is a lease on what is there: he may put his over it, on purpose.
        let forced = push_force_with_lease(&bob).unwrap();
        assert!(!forced.up_to_date);
        assert_eq!(place.git(&remote, &["rev-parse", "main"]), place.git(&bob, &["rev-parse", "HEAD"]));
        assert!(place.git(&remote, &["log", "--format=%s", "main"]).lines().eq(["bob", "one"]), "Ann's second commit is what he put his over");

        // Carl is behind and has nothing of his own: he is brought forward, and what is not committed stays.
        assert!(pull_ff_only(&carl).unwrap().output.contains("Fast-forward") || pull_ff_only(&carl).unwrap().up_to_date);
        assert_eq!(fs::read_to_string(carl.join("b.txt")).unwrap(), "bob\n");
        place.write(&carl, "local.txt", "mine\n");
        place.write(&bob, "a.txt", "one\nbob again\n");
        place.save(&bob, "bob again");
        push(&bob, false).unwrap();
        assert!(pull_ff_only(&carl).is_ok(), "an untracked file that is not in the way is no matter");
        assert_eq!(fs::read_to_string(carl.join("local.txt")).unwrap(), "mine\n");
        // What is changed and in the way is not overwritten.
        place.write(&carl, "a.txt", "one\nlocal edit\n");
        place.write(&bob, "a.txt", "one\nbob again\nand more\n");
        place.save(&bob, "bob more");
        push(&bob, false).unwrap();
        assert!(matches!(pull_ff_only(&carl), Err(Error::Dirty { .. })));
        assert_eq!(fs::read_to_string(carl.join("a.txt")).unwrap(), "one\nlocal edit\n");
    }

    #[test]
    fn a_remote_that_is_not_there_or_not_named_is_told_and_no_prompt_waits_for_a_person() {
        let Some(place) = Place::new("noremote") else { return };
        let repo = place.repo("r");
        place.write(&repo, "a.txt", "a\n");
        place.save(&repo, "one");
        assert_eq!(push(&repo, true), Err(Error::NoRemote));
        place.git(&repo, &["remote", "add", "up", &place.dir.join("one.git").display().to_string()]);
        place.git(&repo, &["remote", "add", "down", &place.dir.join("two.git").display().to_string()]);
        assert_eq!(push(&repo, true), Err(Error::NoRemote), "two remotes and neither is origin: it does not choose");
        place.git(&repo, &["remote", "rename", "up", "origin"]);
        // `origin` is not there as a repository: git says so, in its words.
        let error = push(&repo, true).unwrap_err();
        assert!(matches!(error, Error::Failed { .. }), "{error:?}");
        assert!(error.output().is_some());
    }

    #[test]
    fn a_branch_is_switched_to_with_what_it_can_carry_and_not_with_what_it_cannot() {
        let Some(place) = Place::new("switch") else { return };
        let remote = place.bare("remote.git");
        let repo = place.clone_of(&remote, "r");
        place.write(&repo, "a.txt", "main\n");
        place.write(&repo, "b.txt", "b\n");
        place.save(&repo, "base");
        push(&repo, true).unwrap();
        place.git(&repo, &["checkout", "-q", "-b", "side"]);
        place.write(&repo, "a.txt", "side\n");
        place.save(&repo, "side");
        place.git(&repo, &["checkout", "-q", "main"]);

        // What is changed and is not in the way goes with it.
        place.write(&repo, "b.txt", "b edited\n");
        switch(&repo, "side").unwrap();
        let status_now = status(&repo).unwrap();
        assert_eq!(status_now.branch.name.as_deref(), Some("side"));
        assert_eq!(file(&status_now, "b.txt").worktree, Some(Kind::Modified), "carried");
        place.git(&repo, &["checkout", "-q", "--", "b.txt"]);
        switch(&repo, "main").unwrap();

        // What would be overwritten stops it, in words, and is not touched.
        place.write(&repo, "a.txt", "edited on main\n");
        let refused = switch(&repo, "side").unwrap_err();
        assert!(matches!(&refused, Error::Dirty { output } if output.contains("a.txt")), "{refused:?}");
        assert_eq!(status(&repo).unwrap().branch.name.as_deref(), Some("main"));
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "edited on main\n", "nothing was thrown away");
        place.git(&repo, &["checkout", "-q", "--", "a.txt"]);

        assert!(matches!(switch(&repo, "--detach"), Err(Error::BadName { .. })));
        assert!(matches!(switch(&repo, "no such branch"), Err(Error::BadName { .. })));
        assert!(matches!(switch(&repo, "nope"), Err(Error::Failed { .. })));
        // A file that has a branch's name does not make it a file.
        place.write(&repo, "side-file", "x\n");
        switch(&repo, "side").unwrap();
        switch(&repo, "main").unwrap();

        // A branch that only the remote has: the name past the remote's makes one that follows it.
        let other = place.clone_of(&remote, "other");
        place.git(&other, &["checkout", "-q", "-b", "feature"]);
        place.write(&other, "f.txt", "f\n");
        place.save(&other, "feature");
        place.git(&other, &["push", "-q", "-u", "origin", "feature"]);
        place.git(&repo, &["fetch", "-q"]);
        let listed = branches(&repo).unwrap();
        let names: Vec<(&str, bool, bool)> = listed.iter().map(|branch| (branch.name.as_str(), branch.current, branch.remote)).collect();
        assert!(names.contains(&("main", true, false)) && names.contains(&("side", false, false)));
        assert!(names.contains(&("origin/feature", false, true)) && names.contains(&("origin/main", false, true)), "{names:?}");
        assert!(!names.iter().any(|(name, _, _)| name.ends_with("HEAD")));
        assert!(listed.iter().take_while(|branch| !branch.remote).count() == 2, "the project's first, then the remote's");
        let main = listed.iter().find(|branch| branch.name == "main").unwrap();
        assert_eq!((main.upstream.as_deref(), main.subject.as_str()), (Some("origin/main"), "base"));
        let remote_branch = listed.iter().find(|branch| branch.name == "origin/feature").unwrap();
        switch(&repo, remote_branch.switch_name()).unwrap();
        let on_feature = status(&repo).unwrap().branch;
        assert_eq!((on_feature.name.as_deref(), on_feature.upstream.as_deref()), (Some("feature"), Some("origin/feature")));
    }

    #[test]
    fn the_log_is_the_last_commits_newest_first_and_a_branch_with_none_has_none() {
        let Some(place) = Place::new("log") else { return };
        let repo = place.repo("r");
        assert_eq!(log(&repo, 5), Ok(Vec::new()), "before the first commit");
        assert!(branches(&repo).unwrap().is_empty());
        for number in 1..=5 {
            place.write(&repo, "n.txt", &format!("{number}\n"));
            place.save(&repo, &format!("commit {number}"));
        }
        let last = log(&repo, 3).unwrap();
        assert_eq!(last.iter().map(|commit| commit.subject.as_str()).collect::<Vec<_>>(), ["commit 5", "commit 4", "commit 3"]);
        assert_eq!(last[0].oid, place.git(&repo, &["rev-parse", "HEAD"]));
        assert!(last[0].oid.starts_with(&last[0].short) && last[0].author == "Test Person" && last[0].time > 1_600_000_000);
        assert_eq!(log(&repo, 0).unwrap().len(), 1, "at least one");
        assert_eq!(log(&repo, 100_000).unwrap().len(), 5);
    }

    #[test]
    fn revert_hunk_discards_one_unstaged_hunk_and_branch_changes_diffs_against_merge_base() {
        let Some(place) = Place::new("reverthunk") else { return };
        let repo = place.repo("r");
        let original: String = (1..=12).map(|n| format!("line {n}\n")).collect();
        place.write(&repo, "file.txt", &original);
        place.save(&repo, "base on main");

        // Create a feature branch with a committed change AND two unstaged hunks.
        place.git(&repo, &["checkout", "-q", "-b", "feature"]);
        place.write(&repo, "branch_only.txt", "on feature branch\n");
        place.save(&repo, "feature commit");

        let edited = original.replace("line 2\n", "line 2 changed\n").replace("line 11\n", "line 11 changed\n");
        place.write(&repo, "file.txt", &edited);
        let found = hunks(&repo, "file.txt", Scope::Unstaged).unwrap();
        assert_eq!(found.len(), 2, "two unstaged hunks");

        // Revert only the first hunk; the second unstaged hunk stays intact.
        revert_hunk(&repo, "file.txt", &found[0].head).unwrap();
        let remaining = hunks(&repo, "file.txt", Scope::Unstaged).unwrap();
        assert_eq!(remaining.len(), 1);
        let text_now = fs::read_to_string(repo.join("file.txt")).unwrap();
        assert!(text_now.contains("line 2\n") && text_now.contains("line 11 changed\n"), "{text_now}");

        // BranchVsBase (`branch_changes` and `Scope::BranchBase`) includes both the committed `branch_only.txt` and `file.txt`.
        let bc = branch_changes(&repo).unwrap();
        assert_eq!(bc.base, "main");
        let paths: Vec<&str> = bc.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["branch_only.txt", "file.txt"]);
        let base_diff = diff_text(&repo, "branch_only.txt", Scope::BranchBase).unwrap();
        assert!(base_diff.contains("+on feature branch"), "{base_diff}");

        // A worktree marker whose `base` starts with `-` is ignored rather than passed as a flag to `git merge-base`.
        let wt_path = place.dir.join("wt-flag-base");
        place.git(&repo, &["worktree", "add", "-q", "-b", "wt-branch", wt_path.to_str().unwrap(), "HEAD"]);
        let git_dir = place.git(&wt_path, &["rev-parse", "--git-dir"]);
        let admin = if Path::new(&git_dir).is_absolute() { PathBuf::from(&git_dir) } else { wt_path.join(&git_dir) };
        fs::write(admin.join("cursio-task"), r#"{"name":"wt-flag-base","base":"--is-ancestor","created":1,"copied":[]}"#).unwrap();
        let (resolved_base, _) = base_merge_oid(&wt_path).unwrap();
        assert_eq!(resolved_base, "main");

        // Unstaging a newly added staged file (`@@ -1,N +0,0 @@` in reverse -> `+++ /dev/null`) removes it from the index,
        // and reverting an unstaged file deletion (`@@ -1,N +0,0 @@` in reverse -> `--- /dev/null`) restores it.
        place.write(&repo, "brand_new.txt", "alpha\nbeta\n");
        stage(&repo, &["brand_new.txt".to_string()]).unwrap();
        let staged_new_hunks = hunks(&repo, "brand_new.txt", Scope::Staged).unwrap();
        assert_eq!(staged_new_hunks.len(), 1);
        unstage_hunk(&repo, "brand_new.txt", &staged_new_hunks[0].head).unwrap();
        let after_unstage = status(&repo).unwrap();
        assert!(
            after_unstage.files.iter().any(|f| f.path == "brand_new.txt" && f.index.is_none()),
            "brand_new.txt should be unstaged from index: {:?}",
            after_unstage.files
        );
        fs::remove_file(repo.join("brand_new.txt")).unwrap();

        fs::remove_file(repo.join("branch_only.txt")).unwrap();
        let deleted_hunks = hunks(&repo, "branch_only.txt", Scope::Unstaged).unwrap();
        assert_eq!(deleted_hunks.len(), 1);
        revert_hunk(&repo, "branch_only.txt", &deleted_hunks[0].head).unwrap();
        assert_eq!(fs::read_to_string(repo.join("branch_only.txt")).unwrap(), "on feature branch\n");
    }

    #[test]
    fn the_last_commit_is_taken_back_with_what_it_changed_staged_again_and_what_it_said_given_back() {
        let Some(place) = Place::new("undo-last") else { return };
        let repo = place.repo("r");
        place.write(&repo, "a.txt", "one\n");
        place.save(&repo, "first");
        place.write(&repo, "a.txt", "two\n");
        place.write(&repo, "b.txt", "new\n");
        let second = place.save(&repo, "second\n\nwith a body");
        let undone = undo_last_commit(&repo).expect("taken back");
        assert_eq!(undone.oid, second);
        assert_eq!(undone.short, second[..7]);
        assert_eq!(undone.message, "second\n\nwith a body");
        // The branch is at the first commit again, and nothing the second one changed is lost: it is staged.
        assert_eq!(place.git(&repo, &["log", "--format=%s"]), "first");
        let said = place.git(&repo, &["status", "--porcelain"]);
        assert!(said.contains("M  a.txt") && said.contains("A  b.txt"), "{said}");
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "two\n");
    }

    #[test]
    fn the_first_commit_and_a_merge_are_not_taken_back_and_nothing_is_changed() {
        let Some(place) = Place::new("undo-refused") else { return };
        let repo = place.repo("r");
        // Before the first commit there is nothing to take back.
        assert_eq!(undo_last_commit(&repo), Err(Error::NothingToUndo));
        place.write(&repo, "a.txt", "one\n");
        let first = place.save(&repo, "first");
        assert_eq!(undo_last_commit(&repo), Err(Error::NothingToUndo));
        assert_eq!(place.git(&repo, &["rev-parse", "HEAD"]), first);
        // A merge has two sides, and going back by one commit would say which is meant.
        place.git(&repo, &["checkout", "-q", "-b", "side"]);
        place.write(&repo, "s.txt", "side\n");
        place.save(&repo, "on the side");
        place.git(&repo, &["checkout", "-q", "main"]);
        place.write(&repo, "m.txt", "main\n");
        place.save(&repo, "on main");
        place.git(&repo, &["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
        let merged = place.git(&repo, &["rev-parse", "HEAD"]);
        assert_eq!(undo_last_commit(&repo), Err(Error::MergeCommit));
        assert_eq!(place.git(&repo, &["rev-parse", "HEAD"]), merged);
    }

    #[test]
    fn taking_a_commit_back_that_cannot_be_is_refused_in_words_and_told_apart_on_the_wire() {
        assert_eq!(Error::NothingToUndo.to_string(), "there is no earlier commit to go back to");
        assert!(Error::MergeCommit.to_string().contains("merge"), "{}", Error::MergeCommit);
        assert_eq!(serde_json::to_value(Error::MergeCommit).unwrap()["kind"], "merge_commit");
        let back: Error = serde_json::from_value(serde_json::json!({ "kind": "nothing_to_undo" })).unwrap();
        assert_eq!(back, Error::NothingToUndo);
    }

    #[test]
    fn a_branch_is_made_where_head_is_and_gone_to_and_what_is_changed_goes_along() {
        let Some(place) = Place::new("create-branch") else { return };
        let repo = place.repo("r");
        place.write(&repo, "a.txt", "one\n");
        let first = place.save(&repo, "first");
        place.write(&repo, "a.txt", "edited\n");
        create_branch(&repo, "feature/x").expect("made");
        assert_eq!(place.git(&repo, &["branch", "--show-current"]), "feature/x");
        assert_eq!(place.git(&repo, &["rev-parse", "HEAD"]), first);
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "edited\n");
        // A name that is a branch already is refused by git, and nothing is done.
        assert!(create_branch(&repo, "main").is_err());
        assert_eq!(place.git(&repo, &["branch", "--show-current"]), "feature/x");
        // A name that cannot be a branch does not reach git.
        for bad in ["", "-x", "a..b", "a b", "a~b"] {
            assert!(matches!(create_branch(&repo, bad), Err(Error::BadName { .. })), "{bad:?}");
        }
    }

    #[test]
    fn the_address_of_a_check_says_which_run_of_github_actions_and_which_job_it_is() {
        let run = |repo: &str, number: &str, job: Option<&str>| Some(ActionsRun { repo: repo.into(), run: number.into(), job: job.map(Into::into) });
        assert_eq!(actions_run("https://github.com/acme/widgets/actions/runs/123/job/456"), run("acme/widgets", "123", Some("456")));
        // What follows `?` and `#` is not part of it, and a run with no job is a run.
        assert_eq!(actions_run("https://github.com/acme/widgets/actions/runs/123?pr=7#step:3:1"), run("acme/widgets", "123", None));
        assert_eq!(actions_run("  https://github.com/Acme/.github/actions/runs/9  "), run("Acme/.github", "9", None));
        // A host that is not github.com is named for `gh --repo`.
        assert_eq!(actions_run("http://ghe.example.com/acme/widgets/actions/runs/9/job/1").map(|found| found.repo), Some("ghe.example.com/acme/widgets".to_string()));
        for not in [
            "",
            "https://github.com/acme/widgets/pull/1/checks",
            "https://github.com/acme/widgets/actions/runs/abc",
            "https://github.com/acme/widgets/actions/runs/",
            "https://github.com/-x/widgets/actions/runs/1",
            "https://github.com/a b/c/actions/runs/1",
            "https://github.com/a/../actions/runs/1",
            "ftp://github.com/a/b/actions/runs/1",
            "https://example.com/status/ok",
        ] {
            assert_eq!(actions_run(not), None, "{not:?}");
        }
    }

    #[test]
    fn what_a_terminal_would_act_on_is_left_out_of_what_a_check_said() {
        assert_eq!(inert("\u{1b}[31mred\u{1b}[0m"), "red");
        assert_eq!(inert("a\u{1b}]0;title\u{7}b"), "ab");
        assert_eq!(inert("a\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\b"), "alinkb");
        assert_eq!(inert("tab\there\nline\r\n"), "tab\there\nline\n");
        assert_eq!(inert("bell\u{7} nul\u{0} del\u{7f}"), "bell nul del");
        assert_eq!(inert("\u{1b}"), "");
        assert_eq!(inert("caf\u{e9} \u{2713}"), "caf\u{e9} \u{2713}");
    }

    #[test]
    fn a_sequence_of_a_check_is_read_by_its_grammar_and_the_words_after_it_stay() {
        // A character set is an intermediate and a final: neither is a letter of the words.
        assert_eq!(inert("\u{1b}(B\u{1b}[m"), "");
        assert_eq!(inert("a\u{1b}(0b"), "ab");
        // A string with no end ends with its line, and a control sequence with no final byte ends at the byte that is none.
        assert_eq!(inert("a\u{1b}]0;title\nb"), "a\nb");
        assert_eq!(inert("\u{1b}[31\nhello"), "\nhello");
        // A device string goes with its body; the C1 forms of a control sequence and of a string are read as the others are.
        assert_eq!(inert("\u{1b}Pq#0;2;0;0;0\u{1b}\\after"), "after");
        assert_eq!(inert("\u{9b}31mred\u{9d}0;title\u{9c}!"), "red!");
    }

    #[test]
    fn the_end_of_a_log_is_kept_by_lines_and_by_bytes_and_it_says_what_was_left_out() {
        assert_eq!(log_tail("one\ntwo\n"), "one\ntwo");
        let lines: String = (1..=300).map(|n| format!("line {n}\n")).collect();
        let tail = log_tail(&lines);
        assert!(tail.starts_with("[180 earlier lines left out]\nline 181\n"), "{}", &tail[..50]);
        assert!(tail.ends_with("line 300"));
        assert_eq!(tail.lines().count(), 121);
        let one: String = (1..=121).map(|n| format!("l{n}\n")).collect();
        assert!(log_tail(&one).starts_with("[1 earlier line left out]\nl2\n"));
        // By bytes: a hundred lines of a thousand bytes keep what fits in 16 KB, from the start of a line.
        let wide: String = (0..100).map(|n| format!("{n:03}{}\n", "x".repeat(997))).collect();
        let kept = log_tail(&wide);
        let body = kept.split_once('\n').expect("a notice, then lines").1;
        assert!(kept.starts_with('['), "{}", &kept[..40]);
        assert!(body.len() <= MOST_LOG_BYTES, "{}", body.len());
        assert!(body.starts_with(&format!("{:03}", 100 - body.lines().count())), "{}", &body[..10]);
        // A single line that is longer than that is cut at its start, on the edge of a character.
        let cut = log_tail(&"\u{20ac}".repeat(10_000));
        assert!(cut.len() <= MOST_LOG_BYTES && !cut.is_empty());
        assert!(cut.chars().all(|ch| ch == '\u{20ac}'));
        // What a terminal would act on is gone from it.
        assert_eq!(log_tail("\u{1b}[31mred\u{1b}[0m\n\u{1b}]0;title\u{7}ok\r\n"), "red\nok");
    }

    #[test]
    fn what_the_checks_of_the_pull_request_say_of_one_is_told_in_lines_made_plain() {
        let printed = r#"[
            {"name":"build","state":"FAILURE","bucket":"fail","link":"https://ci.example.com/b/1","workflow":"CI",
             "description":"2 failing\ttests\n\u001b[31mred","startedAt":"2026-10-14T20:00:00Z","completedAt":"2026-10-14T20:05:00Z"},
            {"name":"lint","state":"SUCCESS","bucket":"pass"}]"#;
        assert_eq!(
            checks_summary(printed, "build", None).as_deref(),
            Some(
                "check: build\nworkflow: CI\nstate: FAILURE\nbucket: fail\ndescription: 2 failing tests red\nlink: https://ci.example.com/b/1\n\
                 started: 2026-10-14T20:00:00Z\ncompleted: 2026-10-14T20:05:00Z"
            )
        );
        assert_eq!(checks_summary(printed, "lint", None).as_deref(), Some("check: lint\nstate: SUCCESS\nbucket: pass"));
        // The link the window knows stands in for one that gh did not print.
        assert_eq!(checks_summary(printed, "lint", Some("https://x.test/l")).as_deref(), Some("check: lint\nstate: SUCCESS\nbucket: pass\nlink: https://x.test/l"));
        assert_eq!(checks_summary(printed, "deploy", None), None);
        assert_eq!(checks_summary("no pull requests found", "build", None), None);
    }

    #[test]
    fn the_end_of_what_a_failed_run_said_is_read_from_the_run_that_the_link_names() {
        let Some(place) = Place::new("check-log-run") else { return };
        let repo = place.repo("r");
        place.fake_gh();
        let lines: String = (1..=300).map(|n| format!("line {n}\n")).collect();
        place.gh_says(&lines, "", 0);
        let said = check_failure_log(&repo, "build", Some("https://github.com/acme/widgets/actions/runs/123/job/456?pr=7")).expect("a log");
        assert_eq!(place.gh_args(), [["run", "view", "123", "--repo", "acme/widgets", "--log-failed", "--job", "456"]]);
        assert!(said.starts_with("[180 earlier lines left out]\nline 181\n"), "{said}");
        assert!(said.ends_with("line 300"), "{said}");
    }

    #[test]
    fn a_check_that_has_no_run_to_read_is_told_from_the_pull_request_and_what_goes_wrong_is_said() {
        let Some(place) = Place::new("check-log-pr") else { return };
        let repo = place.repo("r");
        place.fake_gh();
        let printed = r#"[{"name":"deploy","state":"FAILURE","bucket":"fail","description":"timed out"}]"#;
        place.gh_says(printed, "", 0);
        let said = check_failure_log(&repo, "deploy", Some("https://ci.example.com/d/1")).expect("a summary");
        assert_eq!(said, "check: deploy\nstate: FAILURE\nbucket: fail\ndescription: timed out\nlink: https://ci.example.com/d/1");
        assert_eq!(place.gh_args(), [["pr", "checks", "--json", "name,state,bucket,link,workflow,description,startedAt,completedAt"]]);
        // A name the pull request does not list is said so.
        place.gh_says("[]", "", 0);
        let none = check_failure_log(&repo, "deploy", None);
        assert!(matches!(&none, Err(Error::GhFailed { output, .. }) if output.contains("lists no check called deploy")), "{none:?}");
        // gh failing is an error and not an empty log; a run link that gh cannot read is tried again through the pull request.
        place.gh_forget();
        place.gh_says("", "boom", 1);
        assert!(check_failure_log(&repo, "deploy", Some("https://github.com/acme/widgets/actions/runs/1")).is_err());
        assert_eq!(place.gh_args().len(), 2);
        place.no_gh();
        assert_eq!(check_failure_log(&repo, "deploy", None), Err(Error::GhMissing));
    }
}
