//! The checkpoints of a chat's turns as the window deals with them: which turn is the last that can be taken back, what taking a
//! turn back would do, and the words for what it did. How the checkpoints are made at a turn is `acp::engine::keep`, what they are is
//! `checkpoint`. There is no window here, so that what is read, said and asked of git can be tested without one.

use crate::chat::Item;
use crate::checkpoint::{self, Checkpoint, Report, Why};
use std::path::{Path, PathBuf};

mod turn_files;
pub use turn_files::changed_files;

/// What is said of a turn whose checkpoints are not there any more.
const GONE: &str = tr_const!("The checkpoint of this turn is gone");

/// A turn that was kept: where its files are, and by what name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// The folder of the project that the checkpoints are of.
    pub root: PathBuf,
    pub scope: String,
    /// The turn's number in its scope.
    pub n: u32,
}

/// The last turn that was kept and changed files, when it is the last turn of the conversation: its place in the items, which is
/// that of its row, and the turn. A conversation whose last turn changed nothing, or was not kept, has none: the turn before it is
/// not what "the last turn" is.
pub fn last_kept(items: &[Item]) -> Option<(usize, Turn)> {
    let footer = items.iter().rposition(|item| matches!(item, Item::Footer { .. }))?;
    match items.get(footer + 1)? {
        Item::Checkpoint { turn, scope, root, files } if *files > 0 => Some((footer + 1, Turn { root: PathBuf::from(root), scope: scope.clone(), n: *turn })),
        _ => None,
    }
}

/// What taking a turn back would do now, from what the checkpoints of the turn and the files say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub start: Checkpoint,
    pub end: Checkpoint,
    /// The files that go back to what they were before the turn.
    pub put_back: Vec<String>,
    /// The files that the turn made, which are taken away.
    pub delete: Vec<String>,
    /// The files that somebody changed since the turn ended: they are kept, unless the person says to put them back as well.
    pub conflicts: Vec<String>,
    /// How many files are left as they are for a reason that is nobody's change (too large to have been kept, a submodule, a filter).
    pub left: usize,
    /// Whose the files of the turn are: what git brought in, and, where another agent worked in the folder, what this one did not edit itself.
    pub who: Authorship,
}

/// What a reading knows of who did the changes of a turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Authorship {
    /// The tree that the turn's own changes are counted from, when it is not the tree that the turn began with (`checkpoint::turn_base`): empty where the turn began with it.
    pub base: String,
    /// The files that git brought in while the turn went (a pull, a rebase, a checkout): an undo leaves them where git put them.
    pub brought_in: Vec<String>,
    /// Where another agent worked in the folder during the turn: the files that an undo would write back and that this agent did not edit itself (`split_own`). The person is asked about them.
    pub shared: Vec<String>,
    /// And the files of the undo that it did edit itself, which an undo of its own files puts back.
    pub own: Vec<String>,
}

impl Reading {
    fn of(start: Checkpoint, end: Checkpoint, plan: &Report) -> Reading {
        let left = plan.skipped.iter().filter(|one| !matches!(one.why, Why::Changed | Why::AlreadyBack)).count();
        let who = Authorship { base: plan.base.clone(), brought_in: plan.brought_in.clone(), ..Authorship::default() };
        Reading { start, end, put_back: plan.restored.clone(), delete: plan.deleted.clone(), conflicts: plan.conflicts(), left, who }
    }

    /// The tree that the files of the turn are counted from: the one it began with, except where git moved files while it went.
    pub fn base_tree(&self) -> &str {
        if self.who.base.is_empty() { &self.start.tree } else { &self.who.base }
    }

    /// Whether the files are as they were before the turn already: there is nothing to put back, nor anything that was changed since.
    pub fn is_back(&self) -> bool {
        self.put_back.is_empty() && self.delete.is_empty() && self.conflicts.is_empty() && self.left == 0
    }

    /// How many files an undo would write, when the files that were changed since are `overwrite`n or not.
    pub fn would_write(&self, overwrite: bool) -> usize {
        self.put_back.len() + self.delete.len() + if overwrite { self.conflicts.len() } else { 0 }
    }
}

/// Reads the checkpoints of a turn and what an undo of it would do. This asks git, and is not for the thread of a window.
pub fn read(turn: &Turn) -> Result<Reading, String> {
    let turns = checkpoint::turns(&turn.root, &turn.scope).map_err(|error| error.to_string())?;
    let found = turns.into_iter().find(|one| one.n == turn.n);
    let (Some(start), Some(end)) = (found.as_ref().and_then(|one| one.start.clone()), found.and_then(|one| one.end)) else {
        return Err(tr!(GONE).to_string());
    };
    let plan = checkpoint::undo_plan(&turn.root, &start, &end, &[]).map_err(|error| error.to_string())?;
    Ok(Reading::of(start, end, &plan))
}

/// What `read_many` found: the turns whose checkpoints could be read, newest first, and the turns whose checkpoints could not (with what was said of each), oldest last. The files
/// of a turn that is in `left` are not put back by anything that goes over `read`, and stay as the turn left them: whoever cuts the conversation over them says so (`left_words`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Readings {
    pub read: Vec<(Turn, Reading)>,
    pub left: Vec<(Turn, String)>,
}

/// Reads a chronological sequence of turns (`turns`) for rollback from newest to oldest, accounting for
/// intermediate changes made by newer turns in the sequence so that files modified by turn `k + 1` do not
/// appear as false-positive conflicts on turn `k`. A turn that cannot be read is not dropped without a word: it is in `left`.
pub fn read_many(turns: &[Turn]) -> Readings {
    read_many_with(turns, read, |root, from, to| checkpoint::turn_diff(root, from, to).map_err(|error| error.to_string()))
}

/// What is said where the conversation goes back over `turns` turns whose checkpoints could not be read (`Readings::left`): the files of those turns stay as they are.
pub fn left_words(turns: usize) -> String {
    tr_n!(
        turns,
        "The files of {shown} turn stay as they are: its checkpoint cannot be read",
        "The files of {shown} turns stay as they are: their checkpoints cannot be read",
        shown = crate::diff::thousands(turns)
    )
}

/// What going on does where something could not be put back (a file that changed or cannot be read, the turns whose checkpoints cannot be read): the Thread goes back, and the files that can be put
/// back are. It ends the note of the pill of a revert (`thread_back_note`).
pub fn going_on_words() -> &'static str {
    tr!("going on takes the Thread back and puts back the files that it can")
}

/// The line that the pill of a revert says of something that could not be put back (`why`, as it was told, with or without a full stop) and of what going on does about it. It is one line, so that the pill
/// counts the dirty files by their names and does not count the words about the others as one more.
pub fn thread_back_note(why: &str) -> String {
    format!("{}; {}", why.trim_end_matches('.'), going_on_words())
}

/// `read_many` with what it asks of git given: `read_one` reads the checkpoints of a turn and what an undo of it would do (`read`), and `diff` tells the files that
/// differ between two trees of the project at `root` (`checkpoint::turn_diff`), or that it could not. What a newer turn did to a file (renamed it, changed it, made it
/// again) is the rules of this, and they are tested with a stand-in for git (`read_many_tests`): git is a start of a program for each of the commands that make a checkpoint.
fn read_many_with(
    turns: &[Turn],
    mut read_one: impl FnMut(&Turn) -> Result<Reading, String>,
    mut diff: impl FnMut(&Path, &str, &str) -> Result<Vec<checkpoint::FileChange>, String>,
) -> Readings {
    let mut out = Readings::default();
    let mut after_newer: std::collections::HashMap<(PathBuf, String), Checkpoint> = std::collections::HashMap::new();
    let mut newer_conflicts: std::collections::HashSet<(PathBuf, String)> = std::collections::HashSet::new();
    for turn in turns.iter().rev() {
        let mut reading = match read_one(turn) {
            Ok(reading) => reading,
            Err(why) => {
                out.left.push((turn.clone(), why));
                continue;
            }
        };
        // What differs between the end of this turn and the start of a newer one, which git is asked once for each such start and not once for each file that both turns changed:
        // the paths that differ, and none where git cannot say.
        let mut between: std::collections::HashMap<String, Option<std::collections::HashSet<String>>> = std::collections::HashMap::new();
        if !after_newer.is_empty()
            && let Ok(turn_changes) = diff(&turn.root, reading.base_tree(), &reading.end.tree)
        {
            for change in turn_changes {
                let mut entries: Vec<(String, bool)> = Vec::with_capacity(2);
                match (change.from, change.kind) {
                    (Some(from), checkpoint::ChangeKind::Renamed) => {
                        entries.push((from, false));
                        entries.push((change.path, true));
                    }
                    (_, kind) => {
                        entries.push((change.path, kind == checkpoint::ChangeKind::Added));
                    }
                }
                for (path, is_delete) in entries {
                    let key = (turn.root.clone(), path.clone());
                    let Some(newer_start) = after_newer.get(&key) else {
                        continue;
                    };
                    let changed_between = newer_conflicts.contains(&key)
                        || between
                            .entry(newer_start.tree.clone())
                            .or_insert_with(|| {
                                diff(&turn.root, &reading.end.tree, &newer_start.tree)
                                    .ok()
                                    .map(|changes| changes.into_iter().flat_map(|change| [Some(change.path), change.from]).flatten().collect())
                            })
                            .as_ref()
                            .is_none_or(|touched| touched.contains(&path));
                    if changed_between {
                        reading.put_back.retain(|p| p != &path);
                        reading.delete.retain(|p| p != &path);
                        if !reading.conflicts.contains(&path) {
                            reading.conflicts.push(path);
                        }
                    } else {
                        reading.conflicts.retain(|p| p != &path);
                        if is_delete {
                            if !reading.delete.contains(&path) {
                                reading.delete.push(path);
                            }
                        } else if !reading.put_back.contains(&path) {
                            reading.put_back.push(path);
                        }
                    }
                }
            }
        }
        for path in &reading.conflicts {
            let key = (turn.root.clone(), path.clone());
            after_newer.insert(key.clone(), reading.start.clone());
            newer_conflicts.insert(key);
        }
        for path in reading.put_back.iter().chain(reading.delete.iter()) {
            let key = (turn.root.clone(), path.clone());
            after_newer.insert(key.clone(), reading.start.clone());
            newer_conflicts.remove(&key);
        }
        out.read.push((turn.clone(), reading));
    }
    out
}

// ---- what taking the conversation back to a message would do to the files --------------------------------------------

/// Where, among the items, the files begin to be put back when the conversation is taken back to `keep` (the items from `keep` on are cut):
/// at `keep`; or, when nothing is cut off its end (the last turn is taken back at its own end), at the message that began that turn.
pub fn undo_from(items: &[Item], keep: usize) -> usize {
    if keep < items.len() {
        return keep;
    }
    items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).unwrap_or(0)
}

/// The turns that were kept and changed files, from where taking the conversation back to `keep` begins (see `undo_from`), oldest
/// first: the ones whose files are put back. Both the revert and what is shown before it ask this, so that they speak of the same turns.
pub fn turns_to_undo(items: &[Item], keep: usize) -> Vec<Turn> {
    items
        .iter()
        .skip(undo_from(items, keep))
        .filter_map(|item| match item {
            Item::Checkpoint { turn, scope, root, files } if *files > 0 => Some(Turn { root: PathBuf::from(root), scope: scope.clone(), n: *turn }),
            _ => None,
        })
        .collect()
}

/// The checkpoint at the start of a turn: how the files were before it began, which is what taking it back puts them to.
fn start_of(turn: &Turn) -> Result<Checkpoint, String> {
    let turns = checkpoint::turns(&turn.root, &turn.scope).map_err(|error| error.to_string())?;
    turns.into_iter().find(|one| one.n == turn.n).and_then(|one| one.start).ok_or_else(|| tr!(GONE).to_string())
}

/// An object name as git writes one, so that it cannot be taken for an option.
fn is_object_name(text: &str) -> bool {
    (4..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// What putting the files of the project `repo` back to the checkpoint `oid` (the commit or tree that keeps it) would change: each file that
/// is not as the checkpoint has it, by its path, with how many lines the change would put in and how many it would take out. A file git
/// takes for binary is a change of no lines. The files are compared as they are now, the ones git does not know of included (what the agent
/// made is taken away). This asks git, and is not for the thread of a window.
pub fn preview_revert(repo: &Path, oid: &str) -> Result<Vec<(String, usize, usize)>, String> {
    if !is_object_name(oid) {
        return Err(tr_f!("`{oid}` is not the name of a checkpoint", oid = oid));
    }
    let now = checkpoint::tree_now(repo).map_err(|error| error.to_string())?;
    // From what the files are to what they would be: the lines that are "added" are those that the revert puts in.
    let said = checkpoint::numstat(repo, now.as_str(), oid).map_err(|error| error.to_string())?;
    let mut files: Vec<(String, usize, usize)> =
        crate::diff::parse_numstat(&said).into_iter().map(|(path, count)| (path, count.added, count.removed)).collect();
    files.sort();
    Ok(files)
}

/// What taking back `turns` (oldest first, as `turns_to_undo` has them) would change: the files go back to how they were at the start of
/// the oldest turn, which is all the turns after it undone as well. Where the turns are of more than one project, each is told in its own.
pub fn preview_turns(turns: &[Turn]) -> Result<Vec<(String, usize, usize)>, String> {
    let mut seen: Vec<&Path> = Vec::new();
    let mut changed = Vec::new();
    for turn in turns {
        if seen.contains(&turn.root.as_path()) {
            continue;
        }
        seen.push(&turn.root);
        changed.extend(preview_revert(&turn.root, &start_of(turn)?.commit)?);
    }
    Ok(changed)
}

/// What is asked before the files of a turn go back, from what the preview says: "Undo 3 files (+12 -5)", or that there is nothing to put back.
pub fn preview_words(changed: &[(String, usize, usize)]) -> String {
    if changed.is_empty() {
        return tr!("Files already match this checkpoint").to_string();
    }
    let (added, removed) = changed.iter().fold((0, 0), |(added, removed), (_, put, taken)| (added + put, removed + taken));
    tr_n!(changed.len(), "Undo {shown} file (+{added} -{removed})", "Undo {shown} files (+{added} -{removed})", shown = crate::diff::thousands(changed.len()), added = crate::diff::thousands(added), removed = crate::diff::thousands(removed))
}

/// Takes the turn back; the files that are `overwrite` are put back even though they were changed since. This asks git and writes the
/// files, and is not for the thread of a window.
pub fn undo(root: &std::path::Path, start: &Checkpoint, end: &Checkpoint, overwrite: &[String]) -> Result<Report, String> {
    checkpoint::undo(root, start, end, overwrite).map_err(|error| error.to_string())
}

/// Takes the turn back for the files in `only` alone (see `checkpoint::undo_only`): the others are left as they are. This asks git and writes the files, and is not for the thread of a window.
pub fn undo_only(root: &std::path::Path, start: &Checkpoint, end: &Checkpoint, only: &[String]) -> Result<Report, String> {
    checkpoint::undo_only(root, start, end, only).map_err(|error| error.to_string())
}

/// What an undo of a turn did, as the line of the conversation says it: "3 files restored". The files that the turn made and that were
/// taken away are restored to what they were (to not being there). What was changed since is kept, and said so, and so is what git brought in while the turn went, what another agent
/// may have changed (an undo of this agent's own files), and what could not be put back. An undo is not taken back from the conversation: this is the end of it.
pub fn restored_words(report: &Report) -> String {
    let put = report.restored.len() + report.deleted.len();
    let kept = report.conflicts().len();
    let shared = report.skipped.iter().filter(|one| one.why == Why::Shared).count();
    let left = report.skipped.iter().filter(|one| !matches!(one.why, Why::Changed | Why::AlreadyBack | Why::Shared)).count();
    let mut said = if put == 0 { tr!("Nothing restored").to_string() } else { tr_n!(put, "{shown} file restored", "{shown} files restored", shown = crate::diff::thousands(put)) };
    if kept > 0 {
        said.push_str(", ");
        said.push_str(&tr_n!(kept, "{shown} you changed was kept", "{shown} you changed were kept", shown = crate::diff::thousands(kept)));
    }
    let brought = report.brought_in.len();
    if brought > 0 {
        said.push_str(", ");
        said.push_str(&tr_n!(brought, "{shown} that git brought in was left", "{shown} that git brought in were left", shown = crate::diff::thousands(brought)));
    }
    if shared > 0 {
        said.push_str(", ");
        said.push_str(&tr_n!(shared, "{shown} not edited by this agent was left", "{shown} not edited by this agent were left", shown = crate::diff::thousands(shared)));
    }
    if left > 0 {
        said.push_str(", ");
        said.push_str(&tr_f!("{shown} could not be restored", shown = crate::diff::thousands(left)));
    }
    // A link that came back as what an account that may not make links can make is said with the way, for it is not the link that was there.
    let stood_in = crate::io_words::stood_in_words(&report.stood_in.iter().map(|(_, how)| *how).collect::<Vec<_>>());
    if !stood_in.is_empty() {
        said.push_str(", ");
        said.push_str(&stood_in);
    }
    said
}

/// What an undo asks where another agent worked in the folder during the turn and it would put back files that this agent did not edit itself: it says which, by name (the first few) and by count.
pub fn company_words(shared: &[String]) -> String {
    const NAMED: usize = 3;
    let named = shared.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    let names = match shared.len().saturating_sub(NAMED) {
        0 => named,
        more => tr_f!("{names} and {more} more", names = named, more = more),
    };
    tr_n!(
        shared.len(),
        "Another agent worked in this folder, so Undo would also put back {shown} file that this agent did not edit itself: {names}",
        "Another agent worked in this folder, so Undo would also put back {shown} files that this agent did not edit itself: {names}",
        shown = crate::diff::thousands(shared.len()),
        names = names
    )
}

/// What the line under a turn says of another agent that worked in the folder while the turn went on.
pub fn company_line_words() -> &'static str {
    tr!("Another agent worked in this folder during this turn")
}

/// Which of `files` (as an undo of a turn would write them: from the top of the project `root`) this agent edited itself, by what its edit calls told (`edited`, as the rows of its tools have them: whole,
/// or from `cwd`, the folder of the Thread), and which it did not. The first are its own; the others may be the work of an agent that was in the folder, and an undo asks before it writes them.
pub fn split_own(files: &[String], edited: &[String], root: &Path, cwd: &str) -> (Vec<String>, Vec<String>) {
    let told: std::collections::HashSet<String> = edited.iter().filter_map(|path| in_project(root, cwd, path)).collect();
    files.iter().cloned().partition(|file| told.contains(file))
}

/// A path that a tool told, as the checkpoints name it: from the top of the project, with `/` between the names. A relative path is read from `cwd`, and from the top of the project where that is not
/// known; none for a path that lies outside the project.
fn in_project(root: &Path, cwd: &str, path: &str) -> Option<String> {
    let path = Path::new(path);
    let whole = if path.is_absolute() {
        path.to_path_buf()
    } else if cwd.is_empty() {
        root.join(path)
    } else {
        Path::new(cwd).join(path)
    };
    let inside = whole.strip_prefix(root).ok()?;
    Some(crate::os_paths::with_slashes(inside.to_str()?).into_owned())
}

/// What the line under a turn says when files were changed since the turn ended: they are left as they are. `rest` is how many files an
/// undo would still put back; with none, the line says that there is nothing else to do.
pub fn changed_since_words(changed: &[String], rest: usize) -> String {
    let name = |path: &String| Path::new(path).file_name().map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
    let who = match changed {
        [one] => tr_f!("{name} changed", name = name(one)),
        many => tr_n!(many.len(), "{shown} file changed", "{shown} files changed", shown = crate::diff::thousands(many.len())),
    };
    match (rest, changed.len()) {
        (0, _) => tr_f!("{who} since this turn: there is nothing else to restore", who = who),
        (_, 1) => tr_f!("{who} since this turn, so it stays as it is", who = who),
        _ => tr_f!("{who} since this turn, so they stay as they are", who = who),
    }
}

/// What a turn that was kept says of itself under its end: "3 files changed". A turn that changed none says nothing.
pub fn row_words(changed: usize) -> String {
    match changed {
        0 => String::new(),
        count => tr_n!(count, "{shown} file changed", "{shown} files changed", shown = crate::diff::thousands(count)),
    }
}

/// What the line beside the card of a turn says when `more` of the files that the turn changed are none of the card's: commands changed them, or a patch deleted them, and the card's `Undo All` puts them
/// back with the rest.
pub fn beside_words(more: usize) -> String {
    tr_n!(more, "and {shown} more file changed outside the edits above", "and {shown} more files changed outside the edits above", shown = crate::diff::thousands(more))
}

#[cfg(test)]
mod own_work_tests;
#[cfg(test)]
mod read_many_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::How;
    use crate::checkpoint::{Kind, Skipped};

    fn footer() -> Item {
        Item::Footer { how: How::Fine, words: "done".into(), secs: 2 }
    }

    fn kept(turn: u32, files: usize) -> Item {
        Item::Checkpoint { turn, scope: "chat-s1".into(), root: "/p".into(), files }
    }

    /// A new repository in `dir` that puts a file back with the line ends it was written with. An undo puts files back as the git of the machine writes them,
    /// with its `core.autocrlf` (Git for Windows sets it on), and a test that reads its own bytes back asks for them as they were.
    fn init_keeping_line_ends(dir: &Path) {
        for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
            assert!(std::process::Command::new("git").args(args).current_dir(dir).status().unwrap().success(), "git {args:?}");
        }
    }

    fn checkpoint(n: u32) -> Checkpoint {
        Checkpoint {
            scope: "chat-s1".into(),
            n,
            label: format!("{n}"),
            kind: Kind::Start,
            turn: Some(1),
            commit: "c".into(),
            tree: "t".into(),
            at: 0,
            head: None,
            left_out: vec![],
            notes: vec![],
        }
    }

    #[test]
    fn the_last_turn_is_the_one_that_can_be_taken_back_when_it_changed_files() {
        let items = vec![footer(), kept(1, 2), Item::User { text: "again".into(), queued: false, files: vec![] }, footer(), kept(2, 3)];
        let (at, turn) = last_kept(&items).expect("the last turn was kept");
        assert_eq!((at, turn.n, turn.scope.as_str(), turn.root.to_str()), (4, 2, "chat-s1", Some("/p")));
        // A last turn that changed nothing, or was not kept, leaves no turn: the one before it is not the last.
        assert_eq!(last_kept(&[footer(), kept(1, 2), footer(), kept(2, 0)]), None);
        assert_eq!(last_kept(&[footer(), kept(1, 2), footer()]), None);
        assert_eq!(last_kept(&[]), None);
        // What the window said of an undo, after the checkpoint, does not move it.
        let said = Item::Undone { turn: 2, scope: "s".into(), again: false, words: "Put back 3 files".into(), root: "/p".into(), around: None };
        assert_eq!(last_kept(&[footer(), kept(2, 3), said]).map(|(at, _)| at), Some(1));
    }

    #[test]
    fn a_plan_is_back_when_there_is_nothing_to_put_and_nobody_changed_anything() {
        let back = |skipped: Vec<Skipped>| Reading::of(checkpoint(1), checkpoint(2), &Report { skipped, ..Report::default() });
        assert!(back(vec![]).is_back());
        assert!(back(vec![Skipped { path: "a".into(), why: Why::AlreadyBack }]).is_back());
        assert!(!back(vec![Skipped { path: "a".into(), why: Why::Changed }]).is_back());
        assert!(!back(vec![Skipped { path: "a".into(), why: Why::LeftOut }]).is_back());
        let plan = Report { restored: vec!["a".into()], deleted: vec!["b".into()], skipped: vec![Skipped { path: "c".into(), why: Why::Changed }], ..Report::default() };
        let reading = Reading::of(checkpoint(1), checkpoint(2), &plan);
        assert_eq!((reading.would_write(false), reading.would_write(true)), (2, 3));
        assert_eq!(reading.conflicts, ["c"]);
    }

    #[test]
    fn the_row_under_a_turn_says_how_many_files_it_changed_and_says_nothing_for_none() {
        assert_eq!(row_words(3), "3 files changed");
        assert_eq!(row_words(1), "1 file changed");
        assert_eq!(row_words(0), "");
    }

    #[test]
    fn what_an_undo_did_is_said_as_files_restored_and_what_stayed() {
        let report = |restored: &[&str], deleted: &[&str], skipped: Vec<Skipped>| Report {
            restored: restored.iter().map(|path| path.to_string()).collect(),
            deleted: deleted.iter().map(|path| path.to_string()).collect(),
            skipped,
            ..Report::default()
        };
        let changed = |path: &str| Skipped { path: path.into(), why: Why::Changed };
        assert_eq!(restored_words(&report(&["a", "b"], &["c"], vec![])), "3 files restored");
        assert_eq!(restored_words(&report(&["a"], &[], vec![])), "1 file restored");
        assert_eq!(restored_words(&report(&["a", "b"], &[], vec![changed("d")])), "2 files restored, 1 you changed was kept");
        assert_eq!(restored_words(&report(&["a"], &[], vec![changed("d"), changed("e")])), "1 file restored, 2 you changed were kept");
        assert_eq!(restored_words(&report(&[], &[], vec![changed("a")])), "Nothing restored, 1 you changed was kept");
        let failed = Skipped { path: "x".into(), why: Why::Failed("no".into()) };
        // Mended: what could not be done says `restored`, the word of what was done.
        assert_eq!(restored_words(&report(&["a"], &[], vec![failed])), "1 file restored, 1 could not be restored");
    }

    #[test]
    fn a_link_that_came_back_as_a_junction_or_a_copy_is_said_so_with_what_the_person_can_do_and_a_link_that_came_back_as_a_link_is_not() {
        use crate::os_fs::Linked;
        let report = |stood_in: Vec<(&str, Linked)>| Report {
            restored: ["a", "b", "c", "d"].iter().map(|path| path.to_string()).collect(),
            stood_in: stood_in.into_iter().map(|(path, how)| (path.to_string(), how)).collect(),
            ..Report::default()
        };
        assert_eq!(restored_words(&report(vec![])), "4 files restored");
        let one = restored_words(&report(vec![("b", Linked::Junction)]));
        assert!(one.starts_with("4 files restored, 1 link to a folder was made as a junction"), "{one}");
        assert!(one.contains("Developer Mode") && one.contains("administrator"), "the line says what lets an account make links: {one}");
        let two = restored_words(&report(vec![("b", Linked::Copy), ("c", Linked::Copy), ("d", Linked::Junction)]));
        assert!(two.contains("1 link to a folder was made as a junction") && two.contains("2 links to files were made as copies"), "{two}");
        assert_eq!(restored_words(&report(vec![("a", Linked::Symbolic)])), "4 files restored", "a link that came back as a link is not said");
    }

    #[test]
    fn files_changed_since_are_said_in_words_with_the_names_of_one_and_the_count_of_many() {
        let one = ["src/main.rs".to_string()];
        assert_eq!(changed_since_words(&one, 2), "main.rs changed since this turn, so it stays as it is");
        assert_eq!(changed_since_words(&one, 0), "main.rs changed since this turn: there is nothing else to restore");
        let many = ["a".to_string(), "b/c".to_string(), "d".to_string()];
        assert_eq!(changed_since_words(&many, 1), "3 files changed since this turn, so they stay as they are");
        assert_eq!(changed_since_words(&many, 0), "3 files changed since this turn: there is nothing else to restore");
    }

    #[test]
    fn taking_the_conversation_back_puts_back_the_turns_from_there_on_and_the_last_turn_at_its_own_end() {
        let said = |text: &str| Item::Said(text.into());
        let user = |text: &str| Item::User { text: text.into(), queued: false, files: vec![] };
        // 0 user, 1 said, 2 footer, 3 kept turn 1, 4 user, 5 said, 6 footer, 7 kept turn 2 (no files), 8 user, 9 footer, 10 kept turn 3
        let items = vec![user("a"), said("x"), footer(), kept(1, 2), user("b"), said("y"), footer(), kept(2, 0), user("c"), footer(), kept(3, 4)];
        let numbers = |keep: usize| turns_to_undo(&items, keep).iter().map(|turn| turn.n).collect::<Vec<u32>>();
        assert_eq!(numbers(0), [1, 3], "the whole conversation: the turn that changed nothing has nothing to put back");
        assert_eq!(numbers(4), [3], "from the second message on");
        assert_eq!(numbers(8), [3]);
        // Nothing is cut off the end: the turn that the last message began is the one taken back.
        assert_eq!(undo_from(&items, items.len()), 8);
        assert_eq!(numbers(items.len()), [3]);
        assert_eq!(undo_from(&[said("only the agent")], 1), 0, "without a message of the user it is all of it");
        assert!(turns_to_undo(&[], 0).is_empty());
    }

    #[test]
    fn what_is_asked_before_a_revert_says_how_many_files_and_lines_or_that_there_is_nothing_to_put_back() {
        assert_eq!(preview_words(&[]), "Files already match this checkpoint");
        let two = [("a.rs".to_string(), 3, 1), ("b.rs".to_string(), 9, 4)];
        // Mended for T3-10: the question said "Revert 2 files (+12 -5)"; taking files back is called Undo, as the card at the end of a turn has it.
        assert_eq!(preview_words(&two), "Undo 2 files (+12 -5)");
        assert_eq!(preview_words(&two[..1]), "Undo 1 file (+3 -1)");
        assert_eq!(preview_words(&[("logo.png".to_string(), 0, 0)]), "Undo 1 file (+0 -0)", "a binary file is a change of no lines");
    }

    #[test]
    fn a_count_from_a_thousand_up_is_written_with_its_commas_in_every_line_that_counts_files_or_lines() {
        // 1,234 and 12,345 are the sizes of a turn that formatted a project or made a lockfile: b215 wrote them as 1234 and 12345.
        for (count, said) in [(1_234_usize, "1,234"), (12_345, "12,345")] {
            let changed: Vec<(String, usize, usize)> = (0..count).map(|at| (format!("f{at}.rs"), 10, 5)).collect();
            assert_eq!(
                preview_words(&changed),
                format!("Undo {said} files (+{} -{})", crate::diff::thousands(count * 10), crate::diff::thousands(count * 5)),
                "the question before an undo"
            );
            assert_eq!(row_words(count), format!("{said} files changed"), "the row under a turn");
            let names: Vec<String> = (0..count).map(|at| format!("f{at}.rs")).collect();
            assert_eq!(
                changed_since_words(&names, 0),
                format!("{said} files changed since this turn: there is nothing else to restore"),
                "the line about files that were changed since"
            );
            assert_eq!(
                changed_since_words(&names, 1),
                format!("{said} files changed since this turn, so they stay as they are"),
                "the line about files that were changed since, with some to put back"
            );
            let report = Report {
                restored: names.clone(),
                skipped: names.iter().map(|path| Skipped { path: path.clone(), why: Why::Changed }).collect(),
                ..Report::default()
            };
            assert_eq!(restored_words(&report), format!("{said} files restored, {said} you changed were kept"), "what an undo did");
            let failed = Report { skipped: names.iter().map(|path| Skipped { path: path.clone(), why: Why::Failed("no".into()) }).collect(), ..Report::default() };
            assert_eq!(restored_words(&failed), format!("Nothing restored, {said} could not be restored"), "what an undo could not do");
        }
    }

    #[test]
    fn a_name_that_is_no_checkpoint_is_refused_before_git_is_asked() {
        let nowhere = std::env::temp_dir();
        for bad in ["", "abc", "--output=x", "HEAD", "zzzz1234", "abcd 1234"] {
            let said = preview_revert(&nowhere, bad).expect_err(bad);
            assert!(said.contains("is not the name of a checkpoint"), "{bad}: {said}");
        }
    }

    #[test]
    fn a_preview_lists_the_files_that_putting_back_a_checkpoint_changes_with_the_lines_it_puts_in_and_takes_out() {
        let dir = std::env::temp_dir().join(format!("cursio-preview-revert-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(dir.join("same.txt"), "same\n").unwrap();
        std::fs::write(dir.join("gone.txt"), "old\n").unwrap();
        let scope = "chat-preview";

        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        // The turn: one line of a.txt becomes two, a file is made and a file is taken away.
        std::fs::write(dir.join("a.txt"), "one\nTWO\nTWO-B\nthree\n").unwrap();
        std::fs::write(dir.join("new.txt"), "x\ny\n").unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

        let turn = Turn { root: dir.clone(), scope: scope.into(), n: 1 };
        let start = start_of(&turn).expect("the turn has its start");
        // From what the files are to the checkpoint: a.txt gets one line and loses two, the file that was taken away comes back (one line),
        // what the agent made goes (two lines), and what the turn did not touch is not in the list.
        let changed = preview_revert(&dir, &start.commit).unwrap();
        assert_eq!(changed, [("a.txt".to_string(), 1, 2), ("gone.txt".to_string(), 1, 0), ("new.txt".to_string(), 0, 2)]);
        assert_eq!(preview_words(&changed), "Undo 3 files (+2 -4)");
        // The same through the turn, which is how the window asks.
        assert_eq!(preview_turns(std::slice::from_ref(&turn)).unwrap(), changed);

        // Once the files are as the checkpoint has them there is nothing to put back. They are put so by hand: what `undo` does is for the tests of `checkpoint`, and it makes two
        // checkpoints of its own, which here are a start of git for each command that makes them.
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(dir.join("gone.txt"), "old\n").unwrap();
        std::fs::remove_file(dir.join("new.txt")).unwrap();
        assert!(preview_revert(&dir, &start.commit).unwrap().is_empty());
        assert_eq!(preview_words(&preview_turns(&[turn]).unwrap()), "Files already match this checkpoint");

        // A turn that is not there says so, in the words of `read`.
        let missing = Turn { root: dir.clone(), scope: scope.into(), n: 9 };
        assert_eq!(preview_turns(&[missing]), Err(GONE.to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The one test of `read_many` with a real repository: two turns, which is the least that a newer turn can change what an older one finds. What a newer turn did to a file
    /// (renamed it, made it again, a person changed it between) is tested with a stand-in for git, in `read_many_tests`: git is a start of a program for each command of a checkpoint,
    /// and a turn is two checkpoints, so that each turn that this test has costs seconds. That test and this say the same of what git tells.
    #[test]
    fn read_many_rolls_back_multiple_turns_without_false_positive_conflict_from_newer_turn() {
        let dir = std::env::temp_dir().join(format!("cursio-read-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        init_keeping_line_ends(&dir);

        let file = dir.join("app.rs");
        std::fs::write(&file, "v0\n").unwrap();
        let scope = "chat-multi";

        // Turn 1: v0 -> v1
        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(&file, "v1\n").unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

        // Turn 2: v1 -> v2
        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(&file, "v2\n").unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

        let t1 = Turn { root: dir.clone(), scope: scope.into(), n: 1 };
        let t2 = Turn { root: dir.clone(), scope: scope.into(), n: 2 };

        // Single-turn `read(&t1)` sees v2 on disk != v1 (t1.end), whereas `read_many(&[t1, t2])` accounts for t2 undoing v2 -> v1 first.
        let readings = read_many(&[t1.clone(), t2.clone()]);
        assert!(readings.left.is_empty(), "both turns were read: {:?}", readings.left);
        let readings = readings.read;
        assert_eq!(readings.len(), 2);
        assert!(readings[0].1.conflicts.is_empty(), "t2 has no conflicts: {:?}", readings[0].1.conflicts);
        assert!(readings[1].1.conflicts.is_empty(), "t1 must not false-conflict on t2's edit: {:?}", readings[1].1.conflicts);
        // Both turns put app.rs back, the newer one to v1 and the older one to v0, and neither takes anything away. (`undo` does not read these lists: it asks the checkpoints again, so that
        // putting both back is for the tests of `checkpoint`.)
        for (turn, reading) in &readings {
            assert_eq!((reading.put_back.as_slice(), reading.delete.as_slice()), (&["app.rs".to_string()][..], &[][..]), "turn {}: {reading:?}", turn.n);
        }
        assert_eq!((readings[0].0.n, readings[1].0.n), (2, 1), "the newest turn is first");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

// Undo All takes away a file that the agent made, by the checkpoints of the turn (b2161).
#[cfg(test)]
mod made_gone_tests;
#[cfg(test)]
mod read_many_asks_tests;
#[cfg(test)]
mod going_on_tests;
