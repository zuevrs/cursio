//! What the sheet `Clean up branches` says, as plain functions: which rows, which ticks, what the button reads, and the second question.

use super::*;
use crate::gitops::branches::{Candidate, Cleanup, Kept, LeftAlone, Why};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn branch(name: &str, gone: bool, merged: bool, days: i64) -> Candidate {
    Candidate {
        name: name.to_string(),
        oid: format!("{:040}", name.len()),
        subject: format!("work on {name}"),
        time: if days < 0 { 0 } else { NOW - days * DAY },
        merged,
        gone,
        upstream: gone.then(|| format!("origin/{name}")),
    }
}

/// Two gone branches (one of them is in main, too) and two that are only merged.
fn found() -> Cleanup {
    Cleanup {
        default: Some("main".to_string()),
        candidates: vec![
            branch("squashed-a", true, false, 3),
            branch("squashed-b", true, true, 20),
            branch("old-feature", false, true, 90),
            branch("fresh", false, true, -1),
        ],
        left_alone: vec![LeftAlone { name: "main".to_string(), why: Why::Default, path: None }],
    }
}

fn ticks(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn the_gone_branches_are_ticked_at_the_start_and_the_merged_ones_are_not() {
    assert_eq!(start_ticks(&found()), ticks(&["squashed-a", "squashed-b"]));
    assert!(start_ticks(&Cleanup::default()).is_empty());
}

#[test]
fn the_rows_are_in_two_sections_the_gone_ones_first_with_their_ticks_and_ages() {
    let found = found();
    let shown = view(Some(&Ok(found.clone())), &start_ticks(&found), Stage::Pick, "cursio", NOW);
    assert_eq!(shown.title, "Clean up branches");
    assert_eq!(shown.sections.len(), 2);
    let (gone, merged) = (&shown.sections[0], &shown.sections[1]);
    assert_eq!((gone.title.as_str(), merged.title.as_str()), ("Upstream gone", "Merged into main"));
    assert_eq!(gone.rows.iter().map(|row| (row.name.as_str(), row.ticked)).collect::<Vec<_>>(), [("squashed-a", true), ("squashed-b", true)]);
    assert_eq!(merged.rows.iter().map(|row| (row.name.as_str(), row.ticked)).collect::<Vec<_>>(), [("old-feature", false), ("fresh", false)]);
    assert_eq!(gone.rows[0].age.as_deref(), Some("3d"));
    assert_eq!(merged.rows[0].age.as_deref(), Some("3mo"), "90 days");
    assert_eq!(merged.rows[1].age, None, "git did not say when");
    assert_eq!(gone.rows[0].subject, "work on squashed-a");
    assert!(shown.lines[0].starts_with("Branches of cursio that are merged into main, or that lost their upstream"), "{:?}", shown.lines);
    assert_eq!(shown.left_alone.as_deref(), Some("left alone: main (the default branch)"));
}

#[test]
fn the_button_says_how_many_are_ticked_and_does_nothing_for_none() {
    let found = found();
    let say = |names: &[&str], stage| {
        let shown = view(Some(&Ok(found.clone())), &ticks(names), stage, "p", NOW);
        (shown.button, shown.ready, shown.ticked)
    };
    assert_eq!(say(&["fresh"], Stage::Pick), ("Delete 1 branch".to_string(), true, 1));
    assert_eq!(say(&["fresh", "old-feature", "squashed-a"], Stage::Pick), ("Delete 3 branches".to_string(), true, 3));
    assert_eq!(say(&[], Stage::Pick), ("Delete".to_string(), false, 0));
    assert_eq!(say(&["fresh"], Stage::Working), ("Deleting\u{2026}".to_string(), false, 1), "it works once");
    // A tick of a branch that is not on the list any more is not counted.
    assert_eq!(say(&["gone-from-the-list"], Stage::Pick), ("Delete".to_string(), false, 0));
}

#[test]
fn only_a_ticked_branch_that_git_does_not_see_as_merged_needs_the_second_question() {
    let found = found();
    let names = |ticked: &[&str]| unmerged_ticks(&found, &ticks(ticked)).iter().map(|branch| branch.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&["squashed-a"]), ["squashed-a"], "gone, and its commits are not in main");
    assert!(names(&["squashed-b"]).is_empty(), "gone, and merged into main as well: git deletes it by itself");
    assert!(names(&["old-feature", "fresh"]).is_empty());
    assert!(names(&[]).is_empty());
    assert_eq!(names(&["squashed-a", "squashed-b", "fresh"]), ["squashed-a"]);
}

#[test]
fn the_second_question_names_the_branches_in_plain_words_and_its_button_says_anyway() {
    let mut found = found();
    for name in ["u2", "u3", "u4", "u5"] {
        found.candidates.push(branch(name, true, false, 1));
    }
    let all = ticks(&["squashed-a", "squashed-b", "u2", "u3", "u4", "u5"]);
    let shown = view(Some(&Ok(found.clone())), &all, Stage::Sure, "p", NOW);
    assert_eq!(shown.title, "Delete branches that are not merged?");
    assert!(shown.sections.is_empty(), "the list is not shown behind the question");
    assert_eq!(shown.lines[0], "5 of the 6 branches you ticked are not in main as git sees it: squashed-a, u2, u3 and 2 more.");
    assert!(shown.lines[1].contains("squash-merged") && shown.lines[1].contains("never merged"));
    assert!(shown.lines[2].contains("7 days") && shown.lines[2].contains("Undo"));
    assert_eq!((shown.button.as_str(), shown.anyway, shown.back, shown.ready), ("Delete 6 branches anyway", true, "Back", true));
    // One of one: the singular, and not "1 of the 1".
    let one = view(Some(&Ok(found.clone())), &ticks(&["squashed-a"]), Stage::Sure, "p", NOW);
    assert_eq!(one.lines[0], "The branch you ticked is not in main as git sees it: squashed-a.");
    assert!(one.lines[1].starts_with("Its upstream is gone."), "{:?}", one.lines);
    assert_eq!(one.lines[2], "The tip is kept for 7 days: Undo brings the branch back.");
    assert_eq!(one.button, "Delete 1 branch anyway");
    // All of several: none of them is in main, and not "2 of the 2".
    let both = view(Some(&Ok(found.clone())), &ticks(&["squashed-a", "u2"]), Stage::Sure, "p", NOW);
    assert_eq!(both.lines[0], "None of the 2 branches you ticked is in main as git sees it: squashed-a, u2.");
    assert!(both.lines[1].starts_with("Their upstream is gone."), "{:?}", both.lines);
    assert_eq!(both.lines[2], "Each tip is kept for 7 days: Undo brings the branches back.");
    // One that is not merged among others that are: the count of the ones that are not.
    let some = view(Some(&Ok(found.clone())), &ticks(&["squashed-a", "squashed-b"]), Stage::Sure, "p", NOW);
    assert_eq!(some.lines[0], "1 of the 2 branches you ticked is not in main as git sees it: squashed-a.");
    assert!(some.lines[1].starts_with("Its upstream is gone."), "{:?}", some.lines);
    // A project that has no default branch says "any branch".
    found.default = None;
    let none = view(Some(&Ok(found)), &ticks(&["squashed-a"]), Stage::Sure, "p", NOW);
    assert!(none.lines[0].contains("not in any branch as git sees it"), "{:?}", none.lines);
}

#[test]
fn the_sheet_says_that_it_looks_and_that_it_could_not_and_that_there_is_nothing() {
    let looking = view(None, &BTreeSet::new(), Stage::Pick, "p", NOW);
    assert_eq!((looking.lines.as_slice(), looking.ready), (&["Looking at the branches\u{2026}".to_string()][..], false));
    let failed = view(Some(&Err("this folder is not a git repository".to_string())), &BTreeSet::new(), Stage::Pick, "p", NOW);
    assert_eq!(failed.lines, ["The branches could not be read: this folder is not a git repository"]);
    assert!(!failed.ready);
    let empty = Cleanup { default: Some("main".to_string()), candidates: Vec::new(), left_alone: found().left_alone };
    let nothing = view(Some(&Ok(empty.clone())), &BTreeSet::new(), Stage::Pick, "cursio", NOW);
    assert_eq!(nothing.lines, ["Nothing to clean up: no branch of cursio is merged into main or has lost its upstream."]);
    assert_eq!(nothing.left_alone.as_deref(), Some("left alone: main (the default branch)"), "and what is left alone is still said");
    assert!(nothing.sections.is_empty() && !nothing.ready);
    let no_default = view(Some(&Ok(Cleanup { default: None, ..empty })), &BTreeSet::new(), Stage::Pick, "cursio", NOW);
    assert!(no_default.lines[0].contains("there is no main or master to be merged into"), "{:?}", no_default.lines);
}

#[test]
fn a_project_with_no_default_branch_lists_only_the_gone_ones_and_says_why() {
    let found = Cleanup { default: None, candidates: vec![branch("squashed", true, false, 2)], left_alone: Vec::new() };
    let shown = view(Some(&Ok(found.clone())), &start_ticks(&found), Stage::Pick, "p", NOW);
    assert!(shown.lines[0].contains("There is no main or master"), "{:?}", shown.lines);
    assert_eq!(shown.sections.len(), 1);
    assert_eq!(shown.left_alone, None);
}

fn kept(name: &str, because: Because, said: &str) -> Kept {
    Kept { name: name.to_string(), because, said: said.to_string() }
}

#[test]
fn the_line_after_a_clean_up_says_what_went_and_what_stayed_and_why() {
    let mut done = Cleaned { deleted: vec![branch("a", false, true, 1), branch("b", false, true, 1)], ..Cleaned::default() };
    assert_eq!(deleted_words(&done), "Deleted 2 branches");
    done.deleted.truncate(1);
    assert_eq!(deleted_words(&done), "Deleted 1 branch");
    done.kept = vec![kept("c", Because::NotMerged, "x")];
    assert_eq!(deleted_words(&done), "Deleted 1 branch. c stayed: git does not see it as merged");
    done.kept = vec![kept("c", Because::Git, "git said: it is checked out"), kept("d", Because::NotMerged, "x")];
    assert_eq!(deleted_words(&done), "Deleted 1 branch. 2 stayed, c first: git said: it is checked out");
    let none = Cleaned { kept: vec![kept("c", Because::NotMerged, "x")], ..Cleaned::default() };
    assert_eq!(nothing_deleted_words(&none), "Nothing was deleted. c stayed: git does not see it as merged.");
    assert_eq!(nothing_deleted_words(&Cleaned::default()), "Nothing was deleted.");
}

#[test]
fn the_line_after_undo_says_what_came_back_and_what_kept_its_name() {
    let back = Restored { batch: "1".to_string(), restored: vec!["a".to_string(), "b".to_string()], taken: Vec::new() };
    assert_eq!(restored_words(&back), "Brought back 2 branches");
    let some = Restored { batch: "1".to_string(), restored: vec!["a".to_string()], taken: vec!["b".to_string()] };
    assert_eq!(restored_words(&some), "Brought back 1 branch. b stayed as it is: the name is in use again");
    let more = Restored { batch: "1".to_string(), restored: Vec::new(), taken: vec!["b".to_string(), "c".to_string()] };
    assert_eq!(restored_words(&more), "Brought back 0 branches. b, c stayed as they are: the name is in use again");
}

// ---- how a Worktree's folder is written -----------------------------------------------------------------------------------------------------

#[test]
fn the_folder_of_a_worktree_is_written_from_the_home_folder_and_one_elsewhere_whole() {
    let found = Cleanup {
        default: Some("main".to_string()),
        candidates: Vec::new(),
        left_alone: vec![
            LeftAlone { name: "fix-parser".to_string(), why: Why::Worktree, path: Some("/Users/me/projects/alpha-worktrees/fix-parser".to_string()) },
            LeftAlone { name: "elsewhere".to_string(), why: Why::Worktree, path: Some("/srv/work/elsewhere".to_string()) },
            LeftAlone { name: "main".to_string(), why: Why::Default, path: None },
        ],
    };
    let said = super::home_as_tilde(found.clone(), Some(std::path::Path::new("/Users/me")));
    let line = crate::gitops::branches::left_alone_line(&said.left_alone).expect("something is left alone");
    assert_eq!(
        line,
        "left alone: fix-parser (checked out in ~/projects/alpha-worktrees/fix-parser), elsewhere (checked out in /srv/work/elsewhere), main (the default branch)"
    );
    // A home folder that is not known leaves every folder as git wrote it; the data of the command line is never changed by this.
    assert_eq!(super::home_as_tilde(found.clone(), None), found);
    // A folder that only begins with the same letters as the home folder is not under it.
    let near = Cleanup { left_alone: vec![LeftAlone { name: "a".to_string(), why: Why::Worktree, path: Some("/Users/mee/a".to_string()) }], ..Cleanup::default() };
    assert_eq!(super::home_as_tilde(near.clone(), Some(std::path::Path::new("/Users/me"))), near);
}

#[test]
fn the_window_says_what_is_left_alone_as_the_command_line_does_in_english_and_in_its_own_words_in_another_language() {
    let left = vec![
        LeftAlone { name: "main".to_string(), why: Why::Default, path: None },
        LeftAlone { name: "wip/notes".to_string(), why: Why::Current, path: None },
        LeftAlone { name: "fix-parser".to_string(), why: Why::Worktree, path: Some("~/alpha-worktrees/fix-parser".to_string()) },
        LeftAlone { name: "other".to_string(), why: Why::Worktree, path: None },
    ];
    let english = crate::gitops::branches::left_alone_line(&left).expect("something is left alone");
    assert_eq!(super::left_alone_words(&left).as_deref(), Some(english.as_str()), "English is the command line's line");
    assert_eq!(super::left_alone_words(&[]), None, "nothing left alone, no line");
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let said = super::left_alone_words(&left).expect("something is left alone");
    assert!(!said.contains("left alone") && !said.contains("checked out") && !said.contains("the default branch") && !said.contains("this folder is on it"), "{said}");
    for name in ["main", "wip/notes", "fix-parser", "~/alpha-worktrees/fix-parser", "other"] {
        assert!(said.contains(name), "a name of a branch or a folder is said as it is: {said}");
    }
}
