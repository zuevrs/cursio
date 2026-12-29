//! Project context from task metadata alone. Never include a brief, answer or saved decision.
use super::book::Book;
use super::record::Operation;
use crate::assistant_hand::{observed_phase, standing};
use crate::assistants::id::ProjectId;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

const WEEK: u64 = 7 * 24 * 60 * 60;

#[derive(Debug, PartialEq, Eq)]
pub struct ProjectNotes {
    pub project: ProjectId,
    pub lines: Vec<String>,
}

fn title(raw: &str) -> String {
    let plain: String = crate::report::redact(raw).chars().map(|c| match c {
        '<' | '>' | '\u{2028}' | '\u{2029}' => ' ',
        c if c.is_control() || (crate::graphemes::is_unseen(c) && !crate::graphemes::is_joiner(c)) || crate::graphemes::is_tag(c) => ' ',
        c => c,
    }).collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&line, 120).to_owned()
}

/// Only annotate a visible local operation. Never use a shared Git directory
/// to grant visibility, collapse Projects or expose a private checkout path.
fn worktree_branch(task: &Operation) -> Option<String> {
    use crate::assistant_triggers::gate::Checkout;
    use crate::os_fs::canonical;
    if !task.host.is_empty() || !Path::new(&task.folder).is_absolute() { return None }
    let project = canonical(&task.folder).ok()?;
    if ProjectId::of("", &project) != task.project { return None }
    let source = Checkout::find(&project, &project)?;
    let Some(place) = &task.place else { return source.linked_branch() };
    if !Path::new(&place.path).is_absolute() || !Path::new(&place.cwd).is_absolute() { return None }
    let root = canonical(&place.path).ok()?;
    let cwd = canonical(&place.cwd).ok()?;
    let linked = Checkout::find(&cwd, &root)?;
    if linked.root != root || linked.common != source.common || linked.admin == source.admin { return None }
    linked.linked_branch().filter(|branch| *branch == place.branch)
}

/// Supply the reader's permitted Projects and account boundary, even for another assistant's work.
/// Times use the task ledger's seconds. Quote titles as data within each record.
pub fn build(book: &Book, now: u64, visible: impl Fn(&Operation) -> bool) -> Vec<ProjectNotes> {
    let mut groups = BTreeMap::new();
    for task in book.all() {
        if !visible(task) || task.replaced_by.is_some() { continue }
        let phase = observed_phase(task);
        let finished = phase.is_ended() || phase == super::phase::Phase::Interrupted;
        if finished && now.saturating_sub(task.changed) > WEEK { continue }
        groups.entry(&task.project).or_insert_with(Vec::new).push((finished, Reverse(task.changed), &task.id, task, phase));
    }
    let mut projects: Vec<_> = groups.into_iter().collect();
    projects.sort_by_key(|(id, rows)| (rows.iter().map(|row| row.1).min(), *id));
    projects.into_iter().take(4).map(|(project, mut rows)| {
        rows.sort_by_key(|row| (row.0, row.1, row.2));
        let mut active = 0;
        let lines = rows.into_iter().filter(|row| {
            if row.0 { return true }
            active += 1;
            active <= 6
        }).take(12).map(|(_, _, _, task, phase)| {
            let quoted = serde_json::Value::String(title(&task.title));
            let branch = worktree_branch(task).map(|name| format!(" worktree={}", serde_json::Value::String(title(&name))))
                .unwrap_or_default();
            format!("{} {} {} {}{branch} title={quoted}", task.changed, task.owner, task.id.as_str(), standing(phase, task.outcome))
        }).collect();
        ProjectNotes { project: project.clone(), lines }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{fixtures::*, phase::{Outcome, Phase}};

    #[test]
    fn only_a_registered_worktree_in_the_visible_project_contributes_a_branch() {
        use crate::atomic_file::{write, PRIVATE};
        let root = crate::testkit::scratch::fresh("notes-linked");
        let project = root.join("main");
        let admin = project.join(".git/worktrees/review");
        let tree = root.join("tree");
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::create_dir_all(tree.join("src")).unwrap();
        write(&tree.join(".git"), b"gitdir: ../main/.git/worktrees/review\n", PRIVATE).unwrap();
        write(&admin.join("gitdir"), b"../../../../tree/.git\n", PRIVATE).unwrap();
        write(&admin.join("commondir"), b"../..\n", PRIVATE).unwrap();
        write(&admin.join("HEAD"), b"ref: refs/heads/task/review\n", PRIVATE).unwrap();
        let mut book = empty_book();
        claimed(&mut book, "root", "run");
        let task = &mut book.operations[0];
        task.folder = project.display().to_string();
        task.project = ProjectId::of("", &crate::os_fs::canonical(&project).unwrap());
        task.place = Some(super::super::record::Place {
            name: "review".into(), path: tree.display().to_string(), cwd: tree.join("src").display().to_string(),
            branch: "task/review".into(), from: "main".into(), commit: "a".repeat(40),
        });
        let notes = build(&book, 20, |_| true);
        assert!(notes[0].lines[0].contains("task/review"));
        assert!(!notes[0].lines[0].contains(&tree.display().to_string()));
        assert!(build(&book, 20, |_| false).is_empty());
        write(&admin.join("gitdir"), b"../../../../other/.git", PRIVATE).unwrap();
        assert!(!build(&book, 20, |_| true)[0].lines[0].contains("task/review"));
    }

    #[test]
    fn old_open_work_and_week_boundary_survive_but_other_accounts_do_not() {
        let mut book = empty_book();
        claimed(&mut book, "first", "run");
        let mut task = book.operations[0].clone();
        task.id = super::super::id::OperationId::fresh(|_| false).unwrap();
        task.owner = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
        task.phase = Phase::Ended;
        task.outcome = Some(Outcome::Done);
        task.changed = 40;
        task.title = "<bad>\n\u{1b}a\u{2028}\"quoted\"".into();
        book.operations.push(task);
        let notes = build(&book, WEEK + 40, |_| true);
        let lines = &notes[0].lines;
        assert_eq!(lines.len(), 2);
        assert!(lines[1].contains(book.operations[1].owner.as_str()));
        assert!(!lines[1].contains(['<', '>']) && !lines[1].chars().any(char::is_control));
        assert_eq!(build(&book, WEEK + 41, |_| true)[0].lines.len(), 1);
        assert!(build(&book, 40, |_| false).is_empty());
        // `graphemes::head` bounds by Unicode scalar count without splitting clusters (60 × 2 chars = 120).
        assert_eq!(title(&"e\u{301}".repeat(121)), "e\u{301}".repeat(60));
    }

    #[test]
    fn newest_projects_and_open_work_first_regardless_of_storage_order() {
        let mut book = empty_book();
        claimed(&mut book, "root", "run");
        let mut row = book.operations.pop().unwrap();
        for n in 0..5 {
            row.project = ProjectId::of("", Path::new(&format!("p{n}")));
            for i in 0..21 {
                row.id = super::super::id::OperationId::fresh(|_| false).unwrap();
                row.changed = n * 100 + i;
                row.phase = if i < 10 { Phase::Running } else { Phase::Ended };
                book.operations.push(row.clone());
            }
        }
        let notes = build(&book, 500, |_| true);
        assert_eq!(notes.len(), 4);
        assert_eq!(notes[0].project, row.project);
        assert!(notes.iter().all(|p| p.lines.len() == 12));
        assert!(notes[0].lines[0].starts_with("409 "));
        assert!(notes[0].lines[6].starts_with("420 "));
        book.operations.reverse();
        assert_eq!(notes, build(&book, 500, |_| true));
    }
}
