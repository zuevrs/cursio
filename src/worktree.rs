//! Tasks: a git worktree of its own and an agent in it, made in one step. Agents that work side by side in one
//! repository step on each other's files; a task gives each its own folder on its own branch, carries over the files
//! that are not in git (`.env`) so that it can run, runs the project's setup if the project says so, and is archived
//! again when the work is done.
//!
//! Everything here is plain functions on folders and on git, with no window, so that the same code is `cursio worktree`
//! (for scripts and for an agent's tools), and the window's "New Task" and "Archive Task". Git is always run with its
//! arguments as a list (a name that a person typed is never part of a shell line), with no password asked, and given
//! a time to answer. The project's own file, `.cursio/worktree.toml`, can say which more files to copy and which setup
//! to run: nothing is run that it does not say, and the window shows what it will run before it does. Its
//! `.worktreeinclude` names more of what git does not have for a task to take, as a `.gitignore` names what it leaves alone
//! (`include`).

mod include;
// A Worktree whose making stopped at a step that did not end well, and the one step of it that may be run again.
pub mod halt;
#[cfg(test)]
mod words_tests;
#[cfg(test)]
mod no_git_tests;
#[cfg(test)]
mod timeout_tests;
#[cfg(test)]
mod power_tests;
#[cfg(all(test, feature = "gui"))]
mod ended_tests;
#[cfg(test)]
mod submodule_tests;
#[cfg(test)]
mod hidden_untracked_tests;
#[cfg(test)]
mod complaint_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(test)]
mod origin_base_tests;
#[cfg(test)]
mod same_name_tests;
#[cfg(test)]
mod windows_names_tests;
#[cfg(test)]
mod odd_names_tests;
#[cfg(test)]
mod unread_status_tests;
#[cfg(test)]
mod raced_add_tests;
#[cfg(test)]
mod failed_add_tests;
#[cfg(all(test, unix))]
mod spaced_top_tests;
/// The name of a task from what it was asked to do: the window asks for it, and so does a start that gives a helper a Worktree of its own
/// (`helper_worktree.rs`, which is in the build without a window too).
mod name;

pub use name::{name_from_prompt, unique_name};
#[allow(unused_imports)]
pub use name::name_for;

/// What a Task's Worktree takes on the disk, and the clearing of the build output in it (`cursio worktree clear-build`, the Archive Task sheet).
pub mod size;
#[cfg(test)]
mod size_tests;
/// The files that git ignores in a Task's Worktree, which go with it when it is archived (the Archive Task question says which, as `State` says what git lists).
pub mod ignored;
#[cfg(test)]
mod ignored_tests;
#[cfg(test)]
mod ignored_clean_tests;
/// Cleaning away the Worktree of a Task some days after its pull request was merged, only where Archive Task calls it safe (b872). The window
/// alone does it, while it is open, so the headless server has no part of it.
pub mod clean;
/// Caps on how many Worktrees of Tasks a Project keeps and how much room they take together, with a clean-up by itself that takes the one used longest ago, only where
/// Archive Task would without asking (b3715). OFF unless the file says a number, and the window alone does it, as it does the clean-up of merged Tasks.
pub mod cap;
/// Cleaning away the Worktree of a Task that nobody has used for some days, merged or not, on the same terms as the caps (b1554). OFF at `0`, and a project's own table may say its
/// number; the window alone does it, with the other rules of its half-hourly look.
pub mod idle;
/// Run it (b1720): Run, Test and Build for a Task, each started from the Task's own Worktree with a port of the Task's own, so that two Tasks do not meet on one port. The facts
/// only (which service, which port, which line, what the window kept of a start); the window's part is `workspace/tasks/run.rs`.
pub mod run;
#[cfg(test)]
mod windows_paths_tests;
#[cfg(test)]
mod hostile_names_tests;
#[cfg(test)]
mod sandbox_note_tests;
#[cfg(test)]
mod held_words_tests;
#[cfg(all(test, windows))]
mod deep_paths_tests;
#[cfg(test)]
mod own_command_tests;
#[cfg(all(test, unix))]
mod halt_tests;
#[cfg(all(test, unix))]
mod leftover_tests;
#[cfg(all(test, unix))]
mod held_tests;
#[cfg(all(test, windows))]
mod leftover_windows_tests;
#[cfg(test)]
mod held_roots_tests;
#[cfg(test)]
mod halt_output_tests;
#[cfg(test)]
mod held_stage_tests;
#[cfg(test)]
mod halt_silent_tests;
#[cfg(all(test, unix))]
mod leftover_silent_tests;
#[cfg(test)]
mod halt_forget_tests;
#[cfg(test)]
mod late_look_tests;
#[cfg(test)]
mod prefix_tests;
#[cfg(test)]
mod existing_tests;
#[cfg(test)]
mod setup_shim_tests;
#[cfg(test)]
mod setup_pin_tests;
#[cfg(test)]
mod setup_powershell_exit_tests;
#[cfg(test)]
mod says_yes_tests;
#[cfg(test)]
mod listing_words_tests;
#[cfg(test)]
mod dirty_unknown_tests;

#[cfg(all(test, feature = "gui"))]
mod history_words_tests;

use crate::config::Config;
use crate::disk;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use crate::os_fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
#[cfg(any(test, target_os = "macos"))]
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The branch of a task is called this and the name of the task, unless a person names it.
pub const BRANCH_PREFIX: &str = "cursio/";

/// What the branch of a task begins with when the config says what it is (`worktree_branch_prefix`): `cursio/` when it says nothing, and what it says when it does. An empty
/// prefix is the choice of no prefix, and is kept as that.
pub fn prefix_of(setting: Option<&str>) -> &str {
    setting.unwrap_or(BRANCH_PREFIX)
}

/// The branch of a task called `name`, under the prefix that the config gives: the two put together as they are (a prefix that does not end in `/` is a part of the name, as in
/// `feature-`).
pub fn branch_for(setting: Option<&str>, name: &str) -> String {
    format!("{}{name}", prefix_of(setting))
}

/// Why git would not take the branches that a prefix makes (`prefix_fault`), in the three groups that the settings tell apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefixFault {
    /// It begins with a dash: git would take the branch for an option.
    Dash,
    /// It begins with a slash or a dot, or a part of it between slashes begins with a dot.
    Edge,
    /// It has a character, a pair of characters or a part that ends so that git does not take it in the name of a branch.
    Characters,
}

/// Whether a prefix would make branches that git refuses, and why: the rules of `git check-ref-format` for the name of a branch, which `plan` asks of the whole name (that is the
/// word that counts; this one lets the settings say so before a Task does). No fault for a good prefix, and none for the empty one, which is the choice of no prefix.
pub fn prefix_fault(prefix: &str) -> Option<PrefixFault> {
    if prefix.starts_with('-') {
        return Some(PrefixFault::Dash);
    }
    if prefix.starts_with('/') || prefix.split('/').any(|part| part.starts_with('.')) {
        return Some(PrefixFault::Edge);
    }
    let odd = |ch: char| ch.is_control() || matches!(ch, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\');
    if prefix.chars().any(odd) || prefix.contains("..") || prefix.contains("@{") || prefix.contains("//") {
        return Some(PrefixFault::Characters);
    }
    // A part that a `/` follows is a whole part of the name and must not end in `.lock`; the last one goes on into the name of the task.
    let mut parts: Vec<&str> = prefix.split('/').collect();
    parts.pop();
    if parts.iter().any(|part| part.ends_with(".lock")) {
        return Some(PrefixFault::Characters);
    }
    None
}
/// The file in the project that says what more to copy and what to run.
pub const SETTINGS: &str = ".cursio/worktree.toml";
/// What is kept of a task in the folder that git keeps for its worktree: that it is Cursio's, what it was made from.
pub(crate) const MARKER: &str = "cursio-task";
/// What the setup said, in the same place.
const SETUP_LOG: &str = "cursio-setup.log";
/// The files that are copied to a task if the project has them and git does not: what a project needs to run and
/// keeps out of git.
const CARRIED: [&str; 5] = [".env", ".env.local", ".envrc", ".npmrc", ".tool-versions"];
/// Heavy untracked build and dependency caches that are cloned into a new task via APFS Copy-on-Write (`clonefile(2)`)
/// on macOS when present in the project. Across volumes or on filesystems without CoW, they are left alone rather than
/// deep-copied.
pub const COW_CACHES: [&str; 4] = ["target", "node_modules", ".venv", ".next"];
/// The most that is copied of one file: these are small files, and a big one in the list is a mistake.
const MOST_COPIED: u64 = 1 << 20;
/// The most of git's own files for a task that is taken before the task is archived (`Registration`): the index is most of them, and a task of a
/// project that has a bigger one is archived as it always was.
const MOST_REGISTERED: u64 = 16 << 20;
/// The most files the project's file may list, and the most of what it says that is read.
const MOST_LISTED: usize = 64;
const MOST_SETTINGS: u64 = 64 * 1024;
/// How long a name may be.
const MOST_NAME: usize = 64;
/// How many branches the window offers to start from.
const MOST_BRANCHES: usize = 40;
/// How many of the files that have changes in a task are kept by name (`State::files`): the rest are counted.
const MOST_NAMED: usize = 8;
/// What is taken of what git says at once.
const MOST_SAID: u64 = 4 * 1024 * 1024;
/// How long git has to answer: a worktree of a big project takes a while to be checked out.
const GIT_PATIENCE: Duration = Duration::from_secs(120);
/// How long for the questions that are answered from the repository's own files.
const GIT_QUICK: Duration = Duration::from_secs(20);
/// How long the project's setup has to end.
pub const SETUP_PATIENCE: Duration = Duration::from_secs(600);
/// How long the command that runs before a Worktree is taken away is given: someone waits at the question that took it, and what it is for (stopping a
/// server, dropping a database) is short.
pub const REMOVED_PATIENCE: Duration = Duration::from_secs(120);
/// How long what a setup started has to go when it is hung up on request, before what is left of it is killed.
const STOP_GRACE: Duration = Duration::from_millis(1500);
/// What `make_files_unless` says when it was asked to stop before git was: nothing is made then.
pub const STOPPED_FIRST: &str = "it was stopped before anything was made";
/// What is said of a folder whose repository has no commit at all (it was begun with `git init`, and nothing was committed): a worktree
/// is made from a commit, so there is nothing to make it from. In lower case as the rest of what `plan` says; the window says it as a
/// sentence.
pub const NO_COMMITS: &str = tr_const!("this folder has no commits yet, so a worktree cannot be made");

/// A request to stop the making of a task. Whoever holds a copy (the window's Cancel) asks, and the code that makes the task
/// looks: before git is asked for the worktree (nothing is made then), before the setup is started (it is not run), and
/// while the setup runs (it is ended). A step of git that has begun is never cut short: it ends, and the task stays.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// Asks for the making to stop.
    pub fn ask(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether it was asked.
    pub fn asked(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

// ---- git -----------------------------------------------------------------------------------------------------------

/// What git said: whether it ended well, and what it wrote.
struct Said {
    ok: bool,
    out: String,
    err: String,
}

impl Said {
    /// Its complaint, in a line: what a person is told. Git says what it is doing before it says what went wrong (`Preparing worktree (new
    /// branch 'x')`, and after it `fatal: ...`), so the line it calls fatal or an error comes first, and the first line it wrote else.
    fn complaint(&self) -> String {
        let mut lines = self.err.lines().map(str::trim).filter(|line| !line.is_empty());
        let said = lines.clone().find(|line| line.starts_with("fatal: ") || line.starts_with("error: "));
        let line = said.or_else(|| lines.next()).unwrap_or(tr!("git failed without saying why"));
        line.strip_prefix("fatal: ").or_else(|| line.strip_prefix("error: ")).unwrap_or(line).to_string()
    }
}

/// What a person is told when git stopped taking a task's folder away because a file in it was held: on Windows a file that a program has open cannot be deleted, and git says
/// `failed to delete 'FOLDER': Invalid argument` of it, which names the folder and not the file, in the C library's words for a reason that is none (b2460). By then git has
/// taken away what it could of the rest, and `archive` has put back what it keeps for the task: the one thing to do is what the line says. Nothing looks for the held file before
/// git starts; a task that is whole to look at has it in the same words when it is tried.
const HOLDS_A_FILE: &str = tr_const!("a program holds a file in it: close that program and archive the task again");

/// The complaint of `git worktree remove` as a person is told it: `HOLDS_A_FILE` where it is git's failed delete of a folder, for the reasons that a held file gives on Windows
/// (`windows` is false on any other system, where git's own words are the words), and `complaint` as it is for any other.
fn removal_words(complaint: String, windows: bool) -> String {
    let held = windows
        && complaint
            .strip_prefix("failed to delete '")
            .and_then(|rest| rest.rsplit_once("': "))
            .is_some_and(|(_, why)| matches!(why, "Invalid argument" | "Permission denied" | "Device or resource busy" | "Directory not empty"));
    if held { tr!(HOLDS_A_FILE).to_string() } else { complaint }
}

/// Reads a pipe on a thread of its own, so that what git writes does not fill it and stop git. It is not joined: a hook that
/// left something running (a dev server, a watcher) keeps the pipe open for as long as that runs, and nobody waits for that.
#[cfg(unix)]
fn drain<R: Read + std::os::fd::AsRawFd + Send + 'static>(pipe: Option<R>) -> crate::gitops::Drain {
    crate::gitops::drain(pipe, MOST_SAID as usize)
}

/// The same on Windows, where `gitops::drain` takes any pipe that can be read on a thread.
#[cfg(windows)]
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> crate::gitops::Drain {
    crate::gitops::drain(pipe, MOST_SAID as usize)
}

/// What a person is told when there is no git to run: the one thing to do about it. On Windows the sentence has the place to get it, written out
/// (`win_git::GET_IT`, which a test holds it to). It is window text: it is said by `no_git`, in the language of the window (b4927).
const NO_GIT: &str = if cfg!(windows) {
    tr_const!("git is not installed: get Git for Windows at https://git-scm.com/download/win, then try again")
} else {
    tr_const!("git is not installed: install it, then try again")
};

/// `NO_GIT` as a person reads it.
fn no_git() -> &'static str {
    tr!(NO_GIT)
}

/// Whether `error` holds the sentence for a computer with no git, in the language of the window or in English: a caller that has to tell it from other words must not look for the English only.
pub(crate) fn is_no_git(error: &str) -> bool {
    error.contains(no_git()) || error.contains(NO_GIT)
}

/// What a test says in place of git: the folder it is asked in and the words it is asked, and what git says to them.
#[cfg(test)]
type FakeGit = std::rc::Rc<dyn Fn(&Path, &[&str]) -> Said>;

#[cfg(test)]
thread_local! {
    /// The git of a test that starts none (`held_stage_tests`): where it is set, every question that this thread asks of git is answered by it, and no program is started for it. A thread's
    /// own, so that no other test of the binary meets it.
    static TEST_GIT: std::cell::RefCell<Option<FakeGit>> = const { std::cell::RefCell::new(None) };
}

/// Runs git in a folder with these arguments: no shell, no password asked, no program that the folder's own git config names (a
/// `core.fsmonitor` that came with a copy of a repository runs on the first `status`; every other place that asks git turns it off), no
/// lock that only a refresh of the index wants, and ended if it takes too long.
fn run(dir: &Path, args: &[&str], patience: Duration) -> Result<Said, String> {
    #[cfg(test)]
    if let Some(answer) = TEST_GIT.with(|fake| fake.borrow().clone()) {
        return Ok(answer(dir, args));
    }
    let program = disk::git().ok_or_else(no_git)?;
    let mut command = crate::os_exec::command(program);
    command
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.fsmonitor=false"])
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // `-C` does not undo a `GIT_DIR` of the caller: `archive` would remove another repository's worktree and branch.
    crate::gitops::forget_repository(&mut command);
    // Its own group, so that a hook that never ends is ended with the git that was given up on, and not left running in the new folder.
    crate::gitops::lead_group(&mut command);
    let mut child = command.spawn().map_err(|error| tr_f!("cannot run git: {}", crate::io_words::why_not_run("git", &error)))?;
    let following = crate::gitops::follow_group(&child);
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let deadline = Instant::now() + patience;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(3)),
            _ => {
                crate::gitops::end_group(&mut child);
                break None;
            }
        }
    };
    let status = status.ok_or_else(|| tr_f!("git did not answer in {}: try again", crate::elapsed::span(patience.as_secs())))?;
    following.stand_down();
    let until = Instant::now() + crate::gitops::GRACE;
    let (out, err) = (out.take(until), err.take(until));
    Ok(Said {
        ok: status.success(),
        out: String::from_utf8_lossy(&out.bytes).into_owned(),
        err: String::from_utf8_lossy(&err.bytes).into_owned(),
    })
}

/// What git writes, trimmed, when it ends well; else its complaint.
fn ask(dir: &Path, args: &[&str]) -> Result<String, String> {
    ask_within(dir, args, GIT_QUICK)
}

/// `ask` for an answer that is ONE PATH (`rev-parse --show-toplevel`): git ends it with a line break and only that comes off, so a folder whose name begins or ends
/// with a space (Finder lets a person name one so) is the folder that it is. `trim` made it a folder that is not there, and the project could not be looked at.
fn ask_path(dir: &Path, args: &[&str]) -> Result<String, String> {
    let said = run(dir, args, GIT_QUICK)?;
    if !said.ok {
        return Err(said.complaint());
    }
    let line = said.out.strip_suffix('\n').unwrap_or(&said.out);
    Ok(line.strip_suffix('\r').unwrap_or(line).to_string())
}

/// `ask` with the time that git has to answer given: for a question that is only a courtesy and must not hold up what asks it
/// (`helper_worktree.rs` counts the files with changes, which a big project takes seconds to say).
pub(crate) fn ask_within(dir: &Path, args: &[&str], patience: Duration) -> Result<String, String> {
    let said = run(dir, args, patience)?;
    if said.ok { Ok(said.out.trim().to_string()) } else { Err(said.complaint()) }
}

/// Whether git ends well with these arguments (a yes or no that it answers with its status).
pub(crate) fn yes(dir: &Path, args: &[&str]) -> bool {
    run(dir, args, GIT_QUICK).is_ok_and(|said| said.ok)
}

/// What `yes` is for a question whose answer is told to a person: whether git ends well with these arguments, and where it could not be asked at all (it is not there, it did not start, it did not
/// answer in `patience`) the line that says so, for that is no answer: a no made of it tells a person that git refused what it never read (a branch name, on a project that git was slow to open).
fn says_yes_within(dir: &Path, args: &[&str], patience: Duration) -> Result<bool, String> {
    Ok(run(dir, args, patience)?.ok)
}

fn says_yes(dir: &Path, args: &[&str]) -> Result<bool, String> {
    says_yes_within(dir, args, GIT_QUICK)
}

// ---- names and places ----------------------------------------------------------------------------------------------

/// What a task is called: the name of its folder, of its tab, and of its branch after `cursio/`. The words are
/// trimmed and joined by a dash. A name is one folder and nothing more: a `/` in it would put the task somewhere
/// else (an absolute one replaces the whole path), a `..` would climb out, and a name that begins with a dash or
/// a dot is taken for an option or a hidden folder. A character that takes no room, or that turns the text round (`U+202E`), is no part of
/// a name either: an agent chooses names too, and one with it would show in a tab, a branch and a folder as another word.
pub fn tidy_name(name: &str) -> Result<String, String> {
    let name = crate::fold::dashed(name);
    if name.is_empty() {
        return Err(tr!("a task needs a name").to_string());
    }
    if name.chars().count() > MOST_NAME {
        return Err(tr_f!("a name is at most {MOST_NAME} letters", MOST_NAME = MOST_NAME));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(tr!("a name is one folder: it has no / in it").to_string());
    }
    if name.contains("..") {
        return Err(tr!("a name has no .. in it").to_string());
    }
    if name.starts_with(['-', '.']) {
        return Err(tr!("a name does not begin with a dash or a dot").to_string());
    }
    if name.ends_with(['.', '/']) || name.ends_with(".lock") {
        return Err(tr!("git does not take a name that ends so").to_string());
    }
    if let Some(bad) = name.chars().find(|ch| ch.is_control() || crate::graphemes::is_unseen(*ch) || matches!(ch, '~' | '^' | ':' | '?' | '*' | '[' | '@' | '{' | '}' | '"' | '\'' | '`' | '$' | '&' | '|' | ';' | '<' | '>' | '(' | ')' | '!' | '#' | '%' | '=' | '+' | ',')) {
        // The control character is told as a sentence of its own: the name of the thing is not a noun that a language puts into the hole of another.
        return Err(if bad.is_control() || crate::graphemes::is_unseen(bad) { tr!("a name has no control character in it").to_string() } else { tr_f!("a name has no {} in it", bad) });
    }
    if cfg!(windows) && reserved_on_windows(&name) {
        return Err(tr_f!("{name} is a name that Windows keeps for a device", name = name));
    }
    Ok(name)
}

/// Whether Windows keeps the name for a device (`CON`, `PRN`, `AUX`, `NUL`, `COM0` to `COM9`, `LPT0` to `LPT9`: the system keeps `COM0` and `LPT0` as it keeps the ports after them), whatever the case and whatever
/// comes after a dot: a folder of that name cannot be made there. (A name has no `:`, `\`, `<`, `>`, `|`, `?` or `*` in it, which are the characters
/// that Windows refuses in any name, on any machine: `tidy_name` has always said so.)
fn reserved_on_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit())
}

/// A path with `~` expanded to the home folder.
pub fn expand(path: &str, home: Option<&Path>) -> String {
    let path = path.trim();
    let Some(home) = home else {
        return path.to_string();
    };
    if path == "~" {
        return home.to_string_lossy().into_owned();
    }
    if let Some(rest) = crate::os_paths::tilde_below(path) {
        return crate::os_paths::below(home, rest).to_string_lossy().into_owned();
    }
    path.to_string()
}

/// The folder that holds the tasks of every project, as the config says it: `~` is the home folder, and what is not a
/// whole path is refused, since where it would be taken from is anyone's guess.
pub fn resolve_dir(setting: &str, home: Option<&Path>) -> Result<PathBuf, String> {
    let written = expand(setting, home);
    let path = PathBuf::from(&written);
    if !path.is_absolute() {
        return Err(tr_f!("worktree_dir is {setting}: it has to be a whole path, or begin with ~/", setting = format!("{setting:?}")));
    }
    Ok(path)
}

/// Where a task goes: next to the project, in `<project>-worktrees/<name>`, or in `<dir>/<project>/<name>` when the
/// config has a folder for them.
pub fn place(main: &Path, name: &str, dir: Option<&Path>) -> Option<PathBuf> {
    holder(main, dir).map(|holder| holder.join(name))
}

/// The folder that holds the tasks of one project: `<dir>/<project>` when the config has a folder for them, and `<project>-worktrees` next to the project
/// when it has none. It is what `place` puts a task in, and what the chip of a new Task tells a person (`fix377_worktree_is_a_choice`).
pub fn holder(main: &Path, dir: Option<&Path>) -> Option<PathBuf> {
    let project = main.file_name()?.to_string_lossy().into_owned();
    Some(match dir {
        Some(dir) => dir.join(&project),
        None => main.parent()?.join(format!("{project}-worktrees")),
    })
}

/// The words for a folder that Windows cannot make because its path is 248 characters or more (`CreateDirectory` refuses that however the disk is).
/// A shorter one may still fail where the files inside would pass 260; how much is left for them is not known here, so that is git's to say.
#[cfg(any(windows, test))]
fn too_long_for_windows(path: &Path) -> Option<String> {
    const MOST: usize = 247;
    let units = path.to_string_lossy().encode_utf16().count();
    (units > MOST).then(|| {
        tr_f!(
            "the folder for the task would be {units} characters long, and Windows cannot make a folder with more than {MOST}: \
             a shorter name for the task, or a shorter worktree_dir", units = units, MOST = MOST
        )
    })
}

/// A path as it is shown: with the home folder written as `~`.
pub fn shown(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => crate::os_paths::tilde_form(rest),
        None => path.display().to_string(),
    }
}

// ---- what the project says -----------------------------------------------------------------------------------------

/// What `.cursio/worktree.toml` can say.
#[derive(Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
struct Settings {
    /// More files to copy to a task, by their paths from the project.
    copy: Vec<String>,
    /// More untracked cache folders to clone with Copy-on-Write on macOS.
    caches: Vec<String>,
    /// Whether Copy-on-Write cloning of files and cache folders is enabled for this project.
    cow: Option<bool>,
    /// A command to run in the task once it is made.
    setup: Option<String>,
}

/// The project's file, and what is wrong with it in words (it is then as if it said nothing).
fn read_settings(top: &Path) -> (Settings, Option<String>) {
    let path = top.join(SETTINGS);
    let text = match fs::File::open(&path) {
        Ok(file) => {
            let mut text = String::new();
            if file.take(MOST_SETTINGS + 1).read_to_string(&mut text).is_err() {
                return (Settings::default(), Some(tr_f!("{SETTINGS} cannot be read", SETTINGS = SETTINGS)));
            }
            text
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // Where a part of the path is a file (`.cursio` is one), a Unix says that part of the path is not a folder and Windows says that the path is not
            // there, as it says of a project that has no file: so it is told as a Unix tells it, or the file of the project would be left out and nobody told.
            let through_a_file = crate::start_folder::runs_through_a_file(&path, &error);
            let trouble = through_a_file.then(|| {
                let words = crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::NotADirectory));
                tr_f!("{SETTINGS} cannot be read: {words}", SETTINGS = SETTINGS, words = words)
            });
            return (Settings::default(), trouble);
        }
        Err(error) => return (Settings::default(), Some(tr_f!("{SETTINGS} cannot be read: {}", crate::io_words::why(&error), SETTINGS = SETTINGS))),
    };
    if text.len() as u64 > MOST_SETTINGS {
        return (Settings::default(), Some(tr_f!("{SETTINGS} is too big to be a list of files and a command", SETTINGS = SETTINGS)));
    }
    match toml::from_str::<Settings>(&text) {
        Ok(mut settings) => {
            settings.setup = settings.setup.map(|command| command.trim().to_string()).filter(|command| !command.is_empty());
            if settings.setup.as_deref().is_some_and(|command| command.contains('\0') || command.len() > 4096) {
                return (Settings::default(), Some(tr_f!("the setup in {SETTINGS} is not a command", SETTINGS = SETTINGS)));
            }
            settings.copy.truncate(MOST_LISTED);
            settings.caches.truncate(MOST_LISTED);
            (settings, None)
        }
        Err(error) => (Settings::default(), Some(format!("{SETTINGS}: {}", Config::mistake_in(&text, &error)))),
    }
}

/// A path from the project that may be copied: it begins nowhere else, climbs nowhere, and is not git's own.
fn safe_relative(path: &str) -> Option<PathBuf> {
    use std::path::Component;
    let path = Path::new(path.trim());
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) if name != ".git" => clean.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

/// The files that would be copied to a task made from this checkout: the usual ones and the ones the project lists,
/// that are there, and that git does not have (a file that git has is in the task already).
fn carry_list(top: &Path, listed: &[String]) -> Vec<String> {
    let mut wanted: Vec<String> = Vec::new();
    for name in CARRIED.iter().map(|name| name.to_string()).chain(listed.iter().cloned()) {
        let Some(clean) = safe_relative(&name) else { continue };
        let name = crate::os_fs::git_name(&clean);
        if !wanted.contains(&name) && fs::symlink_metadata(top.join(&clean)).is_ok() {
            wanted.push(name);
        }
    }
    if wanted.is_empty() {
        return wanted;
    }
    // What git has, it has in the new folder too.
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(wanted.iter().map(String::as_str));
    if let Ok(said) = run(top, &args, GIT_QUICK)
        && said.ok
    {
        let tracked: Vec<&str> = said.out.split('\0').filter(|name| !name.is_empty()).collect();
        wanted.retain(|name| !tracked.contains(&name.as_str()));
    }
    wanted
}

/// The untracked cache directories (`target`, `node_modules`, `.venv`, `.next`, plus any in `.cursio/worktree.toml`)
/// that exist as real folders in `top` or `main` and have no tracked files in git.
fn cache_list(top: &Path, main: &Path, listed: &[String]) -> Vec<String> {
    let mut wanted: Vec<String> = Vec::new();
    for name in COW_CACHES.iter().map(|name| (*name).to_string()).chain(listed.iter().cloned()) {
        let Some(clean) = safe_relative(&name) else { continue };
        let name = crate::os_fs::git_name(&clean);
        if wanted.contains(&name) {
            continue;
        }
        let in_top = fs::symlink_metadata(top.join(&clean)).is_ok_and(|meta| meta.is_dir());
        let in_main = fs::symlink_metadata(main.join(&clean)).is_ok_and(|meta| meta.is_dir());
        if in_top || in_main {
            wanted.push(name);
        }
    }
    if wanted.is_empty() {
        return wanted;
    }
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(wanted.iter().map(String::as_str));
    if let Ok(said) = run(top, &args, GIT_QUICK)
        && said.ok
    {
        let tracked: Vec<&str> = said.out.split('\0').filter(|name| !name.is_empty()).collect();
        wanted.retain(|name| {
            let prefix = format!("{name}/");
            !tracked.iter().any(|path| *path == name.as_str() || path.starts_with(&prefix))
        });
    }
    wanted
}

// ---- the project a task is made from ------------------------------------------------------------------------------

/// What a task is made from, as the folder a person is in says it: all that the form shows before anything is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The checkout the person is in (its top folder): the files that are carried over are its.
    pub top: PathBuf,
    /// The first worktree of the repository, which is the project itself: the folders of tasks are named after it.
    pub main: PathBuf,
    /// The branch that is checked out in `top`, if one is.
    pub branch: Option<String>,
    /// The branches, the one touched last first.
    pub branches: Vec<String>,
    /// The branches that only `origin` has (no branch of that name is here), the one touched last first, as `origin` names them. A task may be made on one: a branch of
    /// that name is made here, where the remote's is, and follows it (`Start::Remote`).
    pub remote_branches: Vec<String>,
    /// The branches that a worktree has checked out now, the project's own among them: git keeps a branch in one worktree at a time, so a task cannot be made on one of these.
    pub in_use: Vec<String>,
    /// The files that will be copied to a task: the usual ones, the ones `.cursio/worktree.toml` lists and the ones
    /// `.worktreeinclude` names, that are there and that git does not have.
    pub carry: Vec<String>,
    /// The untracked cache directories that can be cloned with Copy-on-Write on macOS, and the folders `.worktreeinclude`
    /// names.
    pub caches: Vec<String>,
    /// The folders that `.worktreeinclude` names and that are there: they are among `caches` too, and are cloned as those are.
    /// They are told apart because somebody asked for them: the form says them, and a task made where they cannot be cloned says so.
    pub include_folders: Vec<String>,
    /// Whether the project's file turns Copy-on-Write on or off (`None` leaves it to the config).
    pub cow: Option<bool>,
    /// What the project says to run in a task once it is made.
    pub setup: Option<String>,
    /// What is wrong with the project's files, in words.
    pub trouble: Option<String>,
    /// `HEAD` names no commit: the branch that is checked out was begun (`git init`) and nothing was committed to it. A branch like
    /// that is not among `branches`, and a task cannot be made from it.
    pub unborn: bool,
}

impl Project {
    /// Whether there is nothing at all to make a task from: no commit is checked out, and no branch has one either. Where another
    /// branch has commits, a task can be made from that one.
    pub fn without_commits(&self) -> bool {
        self.unborn && self.branches.is_empty()
    }
}

/// Looks at the project that `dir` is in.
pub fn look(dir: &Path) -> Result<Project, String> {
    // Git's own words for a folder that is no project say it all (and twice, if they were put in brackets after ours).
    let top = ask_path(dir, &["rev-parse", "--show-toplevel"]).map_err(|error| {
        let home = crate::procinfo::home();
        if error.starts_with("not a git repository") {
            no_repository_words(shown(dir, home.as_deref()))
        } else {
            tr_f!("git cannot look at {}: {error}", shown(dir, home.as_deref()), error = error)
        }
    })?;
    let top = crate::os_fs::git_path(&top);
    let entries = list(&top)?;
    let main = entries.first().map(|entry| entry.path.clone()).unwrap_or_else(|| top.clone());
    // The branches are named by their whole names, cut at `refs/heads/`: where a tag has the name of a branch, the short name of the branch is `heads/v1`.
    let branch = ask(&top, &["symbolic-ref", "--quiet", "HEAD"]).ok().and_then(|said| crate::gitops::branch_said(&said));
    let every: Vec<String> = ask(&top, &["for-each-ref", "--sort=-committerdate", "--format=%(refname)", "refs/heads"])
        .map(|text| text.lines().filter_map(|name| name.strip_prefix("refs/heads/")).filter(|name| !name.is_empty()).map(str::to_string).collect())
        .unwrap_or_default();
    // What the remote has that no branch here is called: its `HEAD` is the remote's pointer to its default, and no branch.
    let remote = remote_name(&top);
    let under = format!("refs/remotes/{remote}/");
    let remote_branches = ask(&top, &["for-each-ref", "--sort=-committerdate", "--format=%(refname)", &format!("refs/remotes/{remote}")])
        .map(|text| {
            text.lines()
                .filter_map(|name| name.strip_prefix(under.as_str()))
                .filter(|name| !name.is_empty() && *name != "HEAD" && !every.iter().any(|here| here == name))
                .map(str::to_string)
                .take(MOST_BRANCHES)
                .collect()
        })
        .unwrap_or_default();
    let in_use = entries.iter().filter_map(|entry| entry.branch.clone()).collect();
    let branches = every.into_iter().take(MOST_BRANCHES).collect();
    let (settings, trouble) = read_settings(&top);
    let included = include::find(&top);
    let listed: Vec<String> = settings.copy.iter().chain(&included.files).cloned().collect();
    let carry = carry_list(&top, &listed);
    let folders: Vec<String> = settings.caches.iter().chain(&included.folders).cloned().collect();
    let caches = cache_list(&top, &main, &folders);
    // The folders that the file named and that `cache_list` kept: they are there, and git has nothing of them.
    let include_folders = included.folders.iter().filter(|name| caches.contains(name)).cloned().collect();
    let trouble = match (trouble, included.trouble) {
        (Some(settings), Some(included)) => Some(format!("{settings}; {included}")),
        (one, other) => one.or(other),
    };
    // A repository that was begun and has had no commit: `HEAD` names a branch that is not there yet.
    let unborn = !yes(&top, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
    Ok(Project { carry, caches, include_folders, cow: settings.cow, setup: settings.setup, top, main, branch, branches, remote_branches, in_use, trouble, unborn })
}

/// What more is asked of a plan than the project and a name.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// A branch of the person's own, in place of `cursio/<name>`.
    pub branch: Option<String>,
    /// The folder that holds the tasks of every project (`worktree_dir` of the config).
    pub dir: Option<PathBuf>,
    /// Whether Copy-on-Write cloning (`worktree_cow` of the config) is enabled.
    pub cow: Option<bool>,
    /// What the branch of a task begins with (`worktree_branch_prefix` of the config): `None` is `cursio/`, and an empty one is no prefix. A branch of the person's own (`branch`) is
    /// taken as it is, with no prefix.
    pub prefix: Option<String>,
}

/// Where the branch of a task comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// A branch of its own that begins where the base is (`create` makes it with `git branch`, just before the folder). Cursio made it, and takes it away with a task whose work is merged.
    #[default]
    New,
    /// A branch of the person's that is here already, as it is. Cursio made no part of it: archiving the task takes its folder and never the branch.
    Existing,
    /// A branch that only `origin` has: a branch of that name is made here, where the remote's is, and follows it. That one is Cursio's to take away, as a new one is,
    /// since the remote keeps what it had.
    Remote,
}

/// What making a task comes to: where, on which branch, from what, what is copied, and what runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub project: Project,
    pub name: String,
    pub branch: String,
    /// Where the branch comes from. `base` is what the task is counted against in every case; it is where the branch begins only for a new one.
    pub start: Start,
    /// What it is made from, as it was asked for (a branch, a tag, a commit) or, when it begins at the remote's branch (the local one is behind
    /// it, or there is none), as `origin/<branch>`; and the commit that is.
    pub base: String,
    pub base_commit: String,
    pub path: PathBuf,
    /// Whether APFS Copy-on-Write cloning is enabled for this task.
    pub cow: bool,
}

/// The remote that the branches of a task come from and are counted against: the project's own, whatever it is called (`origin` where there is one, else the only one the project has: `gitops::primary_remote`),
/// and `origin` where there is none, so that the refs of one that is not set up are still read.
fn remote_name(top: &Path) -> String {
    crate::gitops::primary_remote(top).unwrap_or_else(|| "origin".to_string())
}

/// Whether a word that was typed can be passed to git as a name of something: it must not be taken for an option.
fn plain(word: &str) -> bool {
    !word.is_empty() && !word.starts_with('-') && !word.contains(['\0', '\n', '\r'])
}

/// Where a task that is asked to begin at `base` begins, and what it is then called: the commit, and `base` itself or `origin/<base>` when the
/// commit is the remote's (so that the name is one that git finds again, and a task is counted against what it began at: `state_of`).
///
/// A branch that the remote has further on (the local one is an ancestor of it: nobody here has committed on it since) begins where the
/// remote's is, as the last fetch left it; nothing is fetched, there is no network. A local branch that is level with the remote's, ahead of
/// it or gone another way is the person's word and is kept. A tag, a commit and `HEAD` have no remote twin of that name and are kept too. A
/// branch that only the remote has is taken from there.
fn start_of(top: &Path, base: &str) -> Option<(String, String)> {
    let commit_of = |rev: &str| ask(top, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]).ok().filter(|commit| !commit.is_empty());
    let remote = format!("{}/{base}", remote_name(top));
    let theirs = commit_of(&remote);
    let Some(mine) = commit_of(base) else {
        return theirs.map(|commit| (remote, commit));
    };
    if let Some(commit) = theirs
        && commit != mine
        && yes(top, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{base}")])
        && yes(top, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/{remote}")])
        && yes(top, &["merge-base", "--is-ancestor", &mine, &commit])
    {
        return Some((remote, commit));
    }
    Some((base.to_string(), mine))
}

/// What a task would be, or why it cannot: the name is one folder, the base is a commit, the branch is a new one and
/// is a name that git takes, and the folder is not there. Nothing is made.
pub fn plan(project: &Project, name: &str, base: Option<&str>, options: &Options) -> Result<Plan, String> {
    let name = tidy_name(name)?;
    let (base, base_commit) = base_of(project, base)?;
    let branch = match options.branch.as_deref().map(str::trim).filter(|branch| !branch.is_empty()) {
        Some(branch) => branch.to_string(),
        None => branch_for(options.prefix.as_deref(), &name),
    };
    if !plain(&branch) || !says_yes(&project.top, &["check-ref-format", &format!("refs/heads/{branch}")])? {
        return Err(tr_f!("git does not take {branch} as the name of a branch", branch = format!("{branch:?}")));
    }
    if says_yes(&project.top, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")])? {
        return Err(branch_taken_words(&branch));
    }
    plan_in(project, name, branch, Start::New, base, base_commit, options)
}

/// What a task on a branch that is there already would be, or why it cannot: `on` is a branch of this project, or one that only `origin` has (a branch of that name is then
/// made here, where the remote's is, and follows it). A task begins on a pull request's number by no way here: only on a branch. A branch that a worktree has checked out
/// (the project's own folder too) is refused with that folder named, as git does not let one branch be in two. `base` is what the task is counted against (where the
/// project is when none is given), never where the branch begins; `options.branch` is not read. Nothing is made.
pub fn plan_on(project: &Project, name: &str, on: &str, base: Option<&str>, options: &Options) -> Result<Plan, String> {
    let name = tidy_name(name)?;
    let on = on.trim();
    if !plain(on) || !says_yes(&project.top, &["check-ref-format", &format!("refs/heads/{on}")])? {
        return Err(tr_f!("git does not take {name} as the name of a branch", name = format!("{on:?}")));
    }
    let remote = remote_name(&project.top);
    let start = if says_yes(&project.top, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{on}")])? {
        Start::Existing
    } else if says_yes(&project.top, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/{remote}/{on}")])? {
        Start::Remote
    } else {
        return Err(tr_f!("there is no branch called {on}, here or at {remote}", on = on, remote = remote));
    };
    if let Some(holder) = list(&project.top)?.into_iter().find(|entry| entry.branch.as_deref() == Some(on)) {
        return Err(tr_f!("{on} is checked out in {folder} already: git keeps a branch in one folder at a time", on = on, folder = holder.path.display()));
    }
    let (base, base_commit) = base_of(project, base)?;
    plan_in(project, name, on.to_string(), start, base, base_commit, options)
}

/// What a task is counted against, and the commit that is: the base that was asked for, else the branch the project is on, else `HEAD`.
fn base_of(project: &Project, base: Option<&str>) -> Result<(String, String), String> {
    let base = base.map(str::trim).filter(|base| !base.is_empty()).map(str::to_string);
    let base = base.or_else(|| project.branch.clone()).unwrap_or_else(|| "HEAD".to_string());
    if !plain(&base) {
        return Err(tr_f!("{base} is not a branch, a tag or a commit", base = format!("{base:?}")));
    }
    // A branch of the repository, a tag or a commit; and a branch that only the remote has is taken from there.
    start_of(&project.top, &base).ok_or_else(|| {
        if project.without_commits() { tr!(NO_COMMITS).to_string() } else { tr_f!("there is no branch, tag or commit called {base}", base = base) }
    })
}

/// The rest of a plan, the same for every way a branch comes: the folder is a place of its own and is not there, and what is copied to it.
fn plan_in(project: &Project, name: String, branch: String, start: Start, base: String, base_commit: String, options: &Options) -> Result<Plan, String> {
    let path = place(&project.main, &name, options.dir.as_deref()).ok_or(tr!("the project has no place to put a task"))?;
    if crate::os_fs::is_within(&path, &project.top) || crate::os_fs::is_within(&path, &project.main) {
        return Err(tr_f!("{} is inside the project: its files would show as changes of it", path.display()));
    }
    // A project that has `core.longpaths` on has told git to ask Windows for long paths in the form it takes, so that one is not refused here.
    #[cfg(windows)]
    if let Some(words) = too_long_for_windows(&path)
        && ask(&project.top, &["config", "--type=bool", "--get", "core.longpaths"]).as_deref() != Ok("true")
    {
        return Err(words);
    }
    if fs::symlink_metadata(&path).is_ok() {
        return Err(folder_taken_words(path.display()));
    }
    let cow = options.cow.or(project.cow).unwrap_or(cfg!(target_os = "macos"));
    Ok(Plan { project: project.clone(), name, branch, start, base, base_commit, path, cow })
}

// ---- reasons that other code tells apart by their words ----------------------------------------------------------------

// The sentences are the window's language, and code that has to tell what went wrong asks for the sentence and not for a piece of its English: each of these reasons is said by one function,
// which the code that makes the sentence and the code that reads it both call.

/// What stands where the words that vary are when a sentence is made to be read (`is_said`): a character that no sentence has.
const HOLE: &str = "\u{1}";

/// What `look` says of a folder that is in no git repository.
fn no_repository_words(folder: impl std::fmt::Display) -> String {
    tr_f!("{} is not in a git repository", folder)
}

/// What `archive` says of a folder that git does not list as a worktree of the project.
fn no_task_words(folder: impl std::fmt::Display) -> String {
    tr_f!("{} is not a worktree of this project", folder)
}

/// What `plan` says of a branch that is taken.
fn branch_taken_words(branch: impl std::fmt::Display) -> String {
    tr_f!("a branch called {branch} is there already: another name, or archive the task that has it", branch = branch)
}

/// What `plan` says of a folder that is taken.
fn folder_taken_words(folder: impl std::fmt::Display) -> String {
    tr_f!("{} is there already: another name", folder)
}

/// Whether `why` says `told`, a sentence made with `HOLE` where the name stands: what comes before the hole and what comes after it are there, in that order, and what is between them is not asked.
fn is_said(why: &str, told: &str) -> bool {
    let Some((before, after)) = told.split_once(HOLE) else { return false };
    why.find(before).is_some_and(|at| why[at + before.len()..].contains(after))
}

/// Whether `why` is what `look` says of a folder that is in no git repository.
pub fn is_no_repository(why: &str) -> bool {
    is_said(why, &no_repository_words(HOLE))
}

/// Whether `why` is what `archive` says of a folder that git does not list as a worktree of the project.
pub(crate) fn is_no_task(why: &str) -> bool {
    is_said(why, &no_task_words(HOLE))
}

/// Whether `why` is what `plan` says of a name that is taken: the folder of the new task is there already, or a branch of its name is.
pub fn is_name_taken(why: &str) -> bool {
    is_said(why, &branch_taken_words(HOLE)) || is_said(why, &folder_taken_words(HOLE))
}

// ---- making it -------------------------------------------------------------------------------------------------------

/// The folder where git keeps what is its own of a linked worktree: the file `.git` of the worktree says where.
fn git_dir_of(worktree: &Path) -> Option<PathBuf> {
    let git = worktree.join(".git");
    if git.is_dir() {
        return Some(git);
    }
    let text = crate::os_fs::read_note(&git)?;
    let target = Path::new(text.lines().next()?.trim().strip_prefix("gitdir:")?.trim());
    let found = if target.is_absolute() { target.to_path_buf() } else { worktree.join(target) };
    crate::os_fs::canonical(&found).ok().filter(|dir| dir.is_dir())
}

/// What is kept of a task in git's folder for it: that it is Cursio's, and what it was made from.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
struct Marker {
    name: String,
    base: String,
    branch: String,
    /// When, in seconds of the epoch.
    made: u64,
    /// The branch was there before the task and is somebody's own (`Start::Existing`): archiving takes the folder and never the branch. A task that was made before this
    /// was kept has none of its branches so, as every branch of those was made for the task.
    adopted: bool,
    /// The files that were copied to it: they are not work of the task, and are not counted among its changes, as long as each is
    /// as it was copied (`manifest`).
    copied: Vec<String>,
    /// What each file that was copied held when it was copied, by its path (`digest_of`). A copy that holds that still is the project's
    /// own file, as it was: git counts it as something to lose since it does not have it, and the task does not, so it is not counted
    /// and is taken away before git is asked to remove the folder (`archive`). A copy that was written to is work, and is. A task that
    /// was made before this was kept has none, and its copies are taken as they always were.
    manifest: BTreeMap<String, String>,
}

/// The marker, whole or not at all: it is written a second time when the files that were copied are known, and a plain write that
/// the disk cuts leaves a marker that does not read, and a task that is no longer known as Cursio's. The folder is git's and is there
/// or the task is gone: a write that makes folders would make one for a task that is not there.
fn write_marker(admin: &Path, marker: &Marker) -> Result<(), String> {
    let text = toml::to_string(marker).map_err(|error| error.to_string())?;
    if !admin.is_dir() {
        return Err(crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    }
    crate::atomic_file::write(&admin.join(MARKER), text.as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| crate::io_words::why(&error))
}

/// The most of a marker that is read: it lists the files that were copied to the task, a few lines for each, and a file of more than this is not
/// one that Cursio wrote.
const MOST_MARKER: u64 = 4 << 20;

fn read_marker(admin: &Path) -> Option<Marker> {
    toml::from_str(&crate::os_fs::read_plain(&admin.join(MARKER), MOST_MARKER)?).ok()
}

/// The task, made: git has the worktree on its branch, and Cursio has the mark that it is its own.
pub struct Created {
    pub path: PathBuf,
    pub branch: String,
}

/// What a Worktree that could not be made is told as: the line git gave, and, for a refusal that reads as the disk being read-only or the write not allowed, when
/// the command runs under Claude Code (it sets `CLAUDECODE` in the shell of its tools), what a sandbox that the person turned on there does and the two ways round it. The
/// sandbox makes the project's own `.git` read-only to the commands that Claude runs, and `git worktree add` writes into it (as a helper's commit does, in its own
/// Worktree); `worktree_new` is a tool, which is no command of Claude's shell, and `sandbox.excludedCommands` is Claude's own list of the commands it does not fence.
/// Under any other agent, and for any other refusal, the line is git's alone.
fn cannot_make(complaint: &str, under_claude: bool) -> String {
    let lower = complaint.to_lowercase();
    let refused_to_write = lower.contains("read-only file system") || lower.contains("operation not permitted");
    if under_claude && refused_to_write {
        tr_f!(
            "cannot make a worktree of the project: {complaint} (if Claude's sandbox is on, it makes the project read-only to this command: use the `worktree_new` tool, or put `cursio` in `sandbox.excludedCommands`)",
            complaint = complaint
        )
    } else {
        tr_f!("cannot make a worktree of the project: {complaint}", complaint = complaint)
    }
}

/// How long to wait before each new ask when `git worktree add` ran into another one that ran at the same moment (`raced_with_another_add`): the other is whole in a few
/// milliseconds, so the first pause is short and the last is the longest that a person does not notice in the making of a task.
const RACE_PAUSES: [Duration; 3] = [Duration::from_millis(120), Duration::from_millis(400), Duration::from_millis(1200)];

/// Whether `complaint` (what `Said::complaint` makes of git's words) is the failure of an add that went through the folder of worktrees at the moment another add had made the folder of
/// its own and not yet written the files in it: `failed to read .git/worktrees/ID/commondir` (or `gitdir`), and on a Mac the reason that follows is `Undefined error: 0`, a read that came
/// back empty. Git 2.50.1 does it about once in nine hundred adds that run ten or more at a time (several tasks made at once, as an agent that starts helpers does); the other add is
/// whole a moment later and the same words then go through, so such a failure is asked again and no other is.
fn raced_with_another_add(complaint: &str) -> bool {
    let lower = complaint.to_lowercase();
    lower.contains("failed to read") && lower.contains("worktrees") && (lower.contains("commondir") || lower.contains("gitdir"))
}

/// Asks `attempt` (given the number of the ask, from 0) and, for as long as it ends in the failure of a raced add, asks again after each of `pauses`: the last answer is the one given
/// back, whole or not. An error of running git at all (`Err`) is given back at once, and so is any other failure of git.
fn add_again(pauses: &[Duration], mut attempt: impl FnMut(usize) -> Result<Said, String>) -> Result<Said, String> {
    let mut said = attempt(0)?;
    for (round, pause) in pauses.iter().enumerate() {
        if said.ok || !raced_with_another_add(&said.complaint()) {
            break;
        }
        std::thread::sleep(*pause);
        said = attempt(round + 1)?;
    }
    Ok(said)
}

/// The first part of the path above a Worktree's folder that is there and is no folder: a file, or a link that leads nowhere, where the folders for the Worktree are to be made. Only looked at; nothing is made.
fn stands_in_the_way(path: &Path) -> Option<PathBuf> {
    let there = path.ancestors().skip(1).find(|part| fs::symlink_metadata(part).is_ok())?;
    (!fs::metadata(there).is_ok_and(|meta| meta.is_dir())).then(|| there.to_path_buf())
}

/// A branch that `create` made for a Worktree, and the commit that it made it at.
struct Branched {
    name: String,
    at: String,
}

/// Makes the new branch of a Worktree (`Start::New`) by a step of its own: that is what `git worktree add -b` does first, inside itself, and it leaves the branch where it is when the folder then cannot be made.
/// Done apart, git's answer is the proof that THIS call made the branch: git makes a branch only where none is, and says no to a name that is taken, whoever took it and whatever commit it is at. The branch is then
/// this call's to take away (`drop_unused_branch`), and a branch that anyone else made is never that one. Where no branch is made here (a branch that is there, or the remote's), there is none.
fn make_branch(plan: &Plan, under_claude: bool) -> Result<Option<Branched>, String> {
    if plan.start != Start::New {
        return Ok(None);
    }
    let said = run(&plan.project.main, &["branch", "--", &plan.branch, &plan.base_commit], GIT_PATIENCE)?;
    if !said.ok {
        return Err(cannot_make(&said.complaint(), under_claude));
    }
    Ok(Some(Branched { name: plan.branch.clone(), at: plan.base_commit.clone() }))
}

/// Takes away the branch that `create` made for a Worktree that then could not be made, so that the next try has the name: a name that was asked for is still free, and one that was made from the words of a task is not
/// given a number. Only where nothing says it is anybody's yet: no folder has it checked out (a Worktree that git made whole and then failed on, in a hook, is one; a look at the folders that gives no answer keeps the
/// branch), and it is at the commit it was made at, which the delete itself is asked to hold to, so that a commit on it, or a move of it, in the meantime is somebody's work and is kept. The same commit alone says nothing
/// of who made it; that is `make_branch`'s answer.
fn drop_unused_branch(main: &Path, made: &Branched) {
    let in_use = list(main).map_or(true, |entries| entries.iter().any(|entry| entry.branch.as_deref() == Some(made.name.as_str())));
    if !in_use {
        let _ = run(main, &["update-ref", "-d", &format!("refs/heads/{}", made.name), &made.at], GIT_QUICK);
    }
}

/// The folder of a task, on a branch of its own that begins where the base is (`git branch`, then `git worktree add`). No network: the base is what the repository has. The task is marked as Cursio's. A refusal leaves the
/// project as it was found: a file where the folders for the Worktree are to be made is said before anything is made, and the branch that was made for a folder that then could not be is taken away again
/// (`drop_unused_branch`), so that the same words, or the same name, are tried again as they were.
///
/// Git's parallel checkout (`-c checkout.workers=-1`, a thread for each logical core) was measured for this very call and is NOT given (b2987, 2026-11-20). Git 2.50.1 on a Mac with ten cores, a scratch clone
/// of this repository's `main` (5,580 tracked files), ten runs of each turn about, the folder and the branch gone and `git worktree prune` run before every run, the page cache warm and the machine busy
/// (a load of 6 to 8): the median of `git worktree add -b` was 0.887 s as it is run here (0.758 to 1.177) and 0.613 s with the flag (0.528 to 0.727), a saving of 0.27 s, at 2.25 s of processor time against
/// 0.83 s. A saving of a quarter of a second does not pay for nearly three times the processor time, so the call stays as it is; a repository with many more files than this one is the case to measure
/// again before the flag is added.
pub fn create(plan: &Plan) -> Result<Created, String> {
    let under_claude = std::env::var_os("CLAUDECODE").is_some_and(|set| !set.is_empty());
    // Git makes the branch before it makes the folder, and a folder that cannot be made (a file stands where the holder of the Worktrees is to be) stops it with the branch made: the next try then found the name
    // taken, or was given the next number. The one thing that is known before git is asked is said first.
    if let Some(thing) = stands_in_the_way(&plan.path) {
        return Err(cannot_make(&tr_f!("{path} is not a folder", path = thing.display()), under_claude));
    }
    // Git is given the folder in the spelling it takes: the long one of Windows (`\\?\C:\...`) that a folder that was read from the disk has is
    // taken by it for a remote, or it cannot make the folders under it.
    let path = crate::os_fs::plain(&plan.path).to_string_lossy().into_owned();
    let remote = format!("{}/{}", remote_name(&plan.project.top), plan.branch);
    let branched = make_branch(plan, under_claude)?;
    let args: Vec<&str> = match plan.start {
        // The branch is there (`make_branch` made a new one): the folder is made on it as it is.
        Start::New | Start::Existing => vec!["worktree", "add", "--", &path, &plan.branch],
        // The branch is the remote's: one of that name is made here at the remote's commit, and follows it.
        Start::Remote => vec!["worktree", "add", "--track", "-b", &plan.branch, "--", &path, &remote],
    };
    let said = add_again(&RACE_PAUSES, |_| run(&plan.project.main, &args, GIT_PATIENCE));
    let failed = match said {
        Ok(said) if said.ok => None,
        Ok(said) => Some(cannot_make(&said.complaint(), under_claude)),
        // Git did not run, or did not answer in time: told as it was.
        Err(error) => Some(error),
    };
    if let Some(error) = failed {
        if let Some(branched) = &branched {
            drop_unused_branch(&plan.project.main, branched);
        }
        return Err(error);
    }
    mark(plan)
}

/// The Worktree that git made at the folder of `plan`, marked as a task of Cursio's. Git is not asked for anything and nothing else is written, so a Worktree that git made whole and then stopped on
/// is marked here when a Retry goes on in it (`halt::resume`).
fn mark(plan: &Plan) -> Result<Created, String> {
    // The path git made, however the system names it, and the mark.
    let made = crate::os_fs::canonical(&plan.path).unwrap_or_else(|_| plan.path.clone());
    let admin = git_dir_of(&made).ok_or(tr!("git made the worktree and did not say where it keeps it"))?;
    let marker = Marker {
        name: plan.name.clone(),
        base: plan.base.clone(),
        branch: plan.branch.clone(),
        made: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs()),
        adopted: plan.start == Start::Existing,
        copied: Vec::new(),
        manifest: BTreeMap::new(),
    };
    write_marker(&admin, &marker).map_err(|error| tr_f!("the worktree is made but could not be marked as a task: {error}", error = error))?;
    Ok(Created { path: made, branch: plan.branch.clone() })
}

/// What was copied to a task, and what was not and why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Carried {
    pub copied: Vec<String>,
    /// Heavy untracked cache folders cloned via APFS Copy-on-Write (`clonefile(2)` / `cp -cR`).
    pub cloned: Vec<String>,
    pub skipped: Vec<(String, String)>,
}

/// Outcome of attempting an APFS Copy-on-Write clone (`clonefile(2)` / `cp -cR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CowOutcome {
    /// Cloned instantaneously with Copy-on-Write. Only a Mac makes one, so no other system has this to say.
    #[cfg(any(target_os = "macos", test))]
    Cloned,
    /// Cross-device (`EXDEV`), non-APFS (`ENOTSUP`), or disabled; caller falls back or skips.
    Unsupported,
}

impl CowOutcome {
    /// Whether the clone was made.
    fn was_cloned(self) -> bool {
        #[cfg(any(target_os = "macos", test))]
        {
            self == CowOutcome::Cloned
        }
        #[cfg(not(any(target_os = "macos", test)))]
        {
            false
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Forces `try_clonefile` to report `CowOutcome::Unsupported` so tests can exercise non-APFS / cross-volume fallback.
    static TEST_FORCE_NO_COW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Attempts to clone `from` to `to` using macOS APFS Copy-on-Write (`clonefile(2)` with `cp -cR` fallback for trees).
/// Never follows symlinks at the root (`CLONE_NOFOLLOW`), and returns `Ok(CowOutcome::Unsupported)` when across
/// filesystems (`EXDEV`) or on a volume that does not support `clonefile`.
pub fn try_clonefile(from: &Path, to: &Path) -> Result<CowOutcome, String> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(tr!("it is there already").to_string());
    }
    #[cfg(test)]
    if TEST_FORCE_NO_COW.with(std::cell::Cell::get) {
        return Ok(CowOutcome::Unsupported);
    }
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let from_c = CString::new(from.as_os_str().as_bytes()).map_err(|_| tr!("invalid source path").to_string())?;
        let to_c = CString::new(to.as_os_str().as_bytes()).map_err(|_| tr!("invalid target path").to_string())?;
        // SAFETY: `from_c` and `to_c` are valid NUL-terminated paths; `CLONE_NOFOLLOW` (0x0001) refuses to follow a symlink at the root.
        const CLONE_NOFOLLOW: u32 = 0x0001;
        let rc = unsafe { libc::clonefile(from_c.as_ptr(), to_c.as_ptr(), CLONE_NOFOLLOW) };
        if rc == 0 {
            return Ok(CowOutcome::Cloned);
        }
        let err = std::io::Error::last_os_error();
        match err.raw_os_error() {
            Some(libc::EEXIST) => return Err(tr!("it is there already").to_string()),
            Some(libc::EXDEV | libc::ENOTSUP | libc::EOPNOTSUPP | libc::ENOSYS | libc::EINVAL) => {
                return Ok(CowOutcome::Unsupported);
            }
            _ => {}
        }
        if from.is_dir() {
            let status = Command::new("/bin/cp")
                .args(["-cR", "--"])
                .arg(from)
                .arg(to)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if status.is_ok_and(|s| s.success()) {
                return Ok(CowOutcome::Cloned);
            }
            let _ = fs::remove_dir_all(to);
        }
        Ok(CowOutcome::Unsupported)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (from, to);
        Ok(CowOutcome::Unsupported)
    }
}

/// Copies the files that a project keeps out of git and a task needs (`.env` and the like, and the ones the project's
/// file lists: `Project::carry` is that list, which is also what the form shows before anything is made), by their
/// paths from `top`, to the same paths in `new`. Never over a file that is there. A file that is a link is followed
/// only when it stays in the project; `.git` is never touched; a path that climbs is refused. The copy is made private
/// first and has the mode of the original last, so that what is secret is not readable for a moment.
pub fn carry_env(top: &Path, new: &Path, list: &[String]) -> Carried {
    carry_env_with_cow(top, new, list, cfg!(target_os = "macos"))
}

/// Like [`carry_env`], using APFS Copy-on-Write when `cow` is true and falling back to a byte copy when unsupported.
pub fn carry_env_with_cow(top: &Path, new: &Path, list: &[String], cow: bool) -> Carried {
    let mut done = Carried::default();
    let (Ok(top), Ok(new)) = (crate::os_fs::canonical(top), crate::os_fs::canonical(new)) else {
        done.skipped.push((String::new(), tr!("the folders are not there").to_string()));
        return done;
    };
    for name in list {
        let Some(relative) = safe_relative(name) else {
            done.skipped.push((name.clone(), tr!("it is not a path inside the project").to_string()));
            continue;
        };
        match carry_one(&top, &new, &relative, cow) {
            Ok(()) => done.copied.push(name.clone()),
            Err(why) => done.skipped.push((name.clone(), why)),
        }
    }
    done
}

/// Whether `folder`, with its links followed, is `root` or lies under it. `root` is a place that `canonical` said, and so is what is asked about: a deep folder is
/// said in the long spelling (`\\?\C:\...`) that the short place of its root has not, and `os_fs::is_within` reads the two alike where `Path::starts_with` does not.
fn really_inside(folder: &Path, root: &Path) -> bool {
    crate::os_fs::canonical(folder).is_ok_and(|real| crate::os_fs::is_within(&real, root))
}

fn ensure_parent_inside(new: &Path, relative: &Path) -> Result<(), String> {
    let to = new.join(relative);
    if let Some(folder) = to.parent() {
        // Each folder on the way is looked at before the next is made: a link among them (the project can have one in its
        // files) that leaves the task would take the making of the folders out of it, and the check of the end comes too late.
        let mut at = new.to_path_buf();
        for part in relative.parent().into_iter().flat_map(Path::components) {
            at.push(part);
            match fs::symlink_metadata(&at) {
                Ok(meta) if meta.is_dir() => {}
                Ok(meta) if meta.file_type().is_symlink() => {
                    if !crate::os_fs::canonical(&at).is_ok_and(|real| crate::os_fs::is_within(&real, new) && real.is_dir()) {
                        return Err(tr!("its place in the task is a link that leaves it").to_string());
                    }
                }
                Ok(_) => return Err(tr!("its place in the task is not a folder").to_string()),
                Err(_) => fs::create_dir(&at).map_err(|error| crate::io_words::why(&error))?,
            }
        }
        // A folder of the new worktree that is a link must not take the file out of it.
        if !really_inside(folder, new) {
            return Err(tr!("its place in the task is a link that leaves it").to_string());
        }
    }
    Ok(())
}

fn carry_one(top: &Path, new: &Path, relative: &Path, cow: bool) -> Result<(), String> {
    let from = crate::os_fs::canonical(top.join(relative)).map_err(|_| tr!("it is not there").to_string())?;
    if !crate::os_fs::is_within(&from, top) {
        return Err(tr!("it is a link that leaves the project").to_string());
    }
    let meta = fs::metadata(&from).map_err(|error| crate::io_words::why(&error))?;
    if !meta.is_file() {
        return Err(tr!("it is not a file").to_string());
    }
    if meta.len() > MOST_COPIED {
        return Err(tr!("it is too big to be one of these").to_string());
    }
    ensure_parent_inside(new, relative)?;
    let to = new.join(relative);
    if fs::symlink_metadata(&to).is_ok() {
        return Err(tr!("it is there already").to_string());
    }
    let mode = meta.permissions().mode() & 0o7777;
    if cow && try_clonefile(&from, &to).is_ok_and(CowOutcome::was_cloned) {
        if let Err(error) = crate::os_fs::set_mode(&to, mode) {
            let _ = fs::remove_file(&to);
            return Err(crate::io_words::why(&error));
        }
        return Ok(());
    }
    let mut source = fs::File::open(&from).map_err(|error| crate::io_words::why(&error))?;
    let mut target = match fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&to) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Err(tr!("it is there already").to_string()),
        Err(error) => return Err(crate::io_words::why(&error)),
    };
    let copied = std::io::copy(&mut source, &mut target)
        .map_err(|error| crate::io_words::why(&error))
        .and_then(|_| crate::os_fs::set_mode(&to, mode).map_err(|error| crate::io_words::why(&error)));
    if let Err(error) = copied {
        let _ = fs::remove_file(&to);
        return Err(error);
    }
    Ok(())
}

/// What some bytes hold, in a word that is the same in every build and on every computer (a task is kept for days, and across updates
/// of Cursio, which `DefaultHasher` does not promise to survive): their count, and their 64-bit FNV-1a hash. It tells a copy that is as
/// it was copied from one that was written to; it is no defence against somebody who means to deceive, which a file of the person's own
/// does not need.
fn digest_of_bytes(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{:x}-{hash:016x}", bytes.len())
}

/// What the file at `path` holds (`digest_of_bytes`), when it is a plain file of the size that is copied: a link, a folder or a file
/// that has grown past that is none of what was copied.
fn digest_of(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MOST_COPIED {
        return None;
    }
    fs::read(path).ok().map(|bytes| digest_of_bytes(&bytes))
}

/// Clones heavy untracked cache folders (`target`, `node_modules`, `.venv`, `.next`, plus any in `.cursio/worktree.toml`)
/// from the project into `new` using APFS Copy-on-Write (`clonefile(2)`). When `cow` is false or the filesystem does not
/// support CoW (e.g. across volumes), caches are skipped rather than deep-copied.
pub fn clone_caches(project: &Project, new: &Path, cow: bool, stop: &Stop) -> Vec<String> {
    if !cow || project.caches.is_empty() {
        return Vec::new();
    }
    let (Ok(top), Ok(new)) = (crate::os_fs::canonical(&project.top), crate::os_fs::canonical(new)) else {
        return Vec::new();
    };
    let main = crate::os_fs::canonical(&project.main).unwrap_or_else(|_| top.clone());
    let mut cloned = Vec::new();
    for name in &project.caches {
        if stop.asked() {
            break;
        }
        let Some(relative) = safe_relative(name) else { continue };
        let source = if fs::symlink_metadata(top.join(&relative)).is_ok_and(|meta| meta.is_dir()) {
            top.join(&relative)
        } else if fs::symlink_metadata(main.join(&relative)).is_ok_and(|meta| meta.is_dir()) {
            main.join(&relative)
        } else {
            continue;
        };
        let Ok(real) = crate::os_fs::canonical(&source) else { continue };
        if !crate::os_fs::is_within(&real, &top) && !crate::os_fs::is_within(&real, &main) {
            continue;
        }
        if ensure_parent_inside(&new, &relative).is_err() {
            continue;
        }
        let to = new.join(&relative);
        if fs::symlink_metadata(&to).is_ok() {
            continue;
        }
        if try_clonefile(&real, &to).is_ok_and(CowOutcome::was_cloned) {
            cloned.push(name.clone());
        }
    }
    cloned
}

/// How the project's setup ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setup {
    /// Nothing was to be run, or it was not wanted.
    Nothing,
    Done { command: String, log: PathBuf },
    /// It did not end well, or not in time: what was wrong, and where what it said is.
    Failed { command: String, why: String, log: PathBuf },
    /// It was ended on request while it ran: what it did is where it left it, and what it said is in the log.
    Stopped { command: String, log: PathBuf },
}

/// Where the setup's words are kept: in git's folder for the task, away from its files, and gone with it.
fn log_of(new: &Path, name: &str) -> PathBuf {
    match git_dir_of(new) {
        Some(admin) => admin.join(SETUP_LOG),
        None => log_apart(name),
    }
}

/// Where the words of a command are kept when git has no folder of its own for the task, or when they have to be there after the task is gone
/// (what runs as a Worktree is taken away): the temp folder. A test build keeps these with the other folders of the test process, which go when it ends.
fn log_apart(name: &str) -> PathBuf {
    #[cfg(test)]
    let folder = {
        let folder = crate::testkit::scratch::process_dir("setup-logs");
        let _ = fs::create_dir_all(&folder);
        folder
    };
    #[cfg(not(test))]
    let folder = std::env::temp_dir();
    private_log_in(&folder, name)
}

/// A log of its own, made here and now: a name that is known beforehand (a name and a process) is a name that someone else
/// on the computer can have made first, as a link to a file of the person's, which the setup would then write over. The file is
/// made as a new one (and with a part of its name that is not guessed), and is the person's alone.
fn private_log_in(folder: &Path, name: &str) -> PathBuf {
    use std::hash::{BuildHasher as _, Hasher as _};
    let mut path = PathBuf::new();
    for _ in 0..100 {
        // `RandomState` is seeded from what the system gives for random numbers, and by each use differently.
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u32(std::process::id());
        path = folder.join(format!("cursio-setup-{name}-{}-{:08x}.log", std::process::id(), hasher.finish() as u32));
        match fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
            Ok(_) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            // Not made: the setup's own opening of it says why when it is not there.
            Err(_) => return path,
        }
    }
    path
}

#[cfg(test)]
thread_local! {
    /// The shell a test runs a setup with: the tests do not read the rc files of whoever runs them.
    static TEST_SHELL: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The shell that runs the project's setup, and how it is asked to: the person's own zsh or bash, as a terminal
/// has it, so that the PATH is the one a terminal has (a version manager is applied there and nowhere else); a plain
/// `sh` for any other.
fn setup_shell() -> (PathBuf, Vec<&'static str>) {
    #[cfg(test)]
    if TEST_SHELL.with(|shell| shell.borrow().is_some()) {
        return (PathBuf::from("/bin/sh"), vec!["-c"]);
    }
    let own = crate::os_paths::login_shell_path().filter(|shell| {
        shell.is_absolute() && matches!(shell.file_name().and_then(|name| name.to_str()), Some("zsh" | "bash"))
    });
    match own {
        Some(shell) => {
            let flags = crate::os_shell::login_args(&shell);
            (shell, flags)
        }
        None => {
            let shell = crate::os_shell::plain_shell();
            let flags = crate::os_shell::command_args(&shell);
            (shell, flags)
        }
    }
}

/// Runs the project's setup in the new folder: its words go to a log, it is given a time, and what it was started
/// with (a group of its own) is ended with it. It runs with what the person's terminal would give it, and with
/// `CURSIO_WORKTREE`, `CURSIO_ROOT` and `CURSIO_TASK` to say where it is.
pub fn setup(new: &Path, top: &Path, name: &str, command: &str, patience: Duration, stop: &Stop) -> Setup {
    let (shell, flags) = setup_shell();
    run_setup(&shell, &flags, new, top, name, command, patience, stop)
}

/// Ends the group that a setup was started as, as closing a terminal ends what runs in it: a hang-up for a program that tidies
/// up when it gets one (an install that takes its lock away), a moment for it to go, and then the kill for what is left. The
/// leader is waited for here, so that its number is not another's while the group is signalled.
fn end_group(child: &mut Child, group: crate::os_process::Pid) {
    // Windows has no hang-up to say to a group, so a program that tidies up on one has nothing to hear there, and no moment is given for it: the group is
    // ended at once.
    let until = Instant::now() + if cfg!(windows) { Duration::ZERO } else { STOP_GRACE };
    let mut said: Option<Instant> = None;
    while Instant::now() < until {
        // The hang-up is said again every 100 ms while anyone is left, so that a program that was being started as the first one went
        // out (a fork that had not finished) hears it too; not every poll, a program that tidies up on it is not to be hit 150 times.
        if said.is_none_or(|at| at.elapsed() >= Duration::from_millis(100)) {
            // To the group of the process that was just started, which is its own session and is not waited for yet; a program that was
            // stopped would not hear the hang-up, so it is told to go on as well.
            let _ = crate::os_process::hang_up_group(group);
            said = Some(Instant::now());
        }
        // The leader is taken in as soon as it has gone; the group is empty when signal 0 finds no one in it.
        let _ = child.try_wait();
        if !crate::os_process::is_group_alive(group) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = crate::os_process::kill_hard_group(group);
    // Where the group could not be ended (a leader that the system will not open), the program that leads it is: the one thing `std` can do.
    #[cfg(windows)]
    let _ = child.kill();
    let _ = child.wait();
}

/// The command that the person gave for a Worktree (`worktree_made_command` when one is made, `worktree_removed_command` before one is taken
/// away), run as the project's setup is: the same shell, the same variables, a group of its own that is ended with it. Its words are kept in the
/// temp folder and not in git's folder for the task, which is gone when the task is: what it said of a removal has to be there afterwards.
pub fn run_own(new: &Path, top: &Path, name: &str, command: &str, patience: Duration, stop: &Stop) -> Setup {
    let (shell, flags) = setup_shell();
    run_command(&shell, &flags, new, top, name, command, patience, stop, log_apart(name))
}

#[allow(clippy::too_many_arguments)]
fn run_setup(shell: &Path, flags: &[&str], new: &Path, top: &Path, name: &str, command: &str, patience: Duration, stop: &Stop) -> Setup {
    run_command(shell, flags, new, top, name, command, patience, stop, log_of(new, name))
}

/// `command` as the shell of a setup reads it. A line of one program that npm made a shim of (`npm install`: a `.cmd` with a `.ps1` beside it, which PowerShell takes first and a
/// computer that has not allowed scripts, as Windows has it by default, refuses) goes through `cmd /c`, found where an agent is; a line that begins in quotes is a string to PowerShell
/// and no command (`"C:\Program Files\x.exe" --a`), and the call operator makes it the one it was written as (`os_shell::launch_line_for_c`, the spelling of a line that starts an agent). The setup runs in
/// the Worktree `folder`, whose files are the project's: `cmd` looks in the folder it is in before the PATH and PowerShell does not look there at all, so a project that holds a program of the name of a shim
/// has the shim named by its ending for PowerShell, and a program of an agent's name that `cmd` would run from the project is given the file that was chosen, by its path. An error is the words of a line that
/// is not run because the file that `cmd` would run is no one that was chosen.
#[cfg(windows)]
fn setup_line(shell: &Path, command: &str, folder: &Path) -> Result<String, String> {
    setup_line_in(shell, command, |name| crate::agents::find(name, &crate::agents::search_dirs()), crate::os_shell::held_in(Some(folder)))
}

/// What a Unix reads: the line as it was written, spelt for the shell.
#[cfg(not(windows))]
fn setup_line(shell: &Path, command: &str, folder: &Path) -> Result<String, String> {
    let _ = folder;
    Ok(crate::limits::spelt_for(shell, command))
}

/// `setup_line` where `found` says where a bare name is and `held` whether the folder that the setup runs in has a program of a name.
#[cfg(any(windows, test))]
fn setup_line_in(shell: &Path, command: &str, found: impl Fn(&str) -> Option<PathBuf>, held: impl Fn(&str) -> bool) -> Result<String, String> {
    crate::os_shell::launch_line_for_c(shell, command, found, held).map_err(|refused| refused.why())
}

/// `setup_line` for a folder that holds no program of the names that `found` has.
#[cfg(test)]
fn setup_line_with(shell: &Path, command: &str, found: impl Fn(&str) -> Option<PathBuf>) -> String {
    crate::os_shell::start_line_for(shell, command, found)
}

/// `run_setup` with the log that its words go to given.
#[allow(clippy::too_many_arguments)]
fn run_command(shell: &Path, flags: &[&str], new: &Path, top: &Path, name: &str, command: &str, patience: Duration, stop: &Stop, log: PathBuf) -> Setup {
    let failed = |why: String| Setup::Failed { command: command.to_string(), why, log: log.clone() };
    let file = match fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&log) {
        Ok(file) => file,
        Err(error) => return failed(tr_f!("cannot keep its words in {}: {}", log.display(), crate::io_words::why(&error))),
    };
    use std::io::Write as _;
    let _ = writeln!(&file, "$ {command}");
    let (Ok(out), Ok(err)) = (file.try_clone(), file.try_clone()) else {
        return failed(tr!("cannot keep its words").to_string());
    };
    let line = match setup_line(shell, command, new) {
        Ok(line) => line,
        Err(why) => {
            let _ = writeln!(&file, "{why}");
            return failed(why);
        }
    };
    let mut process = crate::os_exec::command(shell);
    process.args(flags);
    crate::os_shell::push_line(&mut process, shell, &line);
    process
        .current_dir(new)
        .env("CURSIO_WORKTREE", new)
        .env("CURSIO_ROOT", top)
        .env("CURSIO_TASK", name)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err));
    // The shell has a session of its own, so that all that it starts can be ended with it, and no terminal to disturb.
    crate::os_process::lead_session(&mut process);
    let mut child = match process.spawn() {
        Ok(child) => child,
        Err(error) => return failed(tr_f!("cannot run {}: {}", shell.display(), crate::io_words::why_not_run(shell.display(), &error))),
    };
    let group = child.id() as crate::os_process::Pid;
    let deadline = Instant::now() + patience;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            // Asked to stop: it and what it started are ended, and what it had said stays in the log.
            Ok(None) if stop.asked() => {
                end_group(&mut child, group);
                let _ = writeln!(&file, "(stopped: it was asked to)");
                return Setup::Stopped { command: command.to_string(), log };
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => break None,
        }
    };
    // Whatever it left running goes with it: the group of the process that was just started, which is its own session.
    let _ = crate::os_process::kill_hard_group(group);
    match status {
        Some(status) if status.success() => Setup::Done { command: command.to_string(), log },
        Some(status) => failed(match status.code() {
            Some(code) => tr_f!("exited with code {code}", code = code),
            None => tr!("it was ended by a signal").to_string(),
        }),
        None => {
            #[cfg(windows)]
            let _ = child.kill();
            let _ = child.wait();
            failed(tr_f!("it did not end in {}", crate::elapsed::span(patience.as_secs().max(1))))
        }
    }
}

/// What making a task did.
#[derive(Debug, PartialEq, Eq)]
pub struct Made {
    pub path: PathBuf,
    pub branch: String,
    pub carried: Carried,
    pub setup: Setup,
    /// What the command that the person gave for a new Worktree came to (`run_own`): nothing where they gave none or the making was stopped.
    pub own: Setup,
    /// What did not go as it should, though the task is made.
    pub notes: Vec<String>,
}

/// Makes the task: the worktree, the files, and (when it is asked for and the project says one) the setup. A setup
/// that fails does not undo the task: it is made, and what the setup said is where its log is.
#[cfg(test)] // only its tests call it: the window makes a task in two parts, `make_files_unless` and `make_setup_with`
pub fn make(plan: &Plan, run_setup: bool) -> Result<Made, String> {
    let made = make_files(plan)?;
    Ok(if run_setup { make_setup(plan, made) } else { made })
}

/// The first part of making a task, which is quick: the worktree and the files that go to it. The window does the
/// second part after it has said that it is next, since that one can take minutes.
pub fn make_files(plan: &Plan) -> Result<Made, String> {
    make_files_unless(plan, &Stop::default())
}

#[cfg(test)]
thread_local! {
    /// Lets git use its `file` transport for the submodules of a test's repository, which git itself refuses for a submodule that is cloned
    /// from a folder of this computer (`protocol.file.allow`). Production never loosens what git decides there.
    static TEST_FILE_TRANSPORT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How long the submodules of a new task have to be filled: they are cloned, and a big one takes minutes.
const SUBMODULE_PATIENCE: Duration = Duration::from_secs(600);

/// Why a git that fills submodules failed: its first `fatal:` line, which is the cause. The first line of what it writes is only
/// `Cloning into ...`, and the last says that the clone failed.
fn fatal_of(said: &Said) -> String {
    said.err.lines().map(str::trim).find_map(|line| line.strip_prefix("fatal: ")).map_or_else(|| said.complaint(), str::to_string)
}

/// Fills the submodules of a new task. `git worktree add` leaves the folder of each one empty, so a task of a project that has some began
/// with nothing in them, and a build or a test that read one failed for a reason that was none of the task's. Git is asked only when the
/// project has a `.gitmodules` (a project with none costs no call) and the making was not asked to stop. A submodule that cannot be fetched
/// (no network, no access, a transport that git refuses) never stops the task: its folder stays empty, and the answer is a note that says
/// so, and why, in the words of the other notes. A step of git that has begun is let finish (`Stop`), within `SUBMODULE_PATIENCE`.
fn fill_submodules(new: &Path, stop: &Stop) -> Option<String> {
    if stop.asked() || !fs::symlink_metadata(new.join(".gitmodules")).is_ok_and(|meta| meta.is_file()) {
        return None;
    }
    let mut args: Vec<&str> = Vec::new();
    #[cfg(test)]
    if TEST_FILE_TRANSPORT.with(std::cell::Cell::get) {
        args.extend(["-c", "protocol.file.allow=always"]);
    }
    args.extend(["submodule", "update", "--init", "--recursive"]);
    match run(new, &args, SUBMODULE_PATIENCE) {
        Ok(said) if said.ok => None,
        Ok(said) => Some(tr_f!("the submodules are left empty: {}", fatal_of(&said))),
        Err(error) => Some(tr_f!("the submodules are left empty: {error}", error = error)),
    }
}

/// `make_files`, unless it is asked to stop first: then nothing is made, and the answer says so. Once git has been asked for
/// the worktree it is let finish, and what it made is kept.
pub fn make_files_unless(plan: &Plan, stop: &Stop) -> Result<Made, String> {
    if stop.asked() {
        return Err(STOPPED_FIRST.to_string());
    }
    let created = create(plan)?;
    Ok(carry_to(plan, created, stop))
}

/// What follows the folder that git made: the submodules are filled and the files of the project that go to a task are carried in, and the copies are marked. A file that is there is never written over
/// (`carry_one`), so this is also what a Retry goes on with in a Worktree that git made whole and then stopped on (`halt::resume`).
fn carry_to(plan: &Plan, created: Created, stop: &Stop) -> Made {
    // The submodules are filled before anything else is put in the folder: git clones into a place that is empty, and a copied folder that
    // landed in one of their places would stop it.
    let mut notes: Vec<String> = fill_submodules(&created.path, stop).into_iter().collect();
    let mut carried = if plan.cow {
        carry_env(&plan.project.top, &created.path, &plan.project.carry)
    } else {
        carry_env_with_cow(&plan.project.top, &created.path, &plan.project.carry, false)
    };
    carried.cloned = clone_caches(&plan.project, &created.path, plan.cow, stop);
    // A folder that somebody asked for is not copied byte by byte where it cannot be cloned: that is said, and not left to be found out.
    for name in &plan.project.include_folders {
        if !carried.cloned.contains(name) {
            carried.skipped.push((format!("{name}/"), tr!("a folder is cloned with Copy-on-Write, which is off or cannot be done here").to_string()));
        }
    }
    if let Some(admin) = git_dir_of(&created.path)
        && let Some(mut marker) = read_marker(&admin)
    {
        let mut marked = carried.copied.clone();
        for name in &carried.cloned {
            if !marked.contains(name) {
                marked.push(name.clone());
            }
        }
        marker.copied = marked;
        // What each copy holds as it is made: the task is archived without a word of git's about them (a copy that is as it was).
        marker.manifest = carried
            .copied
            .iter()
            .filter_map(|name| Some((name.clone(), digest_of(&created.path.join(safe_relative(name)?))?)))
            .collect();
        if let Err(error) = write_marker(&admin, &marker) {
            notes.push(tr_f!("the files that were copied are not marked: {error}", error = error));
        }
    }
    Made { path: created.path, branch: created.branch, carried, setup: Setup::Nothing, own: Setup::Nothing, notes }
}

/// The second part: what the project says to run in the new folder, if it says something.
#[cfg(test)] // as `make`
pub fn make_setup(plan: &Plan, made: Made) -> Made {
    make_setup_unless(plan, made, &Stop::default())
}

/// `make_setup`, unless it is asked to stop: before it starts it is not run, and while it runs it is ended (`Setup::Stopped`).
/// The task is made either way and is kept.
#[cfg(test)] // as `make`
pub fn make_setup_unless(plan: &Plan, made: Made, stop: &Stop) -> Made {
    make_setup_with(plan, made, None, stop)
}

/// `make_setup_unless`, and after the project's setup the command that the person gave for a new Worktree (`own`, `worktree_made_command`), which is run in
/// the new folder in the same way. It runs whatever the setup came to (a setup that fails leaves the task made, and what the person asked to run in it is
/// theirs), and it does not run once the making was stopped. What it came to is `made.own`.
pub fn make_setup_with(plan: &Plan, mut made: Made, own: Option<&str>, stop: &Stop) -> Made {
    if let Some(command) = plan.project.setup.as_deref().filter(|_| !stop.asked()) {
        made.setup = setup(&made.path, &plan.project.top, &plan.name, command, SETUP_PATIENCE, stop);
    }
    if let Some(command) = own.filter(|_| !stop.asked()) {
        made.own = run_own(&made.path, &plan.project.top, &plan.name, command, SETUP_PATIENCE, stop);
    }
    made
}

// ---- the worktrees there are -----------------------------------------------------------------------------------------

/// Who made a worktree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The project itself, the first worktree.
    Main,
    /// A task, as `cursio worktree new` and the window make it.
    Task,
    /// Somebody's own.
    Other,
}

impl Origin {
    /// Whether Cursio made it, and so may take it away.
    pub fn made(self) -> bool {
        matches!(self, Origin::Task)
    }
}

/// A worktree of a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub head: String,
    pub branch: Option<String>,
    pub locked: bool,
    pub prunable: bool,
    pub origin: Origin,
    /// What it is called: a task's name, else its folder's.
    pub name: String,
    /// What a task was made from.
    pub base: Option<String>,
    /// Its branch was somebody's own before the task (`Start::Existing`): the folder is Cursio's to take away and the branch is not.
    pub adopted: bool,
    /// The files that were copied to it.
    pub copied: Vec<String>,
    /// What each of them held when it was copied, by its path: a copy that holds that still is not the task's work (see `Marker`).
    pub manifest: BTreeMap<String, String>,
}

/// What `git worktree list --porcelain` says, a block to a worktree.
#[derive(Debug, Default, PartialEq, Eq)]
struct Raw {
    path: PathBuf,
    head: String,
    branch: Option<String>,
    locked: bool,
    prunable: bool,
}

/// The worktree that one block of lines says, if it says one.
fn raw_of<'a>(lines: impl Iterator<Item = &'a str>) -> Option<Raw> {
    let mut raw = Raw::default();
    let mut any = false;
    for line in lines {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "worktree" => {
                raw.path = crate::os_fs::git_path(rest);
                any = true;
            }
            "HEAD" => raw.head = rest.to_string(),
            "branch" => raw.branch = Some(rest.strip_prefix("refs/heads/").unwrap_or(rest).to_string()),
            "locked" => raw.locked = true,
            "prunable" => raw.prunable = true,
            _ => {}
        }
    }
    any.then_some(raw)
}

fn parse_list(text: &str) -> Vec<Raw> {
    text.split("\n\n").filter_map(|block| raw_of(block.lines())).collect()
}

/// The same for `--porcelain -z`: each line ends at a zero and a block at a line that is empty, so a path with a line break
/// in it is the path that it is and does not make lines of its own (which could say a branch for it).
fn parse_list_z(text: &str) -> Vec<Raw> {
    text.split("\0\0").filter_map(|block| raw_of(block.split('\0'))).collect()
}

/// The worktrees of the repository that `dir` is in, the project itself first, and who made each.
pub fn list(dir: &Path) -> Result<Vec<Entry>, String> {
    // Where git has `-z` (2.36 and after) a path is read as the path that it is; where it has not, git does not know the
    // switch, and the lines are read as they always were.
    let found = match ask(dir, &["worktree", "list", "--porcelain", "-z"]) {
        Ok(said) => parse_list_z(&said),
        Err(_) => parse_list(&ask(dir, &["worktree", "list", "--porcelain"])?),
    };
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(at, raw)| {
            let marker = git_dir_of(&raw.path).and_then(|admin| read_marker(&admin)).filter(|_| at > 0);
            let origin = if at == 0 {
                Origin::Main
            } else if marker.is_some() || raw.branch.as_deref().is_some_and(|branch| branch.starts_with(BRANCH_PREFIX)) {
                Origin::Task
            } else {
                Origin::Other
            };
            let folder = raw.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let (copied, manifest) = marker.as_ref().map(|marker| (marker.copied.clone(), marker.manifest.clone())).unwrap_or_default();
            Entry {
                name: marker.as_ref().map(|marker| marker.name.clone()).filter(|name| !name.is_empty()).unwrap_or(folder),
                base: marker.as_ref().map(|marker| marker.base.clone()).filter(|base| !base.is_empty()),
                adopted: marker.as_ref().is_some_and(|marker| marker.adopted),
                copied,
                manifest,
                path: raw.path,
                head: raw.head,
                branch: raw.branch,
                locked: raw.locked,
                prunable: raw.prunable,
                origin,
            }
        })
        .collect())
}

/// A task that a folder is in, found from the files alone (no git is run): what the window asks of the folder of every
/// tab to tell whether it has "Archive Task".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Here {
    /// The worktree's folder.
    pub root: PathBuf,
    pub name: String,
    pub branch: Option<String>,
}

/// The task that `dir` is in, or in a folder of: a linked worktree that Cursio made.
pub fn made_in(dir: &Path) -> Option<Here> {
    let mut at = Some(dir);
    while let Some(folder) = at {
        match fs::symlink_metadata(folder.join(".git")) {
            Ok(meta) if meta.is_file() => {
                let admin = git_dir_of(folder)?;
                let branch = crate::os_fs::read_note(&admin.join("HEAD"))
                    .and_then(|head| head.trim().strip_prefix("ref: refs/heads/").map(str::to_string));
                let name = match read_marker(&admin) {
                    Some(marker) if !marker.name.is_empty() => marker.name,
                    Some(_) => folder.file_name()?.to_string_lossy().into_owned(),
                    None if branch.as_deref().is_some_and(|branch| branch.starts_with(BRANCH_PREFIX)) => {
                        folder.file_name()?.to_string_lossy().into_owned()
                    }
                    None => return None,
                };
                return Some(Here { root: folder.to_path_buf(), name, branch });
            }
            // A clone: the project itself.
            Ok(_) => return None,
            Err(_) => at = folder.parent(),
        }
    }
    None
}

// ---- how a task stands, and archiving it -----------------------------------------------------------------------------

/// How a task stands: what would be lost if its folder went.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub branch: Option<String>,
    /// What it is compared with: the base it was made from, or where the project is.
    pub base: String,
    /// Files with changes, new ones too, not counting the files that were copied to it.
    pub changed: usize,
    /// The first of those by name (`MOST_NAMED`), as git says their paths: what a refusal to archive can say is in the way. A folder that
    /// is all new is one name, ending in `/`.
    pub files: Vec<String>,
    /// Commits that the base does not have.
    pub ahead: usize,
    /// Of those, the ones that no branch of any remote has either: work that is only here.
    pub alone: usize,
    /// All that the branch has, the base has.
    pub merged: bool,
    /// The branch was somebody's own before the task (`Entry::adopted`): archiving keeps it whatever it holds, so commits that only it has are no risk, and "merged" is no
    /// reason to take it away.
    pub adopted: bool,
    /// What is not committed in the folder was NOT read: git was asked for the status and it did not come back whole (it timed out, refused the folder,
    /// found its index broken or could not be run), so `changed` and `files` say nothing and an empty list is no "none". The commits were not counted
    /// either when `rev-list` did not answer: `ahead` and `alone` are then nought for want of an answer, and a nought like that is no "none" (b4547). A
    /// folder that is gone is not unread for its status: it has nothing in it to lose.
    pub unread: bool,
}

/// What is said of a status that was not read (`State::unread`), in the one set of words that the sheet, the clean-up and the command tell it in.
pub(crate) const UNREAD: &str = tr_const!("its changes could not be checked");

impl State {
    /// Work that archiving would lose, or leave hanging on a branch that nobody knows of. A status that was not read is a risk: what is in the folder
    /// is not known, and not knowing is no reason to take it away.
    pub fn at_risk(&self) -> bool {
        // Commits that only an adopted branch has stay on it, on a branch that its person knows of: archiving leaves nothing hanging.
        self.unread || self.changed > 0 || (self.alone > 0 && !self.adopted)
    }

    /// What it is, in words. A status that was not read is told where the files with changes would be.
    pub fn words(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.unread {
            parts.push(tr!(UNREAD).to_string());
        } else if self.changed > 0 {
            parts.push(tr_n!(self.changed, "{n} file with changes", "{n} files with changes"));
        }
        if self.alone > 0 {
            parts.push(tr_n!(self.alone, "{n} commit that no other branch has", "{n} commits that no other branch has"));
        } else if self.ahead > 0 {
            parts.push(tr_n!(self.ahead, "{n} commit not in {base}, but pushed", "{n} commits not in {base}, but pushed", base = self.base));
        }
        if parts.is_empty() {
            parts.push(tr!("nothing to lose").to_string());
        }
        parts.push(if self.merged { tr_f!("merged into {base}", base = self.base) } else { tr_f!("not merged into {base}", base = self.base) });
        parts.join("; ")
    }
}

/// Whether `path` is one of the names that were copied to a task, or is inside one that is a folder.
fn copied_or_inside(copied: &[String], path: &str) -> bool {
    let trimmed = path.trim_end_matches('/');
    copied.iter().any(|entry| {
        let entry = entry.trim_end_matches('/');
        path == entry || trimmed == entry || path.starts_with(&format!("{entry}/"))
    })
}

/// Whether what git reports at `path` of a task was brought to it and is as it was brought: a copy that holds what it held when it was
/// made (`Marker::manifest`), or anything in a folder that was cloned to it. That is not the task's work, and nothing that archiving
/// would lose. A copy that was written to is work. A task of before the manifest has none, and its copies are taken as they were.
fn copied_as_given(entry: &Entry, path: &str) -> bool {
    match entry.manifest.get(path) {
        Some(given) => digest_of(&entry.path.join(path)).as_ref() == Some(given),
        None => copied_or_inside(&entry.copied, path),
    }
}

/// How an entry stands, asked of git. A base that is gone is replaced by where the project is; a base that only the remote has (a task that was
/// made on one before its mark said `origin/`) is counted against the remote's. What is asked of the
/// branches is asked in the project, so that it can be asked of a task whose folder is gone; what has changed is
/// only in the folder.
pub fn state_of(entry: &Entry, main: &Entry) -> State {
    let base = entry
        .base
        .clone()
        .filter(|base| plain(base))
        .and_then(|base| {
            [base.clone(), format!("{}/{base}", remote_name(&main.path))]
                .into_iter()
                .find(|rev| yes(&main.path, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]))
        })
        .or_else(|| main.branch.clone())
        .unwrap_or_else(|| main.head.clone());
    // The tip is its branch, or where its head is when it has none.
    let tip = entry.branch.clone().unwrap_or_else(|| entry.head.clone());
    // A branch with no commit yet is listed with a head of all noughts: it has no commits to count, and that is an answer. A count that git did not
    // give (it timed out, an object of the commits is missing, it could not be run) is not "none": a head that is on no branch, with its commits, would go with
    // the folder on a nought, so it makes the state unread, as a status that failed does (b4547).
    let unborn = !entry.head.is_empty() && entry.head.bytes().all(|byte| byte == b'0');
    let count = |args: &[&str]| if unborn { Some(0) } else { ask(&main.path, args).ok().and_then(|text| text.parse::<usize>().ok()) };
    // A copied file that is alone in a folder of the task shows as that folder, which says nothing of what else is in it: when
    // one stands in a folder, git is asked for every untracked file, so that the copied one is known and the others are not hidden.
    let untracked = if entry.copied.iter().any(|name| name.trim_end_matches('/').contains('/')) {
        "--untracked-files=all"
    } else {
        "--untracked-files=normal"
    };
    // A status that does not come back whole (git timed out, refused the folder, found its index broken or could not be run) is not "no changes": it is
    // one that was not read, and what is decided on it (a removal with `--force` for a merged task, a clean-up) must not read it as a clean folder.
    let (changes, unread): (Vec<String>, bool) = if entry.path.exists() {
        match run(&entry.path, &["status", "--porcelain=v1", "-z", untracked], GIT_QUICK) {
            Ok(said) if said.ok => (
                disk::parse_status(said.out.as_bytes())
                    .into_iter()
                    .filter(|change| !copied_as_given(entry, &change.path))
                    .map(|change| change.path)
                    .collect(),
                false,
            ),
            _ => (Vec::new(), true),
        }
    } else {
        (Vec::new(), false)
    };
    let changed = changes.len();
    let files: Vec<String> = changes.into_iter().take(MOST_NAMED).collect();
    let range = format!("{base}..{tip}");
    let ahead = count(&["rev-list", "--count", &range]);
    let alone = count(&["rev-list", "--count", &tip, "--not", &base, "--remotes", "--"]);
    let merged = yes(&main.path, &["merge-base", "--is-ancestor", &tip, &base]);
    let unread = unread || ahead.is_none() || alone.is_none();
    State { branch: entry.branch.clone(), base, changed, files, ahead: ahead.unwrap_or(0), alone: alone.unwrap_or(0), merged, adopted: entry.adopted, unread }
}

/// A path made whole when its end is not there any more: what is there of it is made so, and the rest follows.
fn whole(path: &Path) -> PathBuf {
    let Some(there) = path.ancestors().find(|folder| folder.exists()) else { return path.to_path_buf() };
    let mut found = crate::os_fs::canonical(there).unwrap_or_else(|_| there.to_path_buf());
    if let Ok(rest) = path.strip_prefix(there) {
        found.push(rest);
    }
    found
}

/// What archiving is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Only look: how it stands.
    Check,
    /// Take it away if nothing would be lost.
    Remove,
    /// Take it away whatever is not committed in it. Its commits are not lost: the branch is kept unless it is merged and Cursio made it.
    Force,
    /// Take it away although its commits are in no remote, because the pull request that GitHub merged is why they are no loss (the branch keeps them). That is the only thing it forgives: what is
    /// not committed, a status that was not read and whatever is written into the folder after the look keep the task as they do for `Remove`, since git is asked WITHOUT `--force` and says no to a
    /// file that came after the look (the command that the person gave to run first has up to two minutes, and an agent may be writing). Where git cannot be asked so, a task that holds submodules,
    /// the folder is looked at once more right before. `Force` looks at nothing: it is the person's own word (`--force`, the button that says anyway).
    Merged,
}

impl Mode {
    /// Whether a task in `state` is kept in this mode and not taken away. `Check` is answered before this is asked, and `Force` keeps nothing.
    fn keeps(self, state: &State) -> bool {
        match self {
            Mode::Check | Mode::Force => false,
            Mode::Merged => state.unread || state.changed > 0,
            Mode::Remove => state.at_risk(),
        }
    }
}

/// Why a task that `mode.keeps` is kept: "it has 3 files with changes" is a sentence; a status that was not read has no "it has", its words are a clause of their own.
fn why_it_stays(state: &State) -> String {
    if state.unread { state.words() } else { tr_f!("it has {}", state.words()) }
}

/// How the task at `path` stands NOW: the worktrees git lists are read again and the task is asked about once more. None when git cannot be asked or no longer lists it, which is no answer.
fn state_now(from: &Path, path: &Path) -> Option<State> {
    let wanted = whole(path);
    let entries = list(from).ok()?;
    let main = entries.first()?;
    let entry = entries.iter().find(|entry| whole(&entry.path) == wanted)?;
    Some(state_of(entry, main))
}

/// What archiving did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archived {
    pub state: State,
    /// The folder is gone.
    pub removed: bool,
    /// The branch is gone too: it was merged, and it was one that Cursio made for the task (never one that was there before: `Entry::adopted`).
    pub branch_deleted: bool,
    /// Why it was not taken away, when it was not.
    pub kept: Option<String>,
    /// What the command that the person gave for a Worktree that goes came to (`archive_with`): nothing where they gave none, or where nothing was
    /// going to be taken away.
    pub before: Setup,
}

/// A copy that is out of a task while the task is archived: where it was, what it held and its mode, to be put back.
struct Aside {
    path: PathBuf,
    bytes: Vec<u8>,
    mode: u32,
}

/// Takes the copies of a task that hold still what they were given (`Marker::manifest`) out of its folder, so that git, which counts a file
/// that it does not have as something to lose, has no copy to refuse the removal for. Only the copies that git does count (it does not
/// have them and its ignore lists do not name them) and that are still plain files, in folders of the task, holding what they held, go: a
/// copy that was written to stays, and is what `state_of` says it is.
fn set_aside_copies(entry: &Entry) -> Vec<Aside> {
    if entry.manifest.is_empty() {
        return Vec::new();
    }
    let Ok(root) = crate::os_fs::canonical(&entry.path) else { return Vec::new() };
    // A name with a `*` in it is a name, and not a pattern.
    let mut args = vec!["--literal-pathspecs", "ls-files", "--others", "--exclude-standard", "-z", "--"];
    args.extend(entry.manifest.keys().map(String::as_str));
    let loose = match run(&entry.path, &args, GIT_QUICK) {
        Ok(said) if said.ok => said.out,
        _ => return Vec::new(),
    };
    let mut aside = Vec::new();
    for name in loose.split('\0').filter(|name| !name.is_empty()) {
        let (Some(given), Some(relative)) = (entry.manifest.get(name), safe_relative(name)) else { continue };
        let path = root.join(&relative);
        // A folder on the way that is a link could take the removal of the file out of the task.
        if !path.parent().is_some_and(|folder| really_inside(folder, &root)) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if !meta.is_file() || meta.len() > MOST_COPIED {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        if digest_of_bytes(&bytes) == *given && fs::remove_file(&path).is_ok() {
            aside.push(Aside { path, bytes, mode: meta.permissions().mode() & 0o7777 });
        }
    }
    aside
}

/// Puts back what `set_aside_copies` took, as it was (private first, and its mode last, as a copy is made): a file that is there again is
/// left as it is, and a folder that git took away is not made again.
fn put_back_copies(aside: &[Aside]) {
    use std::io::Write as _;
    for copy in aside {
        let Ok(mut file) = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&copy.path) else { continue };
        if file.write_all(&copy.bytes).and_then(|()| crate::os_fs::set_mode(&copy.path, copy.mode)).is_err() {
            let _ = fs::remove_file(&copy.path);
        }
    }
}

/// What git keeps of a task in its own folder for it (`git_dir_of`), and the file `.git` that ties the task's folder to that, taken before git is asked to
/// remove the task. Git takes the task off its list before it has deleted the folder, so a folder that it could not finish deleting (a program holds a file
/// in it, and Windows does not let a held file go) is left with no task: nothing lists it, and nothing can archive it once the program has let go. What was
/// taken puts the task back, as git had it, where git says no and leaves the folder. A task with submodules is not taken: git's folder for it holds their
/// repositories, which are not copied.
struct Registration {
    /// Git's folder for the task.
    admin: PathBuf,
    /// Each file in it, by its place in it, and what it held.
    files: Vec<(PathBuf, Vec<u8>)>,
    /// Each folder in it, by its place in it: some have no file of git's in them.
    folders: Vec<PathBuf>,
    /// What the file `.git` of the task's folder held.
    link: Vec<u8>,
}

/// Reads the files and folders under `dir`, which is `place` in git's folder for a task, into `files` and `folders`, and says that it could not when
/// there is more than `room` bytes of them, a folder of submodules, or anything that is not a file or a folder. A lock is a git at work now, and
/// is not what the task is.
fn read_registration(dir: &Path, place: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>, folders: &mut Vec<PathBuf>, room: &mut u64) -> Option<()> {
    for found in fs::read_dir(dir).ok()? {
        let name = found.ok()?.file_name();
        let (here, inside) = (dir.join(&name), place.join(&name));
        let meta = fs::symlink_metadata(&here).ok()?;
        if meta.is_dir() {
            if place.as_os_str().is_empty() && name == "modules" {
                return None;
            }
            folders.push(inside.clone());
            read_registration(&here, &inside, files, folders, room)?;
        } else if meta.is_file() {
            if name.to_string_lossy().ends_with(".lock") {
                continue;
            }
            *room = room.checked_sub(meta.len())?;
            files.push((inside, fs::read(&here).ok()?));
        } else {
            return None;
        }
    }
    Some(())
}

impl Registration {
    /// What git keeps for `entry`, if it is a task that is there, with a folder of its own at git's and no more than `MOST_REGISTERED` of it.
    fn take(entry: &Entry) -> Option<Registration> {
        let admin = git_dir_of(&entry.path)?;
        let link = fs::read(entry.path.join(".git")).ok().filter(|text| text.len() <= 4096)?;
        let (mut files, mut folders, mut room) = (Vec::new(), Vec::new(), MOST_REGISTERED);
        read_registration(&admin, Path::new(""), &mut files, &mut folders, &mut room)?;
        Some(Registration { admin, files, folders, link })
    }

    /// Puts the task back where git has taken it off its list and left its folder: what git took is made again, nothing that is there is written over,
    /// and the folder has its link to git's again. A folder that is gone is a task that was taken away, and is left so.
    fn put_back(&self, folder: &Path) {
        if !folder.is_dir() {
            return;
        }
        for place in &self.folders {
            let _ = fs::create_dir_all(self.admin.join(place));
        }
        for (place, bytes) in &self.files {
            let path = self.admin.join(place);
            if fs::symlink_metadata(&path).is_err() {
                let _ = crate::atomic_file::write(&path, bytes, crate::atomic_file::Mode::Usual);
            }
        }
        let link = folder.join(".git");
        if fs::symlink_metadata(&link).is_err() {
            let _ = crate::atomic_file::write(&link, &self.link, crate::atomic_file::Mode::Usual);
        }
    }
}

/// Archives a task: its state is looked at first, and what would be lost is never lost without `Mode::Force`. Only
/// what Cursio made is taken away, and never the project itself. The branch goes with the folder when it is merged,
/// and stays with its commits when it is not; one that was there before the task (`Entry::adopted`) always stays. `from` is a folder of the project that is there (the project's own, or
/// any task's): the task named by `path` may be one whose folder was taken away by hand, which git still lists.
pub fn archive(from: &Path, path: &Path, mode: Mode) -> Result<Archived, String> {
    archive_with(from, path, mode, None)
}

/// `archive`, and where the task is going to be taken away and the person gave a command to run first (`before`, `worktree_removed_command`), that command is run
/// in the task's folder, which is still whole, at the last moment: after every check that could keep the task, and before git is asked to take it. A command that
/// does not end well does not keep the task (a broken one would make a task that cannot be archived), and what it came to is `Archived::before`.
pub fn archive_with(from: &Path, path: &Path, mode: Mode, before: Option<&str>) -> Result<Archived, String> {
    let wanted = whole(path);
    let entries = list(from)?;
    let (main, entry) = (
        entries.first().ok_or(tr!("the project has no worktree"))?,
        entries
            .iter()
            .find(|entry| whole(&entry.path) == wanted)
            .ok_or_else(|| no_task_words(path.display()))?,
    );
    match entry.origin {
        Origin::Main => return Err(tr!("that is the project itself, and not a task").to_string()),
        Origin::Other => return Err(tr!("it was not made by Cursio, so Cursio does not take it away").to_string()),
        Origin::Task => {}
    }
    let state = state_of(entry, main);
    let kept = |state: State, why: String, before: Setup| Ok(Archived { state, removed: false, branch_deleted: false, kept: Some(why), before });
    if mode == Mode::Check {
        return Ok(Archived { state, removed: false, branch_deleted: false, kept: None, before: Setup::Nothing });
    }
    if entry.locked {
        return kept(state, tr!("it is locked: unlock it with git first").to_string(), Setup::Nothing);
    }
    if mode.keeps(&state) {
        let why = why_it_stays(&state);
        return kept(state, why, Setup::Nothing);
    }
    // The task goes, as far as anything above can tell: what the person gave to run before that is run now, in the folder while it is there (a folder that is
    // gone by hand has nothing to run in).
    let ran = match before.filter(|_| entry.path.is_dir()) {
        Some(command) => run_own(&entry.path, &main.path, &entry.name, command, REMOVED_PATIENCE, &Stop::default()),
        None => Setup::Nothing,
    };
    // What is asked of git here is only what git itself allows: without `--force` it refuses what has changes.
    // (A folder that is gone has nothing in it to lose, and git forgets it the same way.)
    let folder = entry.path.to_string_lossy().into_owned();
    // Git refuses a worktree that has submodules, clean or not ("working trees containing submodules cannot be moved or removed"), and a
    // new task has its submodules filled: for it `--force` is how git is asked. What that would lose has been looked at above, as it is for
    // every task: `state_of` counts a submodule that has a change, a new commit or a file that is not committed as a file with changes,
    // and that refuses the removal here unless it was asked to be forced.
    //
    // That look is older than the command that ran above (up to two minutes, and whatever the panes' programs still write), and `--force` takes what it finds: so where git has to be forced only
    // for its submodules, what is in the folder is looked at once more right before, and a task that is at risk then is kept. A look that gives no answer is one that keeps.
    let submodules = holds_submodules(&entry.path);
    if submodules && mode != Mode::Force {
        let again = state_now(from, &entry.path).unwrap_or_else(|| State { unread: true, ..state.clone() });
        if mode.keeps(&again) {
            let why = why_it_stays(&again);
            return kept(again, why, ran);
        }
    }
    let force = mode == Mode::Force || !entry.path.exists() || submodules;
    // Git counts every file that it does not have as one that would be lost, the copies that a task was given too (an `.claude/settings.local.json`
    // that the project keeps out of git, and its `.gitignore` does not name), though each is the project's own file as it was. Those that hold
    // still what they were given are taken out first, and are put back if git says no for another reason: so that the task is archived
    // as it is when nothing of its own is in it, and not by force, which would not stop at the copies.
    let aside = if force { Vec::new() } else { set_aside_copies(entry) };
    // Git takes the task off its list before it deletes the folder, and a folder that it cannot finish deleting (a program holds a file in it) is left
    // with no task: what git keeps for the task is taken first, and is put back where git says no and leaves the folder.
    let registration = Registration::take(entry);
    let args: Vec<&str> = if force { vec!["worktree", "remove", "--force", "--", &folder] } else { vec!["worktree", "remove", "--", &folder] };
    match run(&main.path, &args, GIT_PATIENCE) {
        Ok(said) if said.ok => {}
        failed => {
            put_back_copies(&aside);
            if let Some(registration) = &registration {
                registration.put_back(&entry.path);
            }
            return match failed {
                Ok(said) => kept(state, removal_words(said.complaint(), cfg!(windows)), ran),
                Err(error) => Err(error),
            };
        }
    }
    // A branch that has nothing that its base has not is of no use any more; one that has is kept with its commits. A branch that was there before the task is
    // somebody's own, and Cursio made no part of it: it is kept merged or not, so that what the person had is what they have.
    // The look that said it is merged is older than the command that ran above and than the removal (a program in the folder may commit meanwhile): a branch that is not where the look found
    // it has a commit that nobody looked at, and it is kept.
    let mut branch_deleted = false;
    if let Some(branch) = entry.branch.as_deref().filter(|_| state.merged && !entry.adopted)
        && tip_of(&main.path, branch).is_some_and(|tip| tip == entry.head)
    {
        branch_deleted = run(&main.path, &["branch", "-D", "--", branch], GIT_QUICK).is_ok_and(|said| said.ok);
    }
    Ok(Archived { state, removed: true, branch_deleted, kept: None, before: ran })
}

/// The commit that the local branch `branch` is at, and none when there is no such branch.
fn tip_of(main: &Path, branch: &str) -> Option<String> {
    let said = run(main, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")], GIT_QUICK).ok()?;
    said.ok.then(|| said.out.trim().to_string())
}

/// Whether git keeps submodules for a worktree: the folder `modules` in git's own folder for the worktree says so, and it is what makes
/// `git worktree remove` refuse the worktree without `--force`.
fn holds_submodules(worktree: &Path) -> bool {
    git_dir_of(worktree).is_some_and(|admin| admin.join("modules").is_dir())
}

/// How often `wait_gone` looks.
const WAIT_STEP: Duration = Duration::from_millis(25);

/// Whether a process is still there. `kill` with the signal 0 only looks, and a process of somebody else's answers with a refusal, which
/// says that it is there. A number that is no process to look at is none: 0 and 1, which `kill` would take for a group and for init, and
/// one that a `pid_t` cannot hold, which it would turn into a group too.
fn running(pid: u32) -> bool {
    let Ok(pid) = crate::os_process::Pid::try_from(pid) else { return false };
    if pid <= 1 {
        return false;
    }
    crate::os_process::exists(pid)
}

/// Waits until none of the processes `pids` is there any more, or `within` is over, and says whether they all ended. For what the panes of a
/// task ran, when Archive Task has closed them: the server hangs a pane's programs up and does not wait for them, and a program that still
/// writes into the folder when git is asked to remove it makes `git worktree remove` fail on a folder that is not empty. One that ignores
/// the hang-up is killed by the server after 2 s, so a little more than that is all there is to wait for; when the time is over git is
/// asked all the same, and what is left is what git itself says no to.
pub fn wait_gone(pids: &[u32], within: Duration) -> bool {
    let until = Instant::now() + within;
    loop {
        if !pids.iter().any(|pid| running(*pid)) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(WAIT_STEP);
    }
}

// ---- `cursio worktree` -------------------------------------------------------------------------------------------------

pub const USAGE: &str = "\
       cursio worktree new NAME [--agent AGENT] [--prompt TEXT] [--wait] [--timeout SECS] [--terminal] [--base BRANCH | --branch NAME | --on BRANCH] [--setup | --no-setup] [--cow | --no-cow] [--repo DIR] [--json]
                              a git worktree of its own for a task (next to the
                              project, on a branch cursio/NAME; with --on, on a
                              branch that is there already: one of the project's
                              that no folder has checked out, or one that only
                              origin has, which a branch here then follows. Not
                              a pull request's number, and not with --base or
                              --branch, which name a new branch), the project's
                              .env files and what .worktreeinclude names (files
                              as a .gitignore names them, folders cloned) copied;
                              with --cow they and the project's caches are
                              cloned (copy-on-write, where the disk can), with
                              --no-cow they are plain copies and no cache comes
                              along; without either, the worktree_cow setting
                              and the project's cow decide;
                              with --setup, the setup that
                              .cursio/worktree.toml says is run too (the file is
                              the repository's: its command is shown first, and
                              is not run without this; --no-setup is what it does
                              anyway); with --agent, the agent started in it as a
                              Thread worker (or --terminal for its own screen); a
                              worker that asks for more power than its Manager has
                              is refused whole before the worktree is made: exit 5,
                              a line that begins `refused:` and says what it asked
                              for; the Manager's person can start the wider worker
                              by hand. Every refusal exits 5, the orchestration
                              caps' too (an older Cursio exited 2 for that), and a
                              wrong command exits 2
       cursio worktree list [--repo DIR] [--json]
                              the worktrees of the project, and which ones Cursio made
                              (with --json, how each stands and the panes that are in it)
       cursio worktree archive NAME [--force] [--repo DIR] [--json]
                              take a task away when nothing would be lost; its
                              branch with it when it is merged, and Cursio made
                              it (a branch that was there before the task, as
                              --on gives one, always stays)
       cursio worktree clear-build NAME [--repo DIR] [--json]
                              take the build output out of a task's worktree: the
                              folders a build makes again (target, .next) when git
                              ignores them and holds no file of theirs, never
                              node_modules or .venv, never a link. It says how
                              much it freed, asks nothing, and refuses (exit 5)
                              while an agent is at work in the worktree
       (--repo DIR is the project's folder, the current one by default; --pane PANE instead says it by
       a pane, a number or a name from `cursio ps`: the project that pane is in)
       (the window calls a worktree with an agent in it a task, and `cursio task` is the same command)
";

/// What the command line says when the project has a setup that it did not run.
fn setup_not_run_words() -> &'static str {
    tr!("setup not run: .cursio/worktree.toml has a setup command; pass --setup to run it")
}

/// What programs among the known agents' are installed on this computer.
fn installed_programs(config: &Config) -> std::collections::HashSet<String> {
    let candidates = crate::agents::candidates(config);
    let mut programs: Vec<&str> = candidates.iter().flat_map(crate::agents::Agent::programs).collect();
    programs.sort_unstable();
    programs.dedup();
    crate::agents::installed(&programs, &crate::agents::search_dirs())
}

/// The agent that was asked for by a word: its name, its first word, or the program that it is.
#[cfg(test)]
fn find_agent(config: &Config, wanted: &str) -> Result<crate::agents::Agent, String> {
    let all = crate::agents::candidates(config);
    let found: std::collections::HashSet<String> = all
        .iter()
        .flat_map(crate::agents::Agent::programs)
        .map(str::to_string)
        .collect();
    find_agent_in(config, &found, wanted, false)
}

fn find_agent_in(
    config: &Config,
    found: &std::collections::HashSet<String>,
    wanted: &str,
    terminal: bool,
) -> Result<crate::agents::Agent, String> {
    let all = crate::agents::candidates(config);
    let raw = wanted.trim();
    let (raw, suffix_terminal) = if let Some(base) = raw
        .strip_suffix("(terminal)")
        .or_else(|| raw.strip_suffix("--terminal"))
        .map(str::trim)
        .filter(|base| !base.is_empty())
    {
        (base, true)
    } else {
        (raw, false)
    };
    let terminal = terminal || suffix_terminal;
    let lower = raw.to_lowercase();
    let by = |same: &dyn Fn(&crate::agents::Agent) -> bool| all.iter().find(|agent| same(agent)).cloned();
    let plain_match = by(&|agent| agent.name.to_lowercase() == lower).or_else(|| {
        if lower.contains(char::is_whitespace) {
            None
        } else {
            by(&|agent| agent.name.split_whitespace().next().is_some_and(|word| word.to_lowercase() == lower))
                .or_else(|| by(&|agent| agent.binaries().iter().any(|bin| bin.to_lowercase() == lower)))
                .or_else(|| by(&|agent| agent.programs().iter().any(|program| program.to_lowercase() == lower)))
        }
    });
    if let Some(mut agent) = plain_match {
        let terminal_cmd = if crate::agents::acp_command_of(&agent.command).is_none() {
            Some(agent.command.clone())
        } else {
            agent
                .twin
                .clone()
                .filter(|twin| crate::agents::acp_command_of(twin).is_none())
        };
        if terminal {
            if let Some(cmd) = terminal_cmd {
                agent.command = cmd;
            }
        } else if let Some(cmd) = terminal_cmd {
            match crate::agents::start_line(&[cmd], config, found) {
                crate::agents::StartLine::Thread(line) | crate::agents::StartLine::AsGiven(line) => {
                    agent.command = line;
                }
            }
        }
        return Ok(agent);
    }
    let first = raw.split_whitespace().next().unwrap_or("");
    if !first.is_empty() && first != raw {
        let first_lower = first.to_lowercase();
        if let Some(mut agent) = by(&|agent| agent.name.to_lowercase() == first_lower)
            .or_else(|| by(&|agent| agent.name.split_whitespace().next().is_some_and(|word| word.to_lowercase() == first_lower)))
            .or_else(|| by(&|agent| agent.binaries().iter().any(|bin| bin.to_lowercase() == first_lower)))
        {
            let words = vec![raw.to_string()];
            agent.command = match crate::agents::start_line(&words, config, found) {
                crate::agents::StartLine::Thread(line) | crate::agents::StartLine::AsGiven(line) => line,
            };
            return Ok(agent);
        }
    }
    let names: Vec<String> = all.iter().take(8).map(|agent| agent.name.to_lowercase()).collect();
    Err(tr_f!("no agent is called {lower} ({}, \u{2026})", names.join(", "), lower = lower))
}

/// What `cursio worktree` is run with, as the command line says it.
pub fn command(rest: &[String]) -> i32 {
    command_in(rest, &new_task)
}

/// `command` with the verb that makes a task given: the command line gives `new_task`, which reads the person's configuration, and a test
/// gives one that has a configuration of its own, so that the exit codes are those of the very command that `main` runs (b193).
fn command_in(rest: &[String], new: &dyn Fn(&[String]) -> Result<i32, String>) -> i32 {
    let (verb, rest) = match rest.split_first() {
        Some((verb, rest)) => (verb.as_str(), rest),
        None => ("list", rest),
    };
    let done = match verb {
        "new" | "add" | "create" => new(rest),
        "list" | "ls" => list_tasks(rest),
        "archive" | "rm" | "remove" => archive_task(rest),
        "clear-build" | "clear" => clear_build_task(rest),
        "--help" | "-h" | "help" => {
            print!("{USAGE}");
            Ok(0)
        }
        other => Err(format!("cursio worktree {other}? (new, list, archive or clear-build)")),
    };
    done.unwrap_or_else(|message| {
        eprintln!("cursio: {message}");
        code_of_error(&message)
    })
}

/// What `cursio worktree` exits with for an error: the code of a refusal (5, `control::EXIT_REFUSED`) for one that says `refused:`, as every
/// other command that starts a helper does, so that an agent refused a helper by the caps or by the power of its Manager can tell it from a
/// fault (2), and the words that follow say what to do.
fn code_of_error(message: &str) -> i32 {
    if message.starts_with("refused:") { crate::control::EXIT_REFUSED } else { 2 }
}

fn repo_of(args: &crate::control::Args) -> Result<PathBuf, String> {
    match (args.option(&["--repo"]), args.option(&["--pane"])) {
        (Some(_), Some(_)) => Err(tr!("say the project with --repo or with --pane, not both").to_string()),
        (Some(dir), None) => Ok(PathBuf::from(expand(dir, crate::procinfo::home().as_deref()))),
        (None, Some(pane)) => crate::project::root_for(Some(pane)),
        (None, None) => std::env::current_dir().map_err(|error| tr_f!("where is this? ({})", crate::io_words::why(&error))),
    }
}

fn new_task(rest: &[String]) -> Result<i32, String> {
    let (config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    new_task_in(&config, rest)
}

fn new_task_in(config: &Config, rest: &[String]) -> Result<i32, String> {
    let args = crate::control::Args::read(
        rest,
        &["--setup", "--no-setup", "--cow", "--no-cow", "--json", "--wait", "--terminal"],
        &["--agent", "--prompt", "--timeout", "--base", "--branch", "--on", "--repo", "--pane"],
    )?;
    let json = args.flag(&["--json"]);
    let [name] = args.words.as_slice() else {
        return Err("cursio worktree new NAME [--agent AGENT] [--prompt TEXT] [--wait] [--timeout SECS] [--terminal] [--base BRANCH | --on BRANCH]".to_string());
    };
    // `--on` takes a branch as it is; `--base` and `--branch` are about a new one, and the two ways at once would leave one of them unsaid.
    if args.option(&["--on"]).is_some() && (args.option(&["--base"]).is_some() || args.option(&["--branch"]).is_some()) {
        return Err(tr!("--on takes a branch that is there already: --base and --branch name a new one").to_string());
    }
    let timeout = args.seconds(&["--timeout"])?;
    let wait = args.flag(&["--wait"]);
    let has_prompt = args.option(&["--prompt"]).is_some_and(|p| !p.trim().is_empty());
    let has_agent = args.option(&["--agent"]).is_some_and(|a| !a.trim().is_empty());
    if wait && !has_prompt {
        return Err("--wait requires --prompt".to_string());
    }
    if has_prompt && !has_agent {
        return Err("--prompt requires --agent".to_string());
    }
    if timeout.is_some() && !wait {
        return Err("--timeout requires --wait".to_string());
    }
    let home = crate::procinfo::home();
    let dir = config.worktree_dir.as_deref().map(|setting| resolve_dir(setting, home.as_deref())).transpose()?;
    // The agent is found before anything is made: a name that is wrong makes nothing.
    let terminal = args.flag(&["--terminal"]);
    let agent = args
        .option(&["--agent"])
        .map(|wanted| find_agent_in(config, &installed_programs(config), wanted, terminal))
        .transpose()?;
    let parent_pane = crate::control::current_pane()
        .or_else(|| args.option(&["--pane"]).and_then(|p| p.trim().parse::<u32>().ok()));
    if let Some(agent) = &agent {
        crate::control::check_local_parent_caps(config, parent_pane)?;
        // The server refuses a helper of more power than its Manager when it is launched (`Server::check_power`), after the folder is made.
        crate::control::check_helper_power(parent_pane, &[agent.command.as_str()])?;
    }
    let project = look(&repo_of(&args)?)?;
    let cow = if args.flag(&["--no-cow"]) {
        Some(false)
    } else if args.flag(&["--cow"]) {
        Some(true)
    } else if !config.worktree_cow {
        Some(false)
    } else {
        project.cow.or(Some(config.worktree_cow))
    };
    let options = Options { branch: args.option(&["--branch"]).map(str::to_string), dir, cow, prefix: config.worktree_branch_prefix.clone() };
    let plan = match args.option(&["--on"]) {
        Some(on) => plan_on(&project, name, on, None, &options)?,
        None => plan(&project, name, args.option(&["--base"]), &options)?,
    };
    if let Some(trouble) = &project.trouble {
        eprintln!("cursio: {trouble}");
    }
    // `.cursio/worktree.toml` is a file of the repository, which may be somebody else's: what it says to run is run in the person's
    // own shell only when it is asked for, and is shown before it is run (the window shows it and asks; this has no yes but the flag).
    let run_setup = args.flag(&["--setup"]) && !args.flag(&["--no-setup"]);
    // What is said, as lines for a person; with --json, as one object (the lines are `notes` there).
    let mut said: Vec<String> = Vec::new();
    if let Some(command) = project.setup.as_deref().filter(|_| run_setup) {
        // A person sees it before the setup runs, which can take long; a program that asked for --json gets it among the notes.
        if json {
            said.push(tr_f!("setup   running: {command}", command = command));
        } else {
            println!("{}", tr_f!("setup   running: {command}", command = command));
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
    }
    // The person's own command for a new Worktree runs where the project's setup does: after it, and only where the setup is asked for.
    let made = make_files(&plan)?;
    let made = if run_setup { make_setup_with(&plan, made, config.worktree_made_command.as_deref(), &Stop::default()) } else { made };
    said.push(tr_f!("task    {}", plan.name));
    said.push(tr_f!("folder  {}", made.path.display()));
    said.push(match plan.start {
        Start::New => tr_f!("branch  {} (from {} at {})", made.branch, plan.base, &plan.base_commit[..plan.base_commit.len().min(9)]),
        Start::Existing => tr_f!("branch  {branch} (the branch that was there, as it is; archiving keeps it)", branch = made.branch),
        Start::Remote => tr_f!(
            "branch  {branch} (made here where {remote}/{branch} is, and following it)",
            branch = made.branch,
            remote = remote_name(&plan.project.top)
        ),
    });
    if !made.carried.copied.is_empty() {
        said.push(tr_f!("copied  {}", made.carried.copied.join(", ")));
    }
    if !made.carried.cloned.is_empty() {
        said.push(tr_f!("cloned  {}", made.carried.cloned.join(", ")));
    }
    for (name, why) in &made.carried.skipped {
        said.push(tr_f!("not copied  {name}: {why}", name = name, why = why));
    }
    for note in &made.notes {
        said.push(tr_f!("note    {note}", note = note));
    }
    let mut failed = false;
    match &made.setup {
        Setup::Nothing => {
            if let Some(command) = project.setup.as_deref().filter(|_| !run_setup) {
                if args.flag(&["--no-setup"]) {
                    said.push(tr_f!("setup   not run ({command})", command = command));
                } else {
                    said.push(setup_not_run_words().to_string());
                }
            }
        }
        Setup::Done { command, log } => said.push(tr_f!("setup   {command}: done (what it said: {})", log.display(), command = command)),
        Setup::Failed { command, why, log } => {
            failed = true;
            said.push(tr_f!("setup   {command}: {why} (what it said: {})", log.display(), command = command, why = why));
        }
        // Nothing asks the command line to stop: it is only here so that the match is whole.
        Setup::Stopped { command, log } => {
            failed = true;
            said.push(tr_f!("setup   {command}: stopped (what it said: {})", log.display(), command = command));
        }
    }
    if let Some((line, bad)) = own_command_line(&made.own) {
        failed |= bad;
        said.push(line);
    }
    let mut started = None;
    if let Some(agent) = agent {
        let mut line = crate::control::connect_to(None, true)?;
        let pane = crate::control::launch(
            &mut line,
            crate::wire::Launch {
                cwd: Some(made.path.to_string_lossy().into_owned()),
                name: crate::wire::tidy_name(&plan.name),
                input: Some(format!("{}\r", agent.command)),
                parent_pane,
                idem: None,
            },
        )?;
        said.push(tr_f!("agent   {} in pane {pane}", agent.name, pane = pane));
        started = Some((agent.name, pane, line));
    }
    if json {
        let object = serde_json::json!({
            "ok": true,
            "task": plan.name,
            "folder": made.path.to_string_lossy(),
            "branch": made.branch,
            "start": match plan.start {
                Start::New => "new",
                Start::Existing => "existing",
                Start::Remote => "remote",
            },
            "base": plan.base,
            "setup_failed": failed,
            "agent": started.as_ref().map(|(name, pane, _)| serde_json::json!({"name": name, "pane": pane})),
            "notes": said,
        });
        println!("{object}");
    } else {
        said.iter().for_each(|line| println!("{line}"));
    }
    if let (Some((_, pane, mut line)), Some(prompt)) =
        (started, args.option(&["--prompt"]).filter(|p| !p.trim().is_empty()))
    {
        let code = crate::control::agent_start_prompt_from(
            &mut line,
            parent_pane,
            pane,
            prompt,
            args.flag(&["--wait"]),
            timeout,
        )?;
        if code != 0 {
            return Ok(code);
        }
    }
    Ok(i32::from(failed))
}

/// What a command of the person's own (`worktree_made_command`, `worktree_removed_command`) came to, as a line of the command line, and whether it ended badly: none where none ran.
fn own_command_line(own: &Setup) -> Option<(String, bool)> {
    match own {
        Setup::Nothing => None,
        Setup::Done { command, log } => Some((tr_f!("command {command}: done (what it said: {})", log.display(), command = command), false)),
        Setup::Failed { command, why, log } => Some((tr_f!("command {command}: {why} (what it said: {})", log.display(), command = command, why = why), true)),
        Setup::Stopped { command, log } => Some((tr_f!("command {command}: stopped (what it said: {})", log.display(), command = command), true)),
    }
}

/// The panes of the session server; none where no server runs (a list of tasks does not start one).
fn all_panes() -> Vec<crate::wire::PaneInfo> {
    let Ok(mut line) = crate::control::connect_to(None, false) else { return Vec::new() };
    crate::control::panes_of(&mut line).unwrap_or_default()
}

/// What `list --json` says of changes that are not committed: whether there are any, and `null` where that is not known: no folder, or a status that git did not give. Its words
/// say "its changes could not be checked", and a `false` beside them said that nothing was in the folder.
fn dirty_of(state: Option<&State>) -> Option<bool> {
    state.filter(|state| !state.unread).map(|state| state.changed > 0)
}

fn list_tasks(rest: &[String]) -> Result<i32, String> {
    let args = crate::control::Args::read(rest, &["--json"], &["--repo", "--pane"])?;
    if !args.words.is_empty() {
        return Err("cursio worktree list [--repo DIR] [--json]".to_string());
    }
    let json = args.flag(&["--json"]);
    let entries = list(&repo_of(&args)?)?;
    let home = crate::procinfo::home();
    let Some(main) = entries.first() else { return Ok(0) };
    let panes = if json { all_panes() } else { Vec::new() };
    // A pane is in the worktree whose folder is the deepest one that holds the pane's own.
    let owner = |pane: &crate::wire::PaneInfo| {
        let cwd = Path::new(pane.cwd.as_deref()?);
        let deepest = entries.iter().enumerate().filter(|(_, entry)| crate::os_fs::is_within(cwd, &entry.path));
        deepest.max_by_key(|(_, entry)| entry.path.components().count()).map(|(at, _)| at)
    };
    let mut all = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let kind = match entry.origin {
            Origin::Main => "project",
            Origin::Task => "task",
            Origin::Other => "other",
        };
        let state = (entry.origin.made() && entry.path.exists()).then(|| state_of(entry, main));
        let how = state.as_ref().map(State::words).unwrap_or_default();
        if json {
            let inside: Vec<serde_json::Value> = panes
                .iter()
                .filter(|pane| owner(pane) == Some(at))
                .map(|pane| {
                    let agent = pane.status.as_ref().and_then(|status| status.agent.clone());
                    serde_json::json!({"pane": pane.id, "name": pane.name, "agent": agent})
                })
                .collect();
            all.push(serde_json::json!({
                "kind": kind,
                "name": entry.name,
                "branch": entry.branch,
                "folder": entry.path,
                "dirty": dirty_of(state.as_ref()),
                "state": state.as_ref().map(|_| how.clone()),
                "panes": inside,
            }));
            continue;
        }
        let line = format!(
            "{kind:<8}{:<20} {:<28} {}  {how}",
            entry.name,
            entry.branch.as_deref().unwrap_or(tr!("(detached)")),
            shown(&entry.path, home.as_deref()),
        );
        println!("{}", line.trim_end());
    }
    if json {
        println!("{}", serde_json::json!({"ok": true, "worktrees": all}));
    }
    Ok(0)
}

fn archive_task(rest: &[String]) -> Result<i32, String> {
    let (config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    archive_task_in(&config, rest)
}

fn archive_task_in(config: &Config, rest: &[String]) -> Result<i32, String> {
    let args = crate::control::Args::read(rest, &["--force", "--json"], &["--repo", "--pane"])?;
    let json = args.flag(&["--json"]);
    let [name] = args.words.as_slice() else {
        return Err("cursio worktree archive NAME [--force]".to_string());
    };
    let entries = list(&repo_of(&args)?)?;
    let entry = find_made(&entries, name)?;
    let mode = if args.flag(&["--force"]) { Mode::Force } else { Mode::Remove };
    // Git does not count the files that it ignores (a `.env`, a local database), so the plain mode alone would take them with the folder, and Archive Task warns of them before it does.
    // Here nobody is asked, and a program that calls this (`worktree_archive` of the tools) is never given `--force`: what a person may miss keeps the task, as it does in a clean-up that
    // nobody watches. `--force` is the person's own word for taking it all.
    let held_back = if mode == Mode::Force { None } else { clean::ignored_keeps(entry) };
    // What the person gave to run before a task goes (`worktree_removed_command`) is run as the window's removal runs it (`archive_with`): after the last check that could keep
    // the task, in its folder. A command that ends badly does not keep the task; it makes this a failed run, as the command of a new task does.
    let done = match &held_back {
        Some(why) => {
            let main = entries.first().ok_or(tr!("the project has no worktree"))?;
            Archived { state: state_of(entry, main), removed: false, branch_deleted: false, kept: Some(why.said()), before: Setup::Nothing }
        }
        None => archive_with(&repo_of(&args)?, &entry.path, mode, config.worktree_removed_command.as_deref())?,
    };
    let own = own_command_line(&done.before);
    let command_failed = own.as_ref().is_some_and(|(_, bad)| *bad);
    if let Some(why) = &done.kept {
        if json {
            // What a program is told does not offer --force: whoever asked has not got it to give.
            let message = format!("{}: kept, nothing was taken away: {why}", entry.name);
            println!("{}", serde_json::json!({"ok": false, "kept": true, "message": message}));
            return Ok(1);
        }
        println!("{}: kept: {why}", entry.name);
        if let Some((line, _)) = &own {
            println!("{line}");
        }
        if done.state.at_risk() || held_back.is_some() {
            println!("(--force takes it away anyway; its commits stay on {})", entry.branch.as_deref().unwrap_or("its branch"));
        }
        return Ok(1);
    }
    if json {
        let words = done.state.words();
        println!(
            "{}",
            serde_json::json!({"ok": true, "task": entry.name, "archived": true, "state": words, "branch": entry.branch, "branch_deleted": done.branch_deleted, "command_failed": command_failed})
        );
        return Ok(i32::from(command_failed));
    }
    println!("{}: archived ({})", entry.name, done.state.words());
    match (&entry.branch, done.branch_deleted) {
        (Some(branch), true) => println!("branch {branch} was merged and is gone"),
        (Some(branch), false) => println!("branch {branch} is kept"),
        _ => {}
    }
    if let Some((line, _)) = &own {
        println!("{line}");
    }
    Ok(i32::from(command_failed))
}

/// The task of `entries` that `name` says: by its folder, else by its name or its branch; the names of the others when there is none. The
/// folder is the one word that no two tasks share, so it is looked at first and always says which. A name or a branch that more than one task
/// answers to is not guessed (the first of two tasks that are both called `fix` is not the one that was meant, and `archive` takes away what
/// this finds): the error names each folder.
fn find_made<'a>(entries: &'a [Entry], name: &str) -> Result<&'a Entry, String> {
    let made: Vec<&Entry> = entries.iter().filter(|entry| entry.origin.made()).collect();
    if let Some(by_folder) = made.iter().copied().find(|entry| crate::os_fs::same_place(&entry.path, Path::new(name))) {
        return Ok(by_folder);
    }
    let said: Vec<&Entry> = made.iter().copied().filter(|entry| entry.name == name || entry.branch.as_deref() == Some(name)).collect();
    match said.as_slice() {
        [one] => Ok(*one),
        [] => {
            let names: Vec<&str> = made.iter().map(|entry| entry.name.as_str()).collect();
            Err(tr_f!("no task is called {name} ({})", if names.is_empty() { "there are none".to_string() } else { names.join(", ") }, name = name))
        }
        several => {
            let folders: Vec<String> = several.iter().map(|entry| entry.path.display().to_string()).collect();
            Err(tr_f!("{} tasks are called {name}: say which one by its folder ({})", several.len(), folders.join(", "), name = name))
        }
    }
}

/// Who is at work in the Worktree at `root`, by what the session server says of its panes: a pane whose shell is in the folder or under it, that
/// has not ended, and whose agent says it works or waits. Named as `cursio ps` names a pane: the agent (or the program in it) and the pane's
/// number. A Thread whose turn only its window knows of is not among them: the window's own button asks its own panes.
fn agent_at_work_in(root: &Path, panes: &[crate::wire::PaneInfo]) -> Option<String> {
    use crate::wire::AgentState::{Waiting, Working};
    panes.iter().find_map(|pane| {
        let status = pane.status.as_ref()?;
        let inside = pane.cwd.as_deref().is_some_and(|cwd| crate::os_fs::is_within(Path::new(cwd), root));
        let works = pane.exited.is_none() && inside && matches!(status.state, Working | Waiting);
        works.then(|| tr_f!("{} (pane {})", status.agent.as_deref().unwrap_or(&pane.process), pane.id))
    })
}

/// What `cursio worktree clear-build --json` prints for a clearing that was done.
fn clear_build_json(task: &str, done: &size::Cleared) -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "task": task,
        "freed_bytes": done.freed.bytes,
        "freed_at_least": done.freed.at_least,
        "removed": done.removed,
        "kept": done.kept,
        "words": done.words(),
    })
}

fn clear_build_task(rest: &[String]) -> Result<i32, String> {
    clear_build_with(rest, &all_panes)
}

/// `clear-build` with the panes that the server has given (a test gives its own).
fn clear_build_with(rest: &[String], panes: &dyn Fn() -> Vec<crate::wire::PaneInfo>) -> Result<i32, String> {
    let args = crate::control::Args::read(rest, &["--json"], &["--repo", "--pane"])?;
    let json = args.flag(&["--json"]);
    let [name] = args.words.as_slice() else {
        return Err("cursio worktree clear-build NAME [--json]".to_string());
    };
    let entries = list(&repo_of(&args)?)?;
    let entry = find_made(&entries, name)?;
    // The panes are asked only for a Worktree that is one of ours and is there: nothing is asked for a name that is wrong.
    let running = agent_at_work_in(&entry.path, &panes());
    let done = size::clear_build(&entry.path, running.as_deref())?;
    if json {
        println!("{}", clear_build_json(&entry.name, &done));
    } else {
        println!("{}: {}", entry.name, done.words());
    }
    Ok(if done.kept.iter().any(|kept| kept.failed) { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a test, empty.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-worktree-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        crate::os_fs::canonical(&dir).unwrap()
    }

    /// A git of the test's own: none of the user's settings are read or touched.
    fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
        Command::new(disk::git().expect("git"))
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
            .env("GIT_CONFIG_SYSTEM", crate::os_paths::null_device())
            .output()
            .unwrap()
    }

    fn git_ok(dir: &Path, args: &[&str]) -> String {
        let said = git_of(dir, args);
        assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
        String::from_utf8_lossy(&said.stdout).trim().to_string()
    }

    /// A repository to work in, `app`, in a folder of its own, with one commit and an `.env` that git does not have.
    /// Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as
    /// `SKIPPED`, and the answer is `None`.
    fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
        if disk::git().is_none() {
            println!("SKIPPED: {name}: there is no git here");
            return None;
        }
        let dir = folder(name);
        let top = dir.join("app");
        fs::create_dir_all(top.join("web")).unwrap();
        fs::write(top.join("web/file.txt"), "hello").unwrap();
        fs::write(top.join(".gitignore"), ".env\n.env.local\nnode_modules/\n").unwrap();
        fs::write(top.join(".tool-versions"), "node 22\n").unwrap();
        let init = git_of(&top, &["init", "-q"]);
        if !init.status.success() {
            let said = String::from_utf8_lossy(&init.stderr);
            if said.contains(".git/hooks") && said.contains("Operation not permitted") {
                println!("SKIPPED: {name}: git is refused its hooks folder here (Operation not permitted)");
                let _ = fs::remove_dir_all(&dir);
                return None;
            }
            panic!("init: {said}");
        }
        // The files of a task are written by the git that Cursio runs, with the `core.autocrlf` that the machine has (Git for Windows sets it on): it is
        // put off in the repository, so that the file that is checked out is the file that was committed.
        git_ok(&top, &["config", "core.autocrlf", "false"]);
        git_ok(&top, &["add", "."]);
        git_ok(&top, &["commit", "-q", "-m", "first"]);
        // What a project keeps out of git, and needs to run.
        fs::write(top.join(".env"), "TOKEN=secret\n").unwrap();
        crate::os_fs::set_mode(&top.join(".env"), 0o600).unwrap();
        Some((dir, crate::os_fs::canonical(&top).unwrap()))
    }

    #[test]
    fn a_name_is_one_folder_and_nothing_else() {
        assert_eq!(tidy_name("  fix login  ").unwrap(), "fix-login");
        assert_eq!(tidy_name("fix-login_2.1").unwrap(), "fix-login_2.1");
        assert_eq!(tidy_name("исправить вход").unwrap(), "исправить-вход");
        // (A tab is a space between words, and is made a dash; the bell is no letter.)
        assert_eq!(tidy_name("a\tb").unwrap(), "a-b");
        for bad in ["", "   ", "a/b", "/etc", "..", "a..b", ".hidden", "-rf", "x.lock", "x.", "a\\b", "a:b", "a~b", "a^b", "a$b", "a;b", "a\u{7}b", &"x".repeat(80)] {
            let said = tidy_name(bad);
            assert!(said.is_err(), "{bad:?} was taken as {said:?}");
        }
        assert!(tidy_name("a/b").unwrap_err().contains('/'));
        assert!(tidy_name("a..b").unwrap_err().contains(".."));
    }

    #[test]
    fn a_task_goes_next_to_the_project_or_where_the_config_says() {
        // The places are whole paths of the system that runs the test (`C:\home\me` on Windows, which has no whole path without a drive).
        use crate::testkit::whole;
        let main = PathBuf::from(whole("/home/me/Projects/app"));
        assert_eq!(place(&main, "fix", None), Some(PathBuf::from(whole("/home/me/Projects/app-worktrees/fix"))));
        assert_eq!(place(&main, "fix", Some(Path::new(&whole("/work")))), Some(PathBuf::from(whole("/work/app/fix"))));
        assert_eq!(place(Path::new(&whole("/")), "fix", None), None);
        let home_path = PathBuf::from(whole("/home/me"));
        let home = Some(home_path.as_path());
        assert_eq!(resolve_dir("~/tasks", home).unwrap(), PathBuf::from(whole("/home/me/tasks")));
        assert_eq!(resolve_dir(&whole("/srv/tasks"), home).unwrap(), PathBuf::from(whole("/srv/tasks")));
        assert!(resolve_dir("tasks", home).unwrap_err().contains("whole path"));
        assert!(resolve_dir("~/tasks", None).is_err(), "a ~ that has no home is not a path");
        assert_eq!(shown(&main, home), "~/Projects/app");
        assert_eq!(shown(Path::new(&whole("/srv/x")), home), whole("/srv/x"));
        assert_eq!(shown(&home_path, home), "~");
    }

    #[test]
    fn the_project_says_what_more_to_copy_and_what_to_run() {
        let dir = folder("settings");
        assert_eq!(read_settings(&dir), (Settings::default(), None));
        fs::create_dir_all(dir.join(".cursio")).unwrap();
        fs::write(dir.join(SETTINGS), "copy = [\"web/.env\", \"secrets.json\"]\nsetup = \"  npm install  \"\n").unwrap();
        let (settings, trouble) = read_settings(&dir);
        assert_eq!(trouble, None);
        assert_eq!(settings.copy, ["web/.env", "secrets.json"]);
        assert_eq!(settings.setup.as_deref(), Some("npm install"));
        // A setup of nothing is none; what is not understood is said, and is as if it said nothing.
        fs::write(dir.join(SETTINGS), "setup = \"   \"\n").unwrap();
        assert_eq!(read_settings(&dir).0.setup, None);
        fs::write(dir.join(SETTINGS), "copy = [\n").unwrap();
        let (settings, trouble) = read_settings(&dir);
        assert_eq!(settings, Settings::default());
        assert!(trouble.unwrap().starts_with(".cursio/worktree.toml: line"), "the line is said");
        fs::write(dir.join(SETTINGS), format!("setup = \"{}\"\n", "x".repeat(5000))).unwrap();
        assert!(read_settings(&dir).1.is_some(), "a command of a book is not one");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_paths_inside_the_project_are_copied_and_never_git_s_own() {
        assert_eq!(safe_relative(".env"), Some(PathBuf::from(".env")));
        assert_eq!(safe_relative(" ./web/.env "), Some(PathBuf::from("web/.env")));
        for bad in ["", "/etc/passwd", "../x", "a/../../x", ".git", ".git/config", "a/.git/hooks/post-checkout", "~"] {
            if bad == "~" {
                // (A folder that is called ~ is a name like another.)
                assert_eq!(safe_relative(bad), Some(PathBuf::from("~")));
            } else {
                assert_eq!(safe_relative(bad), None, "{bad:?}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn files_are_carried_over_never_over_another_and_never_out_of_the_project() {
        let dir = folder("carry");
        let (top, new) = (dir.join("top"), dir.join("new"));
        fs::create_dir_all(top.join("web")).unwrap();
        fs::create_dir_all(new.join("web")).unwrap();
        fs::write(top.join(".env"), "A=1\n").unwrap();
        crate::os_fs::set_mode(&top.join(".env"), 0o600).unwrap();
        fs::write(top.join("web/.env.local"), "B=2\n").unwrap();
        crate::os_fs::set_mode(&top.join("web/.env.local"), 0o640).unwrap();
        fs::write(top.join(".npmrc"), "x=1\n").unwrap();
        fs::write(new.join(".npmrc"), "mine=1\n").unwrap();
        fs::write(dir.join("outside.txt"), "not yours\n").unwrap();
        crate::os_fs::symlink("../outside.txt", top.join("link-out")).unwrap();
        crate::os_fs::symlink(".env", top.join("link-in")).unwrap();
        fs::write(top.join("big"), vec![b'x'; (MOST_COPIED + 1) as usize]).unwrap();
        fs::create_dir_all(top.join("folder")).unwrap();
        // A folder of the new worktree that leads out of it (a link that git checked out).
        let away = dir.join("away");
        fs::create_dir_all(&away).unwrap();
        crate::os_fs::symlink(&away, new.join("leak")).unwrap();
        fs::create_dir_all(top.join("leak")).unwrap();
        fs::write(top.join("leak/.env"), "C=3\n").unwrap();

        let list: Vec<String> =
            [".env", "web/.env.local", ".npmrc", "link-out", "link-in", "big", "folder", "../outside.txt", ".git/config", "leak/.env", "gone"]
                .iter()
                .map(|name| name.to_string())
                .collect();
        let done = carry_env(&top, &new, &list);
        assert_eq!(done.copied, [".env", "web/.env.local", "link-in"]);
        assert_eq!(fs::read_to_string(new.join(".env")).unwrap(), "A=1\n");
        // The mode is the original's, and the copy was private first.
        assert_eq!(fs::metadata(new.join(".env")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(new.join("web/.env.local")).unwrap().permissions().mode() & 0o777, 0o640);
        // A link that stays in the project is the file it leads to.
        assert_eq!(fs::read_to_string(new.join("link-in")).unwrap(), "A=1\n");
        assert!(!new.join("link-in").is_symlink());
        let why = |name: &str| done.skipped.iter().find(|(skipped, _)| skipped == name).map(|(_, why)| why.clone()).unwrap_or_default();
        assert_eq!(fs::read_to_string(new.join(".npmrc")).unwrap(), "mine=1\n", "a file that is there is not written over");
        assert!(why(".npmrc").contains("there already"), "{:?}", done.skipped);
        assert!(why("link-out").contains("leaves the project"));
        assert!(why("big").contains("too big"));
        assert!(why("folder").contains("not a file"));
        assert!(why("../outside.txt").contains("not a path inside"));
        assert!(why(".git/config").contains("not a path inside"));
        assert!(why("leak/.env").contains("leaves it"), "{:?}", done.skipped);
        assert!(!away.join(".env").exists(), "nothing was written outside the task");
        assert!(why("gone").contains("not there"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, where a file has no mode to keep and a link to a file asks for a right that an account may not hold (where it has none, the two links are not made, and
    /// that is said). A folder of the new worktree that leads out of it is a junction here, which asks for no right, and the paths that climb or begin elsewhere are spelt as
    /// Windows spells them.
    #[cfg(windows)]
    #[test]
    fn files_are_carried_over_never_over_another_and_never_out_of_the_project_whichever_way_the_path_is_spelt_on_windows() {
        let dir = folder("carry");
        let (top, new) = (dir.join("top"), dir.join("new"));
        fs::create_dir_all(top.join("web")).unwrap();
        fs::create_dir_all(new.join("web")).unwrap();
        fs::write(top.join(".env"), "A=1\n").unwrap();
        fs::write(top.join("web/.env.local"), "B=2\n").unwrap();
        fs::write(top.join(".npmrc"), "x=1\n").unwrap();
        fs::write(new.join(".npmrc"), "mine=1\n").unwrap();
        fs::write(dir.join("outside.txt"), "not yours\n").unwrap();
        let links = crate::os_fs::symlink(r"..\outside.txt", top.join("link-out")).is_ok() && crate::os_fs::symlink(".env", top.join("link-in")).is_ok();
        if !links {
            println!("SKIPPED: the links to a file in the files that are carried: this account has no right to make one");
        }
        fs::write(top.join("big"), vec![b'x'; (MOST_COPIED + 1) as usize]).unwrap();
        fs::create_dir_all(top.join("folder")).unwrap();
        // A folder of the new worktree that leads out of it (a link that git checked out).
        let away = dir.join("away");
        fs::create_dir_all(&away).unwrap();
        crate::os_fs::link_folder(&away, &new.join("leak")).unwrap();
        fs::create_dir_all(top.join("leak")).unwrap();
        fs::write(top.join("leak/.env"), "C=3\n").unwrap();

        let climbing = ["../outside.txt", ".git/config", r"..\outside.txt", r".git\config", r"C:\outside.txt", r"\outside.txt"];
        let list: Vec<String> = [".env", "web/.env.local", ".npmrc", "link-out", "link-in", "big", "folder", "leak/.env", "gone"]
            .iter()
            .chain(&climbing)
            .map(|name| name.to_string())
            .collect();
        let done = carry_env(&top, &new, &list);
        let mut copied = vec![".env", "web/.env.local"];
        if links {
            copied.push("link-in");
        }
        assert_eq!(done.copied, copied, "{done:?}");
        assert_eq!(fs::read_to_string(new.join(".env")).unwrap(), "A=1\n");
        assert_eq!(fs::read_to_string(new.join("web/.env.local")).unwrap(), "B=2\n");
        let why = |name: &str| done.skipped.iter().find(|(skipped, _)| skipped == name).map(|(_, why)| why.clone()).unwrap_or_default();
        if links {
            // A link that stays in the project is the file it leads to.
            assert_eq!(fs::read_to_string(new.join("link-in")).unwrap(), "A=1\n");
            assert!(!new.join("link-in").is_symlink());
            assert!(why("link-out").contains("leaves the project"), "{:?}", done.skipped);
        }
        assert_eq!(fs::read_to_string(new.join(".npmrc")).unwrap(), "mine=1\n", "a file that is there is not written over");
        assert!(why(".npmrc").contains("there already"), "{:?}", done.skipped);
        assert!(why("big").contains("too big"));
        assert!(why("folder").contains("not a file"));
        for name in climbing {
            assert!(why(name).contains("not a path inside"), "{name}: {:?}", done.skipped);
        }
        assert!(why("leak/.env").contains("leaves it"), "{:?}", done.skipped);
        assert!(!away.join(".env").exists(), "nothing was written outside the task");
        assert!(why("gone").contains("not there"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_git_lists_of_worktrees_is_read_block_by_block() {
        let text = "worktree /p/app\nHEAD aaaa\nbranch refs/heads/main\n\nworktree /p/app-worktrees/fix\nHEAD bbbb\nbranch refs/heads/cursio/fix\nlocked busy\n\nworktree /p/loose\nHEAD cccc\ndetached\nprunable gone\n";
        let found = parse_list(text);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], Raw { path: "/p/app".into(), head: "aaaa".into(), branch: Some("main".into()), locked: false, prunable: false });
        assert_eq!(found[1].branch.as_deref(), Some("cursio/fix"));
        assert!(found[1].locked && !found[1].prunable);
        assert_eq!(found[2].branch, None);
        assert!(found[2].prunable);
        assert!(parse_list("").is_empty());
    }

    #[test]
    fn a_task_is_a_worktree_on_a_branch_of_its_own_with_the_files_it_needs() {
        let Some((dir, top)) = repository("task") else { return };
        let project = look(&top.join("web")).unwrap();
        assert_eq!(project.top, top);
        assert_eq!(project.main, top);
        assert_eq!(project.branch.as_deref(), Some("main"));
        assert_eq!(project.branches, ["main"]);
        // `.env` is not in git and is carried; `.tool-versions` is, and is in the task already.
        assert_eq!(project.carry, [".env"]);
        assert_eq!(project.setup, None);

        let planned = plan(&project, "  fix login ", None, &Options::default()).unwrap();
        assert_eq!(planned.name, "fix-login");
        assert_eq!(planned.branch, "cursio/fix-login");
        assert_eq!(planned.base, "main");
        assert_eq!(planned.path, dir.join("app-worktrees/fix-login"));
        assert!(!planned.path.exists(), "planning makes nothing");

        let made = make(&planned, true).unwrap();
        assert_eq!(made.path, dir.join("app-worktrees/fix-login"));
        assert!(made.path.join("web/file.txt").exists());
        assert_eq!(fs::read_to_string(made.path.join(".env")).unwrap(), "TOKEN=secret\n");
        assert_eq!(made.carried.copied, [".env"]);
        assert_eq!(made.setup, Setup::Nothing);
        assert_eq!(git_ok(&made.path, &["rev-parse", "--abbrev-ref", "HEAD"]), "cursio/fix-login");
        assert_eq!(git_ok(&top, &["rev-parse", "main"]), git_ok(&made.path, &["rev-parse", "HEAD"]));
        // The copied file is not work: it shows as no change of the task.
        let entries = list(&top).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!((entries[0].origin, entries[1].origin), (Origin::Main, Origin::Task));
        assert_eq!(entries[1].name, "fix-login");
        assert_eq!(entries[1].base.as_deref(), Some("main"));
        assert_eq!(entries[1].copied, [".env"]);
        assert_eq!(entries[1].path, made.path);

        // The same name again: the branch is there, and so is the folder.
        let again = plan_again(&project, "fix login").unwrap_err();
        assert!(again.contains("cursio/fix-login") && again.contains("there already"), "{again}");
        // Another name, from a tag, and from a commit; and a base that is nothing.
        git_ok(&top, &["tag", "v1"]);
        let first = git_ok(&top, &["rev-parse", "HEAD"]);
        assert_eq!(plan_with(&project, "from-tag", Some("v1")).unwrap().base_commit, first);
        assert_eq!(plan_with(&project, "from-sha", Some(&first[..10])).unwrap().base_commit, first);
        assert!(plan_with(&project, "nothing", Some("no-such-thing")).unwrap_err().contains("no-such-thing"));
        assert!(plan_with(&project, "option", Some("--output=/tmp/x")).is_err(), "a base is not an option of git");
        // A branch of the person's own, which git has to take.
        let own = Options { branch: Some("feature/login".into()), dir: None, cow: None, prefix: None };
        assert_eq!(plan(&project, "mine", None, &own).unwrap().branch, "feature/login");
        let bad = Options { branch: Some("a b..c".into()), dir: None, cow: None, prefix: None };
        assert!(plan(&project, "bad", None, &bad).unwrap_err().contains("branch"));
        let option = Options { branch: Some("-x".into()), dir: None, cow: None, prefix: None };
        assert!(plan(&project, "option", None, &option).is_err());
        // The config's folder, and a folder inside the project (which would show as its changes).
        let elsewhere = Options { branch: None, dir: Some(dir.join("tasks")), cow: None, prefix: None };
        assert_eq!(plan(&project, "there", None, &elsewhere).unwrap().path, dir.join("tasks/app/there"));
        let inside = Options { branch: None, dir: Some(top.join("tasks")), cow: None, prefix: None };
        assert!(plan(&project, "inside", None, &inside).unwrap_err().contains("inside the project"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn plan_with(project: &Project, name: &str, base: Option<&str>) -> Result<Plan, String> {
        plan(project, name, base, &Options::default())
    }

    /// A folder that the disk names in the long spelling of Windows (`\\?\C:\...`, what the std library answers there to `canonicalize`) is a
    /// folder like any other: git is given the short spelling that it takes, and the folder that is told is in it too. (The std call is made here
    /// on purpose: `os_fs::canonical` puts the long spelling in the short one, and the folder is to be given as the disk spells it.) A Unix has no
    /// such spelling, and the folder is as it is.
    #[test]
    fn a_task_in_a_folder_that_the_disk_names_in_the_long_spelling_is_made_and_told_in_the_short_one() {
        let Some((dir, top)) = repository("long-spelling") else { return };
        let project = look(&top).unwrap();
        let given = std::fs::canonicalize(&dir).unwrap().join("tasks");
        let planned = plan(&project, "long", None, &Options { dir: Some(given), ..Options::default() }).unwrap();
        let made = create(&planned).unwrap();
        assert!(made.path.join("web").join("file.txt").is_file(), "git made the folder: {:?}", made.path);
        assert!(!made.path.to_string_lossy().starts_with(r"\\?\"), "the folder that is told is read by a person and given to programs: {:?}", made.path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_repository_with_no_commit_says_in_plain_words_that_it_has_nothing_to_make_a_worktree_from() {
        if disk::git().is_none() {
            println!("SKIPPED: no commit: there is no git here");
            return;
        }
        // Begun with `git init`, and nothing committed: git itself has no branch yet, only the name `main` that HEAD points at.
        let dir = folder("no-commit");
        let init = git_of(&dir, &["init", "-q"]);
        if !init.status.success() {
            let said = String::from_utf8_lossy(&init.stderr);
            if said.contains(".git/hooks") && said.contains("Operation not permitted") {
                println!("SKIPPED: no commit: git is refused its hooks folder here (Operation not permitted)");
                let _ = fs::remove_dir_all(&dir);
                return;
            }
            panic!("init: {said}");
        }
        let project = look(&dir).unwrap();
        assert!(project.unborn && project.without_commits(), "a repository with no commit says so");
        assert_eq!((project.branch.as_deref(), project.branches.is_empty()), (Some("main"), true));
        // Whatever is asked, the one thing said is why: not that there is no branch called main.
        for base in [None, Some("main"), Some("HEAD")] {
            let said = plan_with(&project, "try-it", base).unwrap_err();
            assert_eq!(said, NO_COMMITS, "base {base:?}");
        }
        assert_eq!(NO_COMMITS, "this folder has no commits yet, so a worktree cannot be made");
        assert!(!NO_COMMITS.contains("no branch"), "it does not blame a branch");
        // The first commit ends it: the same folder is a project like any other.
        fs::write(dir.join("file.txt"), "hello").unwrap();
        git_ok(&dir, &["add", "."]);
        git_ok(&dir, &["commit", "-q", "-m", "first"]);
        let project = look(&dir).unwrap();
        assert!(!project.unborn && !project.without_commits());
        assert!(plan_with(&project, "try-it", None).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_branch_with_no_commit_is_a_project_without_commits_only_when_no_other_branch_has_one() {
        let project = |unborn: bool, branches: &[&str]| Project {
            top: PathBuf::from("/p"),
            main: PathBuf::from("/p"),
            branch: Some("new".to_string()),
            branches: branches.iter().map(|branch| branch.to_string()).collect(),
            remote_branches: Vec::new(),
            in_use: Vec::new(),
            carry: Vec::new(),
            caches: Vec::new(),
            include_folders: Vec::new(),
            cow: None,
            setup: None,
            trouble: None,
            unborn,
        };
        assert!(project(true, &[]).without_commits());
        assert!(!project(true, &["main"]).without_commits(), "a task can be made from the branch that has commits");
        assert!(!project(false, &[]).without_commits(), "a checked-out commit is something to make it from");
    }

    #[cfg(unix)]
    #[test]
    fn the_log_of_a_setup_is_a_new_file_of_its_own_and_not_one_that_someone_made_first() {
        let dir = folder("log");
        // The old name was known beforehand, so that someone else could have made it first, as a link to a file of the person's.
        let old_name = dir.join(format!("cursio-setup-t-{}.log", std::process::id()));
        let precious = dir.join("precious.txt");
        fs::write(&precious, "keep").unwrap();
        crate::os_fs::symlink(&precious, &old_name).unwrap();
        let log = private_log_in(&dir, "t");
        assert_ne!(log, old_name, "the name is the one that was known before");
        let meta = fs::symlink_metadata(&log).unwrap();
        assert!(meta.is_file() && meta.len() == 0, "it is a new file: {meta:?}");
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        // Another is another, and what the link pointed at was not touched.
        assert_ne!(private_log_in(&dir, "t"), log);
        assert_eq!(fs::read_to_string(&precious).unwrap(), "keep");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows: what someone made first is a file of the person's own (a link to one asks for a right that an account may not hold), and a log has no mode to be private by.
    #[cfg(windows)]
    #[test]
    fn the_log_of_a_setup_is_a_new_file_of_its_own_and_not_one_that_someone_made_first_on_windows() {
        let dir = folder("log");
        let old_name = dir.join(format!("cursio-setup-t-{}.log", std::process::id()));
        fs::write(&old_name, "keep").unwrap();
        let log = private_log_in(&dir, "t");
        assert_ne!(log, old_name, "the name is the one that was known before");
        let meta = fs::symlink_metadata(&log).unwrap();
        assert!(meta.is_file() && meta.len() == 0, "it is a new file: {meta:?}");
        // Another is another, and what was there first was not touched.
        assert_ne!(private_log_in(&dir, "t"), log);
        assert_eq!(fs::read_to_string(&old_name).unwrap(), "keep");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_on_the_way_in_the_task_is_looked_at_before_a_folder_is_made_through_it() {
        let dir = folder("carry-link");
        let (top, new, outside) = (dir.join("top"), dir.join("new"), dir.join("outside"));
        fs::create_dir_all(top.join("linked/sub")).unwrap();
        fs::write(top.join("linked/sub/.env"), "A=1\n").unwrap();
        fs::create_dir_all(top.join("inside/deep")).unwrap();
        fs::write(top.join("inside/deep/.env"), "B=2\n").unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::create_dir_all(&outside).unwrap();
        // A link of the project's files that leaves the task, as git has checked it out in the new folder.
        crate::os_fs::symlink(&outside, new.join("linked")).unwrap();
        let carried = carry_env(&top, &new, &["linked/sub/.env".to_string()]);
        assert!(carried.copied.is_empty(), "{carried:?}");
        assert!(carried.skipped.len() == 1 && carried.skipped[0].1.contains("link that leaves"), "{carried:?}");
        assert!(!outside.join("sub").exists(), "a folder was made outside the task");
        assert!(fs::read_dir(&outside).unwrap().next().is_none(), "something was made outside the task");
        // A link that stays in the task is followed, and a folder that is not there yet is made.
        fs::create_dir_all(new.join("real")).unwrap();
        crate::os_fs::symlink(new.join("real"), new.join("inside")).unwrap();
        let carried = carry_env(&top, &new, &["inside/deep/.env".to_string()]);
        assert_eq!(carried.copied, ["inside/deep/.env"], "{carried:?}");
        assert_eq!(fs::read_to_string(new.join("real/deep/.env")).unwrap(), "B=2\n");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, with the junctions that a folder is linked by there (they ask for no right, and git checks out a link to a folder as one).
    #[cfg(windows)]
    #[test]
    fn a_link_on_the_way_in_the_task_is_looked_at_before_a_folder_is_made_through_it_on_windows() {
        let dir = folder("carry-link");
        let (top, new, outside) = (dir.join("top"), dir.join("new"), dir.join("outside"));
        fs::create_dir_all(top.join("linked/sub")).unwrap();
        fs::write(top.join("linked/sub/.env"), "A=1\n").unwrap();
        fs::create_dir_all(top.join("inside/deep")).unwrap();
        fs::write(top.join("inside/deep/.env"), "B=2\n").unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::create_dir_all(&outside).unwrap();
        // A link of the project's files that leaves the task, as git has checked it out in the new folder.
        crate::os_fs::link_folder(&outside, &new.join("linked")).unwrap();
        let carried = carry_env(&top, &new, &["linked/sub/.env".to_string()]);
        assert!(carried.copied.is_empty(), "{carried:?}");
        assert!(carried.skipped.len() == 1 && carried.skipped[0].1.contains("link that leaves"), "{carried:?}");
        assert!(!outside.join("sub").exists(), "a folder was made outside the task");
        assert!(fs::read_dir(&outside).unwrap().next().is_none(), "something was made outside the task");
        // A link that stays in the task is followed, and a folder that is not there yet is made.
        fs::create_dir_all(new.join("real")).unwrap();
        crate::os_fs::link_folder(&new.join("real"), &new.join("inside")).unwrap();
        let carried = carry_env(&top, &new, &["inside/deep/.env".to_string()]);
        assert_eq!(carried.copied, ["inside/deep/.env"], "{carried:?}");
        assert_eq!(fs::read_to_string(new.join("real/deep/.env")).unwrap(), "B=2\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_worktree_whose_folder_has_a_line_break_in_its_name_is_listed_by_that_name() {
        // What git says with `-z`: a path with a line break in it is one path, and does not make a line that says a branch.
        let text = "worktree /a/b\nbranch refs/heads/spoofed\0HEAD 1111\0branch refs/heads/real\0\0worktree /c\0HEAD 2222\0detached\0\0";
        let raws = parse_list_z(text);
        assert_eq!(raws.len(), 2);
        assert_eq!(raws[0].path, PathBuf::from("/a/b\nbranch refs/heads/spoofed"));
        assert_eq!((raws[0].branch.as_deref(), raws[0].head.as_str()), (Some("real"), "1111"));
        assert_eq!((raws[1].path.as_path(), raws[1].branch.as_deref()), (Path::new("/c"), None));
        // And with git itself.
        let Some((dir, top)) = repository("list-z") else { return };
        let odd = dir.join("odd\nname");
        git_ok(&top, &["worktree", "add", "-q", "-b", "oddly", odd.to_str().unwrap()]);
        let entries = list(&top).unwrap();
        assert_eq!(entries.len(), 2, "{entries:?}");
        assert_eq!(entries[1].path, odd, "{entries:?}");
        assert_eq!(entries[1].branch.as_deref(), Some("oddly"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same read of what git says with `-z`, with the paths as git spells them on Windows (a drive, and `/`). No folder can have a line break in its name there, so no worktree is made with one:
    /// the text is the path of a worktree that was made elsewhere.
    #[cfg(windows)]
    #[test]
    fn a_path_with_a_line_break_in_what_git_lists_is_one_path_and_makes_no_line_that_says_a_branch_on_windows() {
        let text = "worktree C:/a/b\nbranch refs/heads/spoofed\0HEAD 1111\0branch refs/heads/real\0\0worktree C:/c\0HEAD 2222\0detached\0\0";
        let raws = parse_list_z(text);
        assert_eq!(raws.len(), 2);
        assert_eq!(raws[0].path, PathBuf::from("C:/a/b\nbranch refs/heads/spoofed"));
        assert_eq!((raws[0].branch.as_deref(), raws[0].head.as_str()), (Some("real"), "1111"));
        assert_eq!((raws[1].path.as_path(), raws[1].branch.as_deref()), (Path::new("C:/c"), None));
    }

    #[cfg(unix)]
    #[test]
    fn the_command_line_runs_the_setup_of_the_projects_file_only_when_it_is_asked_to() {
        let Some((dir, top)) = repository("cli-setup") else { return };
        TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
        // `.cursio/worktree.toml` is a file of the repository: whoever wrote it, its command is not run with no yes.
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join(SETTINGS), "setup = \"echo ran > setup-ran.txt\"\n").unwrap();
        let repo = top.to_str().unwrap();
        let words = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        let tasks = dir.join("app-worktrees");
        // Without the flag the task is made and the command is left.
        assert_eq!(new_task_in(&Config::default(), &words(&["plain", "--repo", repo])), Ok(0));
        assert!(tasks.join("plain/web/file.txt").exists(), "the task is made");
        assert!(!tasks.join("plain/setup-ran.txt").exists(), "the project's command was run with no yes");
        // `--no-setup` is still taken, and changes nothing.
        assert_eq!(new_task_in(&Config::default(), &words(&["no", "--no-setup", "--repo", repo])), Ok(0));
        assert!(!tasks.join("no/setup-ran.txt").exists());
        // With the flag it is run; and a person who says both is not run.
        assert_eq!(new_task_in(&Config::default(), &words(&["asked", "--setup", "--repo", repo])), Ok(0));
        assert_eq!(fs::read_to_string(tasks.join("asked/setup-ran.txt")).unwrap(), "ran\n");
        assert_eq!(new_task_in(&Config::default(), &words(&["both", "--setup", "--no-setup", "--repo", repo])), Ok(0));
        assert!(!tasks.join("both/setup-ran.txt").exists());
        assert_eq!(
            setup_not_run_words(),
            "setup not run: .cursio/worktree.toml has a setup command; pass --setup to run it"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows: the setup is run by the shell that the machine has (PowerShell or `cmd`), so the command is one that both read, `cmd` called for what is its own.
    #[cfg(windows)]
    #[test]
    fn the_command_line_runs_the_setup_of_the_projects_file_only_when_it_is_asked_to_on_windows() {
        let Some((dir, top)) = repository("cli-setup") else { return };
        // `.cursio/worktree.toml` is a file of the repository: whoever wrote it, its command is not run with no yes.
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join(SETTINGS), "setup = 'cmd /c \"echo ran> setup-ran.txt\"'\n").unwrap();
        let repo = top.to_str().unwrap();
        let words = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        let tasks = dir.join("app-worktrees");
        // Without the flag the task is made and the command is left.
        assert_eq!(new_task_in(&Config::default(), &words(&["plain", "--repo", repo])), Ok(0));
        assert!(tasks.join("plain/web/file.txt").exists(), "the task is made");
        assert!(!tasks.join("plain/setup-ran.txt").exists(), "the project's command was run with no yes");
        // `--no-setup` is still taken, and changes nothing.
        assert_eq!(new_task_in(&Config::default(), &words(&["no", "--no-setup", "--repo", repo])), Ok(0));
        assert!(!tasks.join("no/setup-ran.txt").exists());
        // With the flag it is run; and a person who says both is not run.
        assert_eq!(new_task_in(&Config::default(), &words(&["asked", "--setup", "--repo", repo])), Ok(0));
        assert_eq!(fs::read_to_string(tasks.join("asked/setup-ran.txt")).unwrap().trim(), "ran");
        assert_eq!(new_task_in(&Config::default(), &words(&["both", "--setup", "--no-setup", "--repo", repo])), Ok(0));
        assert!(!tasks.join("both/setup-ran.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_hook_that_leaves_something_running_does_not_hold_the_new_task_up() {
        let Some((dir, top)) = repository("held") else { return };
        // A `post-checkout` hook that starts something in the background that keeps git's output open, as a watcher or a dev
        // server does. (This repository's own hooks are used, whatever the person's git config says.)
        let hooks = top.join(".git/hooks");
        let hook = crate::testkit::stage::executable(&hooks.join("post-checkout"), "#!/bin/sh\nsleep 12 &\n");
        // The hook has never been run, and the system holds the first run of a program back, one at a time over the whole Mac: the 9 s
        // below are for what the task waits for the hook's leftover, not for that queue. It is run once here (its leftover is a sleep
        // with no output open, which nothing waits for), so that the run that is timed is not its first.
        crate::testkit::stage::first_run(&hook);
        git_ok(&top, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
        let planned = plan_with(&look(&top).unwrap(), "held", None).unwrap();
        let began = Instant::now();
        let made = create(&planned).unwrap();
        let took = began.elapsed();
        assert!(made.path.join("web/file.txt").exists(), "the worktree is there");
        assert!(took < crate::testkit::slack_below(Duration::from_secs(9), Duration::from_secs(12)), "making the task waited for what the hook left running: {took:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows: the hook is a script of the `sh` that Git for Windows has (which is what runs a hook there, whatever the file is called), and its leftover is a `sleep`
    /// of that `sh`, which holds git's output open as it does anywhere. The folder the leftover began in is held by it until it ends, and is taken away when it has.
    #[cfg(windows)]
    #[test]
    fn a_hook_that_leaves_something_running_does_not_hold_the_new_task_up_on_windows() {
        let Some((dir, top)) = repository("held") else { return };
        let hooks = top.join(".git/hooks");
        crate::testkit::stage_windows::shell_script(&hooks.join("post-checkout"), "#!/bin/sh\nsleep 12 &\n");
        git_ok(&top, &["config", "core.hooksPath", &hooks.to_string_lossy().replace('\\', "/")]);
        // A call that waits for what the hook left takes its twelve seconds every time, and one that a busy machine held back (a start of git costs more here) takes long once: the better of two
        // tasks is what the bound is for.
        let bound = crate::testkit::slack_below(Duration::from_secs(9), Duration::from_secs(12));
        let mut took = Duration::MAX;
        for name in ["held", "held-again"] {
            let planned = plan_with(&look(&top).unwrap(), name, None).unwrap();
            let began = Instant::now();
            let made = create(&planned).unwrap();
            took = took.min(began.elapsed());
            assert!(made.path.join("web/file.txt").exists(), "the worktree is there");
            if took < bound {
                break;
            }
        }
        assert!(took < bound, "making the task waited for what the hook left running: the better of two took {took:?}");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while fs::remove_dir_all(&dir).is_err() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn plan_again(project: &Project, name: &str) -> Result<Plan, String> {
        plan_with(project, name, None)
    }

    #[test]
    fn a_task_made_from_a_task_is_still_put_next_to_the_project() {
        let Some((dir, top)) = repository("nested") else { return };
        let first = make(&plan_with(&look(&top).unwrap(), "one", None).unwrap(), true).unwrap();
        // Asked from inside the first task: it is the same project, and its folder is where the first one's is.
        let project = look(&first.path).unwrap();
        assert_eq!(project.top, first.path);
        assert_eq!(project.main, top);
        assert_eq!(project.branch.as_deref(), Some("cursio/one"));
        assert_eq!(project.carry, [".env"], "the task has the .env that was carried to it");
        let plan = plan_with(&project, "two", None).unwrap();
        assert_eq!(plan.path, dir.join("app-worktrees/two"));
        assert_eq!(plan.base, "cursio/one", "it begins where the person is");
        let second = make(&plan, true).unwrap();
        assert_eq!(list(&top).unwrap().len(), 3);
        assert_eq!(made_in(&second.path.join("web")).unwrap().name, "two");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_task_is_known_by_its_files_alone() {
        let Some((dir, top)) = repository("here") else { return };
        let made = make(&plan_with(&look(&top).unwrap(), "known", None).unwrap(), true).unwrap();
        let here = made_in(&made.path.join("web")).unwrap();
        assert_eq!((here.name.as_str(), here.branch.as_deref(), &here.root), ("known", Some("cursio/known"), &made.path));
        // The project is no task; a folder that is nowhere is none; a worktree of somebody's is none.
        assert_eq!(made_in(&top), None);
        assert_eq!(made_in(&dir), None);
        let theirs = dir.join("theirs");
        git_ok(&top, &["worktree", "add", "-q", "-b", "mine", theirs.to_str().unwrap()]);
        assert_eq!(made_in(&theirs), None);
        let entries = list(&top).unwrap();
        let origin = |name: &str| entries.iter().find(|entry| entry.name == name).map(|entry| entry.origin);
        assert_eq!(origin("theirs"), Some(Origin::Other));
        // A linked worktree on a `cursio/` branch is recognized as a Cursio task even without the marker file.
        let legacy = dir.join("app.cursio/review-builder");
        git_ok(&top, &["worktree", "add", "-q", "-b", "cursio/review-builder", legacy.to_str().unwrap()]);
        assert_eq!(made_in(&legacy).unwrap().name, "review-builder");
        let entries = list(&top).unwrap();
        assert_eq!(entries.iter().find(|entry| entry.name == "review-builder").map(|entry| entry.origin), Some(Origin::Task));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn archiving_tells_what_would_be_lost_and_never_loses_it() {
        let Some((dir, top)) = repository("archive") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "work", None).unwrap(), true).unwrap();
        let entries = list(&top).unwrap();
        let (main, entry) = (&entries[0], &entries[1]);

        // Just made: nothing to lose, and the copied `.env` is no change of its own.
        let fresh = state_of(entry, main);
        assert_eq!((fresh.changed, fresh.ahead, fresh.alone, fresh.merged), (0, 0, 0, true), "{fresh:?}");
        assert!(!fresh.at_risk());
        assert_eq!(fresh.words(), "nothing to lose; merged into main");

        // A file that is new, and a commit: both are work.
        fs::write(made.path.join("new.txt"), "x").unwrap();
        let dirty = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(!dirty.removed && dirty.kept.as_deref().unwrap().contains("1 file with changes"), "{dirty:?}");
        assert!(made.path.exists());
        git_ok(&made.path, &["add", "new.txt"]);
        git_ok(&made.path, &["commit", "-q", "-m", "work"]);
        let committed = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(!committed.removed, "{committed:?}");
        assert_eq!((committed.state.changed, committed.state.ahead, committed.state.alone, committed.state.merged), (0, 1, 1, false));
        assert!(committed.kept.unwrap().contains("1 commit that no other branch has"));
        let check = archive(&made.path, &made.path, Mode::Check).unwrap();
        assert!(!check.removed && check.kept.is_none(), "a look takes nothing away");

        // Once the commit is on a remote's branch it is not alone, and the task can go; the branch stays unmerged.
        let tip = git_ok(&made.path, &["rev-parse", "HEAD"]);
        git_ok(&top, &["update-ref", "refs/remotes/origin/work", &tip]);
        fs::write(made.path.join("again.txt"), "y").unwrap();
        let force = archive(&top, &made.path, Mode::Force).unwrap();
        assert!(force.removed && !force.branch_deleted, "the commits stay on their branch: {force:?}");
        assert!(!made.path.exists());
        assert!(git_ok(&top, &["branch", "--list", "cursio/work"]).contains("cursio/work"));
        assert_eq!(list(&top).unwrap().len(), 1, "git forgot the worktree");

        // A task that was merged goes with its branch.
        let merged = make(&plan_with(&project, "done", None).unwrap(), true).unwrap();
        fs::write(merged.path.join("done.txt"), "z").unwrap();
        git_ok(&merged.path, &["add", "done.txt"]);
        git_ok(&merged.path, &["commit", "-q", "-m", "done"]);
        git_ok(&top, &["merge", "-q", "--ff-only", "cursio/done"]);
        let archived = archive(&merged.path, &merged.path, Mode::Remove).unwrap();
        assert!(archived.removed && archived.branch_deleted, "{archived:?}");
        assert!(git_ok(&top, &["branch", "--list", "cursio/done"]).is_empty());
        assert!(!merged.path.exists());

        // What is not a task is not taken away: the project, a worktree of somebody's, a folder that is no worktree.
        assert!(archive(&top, &top, Mode::Force).unwrap_err().contains("project itself"));
        let theirs = dir.join("theirs");
        git_ok(&top, &["worktree", "add", "-q", "-b", "mine", theirs.to_str().unwrap()]);
        assert!(archive(&top, &theirs, Mode::Force).unwrap_err().contains("not made by Cursio"));
        assert!(theirs.exists());
        assert!(archive(&top, &dir, Mode::Force).unwrap_err().contains("not a worktree of this project"));
        assert!(archive(&dir, &top, Mode::Force).is_err(), "a folder that is no repository has no tasks");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fresh_worktree_is_removed_and_one_with_a_file_of_its_own_is_refused_with_the_file_named() {
        let Some((dir, top)) = repository("named") else { return };
        let project = look(&top).unwrap();
        // What a cancelled task leaves is a worktree just made: nothing in it is anybody's work, and it goes (its branch with it, as nothing
        // of the branch is the base's lack).
        let fresh = make(&plan_with(&project, "fresh", None).unwrap(), true).unwrap();
        let gone = archive(&fresh.path, &fresh.path, Mode::Remove).unwrap();
        assert!(gone.removed && gone.kept.is_none() && gone.branch_deleted, "{gone:?}");
        assert!(gone.state.files.is_empty(), "the copied .env is no file of its own: {:?}", gone.state);
        assert!(!fresh.path.exists());
        assert_eq!(list(&top).unwrap().len(), 1, "git forgot the worktree");

        // One with a file that is new in it stays, whole, and the refusal names the file.
        let busy = make(&plan_with(&project, "busy", None).unwrap(), true).unwrap();
        fs::write(busy.path.join("notes.txt"), "mine").unwrap();
        let refused = archive(&busy.path, &busy.path, Mode::Remove).unwrap();
        assert!(!refused.removed && refused.kept.is_some(), "{refused:?}");
        assert_eq!((refused.state.changed, refused.state.files.as_slice()), (1, ["notes.txt".to_string()].as_slice()), "{refused:?}");
        assert_eq!(fs::read_to_string(busy.path.join("notes.txt")).unwrap(), "mine", "nothing of it was touched");
        assert_eq!(list(&top).unwrap().len(), 2, "git still lists it");

        // A change to a file that is tracked is named too, and the names are the first few: the rest are counted.
        git_ok(&busy.path, &["add", "notes.txt"]);
        git_ok(&busy.path, &["commit", "-q", "-m", "notes"]);
        for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt", "f.txt", "g.txt", "h.txt", "i.txt", "j.txt"] {
            fs::write(busy.path.join(name), "x").unwrap();
        }
        fs::write(busy.path.join("notes.txt"), "mine, changed").unwrap();
        let crowded = archive(&busy.path, &busy.path, Mode::Check).unwrap();
        assert_eq!(crowded.state.changed, 11, "{crowded:?}");
        assert_eq!(crowded.state.files.len(), MOST_NAMED, "the names are the first few");
        assert_eq!(&crowded.state.files[..2], ["a.txt", "b.txt"], "in the order of the paths");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_task_whose_folder_was_taken_away_by_hand_is_forgotten_by_git_when_archived() {
        let Some((dir, top)) = repository("gone") else { return };
        let made = make(&plan_with(&look(&top).unwrap(), "lost", None).unwrap(), true).unwrap();
        assert_eq!(list(&top).unwrap()[1].origin, Origin::Task);
        fs::remove_dir_all(&made.path).unwrap();
        // Git still lists it, as one to prune.
        assert!(list(&top).unwrap()[1].prunable);
        let done = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(done.removed && done.branch_deleted, "{done:?}");
        assert_eq!(list(&top).unwrap().len(), 1);
        assert!(git_ok(&top, &["branch", "--list", "cursio/lost"]).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// What git leaves when it stops at a file that a program holds: its folder for the task is gone, and so is the link in the task's folder, which is there.
    /// What was taken before is what makes the task a task again, one that is listed and archived.
    #[test]
    fn a_task_that_git_let_go_of_with_its_folder_left_is_put_back_by_what_was_taken_of_it() {
        let Some((dir, top)) = repository("put-back") else { return };
        let made = make(&plan_with(&look(&top).unwrap(), "stuck", None).unwrap(), true).unwrap();
        let entry = list(&top).unwrap().remove(1);
        let taken = Registration::take(&entry).expect("a task that is there has its files at git's");
        let admin = git_dir_of(&made.path).unwrap();
        fs::write(made.path.join("notes.txt"), "mine").unwrap();
        fs::remove_dir_all(&admin).unwrap();
        fs::remove_file(made.path.join(".git")).unwrap();
        assert_eq!(list(&top).unwrap().len(), 1, "git does not list it any more");

        taken.put_back(&made.path);
        let again = list(&top).unwrap();
        assert_eq!((again.len(), again[1].origin, again[1].name.as_str(), again[1].prunable), (2, Origin::Task, "stuck", false), "{again:?}");
        assert!(state_of(&again[1], &again[0]).files.contains(&"notes.txt".to_string()), "git reads the folder as the task's again");
        let done = archive(&top, &made.path, Mode::Force).unwrap();
        assert!(done.removed && !made.path.exists(), "{done:?}");

        // A folder that is gone is a task that was taken away: nothing is made for it.
        taken.put_back(&made.path);
        assert!(!admin.exists() && !made.path.exists() && list(&top).unwrap().len() == 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_setup_runs_in_the_new_folder_with_its_words_kept_and_a_time() {
        let dir = folder("setup");
        let (top, new) = (dir.join("top"), dir.join("new"));
        fs::create_dir_all(&top).unwrap();
        fs::create_dir_all(&new).unwrap();
        let sh = Path::new("/bin/sh");
        let done = run_setup(sh, &["-c"], &new, &top, "t", "pwd; echo \"$CURSIO_TASK $CURSIO_ROOT $CURSIO_WORKTREE\"; echo oops >&2", Duration::from_secs(20), &Stop::default());
        let Setup::Done { log, .. } = done else { panic!("{done:?}") };
        let said = fs::read_to_string(&log).unwrap();
        assert!(said.starts_with("$ pwd;"), "{said}");
        assert!(said.contains(&format!("{}\n", new.display())), "it ran in the new folder: {said}");
        assert!(said.contains(&format!("t {} {}", top.display(), new.display())), "{said}");
        assert!(said.contains("oops"), "what it says on the error line is kept too");
        assert_eq!(fs::metadata(&log).unwrap().permissions().mode() & 0o777, 0o600);
        // It ended badly: how, and where its words are.
        let failed = run_setup(sh, &["-c"], &new, &top, "t", "echo trouble; exit 3", Duration::from_secs(20), &Stop::default());
        let Setup::Failed { why, log, .. } = failed else { panic!("{failed:?}") };
        assert_eq!(why, "exited with code 3");
        assert!(fs::read_to_string(log).unwrap().contains("trouble"));
        // It did not end in time: it, and what it started, are ended. The two seconds of the stand-in's background are its own clock, which
        // goes on while this process is not run (held still, or starved) and so can run out before the group is ended; a group that is not
        // ended lets them run out every time. So when the marker is there after the first run, the same is run once more with the marker
        // taken away, and one run that leaves none is what the line is for.
        let marker = dir.join("still-here");
        let mut left = true;
        for _ in 0..2 {
            let _ = fs::remove_file(&marker);
            let started = Instant::now();
            let late = run_setup(sh, &["-c"], &new, &top, "t", &format!("(sleep 2; touch {}) & sleep 30", marker.display()), Duration::from_millis(300), &Stop::default());
            let Setup::Failed { why, .. } = late else { panic!("{late:?}") };
            assert!(why.starts_with("it did not end in"), "{why}");
            assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "it was not waited for");
            std::thread::sleep(Duration::from_millis(2600));
            left = marker.exists();
            if !left {
                break;
            }
        }
        assert!(!left, "what it started in the background went with it: it was there after two runs");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, with the shell that it has (`cmd`, as the setup of a person is run by it where PowerShell is not found).
    #[cfg(windows)]
    #[test]
    fn the_setup_runs_in_the_new_folder_with_its_words_kept_and_a_time_on_windows() {
        let dir = folder("setup");
        let (top, new) = (dir.join("top"), dir.join("new"));
        fs::create_dir_all(&top).unwrap();
        fs::create_dir_all(&new).unwrap();
        let cmd = crate::os_shell::cmd_program();
        let flags = crate::os_shell::command_args(&cmd);
        let done = run_setup(&cmd, &flags, &new, &top, "t", "cd & echo %CURSIO_TASK% %CURSIO_ROOT% %CURSIO_WORKTREE% & echo oops 1>&2", Duration::from_secs(20), &Stop::default());
        let Setup::Done { log, .. } = done else { panic!("{done:?}") };
        let said = fs::read_to_string(&log).unwrap();
        assert!(said.starts_with("$ cd &"), "{said}");
        assert!(said.contains(&format!("{}\r\n", new.display())), "it ran in the new folder: {said}");
        assert!(said.contains(&format!("t {} {}", top.display(), new.display())), "{said}");
        assert!(said.contains("oops"), "what it says on the error line is kept too");
        // It ended badly: how, and where its words are.
        let failed = run_setup(&cmd, &flags, &new, &top, "t", "echo trouble & exit 3", Duration::from_secs(20), &Stop::default());
        let Setup::Failed { why, log, .. } = failed else { panic!("{failed:?}") };
        assert_eq!(why, "exited with code 3");
        assert!(fs::read_to_string(log).unwrap().contains("trouble"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows of what a setup that does not end in time leaves: it, and what it started in the background, are ended. What it started says that it began (`began`), and is
    /// to leave another file (`still-here`) once its count is out: the file is not there when the group was ended. When it had not begun in time, or its count was out before the group was ended,
    /// the same is run again.
    #[cfg(windows)]
    #[test]
    fn a_setup_that_does_not_end_in_time_is_ended_with_what_it_started_on_windows() {
        let dir = folder("setup-late");
        let (top, new) = (dir.join("top"), dir.join("new"));
        fs::create_dir_all(&top).unwrap();
        fs::create_dir_all(&new).unwrap();
        let (began, marker) = (new.join("began"), new.join("still-here"));
        let cmd = crate::os_shell::cmd_program();
        let flags = crate::os_shell::command_args(&cmd);
        let line = "start /b cmd /c \"type nul > began & ping -n 4 127.0.0.1 > nul & type nul > still-here\" & ping -n 31 127.0.0.1 > nul";
        // The count of what it started is its own clock, which goes on while this process is not run (held still, or starved) and can run out before the group is ended; a group that is not ended
        // lets it run out every time. So when the marker is there after a run that had begun, the same is run again with both files taken away, and one run that leaves none is what the line is for.
        let (mut began_in, mut left_in, mut ended) = (0, 0, false);
        for _round in 1..=3 {
            let _ = fs::remove_file(&began);
            let _ = fs::remove_file(&marker);
            let started = Instant::now();
            let late = run_setup(&cmd, &flags, &new, &top, "t", line, Duration::from_millis(1500), &Stop::default());
            let Setup::Failed { why, .. } = late else { panic!("{late:?}") };
            assert!(why.starts_with("it did not end in"), "{why}");
            assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "it was not waited for");
            if !began.exists() {
                continue;
            }
            began_in += 1;
            std::thread::sleep(Duration::from_millis(3500));
            if marker.exists() {
                left_in += 1;
                continue;
            }
            ended = true;
            break;
        }
        assert!(ended, "what the setup started in the background went with it in none of three runs: it had begun in {began_in} and left its marker in {left_in}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The number that a stand-in setup wrote of itself (`echo $$`): the leader of its group, since it has a session of its own.
    #[cfg(unix)]
    fn leader_said_in(file: &Path) -> i32 {
        for _ in 0..500 * crate::testkit::slack() {
            if let Some(number) = fs::read_to_string(file).ok().and_then(|text| text.trim().parse::<i32>().ok()) {
                return number;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the setup did not say its number in {}", file.display());
    }

    /// Whether anyone of the group is left: signal 0 asks and signals no one.
    #[cfg(unix)]
    fn group_is_there(leader: i32) -> bool {
        // SAFETY: signal 0 to a group only asks whether it has a member.
        unsafe { libc::kill(-leader, 0) == 0 }
    }

    /// Waits up to `most` (stretched by the slack: a deadline, no pace) for the group to be gone.
    #[cfg(unix)]
    fn group_goes_within(leader: i32, most: Duration) -> bool {
        let until = Instant::now() + crate::testkit::slack_for(most);
        while group_is_there(leader) {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// The program and the flags that a stand-in setup is started with (fix161 t7, b498): `sh -c`, with the hang-up at its default first. A test that is
    /// run under `nohup` (an automated job, a run that has to outlive its terminal) has the hang-up IGNORED, and a signal that is ignored stays so in every program
    /// that is started, so the stand-in's shell never heard the hang-up that `end_group` says first and was ended by the kill after `STOP_GRACE`: the call came
    /// back at the grace and not before, and the test that bounds it by the grace failed. A person's setup is started by a window that has no signal
    /// ignored, so the test is given what the window has. `perl` puts the default back and takes the place of itself with `sh` (the same process, so the same
    /// number and session, which the setup's own `pre_exec` made it the leader of), as a `pre_exec` of the test's own would if the test could reach the command.
    #[cfg(unix)]
    const HUP_AS_A_WINDOW_HAS_IT: (&str, &[&str]) = ("/usr/bin/perl", &["-e", "$SIG{HUP} = 'DEFAULT'; exec '/bin/sh', '-c', $ARGV[0]", "--"]);

    /// Runs `command` as a setup on a thread of its own with `stop`, and gives the leader's number and what the call answers.
    #[cfg(unix)]
    fn setup_in_background(
        dir: &Path,
        command: &str,
        stop: &Stop,
    ) -> (i32, std::sync::mpsc::Receiver<Setup>) {
        let (top, new, said) = (dir.join("top"), dir.join("new"), dir.join("leader"));
        fs::create_dir_all(&top).unwrap();
        fs::create_dir_all(&new).unwrap();
        let (answer, heard) = std::sync::mpsc::channel();
        let (stop, command) = (stop.clone(), format!("echo $$ > {}; {command}", said.display()));
        std::thread::spawn(move || {
            let (starter, flags) = HUP_AS_A_WINDOW_HAS_IT;
            let done = run_setup(Path::new(starter), flags, &new, &top, "t", &command, Duration::from_secs(120), &stop);
            let _ = answer.send(done);
        });
        (leader_said_in(&said), heard)
    }

    #[cfg(unix)]
    #[test]
    fn a_setup_that_is_asked_to_stop_is_ended_with_what_it_started_and_the_call_comes_back_at_once() {
        // The call is to come back within STOP_GRACE of the request. A process that was not run for a while (held still, or starved) makes
        // one call take long and never short, and a call that waits for what it ended takes long every time: so when the first call took
        // the bound, the better of two is what the bound is for.
        let mut best = Duration::MAX;
        for _ in 0..2 {
            let dir = folder("stopsetup");
            let stop = Stop::default();
            let (leader, heard) = setup_in_background(&dir, "sleep 30", &stop);
            assert!(group_is_there(leader), "the stand-in setup is running");
            let asked = Instant::now();
            stop.ask();
            let done = heard.recv_timeout(crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30))).expect("the setup was not ended by the request");
            best = best.min(asked.elapsed());
            let Setup::Stopped { command, log } = done else { panic!("{done:?}") };
            assert!(command.starts_with("echo $$"), "{command}");
            assert!(fs::read_to_string(&log).unwrap().contains("(stopped"), "the log says that it was stopped");
            assert!(group_goes_within(leader, Duration::from_secs(2)), "the process group of the setup is still there");
            let _ = fs::remove_dir_all(&dir);
            if best < STOP_GRACE {
                break;
            }
        }
        assert!(best < STOP_GRACE, "Cancel waited for the setup, and the better of two calls took {best:?}");
    }

    /// The same on Windows: what the setup started is a copy of `ping` that has a long count, so that it is told by its image from every other, and the call comes back
    /// within the grace as the group is ended at once there (Windows has no hang-up for it to hear).
    #[cfg(windows)]
    #[test]
    fn a_setup_that_is_asked_to_stop_is_ended_with_what_it_started_and_the_call_comes_back_at_once_on_windows() {
        let mut best = Duration::MAX;
        for _ in 0..2 {
            let dir = folder("stopsetup");
            let (top, new) = (dir.join("top"), dir.join("new"));
            fs::create_dir_all(&top).unwrap();
            fs::create_dir_all(&new).unwrap();
            let sleeper = crate::testkit::stage_windows::copy_of_system_program(&dir, "sleeper.exe", "PING.EXE");
            let stop = Stop::default();
            let (answer, heard) = std::sync::mpsc::channel();
            let (asking, command, home, there) = (stop.clone(), format!("\"{}\" -n 60 127.0.0.1 > nul", sleeper.display()), new.clone(), top.clone());
            std::thread::spawn(move || {
                let cmd = crate::os_shell::cmd_program();
                let flags = crate::os_shell::command_args(&cmd);
                let _ = answer.send(run_setup(&cmd, &flags, &home, &there, "t", &command, Duration::from_secs(120), &asking));
            });
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            while !crate::testkit::stage_windows::runs(&sleeper) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(crate::testkit::stage_windows::runs(&sleeper), "the stand-in setup is running");
            let asked = Instant::now();
            stop.ask();
            let done = heard.recv_timeout(crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30))).expect("the setup was not ended by the request");
            best = best.min(asked.elapsed());
            let Setup::Stopped { command, log } = done else { panic!("{done:?}") };
            assert!(command.contains("sleeper.exe"), "{command}");
            assert!(fs::read_to_string(&log).unwrap().contains("(stopped"), "the log says that it was stopped");
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
            while crate::testkit::stage_windows::runs(&sleeper) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(!crate::testkit::stage_windows::runs(&sleeper), "what the setup started is still running");
            let _ = fs::remove_dir_all(&dir);
            if best < STOP_GRACE {
                break;
            }
        }
        assert!(best < STOP_GRACE, "Cancel waited for the setup, and the better of two calls took {best:?}");
    }

    // Stays on Unix: the hang-up that the setup ignores (`trap '' HUP TERM`) is a signal, and Windows has none: the group of a setup is ended at once there.
    #[cfg(unix)]
    #[test]
    fn a_setup_that_ignores_the_hang_up_is_killed_after_a_moment_with_what_it_started() {
        // Killed after the grace and not waited for for the 30 s of what it started: the better of two calls, as above, for a process that
        // was not run for a while.
        // The margin over the grace tells it from a wait for the 30 s of what it started: stretched by the slack, but never up to them.
        let bound = STOP_GRACE + crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(25));
        let mut best = Duration::MAX;
        for _ in 0..2 {
            let dir = folder("stopstubborn");
            let stop = Stop::default();
            // The hang-up and the termination are ignored, by the shell and (inherited) by what it starts.
            let (leader, heard) = setup_in_background(&dir, "trap '' HUP TERM; sleep 30 & wait", &stop);
            let asked = Instant::now();
            stop.ask();
            let done = heard.recv_timeout(crate::testkit::slack_below(Duration::from_secs(8), Duration::from_secs(30))).expect("the setup was not ended by the request");
            best = best.min(asked.elapsed());
            assert!(matches!(done, Setup::Stopped { .. }), "{done:?}");
            assert!(group_goes_within(leader, Duration::from_secs(2)), "what ignored the hang-up was left running");
            let _ = fs::remove_dir_all(&dir);
            if best < bound {
                break;
            }
        }
        assert!(best < bound, "it was waited for, and the better of two calls took {best:?}");
    }

    #[test]
    fn a_stop_asked_before_git_is_asked_makes_no_worktree_and_no_branch() {
        let Some((dir, top)) = repository("stopfirst") else { return };
        let project = look(&top).unwrap();
        let plan = plan_with(&project, "early", None).unwrap();
        let stop = Stop::default();
        stop.ask();
        assert_eq!(make_files_unless(&plan, &stop).unwrap_err(), STOPPED_FIRST);
        assert!(!plan.path.exists(), "no folder was made");
        assert!(git_ok(&top, &["branch", "--list", "cursio/early"]).is_empty(), "no branch was made");
        assert_eq!(list(&top).unwrap().len(), 1, "git lists the project and nothing else");
        // The same plan, not stopped, is made: the stop is the only thing that was in the way.
        let made = make_files_unless(&plan, &Stop::default()).unwrap();
        assert!(made.path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stop_asked_after_the_worktree_is_made_does_not_run_the_setup_and_keeps_the_task() {
        let Some((dir, top)) = repository("stopbetween") else { return };
        TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
        let ran = dir.join("setup-ran");
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join(SETTINGS), format!("setup = \"touch {}\"\n", ran.display())).unwrap();
        let project = look(&top).unwrap();
        let plan = plan_with(&project, "between", None).unwrap();
        let stop = Stop::default();
        let made = make_files_unless(&plan, &stop).unwrap();
        stop.ask();
        let made = make_setup_unless(&plan, made, &stop);
        assert_eq!(made.setup, Setup::Nothing, "the setup was not started");
        assert!(!ran.exists(), "...and so it did not run");
        assert!(made.path.exists(), "the worktree is kept");
        assert!(!git_ok(&top, &["branch", "--list", "cursio/between"]).is_empty(), "...and its branch");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_stop_asked_while_the_setup_of_a_task_runs_ends_it_and_keeps_the_worktree_and_its_branch() {
        let Some((dir, top)) = repository("stopduring") else { return };
        let leader = dir.join("leader");
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join(SETTINGS), format!("setup = \"echo $$ > {}; sleep 30\"\n", leader.display())).unwrap();
        let project = look(&top).unwrap();
        let plan = plan_with(&project, "during", None).unwrap();
        let stop = Stop::default();
        let made = make_files_unless(&plan, &stop).unwrap();
        let (answer, heard) = std::sync::mpsc::channel();
        let (again, asked_to) = (plan.clone(), stop.clone());
        std::thread::spawn(move || {
            TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
            let _ = answer.send(make_setup_unless(&again, made, &asked_to));
        });
        let number = leader_said_in(&leader);
        let asked = Instant::now();
        stop.ask();
        let made = heard.recv_timeout(crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30))).expect("the setup was not ended by the request");
        assert!(asked.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30)), "Cancel waited {:?}", asked.elapsed());
        assert!(matches!(made.setup, Setup::Stopped { .. }), "{:?}", made.setup);
        assert!(group_goes_within(number, Duration::from_secs(2)), "the setup's group is still there");
        assert!(made.path.exists(), "the worktree is kept");
        assert!(git_ok(&top, &["worktree", "list", "--porcelain"]).contains("during"), "git still lists it");
        assert!(!git_ok(&top, &["branch", "--list", "cursio/during"]).is_empty(), "its branch is kept");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, with the shell that the machine has (the setup begins by making a file in the new folder, which says that it runs).
    #[cfg(windows)]
    #[test]
    fn a_stop_asked_while_the_setup_of_a_task_runs_ends_it_and_keeps_the_worktree_and_its_branch_on_windows() {
        let Some((dir, top)) = repository("stopduring") else { return };
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join(SETTINGS), "setup = 'cmd /c \"type nul > began & ping -n 60 127.0.0.1 > nul\"'\n").unwrap();
        let project = look(&top).unwrap();
        let plan = plan_with(&project, "during", None).unwrap();
        let stop = Stop::default();
        let made = make_files_unless(&plan, &stop).unwrap();
        let began = made.path.join("began");
        let (answer, heard) = std::sync::mpsc::channel();
        let (again, asked_to) = (plan.clone(), stop.clone());
        std::thread::spawn(move || {
            let _ = answer.send(make_setup_unless(&again, made, &asked_to));
        });
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
        while !began.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(began.exists(), "the setup is running");
        let asked = Instant::now();
        stop.ask();
        let made = heard.recv_timeout(crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30))).expect("the setup was not ended by the request");
        assert!(asked.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30)), "Cancel waited {:?}", asked.elapsed());
        assert!(matches!(made.setup, Setup::Stopped { .. }), "{:?}", made.setup);
        assert!(made.path.exists(), "the worktree is kept");
        assert!(git_ok(&top, &["worktree", "list", "--porcelain"]).contains("during"), "git still lists it");
        assert!(!git_ok(&top, &["branch", "--list", "cursio/during"]).is_empty(), "its branch is kept");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_task_made_with_a_project_file_that_says_a_setup_runs_it_after_the_files_are_there() {
        let Some((dir, top)) = repository("project-file") else { return };
        TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join("secrets.json"), "{}").unwrap();
        fs::write(
            top.join(SETTINGS),
            "copy = [\"secrets.json\", \"../escape\", \".git/config\"]\nsetup = \"cat .env > setup-saw-env.txt; echo ready\"\n",
        )
        .unwrap();
        let project = look(&top).unwrap();
        assert_eq!(project.carry, [".env", "secrets.json"], "what climbs or is git's own is not even offered");
        assert_eq!(project.setup.as_deref(), Some("cat .env > setup-saw-env.txt; echo ready"));
        let plan = plan_with(&project, "with-setup", None).unwrap();
        // Not asked for: not run.
        let skipped = {
            let mut other = plan.clone();
            other.name = "no-setup".into();
            other.branch = "cursio/no-setup".into();
            other.path = dir.join("app-worktrees/no-setup");
            make(&other, false).unwrap()
        };
        assert_eq!(skipped.setup, Setup::Nothing);
        assert!(!skipped.path.join("setup-saw-env.txt").exists());
        let made = make(&plan, true).unwrap();
        assert!(matches!(made.setup, Setup::Done { .. }), "{:?}", made.setup);
        assert_eq!(fs::read_to_string(made.path.join("setup-saw-env.txt")).unwrap(), "TOKEN=secret\n", "the files were there first");
        assert!(made.path.join("secrets.json").exists());
        // The words of the setup are in git's folder for the task, and not among its files.
        let entries = list(&top).unwrap();
        let task = entries.iter().find(|entry| entry.name == "with-setup").unwrap();
        assert_eq!(task.copied, [".env", "secrets.json"]);
        assert!(git_dir_of(&task.path).unwrap().join(SETUP_LOG).exists());
        assert!(!task.path.join(SETUP_LOG).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, with the setup read by the shell that the machine has: `cmd` is called for the line that is its own (`type` of the `.env` that was carried).
    #[cfg(windows)]
    #[test]
    fn a_task_made_with_a_project_file_that_says_a_setup_runs_it_after_the_files_are_there_on_windows() {
        let Some((dir, top)) = repository("project-file") else { return };
        fs::create_dir_all(top.join(".cursio")).unwrap();
        fs::write(top.join("secrets.json"), "{}").unwrap();
        fs::write(
            top.join(SETTINGS),
            "copy = [\"secrets.json\", \"../escape\", \".git/config\", \"..\\\\escape\", '.git\\config']\nsetup = 'cmd /c \"type .env > setup-saw-env.txt & echo ready\"'\n",
        )
        .unwrap();
        let project = look(&top).unwrap();
        assert_eq!(project.carry, [".env", "secrets.json"], "what climbs or is git's own is not even offered");
        assert_eq!(project.setup.as_deref(), Some("cmd /c \"type .env > setup-saw-env.txt & echo ready\""));
        let plan = plan_with(&project, "with-setup", None).unwrap();
        // Not asked for: not run.
        let skipped = {
            let mut other = plan.clone();
            other.name = "no-setup".into();
            other.branch = "cursio/no-setup".into();
            other.path = dir.join("app-worktrees/no-setup");
            make(&other, false).unwrap()
        };
        assert_eq!(skipped.setup, Setup::Nothing);
        assert!(!skipped.path.join("setup-saw-env.txt").exists());
        let made = make(&plan, true).unwrap();
        assert!(matches!(made.setup, Setup::Done { .. }), "{:?}", made.setup);
        assert_eq!(fs::read_to_string(made.path.join("setup-saw-env.txt")).unwrap(), "TOKEN=secret\n", "the files were there first");
        assert!(made.path.join("secrets.json").exists());
        // The words of the setup are in git's folder for the task, and not among its files.
        let entries = list(&top).unwrap();
        let task = entries.iter().find(|entry| entry.name == "with-setup").unwrap();
        assert_eq!(task.copied, [".env", "secrets.json"]);
        assert!(git_dir_of(&task.path).unwrap().join(SETUP_LOG).exists());
        assert!(!task.path.join(SETUP_LOG).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_agent_is_found_by_its_name_its_first_word_or_its_program() {
        let config = Config::default();
        let claude = |wanted: &str| find_agent(&config, wanted).map(|agent| agent.name);
        assert_eq!(claude("Claude Code").unwrap(), "Claude Code");
        assert_eq!(claude("claude").unwrap(), "Claude Code");
        assert_eq!(claude(" CODEX ").unwrap(), "Codex");
        assert_eq!(claude("omp").unwrap(), "omp");
        let error = claude("nobody").unwrap_err();
        assert!(error.contains("no agent is called nobody") && error.contains("claude code"), "{error}");

        // A plain agent name starts a Thread helper (`cursio acp --name ... -- ...`) by default,
        // and a Terminal child when `--terminal` or a command with flags is given.
        for (wanted, expected_name, expected_acp) in [
            // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
            ("claude", "Claude Code", "npx -y @agentclientprotocol/claude-agent-acp@0.115.1"),
            ("Claude Code", "Claude Code", "npx -y @agentclientprotocol/claude-agent-acp@0.115.1"),
            ("codex", "Codex", "npx -y @agentclientprotocol/codex-acp@2.13.0"),
            ("omp", "omp", "omp --mode rpc"),
            ("pi", "pi", "npx -y pi-acp@0.0.35"),
            ("opencode", "OpenCode", "opencode acp"),
            ("cursor-agent", "Cursor Agent", "cursor-agent acp"),
            ("gemini", "Gemini CLI", "gemini --acp"),
        ] {
            let agent = find_agent(&config, wanted).unwrap_or_else(|e| panic!("{wanted}: {e}"));
            assert_eq!(agent.name, expected_name, "{wanted}");
            assert_eq!(
                crate::agents::acp_command_of(&agent.command),
                Some(expected_acp),
                "{wanted} should start a Thread by default, got {:?}",
                agent.command
            );
        }

        let all_programs: std::collections::HashSet<String> = crate::agents::candidates(&config)
            .iter()
            .flat_map(crate::agents::Agent::programs)
            .map(str::to_string)
            .collect();
        let term_claude = find_agent_in(&config, &all_programs, "claude", true).unwrap();
        assert_eq!((term_claude.name.as_str(), term_claude.command.as_str()), ("Claude Code", "claude"));
        let term_omp = find_agent_in(&config, &all_programs, "omp", true).unwrap();
        assert_eq!((term_omp.name.as_str(), term_omp.command.as_str()), ("omp", "omp"));
        let suffix_term = find_agent_in(&config, &all_programs, "claude (terminal)", false).unwrap();
        assert_eq!((suffix_term.name.as_str(), suffix_term.command.as_str()), ("Claude Code", "claude"));
        let flagged = find_agent_in(&config, &all_programs, "claude --resume", false).unwrap();
        assert_eq!((flagged.name.as_str(), flagged.command.as_str()), ("Claude Code", "claude --resume"));
    }

    #[test]
    fn the_command_line_is_understood_before_anything_is_made() {
        // A word that is not a verb; an option that is not one; a task that is not there.
        assert_eq!(command(&["nonsense".to_string()]), 2);
        assert_eq!(new_task(&["--nonsense".to_string(), "x".to_string()]).unwrap_err(), "--nonsense is not an option of this command");
        assert!(new_task(&[]).unwrap_err().contains("NAME"));
        assert!(
            new_task(&["--wait".to_string(), "x".to_string()])
                .unwrap_err()
                .contains("--wait requires --prompt"),
        );
        assert!(
            new_task(&["--prompt".to_string(), "hi".to_string(), "x".to_string()])
                .unwrap_err()
                .contains("--prompt requires --agent"),
        );
        assert!(archive_task(&[]).unwrap_err().contains("NAME"));
        let outside = folder("outside");
        let there = vec!["--repo".to_string(), outside.to_string_lossy().into_owned()];
        let mut listing = there.clone();
        listing.insert(0, "x".to_string());
        assert!(archive_task(&listing).is_err(), "a folder that is no repository has no tasks");
        assert!(list_tasks(&there).unwrap_err().contains("git"), "it says why");
        let _ = fs::remove_dir_all(&outside);

        if let Some((dir, top)) = repository("refused-before-make") {
            let mut config = Config::default();
            config.orchestration.enabled = false;
            config.agents.push(crate::config::AgentConfig {
                name: "sh-helper".into(),
                command: "sh".into(),
            });
            let err = new_task_in(
                &config,
                &[
                    "--repo".to_string(),
                    top.to_string_lossy().into_owned(),
                    "--pane".to_string(),
                    "1".to_string(),
                    "--agent".to_string(),
                    "sh-helper".to_string(),
                    "blocked-task".to_string(),
                ],
            )
            .unwrap_err();
            assert!(err.starts_with("refused:"), "{err}");
            assert_eq!(
                list(&top).unwrap().len(),
                1,
                "a refused parent cap check must not leave a worktree on disk"
            );
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_folder_that_is_no_project_is_said_to_be_none_once() {
        if disk::git().is_none() {
            println!("SKIPPED: a_folder_that_is_no_project_is_said_to_be_none_once: there is no git here");
            return;
        }
        let outside = folder("nogit");
        let said = look(&outside).unwrap_err();
        assert!(said.ends_with(" is not in a git repository"), "git's own words are not said again after ours: {said}");
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn apfs_cow_clones_heavy_caches_and_falls_back_cleanly_when_unsupported_or_disabled() {
        let Some((dir, top)) = repository("cow-caches") else { return };
        // Populate standard heavy cache directories in the main worktree.
        fs::create_dir_all(top.join("target/release")).unwrap();
        fs::write(top.join("target/release/app"), "compiled-binary").unwrap();
        fs::create_dir_all(top.join("node_modules/pkg")).unwrap();
        fs::write(top.join("node_modules/pkg/index.js"), "module.exports = 1;").unwrap();
        fs::create_dir_all(top.join(".venv/bin")).unwrap();
        fs::write(top.join(".venv/bin/python"), "#!/bin/sh\n").unwrap();
        fs::create_dir_all(top.join(".next/cache")).unwrap();
        fs::write(top.join(".next/cache/build"), "next-cache").unwrap();

        let project = look(&top).unwrap();
        assert_eq!(project.caches, ["target", "node_modules", ".venv", ".next"]);

        // 1. With CoW enabled (default on macOS), all untracked cache trees and `.env` are cloned into the new task,
        //    and do NOT count as uncommitted work when checking archive state.
        let plan_cow = plan(&project, "with-cow", None, &Options { cow: Some(true), ..Options::default() }).unwrap();
        assert!(plan_cow.cow);
        let made_cow = make(&plan_cow, false).unwrap();
        assert_eq!(made_cow.carried.copied, [".env"]);
        if cfg!(target_os = "macos") {
            assert_eq!(made_cow.carried.cloned, ["target", "node_modules", ".venv", ".next"]);
            assert_eq!(fs::read_to_string(made_cow.path.join("target/release/app")).unwrap(), "compiled-binary");
            assert_eq!(fs::read_to_string(made_cow.path.join("node_modules/pkg/index.js")).unwrap(), "module.exports = 1;");
            assert_eq!(fs::read_to_string(made_cow.path.join(".venv/bin/python")).unwrap(), "#!/bin/sh\n");
            assert_eq!(fs::read_to_string(made_cow.path.join(".next/cache/build")).unwrap(), "next-cache");
        }
        let entries = list(&top).unwrap();
        let cow_entry = entries.iter().find(|e| e.name == "with-cow").unwrap();
        let state = state_of(cow_entry, &entries[0]);
        assert_eq!(state.changed, 0, "CoW-cloned cache directories must not count as dirty task changes");

        // 2. With `worktree_cow = false`, `.env` is still byte-copied, and heavy caches are not cloned.
        let plan_off = plan(&project, "no-cow", None, &Options { cow: Some(false), ..Options::default() }).unwrap();
        assert!(!plan_off.cow);
        let made_off = make(&plan_off, false).unwrap();
        assert_eq!(made_off.carried.copied, [".env"]);
        assert!(made_off.carried.cloned.is_empty());
        assert_eq!(fs::read_to_string(made_off.path.join(".env")).unwrap(), "TOKEN=secret\n");
        assert!(!made_off.path.join("target").exists());
        assert!(!made_off.path.join("node_modules").exists());

        // 3. When the filesystem or cross-volume boundary does not support CoW (`EXDEV` / `ENOTSUP`),
        //    `try_clonefile` returns `CowOutcome::Unsupported`, `.env` falls back to byte-copy, and heavy caches are skipped cleanly.
        TEST_FORCE_NO_COW.with(|f| f.set(true));
        let outcome = try_clonefile(&top.join(".env"), &dir.join("probe-env"));
        let plan_fallback = plan(&project, "fallback", None, &Options { cow: Some(true), ..Options::default() }).unwrap();
        let made_fallback = make(&plan_fallback, false);
        TEST_FORCE_NO_COW.with(|f| f.set(false));
        assert_eq!(outcome, Ok(CowOutcome::Unsupported));
        let made_fallback = made_fallback.unwrap();
        assert_eq!(made_fallback.carried.copied, [".env"]);
        assert!(made_fallback.carried.cloned.is_empty());
        assert_eq!(fs::read_to_string(made_fallback.path.join(".env")).unwrap(), "TOKEN=secret\n");
        assert!(!made_fallback.path.join("target").exists());

        // Pre-existing target directory is refused upfront and never removed even if source clone fails.
        let existing = dir.join("pre-existing");
        fs::create_dir_all(&existing).unwrap();
        fs::write(existing.join("keep.txt"), "safe").unwrap();
        assert_eq!(try_clonefile(&dir.join("missing-src"), &existing), Err("it is there already".to_string()));
        assert_eq!(fs::read_to_string(existing.join("keep.txt")).unwrap(), "safe");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_worktreeinclude_names_more_files_and_folders_for_a_task_to_take_and_what_git_has_is_not_taken() {
        let Some((dir, top)) = repository("include") else { return };
        // What the project keeps out of git: files, a file that is alone in a folder, and a folder of keys.
        fs::write(top.join(".env.production"), "PROD=1\n").unwrap();
        fs::write(top.join("web/.env.local"), "LOCAL=1\n").unwrap();
        fs::create_dir_all(top.join(".claude")).unwrap();
        fs::write(top.join(".claude/settings.local.json"), "{}\n").unwrap();
        fs::create_dir_all(top.join("certs/old")).unwrap();
        fs::write(top.join("certs/ca.pem"), "CA\n").unwrap();
        fs::write(top.join("certs/old/ca.pem"), "OLD\n").unwrap();
        fs::write(top.join("local.pem"), "KEY\n").unwrap();
        fs::write(top.join("public.pem"), "PUBLIC\n").unwrap();
        // One that the list names and that git has: every task has it already.
        fs::write(top.join(".env.example"), "TOKEN=\n").unwrap();
        fs::write(
            top.join(include::FILE),
            "# what a task needs\n.env*\n!.env.example\n.claude/settings.local.json\ncerts/\n*.pem\n!public.pem\n",
        )
        .unwrap();
        git_ok(&top, &["add", ".env.example", include::FILE]);
        git_ok(&top, &["commit", "-q", "-m", "the list"]);

        let project = look(&top).unwrap();
        assert_eq!(project.carry, [".env", ".env.production", "local.pem", "web/.env.local", ".claude/settings.local.json"]);
        assert_eq!(project.include_folders, ["certs"]);
        assert_eq!(project.caches, ["certs"], "a folder that is named is cloned as the caches are");
        assert_eq!(project.trouble, None);

        // By bytes, where there is no Copy-on-Write: the files are copied, and the folder is said not to be.
        let bytes = plan(&project, "bytes", None, &Options { cow: Some(false), ..Options::default() }).unwrap();
        let made = make(&bytes, false).unwrap();
        assert_eq!(made.carried.copied, project.carry);
        assert!(made.carried.cloned.is_empty());
        assert_eq!(made.carried.skipped.len(), 1, "{:?}", made.carried.skipped);
        assert_eq!(made.carried.skipped[0].0, "certs/");
        assert!(made.carried.skipped[0].1.contains("Copy-on-Write"), "{:?}", made.carried.skipped);
        for (name, text) in [
            (".env", "TOKEN=secret\n"),
            (".env.production", "PROD=1\n"),
            ("web/.env.local", "LOCAL=1\n"),
            (".claude/settings.local.json", "{}\n"),
            ("local.pem", "KEY\n"),
            (".env.example", "TOKEN=\n"),
        ] {
            assert_eq!(fs::read_to_string(made.path.join(name)).unwrap(), text, "{name}");
        }
        assert!(!made.path.join("public.pem").exists(), "a file that is left out stays out");
        assert!(!made.path.join("certs").exists(), "a folder is cloned, and is not copied byte by byte");
        // What was taken is no work of the task, though one of the files is alone in a folder of the task.
        let entries = list(&top).unwrap();
        let task = entries.iter().find(|entry| entry.name == "bytes").unwrap();
        assert_eq!(task.copied, project.carry);
        assert_eq!(state_of(task, &entries[0]).changed, 0);

        // With it, where the volume has it, the folder is cloned whole, what is in it too.
        let cloning = plan(&project, "cloning", None, &Options { cow: Some(true), ..Options::default() }).unwrap();
        let made_cow = make(&cloning, false).unwrap();
        assert_eq!(made_cow.carried.copied, project.carry);
        if cfg!(target_os = "macos") {
            assert_eq!(made_cow.carried.cloned, ["certs"]);
            assert!(made_cow.carried.skipped.is_empty(), "{:?}", made_cow.carried.skipped);
            assert_eq!(fs::read_to_string(made_cow.path.join("certs/ca.pem")).unwrap(), "CA\n");
            assert_eq!(fs::read_to_string(made_cow.path.join("certs/old/ca.pem")).unwrap(), "OLD\n");
            let entries = list(&top).unwrap();
            let task = entries.iter().find(|entry| entry.name == "cloning").unwrap();
            assert_eq!(state_of(task, &entries[0]).changed, 0, "a folder that was cloned is no work of the task");
        }

        // On a volume that has none, as the first part of the test: the files are copied, the folder is said not to be.
        TEST_FORCE_NO_COW.with(|f| f.set(true));
        let elsewhere = plan(&project, "elsewhere", None, &Options { cow: Some(true), ..Options::default() }).unwrap();
        let made_elsewhere = make(&elsewhere, false);
        TEST_FORCE_NO_COW.with(|f| f.set(false));
        let made_elsewhere = made_elsewhere.unwrap();
        assert_eq!(made_elsewhere.carried.copied, project.carry);
        assert!(made_elsewhere.carried.cloned.is_empty());
        assert_eq!(made_elsewhere.carried.skipped.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["certs/"]);
        assert_eq!(fs::read_to_string(made_elsewhere.path.join(".claude/settings.local.json")).unwrap(), "{}\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_worktreeinclude_that_is_a_link_or_names_the_way_out_takes_nothing_of_it_and_says_why() {
        let Some((dir, top)) = repository("include-out") else { return };
        // A link, even to a good list that stands elsewhere, is not followed.
        fs::write(dir.join("elsewhere"), ".env*\ncerts/\n").unwrap();
        crate::os_fs::symlink(dir.join("elsewhere"), top.join(include::FILE)).unwrap();
        fs::create_dir_all(top.join("certs")).unwrap();
        fs::write(top.join("certs/ca.pem"), "CA\n").unwrap();
        fs::write(top.join(".env.production"), "PROD=1\n").unwrap();
        let project = look(&top).unwrap();
        assert_eq!(project.carry, [".env"], "only what a task takes by itself");
        assert!(project.caches.is_empty() && project.include_folders.is_empty());
        assert!(project.trouble.as_deref().unwrap().contains(".worktreeinclude is not a plain file"), "{:?}", project.trouble);
        // A list that names the way out, what is above the project and git's own folder names nothing of it.
        fs::remove_file(top.join(include::FILE)).unwrap();
        fs::write(dir.join("outside.txt"), "not yours\n").unwrap();
        fs::write(top.join(include::FILE), "../outside.txt\n/outside.txt\n**/outside.txt\n.git/\n.git/config\n/etc/passwd\n..\n").unwrap();
        let project = look(&top).unwrap();
        assert_eq!(project.carry, [".env"]);
        assert!(project.caches.is_empty() && project.include_folders.is_empty());
        assert_eq!(project.trouble, None);
        let made = make(&plan_with(&project, "out", None).unwrap(), false).unwrap();
        assert_eq!(made.carried.copied, [".env"]);
        assert!(made.path.join(".git").is_file(), "git's own pointer to the task is as git left it");
        assert!(!made.path.join("outside.txt").exists(), "what is above the project is not brought in");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows: a link to a file is made where the account may make one (a list that is a link is not followed), and the list that names the way out names it as Windows spells it too.
    #[cfg(windows)]
    #[test]
    fn a_worktreeinclude_that_is_a_link_or_names_the_way_out_takes_nothing_of_it_and_says_why_on_windows() {
        let Some((dir, top)) = repository("include-out") else { return };
        fs::write(dir.join("elsewhere"), ".env*\ncerts/\n").unwrap();
        fs::create_dir_all(top.join("certs")).unwrap();
        fs::write(top.join("certs/ca.pem"), "CA\n").unwrap();
        fs::write(top.join(".env.production"), "PROD=1\n").unwrap();
        // A link, even to a good list that stands elsewhere, is not followed.
        if crate::os_fs::symlink(dir.join("elsewhere"), top.join(include::FILE)).is_ok() {
            let project = look(&top).unwrap();
            assert_eq!(project.carry, [".env"], "only what a task takes by itself");
            assert!(project.caches.is_empty() && project.include_folders.is_empty());
            assert!(project.trouble.as_deref().unwrap().contains(".worktreeinclude is not a plain file"), "{:?}", project.trouble);
            fs::remove_file(top.join(include::FILE)).unwrap();
        } else {
            println!("SKIPPED: the list that is a link: this account has no right to make a link to a file");
        }
        // A list that names the way out, what is above the project and git's own folder names nothing of it.
        fs::write(dir.join("outside.txt"), "not yours\n").unwrap();
        fs::write(top.join(include::FILE), "../outside.txt\n/outside.txt\n**/outside.txt\n.git/\n.git/config\nC:/outside.txt\n..\\outside.txt\n.git\\config\n..\n").unwrap();
        let project = look(&top).unwrap();
        assert_eq!(project.carry, [".env"]);
        assert!(project.caches.is_empty() && project.include_folders.is_empty());
        assert_eq!(project.trouble, None);
        let made = make(&plan_with(&project, "out", None).unwrap(), false).unwrap();
        assert_eq!(made.carried.copied, [".env"]);
        assert!(made.path.join(".git").is_file(), "git's own pointer to the task is as git left it");
        assert!(!made.path.join("outside.txt").exists(), "what is above the project is not brought in");
        let _ = fs::remove_dir_all(&dir);
    }

    /// A project with what `.claude` keeps for itself, which git does not have, and a `.worktreeinclude` that takes it with a task. The
    /// project's own `.gitignore` says that git counts both files, whatever the global ignore list of the machine that runs this names
    /// (a developer's often has `.claude/settings.local.json`: a clean machine, which is where it went wrong, does not).
    fn repository_with_claude(name: &str) -> Option<(PathBuf, PathBuf)> {
        let (dir, top) = repository(name)?;
        fs::create_dir_all(top.join(".claude")).unwrap();
        fs::write(top.join(".claude/settings.local.json"), "{\"permissions\": []}\n").unwrap();
        crate::os_fs::set_mode(&top.join(".claude/settings.local.json"), 0o640).unwrap();
        fs::write(top.join(".env.production"), "PROD=1\n").unwrap();
        fs::write(top.join(".gitignore"), ".env\n.env.local\nnode_modules/\n!.claude/settings.local.json\n!.env.production\n").unwrap();
        fs::write(top.join(include::FILE), ".claude/settings.local.json\n.env.production\n").unwrap();
        git_ok(&top, &["add", ".gitignore", include::FILE]);
        git_ok(&top, &["commit", "-q", "-m", "the list"]);
        Some((dir, top))
    }

    /// The task called `name` of the repository at `top`, as `list` has it, and the project itself.
    fn task_named(top: &Path, name: &str) -> (Entry, Entry) {
        let mut entries = list(top).unwrap();
        let at = entries.iter().position(|entry| entry.name == name).expect("the task is listed");
        (entries.remove(at), entries.remove(0))
    }

    #[cfg(unix)]
    #[test]
    fn a_digest_is_the_same_in_every_build_and_tells_what_was_written() {
        // Known values of FNV-1a, with the count in front.
        assert_eq!(digest_of_bytes(b""), "0-cbf29ce484222325");
        assert_eq!(digest_of_bytes(b"a"), "1-af63dc4c8601ec8c");
        assert_eq!(digest_of_bytes(b"foobar"), "6-85944171f73967e8");
        assert_ne!(digest_of_bytes(b"{}\n"), digest_of_bytes(b"{ }\n"));
        let dir = folder("digest");
        fs::write(dir.join("plain"), "{}\n").unwrap();
        assert_eq!(digest_of(&dir.join("plain")).as_deref(), Some(digest_of_bytes(b"{}\n").as_str()));
        crate::os_fs::symlink(dir.join("plain"), dir.join("link")).unwrap();
        assert_eq!(digest_of(&dir.join("link")), None, "a link is none of what was copied");
        assert_eq!(digest_of(&dir), None, "nor is a folder");
        assert_eq!(digest_of(&dir.join("gone")), None);
        fs::write(dir.join("big"), vec![b'x'; MOST_COPIED as usize + 1]).unwrap();
        assert_eq!(digest_of(&dir.join("big")), None, "nor is a file that is bigger than these are");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows: a link to a file is tried where the account may make one, and a junction is the link to a folder that asks for no right.
    #[cfg(windows)]
    #[test]
    fn a_digest_is_the_same_in_every_build_and_tells_what_was_written_on_windows() {
        // Known values of FNV-1a, with the count in front.
        assert_eq!(digest_of_bytes(b""), "0-cbf29ce484222325");
        assert_eq!(digest_of_bytes(b"a"), "1-af63dc4c8601ec8c");
        assert_eq!(digest_of_bytes(b"foobar"), "6-85944171f73967e8");
        assert_ne!(digest_of_bytes(b"{}\n"), digest_of_bytes(b"{ }\n"));
        let dir = folder("digest");
        fs::write(dir.join("plain"), "{}\n").unwrap();
        assert_eq!(digest_of(&dir.join("plain")).as_deref(), Some(digest_of_bytes(b"{}\n").as_str()));
        if crate::os_fs::symlink(dir.join("plain"), dir.join("link")).is_ok() {
            assert_eq!(digest_of(&dir.join("link")), None, "a link is none of what was copied");
        } else {
            println!("SKIPPED: the link to a file in the digest: this account has no right to make one");
        }
        fs::create_dir_all(dir.join("sub")).unwrap();
        crate::os_fs::link_folder(&dir.join("sub"), &dir.join("junction")).unwrap();
        assert_eq!(digest_of(&dir.join("junction")), None, "a link to a folder is none of what was copied");
        assert_eq!(digest_of(&dir), None, "nor is a folder");
        assert_eq!(digest_of(&dir.join("gone")), None);
        fs::write(dir.join("big"), vec![b'x'; MOST_COPIED as usize + 1]).unwrap();
        assert_eq!(digest_of(&dir.join("big")), None, "nor is a file that is bigger than these are");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_marker_keeps_the_manifest_whatever_the_names_are_and_one_that_is_older_has_none() {
        let marker = Marker {
            name: "a".into(),
            base: "main".into(),
            branch: "cursio/a".into(),
            made: 5,
            adopted: false,
            copied: vec![".env".into(), "a b/\"q\".json".into(), "certs".into()],
            manifest: BTreeMap::from([(".env".to_string(), digest_of_bytes(b"x")), ("a b/\"q\".json".to_string(), digest_of_bytes(b"{}"))]),
        };
        let text = toml::to_string(&marker).unwrap();
        assert_eq!(toml::from_str::<Marker>(&text).unwrap(), marker, "{text}");
        // What an earlier Cursio wrote: the names of what was copied, and no manifest.
        let older: Marker = toml::from_str("name = \"a\"\nbase = \"main\"\nbranch = \"cursio/a\"\nmade = 5\ncopied = [\".env\"]\n").unwrap();
        assert_eq!(older.copied, [".env"]);
        assert!(older.manifest.is_empty());
    }

    #[test]
    fn a_task_with_copies_that_git_does_not_ignore_is_archived_without_force_and_the_project_is_as_it_was() {
        let Some((dir, top)) = repository_with_claude("manifest") else { return };
        let project = look(&top).unwrap();
        assert!(project.carry.contains(&".claude/settings.local.json".to_string()) && project.carry.contains(&".env.production".to_string()), "{:?}", project.carry);
        // With Copy-on-Write where the volume has it, and by bytes where it has not: the copies are the same.
        for (name, cow) in [("inc", true), ("inc-bytes", false)] {
            let made = make(&plan(&project, name, None, &Options { cow: Some(cow), ..Options::default() }).unwrap(), false).unwrap();
            // What the bug was made of: git has none of these, and will not take the folder away for them.
            let loose = git_ok(&made.path, &["status", "--porcelain", "--untracked-files=all"]);
            assert!(loose.contains(".claude/settings.local.json") && loose.contains(".env.production"), "{loose}");
            let (task, main) = task_named(&top, name);
            assert_eq!(task.manifest.keys().cloned().collect::<Vec<_>>(), {
                let mut kept = made.carried.copied.clone();
                kept.sort();
                kept
            });
            assert_eq!(task.manifest[".claude/settings.local.json"], digest_of_bytes(b"{\"permissions\": []}\n"));
            let state = state_of(&task, &main);
            assert_eq!((state.changed, state.ahead, state.alone, state.merged), (0, 0, 0, true), "{state:?}");
            let done = archive(&top, &made.path, Mode::Remove).unwrap();
            assert!(done.removed && done.kept.is_none() && done.branch_deleted, "{done:?}");
            assert!(!made.path.exists(), "{name}: the folder is gone");
        }
        assert_eq!(fs::read_to_string(top.join(".claude/settings.local.json")).unwrap(), "{\"permissions\": []}\n", "the project's own file is as it was");
        assert_eq!(fs::read_to_string(top.join(".env.production")).unwrap(), "PROD=1\n");
        assert_eq!(list(&top).unwrap().len(), 1, "git forgot both worktrees");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_that_was_written_to_is_work_and_keeps_the_task_until_it_is_forced() {
        let Some((dir, top)) = repository_with_claude("manifest-written") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "edited", None).unwrap(), false).unwrap();
        fs::write(made.path.join(".claude/settings.local.json"), "{\"permissions\": [\"Bash\"]}\n").unwrap();
        let (task, main) = task_named(&top, "edited");
        let state = state_of(&task, &main);
        assert_eq!(state.changed, 1, "the copy that was written to is a change, the one that was not is none: {state:?}");
        let kept = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(!kept.removed && kept.kept.as_deref().unwrap().contains("1 file with changes"), "{kept:?}");
        // Nothing was taken out of it: what was written is where it was, and the other copy is too.
        assert_eq!(fs::read_to_string(made.path.join(".claude/settings.local.json")).unwrap(), "{\"permissions\": [\"Bash\"]}\n");
        assert_eq!(fs::read_to_string(made.path.join(".env.production")).unwrap(), "PROD=1\n");
        // A copy that was taken away is no work either: git has nothing to say of a file that is not there.
        fs::remove_file(made.path.join(".claude/settings.local.json")).unwrap();
        let (task, main) = task_named(&top, "edited");
        assert_eq!(state_of(&task, &main).changed, 0);
        // Written to again, it is forced away: the person said so.
        fs::write(made.path.join(".claude/settings.local.json"), "{}\n").unwrap();
        let forced = archive(&top, &made.path, Mode::Force).unwrap();
        assert!(forced.removed && !made.path.exists(), "{forced:?}");
        assert_eq!(fs::read_to_string(top.join(".claude/settings.local.json")).unwrap(), "{\"permissions\": []}\n", "the project's own file is as it was");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_copies_that_git_counts_are_taken_out_and_they_come_back_as_they_were() {
        let Some((dir, top)) = repository_with_claude("manifest-aside") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "aside", None).unwrap(), false).unwrap();
        // One that the task committed (git has it now), one that the `.gitignore` of the project names (`.env`), and the one that is left.
        git_ok(&made.path, &["add", "-f", ".env.production"]);
        git_ok(&made.path, &["commit", "-q", "-m", "keep it"]);
        let (task, _) = task_named(&top, "aside");
        let was = fs::metadata(made.path.join(".claude/settings.local.json")).unwrap().permissions().mode() & 0o7777;
        assert_eq!(was, 0o640, "the copy has the mode of the original");
        let aside = set_aside_copies(&task);
        let root = crate::os_fs::canonical(&made.path).unwrap();
        let taken: Vec<&Path> = aside.iter().map(|copy| copy.path.strip_prefix(&root).unwrap()).collect();
        assert_eq!(taken, [Path::new(".claude/settings.local.json")], "git counts this one and no other");
        assert!(!made.path.join(".claude/settings.local.json").exists());
        assert!(made.path.join(".env.production").exists() && made.path.join(".env").exists(), "a committed copy and an ignored one stay");
        assert_eq!(git_ok(&made.path, &["status", "--porcelain", "--untracked-files=all"]), "", "git has nothing left to refuse the removal for");
        put_back_copies(&aside);
        assert_eq!(fs::read_to_string(made.path.join(".claude/settings.local.json")).unwrap(), "{\"permissions\": []}\n");
        assert_eq!(fs::metadata(made.path.join(".claude/settings.local.json")).unwrap().permissions().mode() & 0o7777, was, "and with its mode");
        // One that is there again is not written over.
        fs::write(made.path.join(".claude/settings.local.json"), "newer").unwrap();
        put_back_copies(&aside);
        assert_eq!(fs::read_to_string(made.path.join(".claude/settings.local.json")).unwrap(), "newer");
        // A link on the way that leaves the task takes nothing out of it: the file it leads to is not touched.
        let outside = dir.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("settings.local.json"), "{\"permissions\": []}\n").unwrap();
        fs::remove_dir_all(made.path.join(".claude")).unwrap();
        crate::os_fs::symlink(&outside, made.path.join(".claude")).unwrap();
        assert!(set_aside_copies(&task).is_empty());
        assert!(outside.join("settings.local.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, where a copy has no mode to come back with, and the link on the way that leaves the task is a junction.
    #[cfg(windows)]
    #[test]
    fn only_the_copies_that_git_counts_are_taken_out_and_they_come_back_as_they_were_on_windows() {
        let Some((dir, top)) = repository_with_claude("manifest-aside") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "aside", None).unwrap(), false).unwrap();
        // One that the task committed (git has it now), one that the `.gitignore` of the project names (`.env`), and the one that is left.
        git_ok(&made.path, &["add", "-f", ".env.production"]);
        git_ok(&made.path, &["commit", "-q", "-m", "keep it"]);
        let (task, _) = task_named(&top, "aside");
        let aside = set_aside_copies(&task);
        let root = crate::os_fs::canonical(&made.path).unwrap();
        let taken: Vec<&Path> = aside.iter().map(|copy| copy.path.strip_prefix(&root).unwrap()).collect();
        assert_eq!(taken, [Path::new(".claude/settings.local.json")], "git counts this one and no other");
        assert!(!made.path.join(".claude/settings.local.json").exists());
        assert!(made.path.join(".env.production").exists() && made.path.join(".env").exists(), "a committed copy and an ignored one stay");
        assert_eq!(git_ok(&made.path, &["status", "--porcelain", "--untracked-files=all"]), "", "git has nothing left to refuse the removal for");
        put_back_copies(&aside);
        assert_eq!(fs::read_to_string(made.path.join(".claude/settings.local.json")).unwrap(), "{\"permissions\": []}\n");
        // One that is there again is not written over.
        fs::write(made.path.join(".claude/settings.local.json"), "newer").unwrap();
        put_back_copies(&aside);
        assert_eq!(fs::read_to_string(made.path.join(".claude/settings.local.json")).unwrap(), "newer");
        // A link on the way that leaves the task takes nothing out of it: the file it leads to is not touched.
        let outside = dir.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("settings.local.json"), "{\"permissions\": []}\n").unwrap();
        fs::remove_dir_all(made.path.join(".claude")).unwrap();
        crate::os_fs::link_folder(&outside, &made.path.join(".claude")).unwrap();
        assert!(set_aside_copies(&task).is_empty());
        assert!(outside.join("settings.local.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn copies_that_were_taken_out_come_back_when_git_still_says_no() {
        let Some((dir, top)) = repository_with_claude("manifest-back") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "refused", None).unwrap(), false).unwrap();
        // A folder that is said to have been cloned to the task, with a file in it that git does not have: the state of the task does
        // not count it, and git does, so it refuses what the state allowed.
        let admin = git_dir_of(&made.path).unwrap();
        let mut marker = read_marker(&admin).unwrap();
        marker.copied.push("cloned".to_string());
        write_marker(&admin, &marker).unwrap();
        fs::create_dir_all(made.path.join("cloned")).unwrap();
        fs::write(made.path.join("cloned/cache.bin"), "x").unwrap();
        let (task, main) = task_named(&top, "refused");
        assert_eq!(state_of(&task, &main).changed, 0);
        let said = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(!said.removed && said.kept.as_deref().unwrap().contains("untracked"), "{said:?}");
        // What was taken out is back, as it was, and nothing else was touched.
        let copy = made.path.join(".claude/settings.local.json");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "{\"permissions\": []}\n");
        assert_eq!(fs::metadata(&copy).unwrap().permissions().mode() & 0o7777, 0o640);
        assert_eq!(fs::read_to_string(made.path.join(".env.production")).unwrap(), "PROD=1\n");
        assert!(made.path.join("cloned/cache.bin").exists());
        assert_eq!(list(&top).unwrap().len(), 2, "the task is still there for git");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on Windows, where a copy has no mode to come back with.
    #[cfg(windows)]
    #[test]
    fn copies_that_were_taken_out_come_back_when_git_still_says_no_on_windows() {
        let Some((dir, top)) = repository_with_claude("manifest-back") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "refused", None).unwrap(), false).unwrap();
        // A folder that is said to have been cloned to the task, with a file in it that git does not have: the state of the task does
        // not count it, and git does, so it refuses what the state allowed.
        let admin = git_dir_of(&made.path).unwrap();
        let mut marker = read_marker(&admin).unwrap();
        marker.copied.push("cloned".to_string());
        write_marker(&admin, &marker).unwrap();
        fs::create_dir_all(made.path.join("cloned")).unwrap();
        fs::write(made.path.join("cloned/cache.bin"), "x").unwrap();
        let (task, main) = task_named(&top, "refused");
        assert_eq!(state_of(&task, &main).changed, 0);
        let said = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(!said.removed && said.kept.as_deref().unwrap().contains("untracked"), "{said:?}");
        // What was taken out is back, and nothing else was touched.
        let copy = made.path.join(".claude/settings.local.json");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "{\"permissions\": []}\n");
        assert_eq!(fs::read_to_string(made.path.join(".env.production")).unwrap(), "PROD=1\n");
        assert!(made.path.join("cloned/cache.bin").exists());
        assert_eq!(list(&top).unwrap().len(), 2, "the task is still there for git");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_task_made_before_the_manifest_is_judged_as_it_always_was() {
        let Some((dir, top)) = repository_with_claude("manifest-older") else { return };
        let project = look(&top).unwrap();
        let made = make(&plan_with(&project, "older", None).unwrap(), false).unwrap();
        // The marker an earlier Cursio wrote: the names of the copies, and nothing of what they held.
        let admin = git_dir_of(&made.path).unwrap();
        let mut marker = read_marker(&admin).unwrap();
        marker.manifest.clear();
        write_marker(&admin, &marker).unwrap();
        fs::write(made.path.join(".claude/settings.local.json"), "{\"written\": true}\n").unwrap();
        let (task, main) = task_named(&top, "older");
        assert!(task.manifest.is_empty() && !task.copied.is_empty());
        assert_eq!(state_of(&task, &main).changed, 0, "its copies are not counted, written to or not");
        assert!(set_aside_copies(&task).is_empty(), "and none is taken out: nothing says what it held");
        let said = archive(&top, &made.path, Mode::Remove).unwrap();
        assert!(!said.removed && said.kept.is_some(), "git says what it said before: {said:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}
