//! The checkpoints of a chat's turns as the window deals with them: which turn is the last that can be taken back, what taking a
//! turn back would do, and the words for what it did. How the checkpoints are made at a turn is `acp::engine::keep`, what they are is
//! `checkpoint`. There is no window here, so that what is read, said and asked of git can be tested without one.

use crate::chat::Item;
use crate::checkpoint::{self, Checkpoint, Report, Why};
use std::path::{Path, PathBuf};

mod turn_files;
pub use turn_files::changed_files;

/// What is said of a turn whose checkpoints are not there any more.
const GONE: &str = tr_const!("The checkpoint of this turn is gone: it was cleared away, or the project's git was changed.");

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
}

impl Reading {
    fn of(start: Checkpoint, end: Checkpoint, plan: &Report) -> Reading {
        let left = plan.skipped.iter().filter(|one| !matches!(one.why, Why::Changed | Why::AlreadyBack)).count();
        Reading { start, end, put_back: plan.restored.clone(), delete: plan.deleted.clone(), conflicts: plan.conflicts(), left }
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

/// Reads a chronological sequence of turns (`turns`) for rollback from newest to oldest, accounting for
/// intermediate changes made by newer turns in the sequence so that files modified by turn `k + 1` do not
/// appear as false-positive conflicts on turn `k`.
pub fn read_many(turns: &[Turn]) -> Vec<(Turn, Reading)> {
    read_many_with(turns, read, |root, a, b| checkpoint::turn_diff(root, a, b).ok())
}

/// `read_many` with what it asks of git given: what a turn reads as (`read_one`), and what differs between two checkpoints (`diff`, None where git cannot say).
fn read_many_with(
    turns: &[Turn],
    read_one: impl Fn(&Turn) -> Result<Reading, String>,
    mut diff: impl FnMut(&Path, &str, &str) -> Option<Vec<checkpoint::FileChange>>,
) -> Vec<(Turn, Reading)> {
    let mut out = Vec::new();
    let mut after_newer: std::collections::HashMap<(PathBuf, String), Checkpoint> = std::collections::HashMap::new();
    let mut newer_conflicts: std::collections::HashSet<(PathBuf, String)> = std::collections::HashSet::new();
    for turn in turns.iter().rev() {
        let Ok(mut reading) = read_one(turn) else {
            continue;
        };
        // What differs between the end of this turn and the start of a newer one, which git is asked once for each such start and not once for each file that both turns changed:
        // the paths that differ, and none where git cannot say.
        let mut between: std::collections::HashMap<String, Option<std::collections::HashSet<String>>> = std::collections::HashMap::new();
        if !after_newer.is_empty()
            && let Some(turn_changes) = diff(&turn.root, &reading.start.tree, &reading.end.tree)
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
        out.push((turn.clone(), reading));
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

/// What an undo of a turn did, as the line of the conversation says it: "3 files restored". The files that the turn made and that were
/// taken away are restored to what they were (to not being there). What was changed since is kept, and said so, and so is what could not be
/// put back. An undo is not taken back from the conversation: this is the end of it.
pub fn restored_words(report: &Report) -> String {
    let put = report.restored.len() + report.deleted.len();
    let kept = report.conflicts().len();
    let left = report.skipped.iter().filter(|one| !matches!(one.why, Why::Changed | Why::AlreadyBack)).count();
    let mut said = if put == 0 { tr!("Nothing restored").to_string() } else { tr_n!(put, "{shown} file restored", "{shown} files restored", shown = crate::diff::thousands(put)) };
    if kept > 0 {
        said.push_str(", ");
        said.push_str(&tr_n!(kept, "{shown} you changed was kept", "{shown} you changed were kept", shown = crate::diff::thousands(kept)));
    }
    if left > 0 {
        said.push_str(", ");
        said.push_str(&tr_f!("{shown} could not be put back", shown = crate::diff::thousands(left)));
    }
    said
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
        (0, _) => tr_f!("{who} since this turn: there is nothing else to put back", who = who),
        (_, 1) => tr_f!("{who} since this turn, so it stays as it is", who = who),
        _ => tr_f!("{who} since this turn, so they stay as they are", who = who),
    }
}

/// The limits of the checkpoints as plain values: how many files, how much in all, and how large a file may be.
pub fn limit_words(limits: &checkpoint::Limits) -> (String, String, String) {
    use crate::diff::thousands;
    (tr_f!("{} files", thousands(limits.max_files)), tr_f!("{} MiB", thousands((limits.max_bytes >> 20) as usize)), tr_f!("{} MiB", thousands((limits.max_file >> 20) as usize)))
}

/// What a turn that was kept says of itself under its end: "3 files changed". A turn that changed none says nothing.
pub fn row_words(changed: usize) -> String {
    match changed {
        0 => String::new(),
        count => tr_n!(count, "{shown} file changed", "{shown} files changed", shown = crate::diff::thousands(count)),
    }
}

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
    fn the_limits_are_said_as_values_with_their_thousands_told_apart() {
        let (files, size, one) = limit_words(&checkpoint::Limits::default());
        assert_eq!((files.as_str(), size.as_str(), one.as_str()), ("50,000 files", "2,048 MiB", "50 MiB"));
        let small = checkpoint::Limits { max_files: 999, max_bytes: 64 << 20, ..checkpoint::Limits::default() };
        assert_eq!((limit_words(&small).0.as_str(), limit_words(&small).1.as_str()), ("999 files", "64 MiB"));
        // b340: these two pinned `grouped`, a copy of `diff::thousands` that this file had; they pin the place a person reads, the Settings line of the limits.
        let none = checkpoint::Limits { max_files: 0, ..checkpoint::Limits::default() };
        let many = checkpoint::Limits { max_files: 1_234_567, max_bytes: 3_000_000 << 20, ..checkpoint::Limits::default() };
        assert_eq!(limit_words(&none).0, "0 files");
        assert_eq!((limit_words(&many).0.as_str(), limit_words(&many).1.as_str()), ("1,234,567 files", "3,000,000 MiB"));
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
        assert_eq!(restored_words(&report(&["a"], &[], vec![failed])), "1 file restored, 1 could not be put back");
    }

    #[test]
    fn files_changed_since_are_said_in_words_with_the_names_of_one_and_the_count_of_many() {
        let one = ["src/main.rs".to_string()];
        assert_eq!(changed_since_words(&one, 2), "main.rs changed since this turn, so it stays as it is");
        assert_eq!(changed_since_words(&one, 0), "main.rs changed since this turn: there is nothing else to put back");
        let many = ["a".to_string(), "b/c".to_string(), "d".to_string()];
        assert_eq!(changed_since_words(&many, 1), "3 files changed since this turn, so they stay as they are");
        assert_eq!(changed_since_words(&many, 0), "3 files changed since this turn: there is nothing else to put back");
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
                format!("{said} files changed since this turn: there is nothing else to put back"),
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
            assert_eq!(restored_words(&failed), format!("Nothing restored, {said} could not be put back"), "what an undo could not do");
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

        checkpoint::on_turn_start(scope, &dir).unwrap();
        // The turn: one line of a.txt becomes two, a file is made and a file is taken away.
        std::fs::write(dir.join("a.txt"), "one\nTWO\nTWO-B\nthree\n").unwrap();
        std::fs::write(dir.join("new.txt"), "x\ny\n").unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();

        let turn = Turn { root: dir.clone(), scope: scope.into(), n: 1 };
        let start = start_of(&turn).expect("the turn has its start");
        // From what the files are to the checkpoint: a.txt gets one line and loses two, the file that was taken away comes back (one line),
        // what the agent made goes (two lines), and what the turn did not touch is not in the list.
        let changed = preview_revert(&dir, &start.commit).unwrap();
        assert_eq!(changed, [("a.txt".to_string(), 1, 2), ("gone.txt".to_string(), 1, 0), ("new.txt".to_string(), 0, 2)]);
        assert_eq!(preview_words(&changed), "Undo 3 files (+2 -4)");
        // The same through the turn, which is how the window asks.
        assert_eq!(preview_turns(std::slice::from_ref(&turn)).unwrap(), changed);

        // Once the files are as the checkpoint has them there is nothing to put back.
        let end = checkpoint::turns(&dir, scope).unwrap().remove(0).end.expect("the turn has its end");
        undo(&dir, &start, &end, &[]).unwrap();
        assert!(preview_revert(&dir, &start.commit).unwrap().is_empty());
        assert_eq!(preview_words(&preview_turns(&[turn]).unwrap()), "Files already match this checkpoint");

        // A turn that is not there says so, in the words of `read`.
        let missing = Turn { root: dir.clone(), scope: scope.into(), n: 9 };
        assert_eq!(preview_turns(&[missing]), Err(GONE.to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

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
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(&file, "v1\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();

        // Turn 2: v1 -> v2
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(&file, "v2\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();

        let t1 = Turn { root: dir.clone(), scope: scope.into(), n: 1 };
        let t2 = Turn { root: dir.clone(), scope: scope.into(), n: 2 };

        // Single-turn `read(&t1)` sees v2 on disk != v1 (t1.end), whereas `read_many(&[t1, t2])` accounts for t2 undoing v2 -> v1 first.
        let readings = read_many(&[t1.clone(), t2.clone()]);
        assert_eq!(readings.len(), 2);
        assert!(readings[0].1.conflicts.is_empty(), "t2 has no conflicts: {:?}", readings[0].1.conflicts);
        assert!(readings[1].1.conflicts.is_empty(), "t1 must not false-conflict on t2's edit: {:?}", readings[1].1.conflicts);

        for (turn, reading) in &readings {
            undo(&turn.root, &reading.start, &reading.end, &[]).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "v0\n");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_many_handles_renames_and_conflicts_across_turns_without_false_conflict_or_lost_conflict() {
        let dir = std::env::temp_dir().join(format!("cursio-read-many-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        init_keeping_line_ends(&dir);

        let scope = "chat-multi-rename";
        std::fs::write(dir.join("a.rs"), "line1\nline2\nline3\n").unwrap();
        std::fs::write(dir.join("stay.rs"), "s0\n").unwrap();

        // Turn 1: renames a.rs -> b.rs, and edits stay.rs s0 -> s1.
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::remove_file(dir.join("a.rs")).unwrap();
        std::fs::write(dir.join("b.rs"), "line1\nline2\nline3\n").unwrap();
        std::fs::write(dir.join("stay.rs"), "s1\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();

        // Turn 2: edits b.rs and edits stay.rs s1 -> s2.
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(dir.join("b.rs"), "line1\nline2\nline3\nline4\n").unwrap();
        std::fs::write(dir.join("stay.rs"), "s2\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();

        let t1 = Turn { root: dir.clone(), scope: scope.into(), n: 1 };
        let t2 = Turn { root: dir.clone(), scope: scope.into(), n: 2 };

        // 1. With no hand edit after Turn 2, rolling back [t1, t2] has no conflicts on either b.rs or stay.rs,
        //    and t1's reading records b.rs in `delete` (since t1 created b.rs via rename) and a.rs in `put_back`.
        let clean = read_many(&[t1.clone(), t2.clone()]);
        assert_eq!(clean.len(), 2);
        assert!(clean[0].1.conflicts.is_empty(), "t2 has no conflicts: {:?}", clean[0].1.conflicts);
        assert!(clean[1].1.conflicts.is_empty(), "t1 must not false-conflict on b.rs renamed in t1 and edited in t2: {:?}", clean[1].1.conflicts);
        assert!(clean[1].1.delete.contains(&"b.rs".to_string()), "b.rs (created by rename in t1) belongs in t1.delete, not put_back: {:?}", clean[1].1);
        assert!(!clean[1].1.put_back.contains(&"b.rs".to_string()), "b.rs must not be in t1.put_back: {:?}", clean[1].1);
        assert!(clean[1].1.put_back.contains(&"a.rs".to_string()), "a.rs (renamed from in t1) belongs in t1.put_back: {:?}", clean[1].1);

        // 2. If the person edits stay.rs after Turn 2 (so Turn 2 has a conflict on stay.rs and will NOT roll it back),
        //    OR if Turn 3 touched stay.rs after a hand edit between Turn 1 and Turn 2, Turn 1 keeps stay.rs in its conflicts.
        std::fs::write(dir.join("stay.rs"), "s3-by-hand\n").unwrap();
        let with_conflict = read_many(&[t1.clone(), t2.clone()]);
        assert_eq!(with_conflict[0].1.conflicts, ["stay.rs"], "t2 conflicts on stay.rs");
        assert_eq!(with_conflict[1].1.conflicts, ["stay.rs"], "t1 also conflicts on stay.rs because t2 did not roll it back");

        for (turn, reading) in &with_conflict {
            undo(&turn.root, &reading.start, &reading.end, &[]).unwrap();
        }
        assert_eq!(std::fs::read_to_string(dir.join("a.rs")).unwrap(), "line1\nline2\nline3\n", "a.rs was restored across the rename");
        assert!(!dir.join("b.rs").exists(), "b.rs was removed");
        assert_eq!(std::fs::read_to_string(dir.join("stay.rs")).unwrap(), "s3-by-hand\n", "person's edit in stay.rs was preserved");

        // 3. Reverse rename direction: Turn 3 creates x.rs, Turn 4 renames x.rs -> y.rs.
        //    Between Turn 3 and Turn 4, the person edited x.rs by hand!
        //    Rolling back [t3, t4] must detect that x.rs changed between t3.end and t4.start and flag x.rs as a conflict on t3.
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(dir.join("x.rs"), "one\ntwo\nthree\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();
        std::fs::write(dir.join("x.rs"), "one\ntwo\nthree\nhand-between\n").unwrap();
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::remove_file(dir.join("x.rs")).unwrap();
        std::fs::write(dir.join("y.rs"), "one\ntwo\nthree\nhand-between\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();
        let t3 = Turn { root: dir.clone(), scope: scope.into(), n: 3 };
        let t4 = Turn { root: dir.clone(), scope: scope.into(), n: 4 };
        let mid_conflict = read_many(&[t3, t4]);
        assert!(mid_conflict[0].1.conflicts.is_empty(), "t4 itself has no post-t4 conflict");
        assert_eq!(mid_conflict[1].1.conflicts, ["x.rs"], "t3 conflicts on x.rs because person edited x.rs before t4 renamed it");

        // 4. What if Turn 5 renames p.rs -> q.rs, and Turn 6 creates a new file p.rs (or edits p.rs)?
        //    Then p.rs is in `t5`'s `change.from` (not `change.path`!), and on disk p.rs has Turn 6's content (not t5.end where p.rs was absent).
        std::fs::write(dir.join("p.rs"), "p-one\np-two\np-three\n").unwrap();
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::remove_file(dir.join("p.rs")).unwrap();
        std::fs::write(dir.join("q.rs"), "p-one\np-two\np-three\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();
        checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(dir.join("p.rs"), "p-reborn-in-t6\n").unwrap();
        checkpoint::on_turn_end(scope, &dir).unwrap();
        let t5 = Turn { root: dir.clone(), scope: scope.into(), n: 5 };
        let t6 = Turn { root: dir.clone(), scope: scope.into(), n: 6 };
        let from_touched = read_many(&[t5, t6]);
        assert!(from_touched[0].1.conflicts.is_empty(), "t6 has no conflicts: {:?}", from_touched[0].1.conflicts);
        assert!(from_touched[1].1.conflicts.is_empty(), "t5 must not false-conflict on p.rs (its rename source) recreated by t6: {:?}", from_touched[1].1.conflicts);
        assert!(from_touched[1].1.put_back.contains(&"p.rs".to_string()), "p.rs belongs in t5.put_back: {:?}", from_touched[1].1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

// Undo All takes away a file that the agent made, by the checkpoints of the turn (b2161).
#[cfg(test)]
mod made_gone_tests;
#[cfg(test)]
mod read_many_asks_tests;
