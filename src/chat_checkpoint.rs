//! The checkpoints of a chat's turns as the window deals with them: which turn is the last that can be taken back, what taking a
//! turn back would do, and the words for what it did. How the checkpoints are made at a turn is `acp::engine::keep`, what they are is
//! `checkpoint`. There is no window here, so that what is read, said and asked of git can be tested without one.

use crate::chat::Item;
use crate::checkpoint::{self, Checkpoint, Report, Why};
use std::path::PathBuf;

/// How many paths a list names before it says how many more there are.
pub const MOST_PATHS: usize = 8;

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
        return Err("The checkpoint of this turn is gone: it was cleared away, or the project's git was changed.".to_string());
    };
    let plan = checkpoint::undo_plan(&turn.root, &start, &end, &[]).map_err(|error| error.to_string())?;
    Ok(Reading::of(start, end, &plan))
}

/// Reads a chronological sequence of turns (`turns`) for rollback from newest to oldest, accounting for
/// intermediate changes made by newer turns in the sequence so that files modified by turn `k + 1` do not
/// appear as false-positive conflicts on turn `k`.
pub fn read_many(turns: &[Turn]) -> Vec<(Turn, Reading)> {
    let mut out = Vec::new();
    let mut after_newer: std::collections::HashMap<(PathBuf, String), Checkpoint> = std::collections::HashMap::new();
    for turn in turns.iter().rev() {
        let Ok(mut reading) = read(turn) else {
            continue;
        };
        if !after_newer.is_empty()
            && let Ok(turn_changes) = checkpoint::turn_diff(&turn.root, &reading.start.tree, &reading.end.tree)
        {
            for change in turn_changes {
                let path = change.path;
                let Some(newer_start) = after_newer.get(&(turn.root.clone(), path.clone())) else {
                    continue;
                };
                let changed_between = checkpoint::turn_diff(&turn.root, &reading.end.tree, &newer_start.tree)
                    .map(|diff| diff.iter().any(|c| c.path == path || c.from.as_deref() == Some(path.as_str())))
                    .unwrap_or(true);
                if changed_between {
                    reading.put_back.retain(|p| p != &path);
                    reading.delete.retain(|p| p != &path);
                    if !reading.conflicts.contains(&path) {
                        reading.conflicts.push(path);
                    }
                } else {
                    reading.conflicts.retain(|p| p != &path);
                    if change.kind == checkpoint::ChangeKind::Added {
                        if !reading.delete.contains(&path) {
                            reading.delete.push(path);
                        }
                    } else if !reading.put_back.contains(&path) {
                        reading.put_back.push(path);
                    }
                }
            }
        }
        for path in reading.put_back.iter().chain(reading.delete.iter()) {
            after_newer.insert((turn.root.clone(), path.clone()), reading.start.clone());
        }
        out.push((turn.clone(), reading));
    }
    out
}

/// Takes the turn back; the files that are `overwrite` are put back even though they were changed since. This asks git and writes the
/// files, and is not for the thread of a window.
pub fn undo(root: &std::path::Path, start: &Checkpoint, end: &Checkpoint, overwrite: &[String]) -> Result<Report, String> {
    checkpoint::undo(root, start, end, overwrite).map_err(|error| error.to_string())
}

/// What an undo did, in a line: "Put back 3 files, kept 1 you changed". `again`: the undo was the taking back of an undo, so what it did
/// was to bring the changes of the turn back.
pub fn done_words(report: &Report, again: bool) -> String {
    let put = report.restored.len() + report.deleted.len();
    let kept = report.conflicts().len();
    let left = report.skipped.iter().filter(|one| !matches!(one.why, Why::Changed | Why::AlreadyBack)).count();
    let verb = if again { "Brought back" } else { "Put back" };
    let mut said = if put == 0 { format!("Nothing {}", if again { "brought back" } else { "put back" }) } else { format!("{verb} {put} {}", files(put)) };
    if kept > 0 {
        said.push_str(&format!(", kept {kept} you changed"));
    }
    if left > 0 {
        said.push_str(&format!(", left {left} that could not be put back"));
    }
    said
}

/// The way back from an undo: the checkpoints around it, when it wrote anything and both could be made.
pub fn way_back(report: &Report) -> Option<Box<(Checkpoint, Checkpoint)>> {
    Some(Box::new((report.before.clone()?, report.after.clone()?)))
}

/// "file" or "files", for `count` of them.
pub fn files(count: usize) -> &'static str {
    if count == 1 { "file" } else { "files" }
}

/// The paths a list names, and how many more there are than it names.
pub fn shown(paths: &[String]) -> (&[String], usize) {
    let named = paths.len().min(MOST_PATHS);
    (&paths[..named], paths.len() - named)
}

/// The limits of the checkpoints as plain values: how many files, how much in all, and how large a file may be.
pub fn limit_words(limits: &checkpoint::Limits) -> (String, String, String) {
    (format!("{} files", grouped(limits.max_files as u64)), format!("{} MiB", grouped(limits.max_bytes >> 20)), format!("{} MiB", grouped(limits.max_file >> 20)))
}

/// A number with its thousands told apart by commas: 50,000.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// What a turn that was kept says of itself under its end: "Checkpoint kept · 3 files changed".
pub fn row_words(changed: usize) -> String {
    match changed {
        0 => "Checkpoint kept \u{b7} no files changed".to_string(),
        count => format!("Checkpoint kept \u{b7} {count} {} changed", files(count)),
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
        let said = Item::Undone { turn: 2, again: false, words: "Put back 3 files".into(), root: "/p".into(), around: None };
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
    fn what_an_undo_did_is_said_in_a_line() {
        let report = |restored: &[&str], deleted: &[&str], skipped: Vec<Skipped>| Report {
            restored: restored.iter().map(|path| path.to_string()).collect(),
            deleted: deleted.iter().map(|path| path.to_string()).collect(),
            skipped,
            ..Report::default()
        };
        let changed = |path: &str| Skipped { path: path.into(), why: Why::Changed };
        assert_eq!(done_words(&report(&["a", "b"], &["c"], vec![changed("d")]), false), "Put back 3 files, kept 1 you changed");
        assert_eq!(done_words(&report(&["a"], &[], vec![]), false), "Put back 1 file");
        assert_eq!(done_words(&report(&[], &[], vec![changed("a"), changed("b")]), false), "Nothing put back, kept 2 you changed");
        assert_eq!(done_words(&report(&["a", "b"], &[], vec![]), true), "Brought back 2 files");
        let failed = Skipped { path: "x".into(), why: Why::Failed("no".into()) };
        assert_eq!(done_words(&report(&["a"], &[], vec![failed, Skipped { path: "y".into(), why: Why::AlreadyBack }]), false), "Put back 1 file, left 1 that could not be put back");
    }

    #[test]
    fn a_list_names_at_most_eight_paths_and_counts_the_rest() {
        let paths: Vec<String> = (0..11).map(|n| format!("f{n}")).collect();
        let (named, more) = shown(&paths);
        assert_eq!((named.len(), more), (8, 3));
        assert_eq!(shown(&paths[..8]).1, 0);
        assert_eq!(shown(&[]).0.len(), 0);
    }

    #[test]
    fn the_way_back_needs_both_checkpoints_that_an_undo_made() {
        let both = Report { before: Some(checkpoint(1)), after: Some(checkpoint(2)), ..Report::default() };
        assert_eq!(way_back(&both).map(|pair| (pair.0.n, pair.1.n)), Some((1, 2)));
        assert!(way_back(&Report { before: Some(checkpoint(1)), ..Report::default() }).is_none());
        assert!(way_back(&Report::default()).is_none());
    }

    #[test]
    fn the_limits_are_said_as_values_with_their_thousands_told_apart() {
        let (files, size, one) = limit_words(&checkpoint::Limits::default());
        assert_eq!((files.as_str(), size.as_str(), one.as_str()), ("50,000 files", "2,048 MiB", "50 MiB"));
        let small = checkpoint::Limits { max_files: 999, max_bytes: 64 << 20, ..checkpoint::Limits::default() };
        assert_eq!((limit_words(&small).0.as_str(), limit_words(&small).1.as_str()), ("999 files", "64 MiB"));
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(grouped(0), "0");
    }

    #[test]
    fn the_row_under_a_turn_says_how_many_files_it_changed() {
        assert_eq!(row_words(3), "Checkpoint kept \u{b7} 3 files changed");
        assert_eq!(row_words(1), "Checkpoint kept \u{b7} 1 file changed");
        assert_eq!(row_words(0), "Checkpoint kept \u{b7} no files changed");
    }

    #[test]
    fn read_many_rolls_back_multiple_turns_without_false_positive_conflict_from_newer_turn() {
        let dir = std::env::temp_dir().join(format!("cursio-read-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let status = std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap();
        assert!(status.success());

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
}
