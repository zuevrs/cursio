//! The commits and the branches of an `@` (`@git:`): what a row says, how what is typed ranks them, which rows a bare `@` and an `@git:` have, and where git is not there.

use super::*;

fn commit(short: &str, subject: &str, about: &str) -> GitRef {
    GitRef { kind: GitKind::Commit, rev: format!("{short}{}", "0".repeat(33)), name: short.to_string(), subject: subject.to_string(), about: about.to_string(), current: false }
}

fn branch(name: &str, subject: &str, current: bool) -> GitRef {
    GitRef { kind: GitKind::Branch, rev: name.to_string(), name: name.to_string(), subject: subject.to_string(), about: "2d ago".to_string(), current }
}

fn history() -> Vec<GitRef> {
    vec![
        commit("a1b2c3d", "Say in the docs that the parser keeps going", "Ada \u{b7} 1h ago"),
        commit("b2c3d4e", "Keep going after a row that has no fields", "Ada \u{b7} 2h ago"),
        commit("c3d4e5f", "Read the rows of a table, a line at a time", "Grace \u{b7} 3d ago"),
        branch("feature/error-recovery", "Keep going after a row that has no fields", true),
        branch("fix/empty-input", "Read an empty file", false),
        branch("origin/main", "Read the rows of a table, a line at a time", false),
    ]
}

fn titles(rows: &[Offer]) -> Vec<String> {
    rows.iter().map(Offer::title).collect()
}

fn clone_with<'a>(history: &'a [GitRef]) -> Sources<'a> {
    Sources { git: true, history, ..Sources::default() }
}

#[test]
fn a_row_of_a_commit_says_what_it_said_and_a_row_of_a_branch_its_name_and_both_leave_their_name_after_git_in_the_field() {
    let all = history();
    let said = Offer::Git(all[0].clone());
    assert_eq!(said.title(), "Say in the docs that the parser keeps going");
    assert_eq!(said.note(), "a1b2c3d \u{b7} Ada \u{b7} 1h ago");
    assert_eq!(said.text(), "@git:a1b2c3d ");
    assert_eq!((said.section(), said.badge()), (Some(Section::Commits), None));
    let current = Offer::Git(all[3].clone());
    assert_eq!(current.title(), "feature/error-recovery");
    assert_eq!(current.note(), "Branch \u{b7} 2d ago");
    assert_eq!(current.text(), "@git:feature/error-recovery ");
    assert_eq!((current.section(), current.badge()), (Some(Section::Branches), Some("Current")));
    assert_eq!(Offer::Git(all[4].clone()).badge(), None, "only the branch that the clone is on is the current one");
    assert_eq!((Section::Commits.words(), Section::Branches.words()), ("Commits", "Branches"));
    // A commit that said nothing is named by its hash, so that its row is not blank.
    assert_eq!(Offer::Git(commit("e5f6a7b", "", "Ada \u{b7} 1h ago")).title(), "e5f6a7b");
}

#[test]
fn a_git_word_with_nothing_after_it_lists_the_two_diffs_then_the_commits_then_the_branches() {
    let all = history();
    let rows = mentions(&clone_with(&all), "git:", 40);
    assert_eq!(
        titles(&rows),
        [
            "@diff",
            "@diff:branch",
            "Say in the docs that the parser keeps going",
            "Keep going after a row that has no fields",
            "Read the rows of a table, a line at a time",
            "feature/error-recovery",
            "fix/empty-input",
            "origin/main"
        ]
    );
    assert!(Section::parted(&rows), "a head stands over the commits and another over the branches");
    // Typed in any case, and the word of the diffs is a word of this one too.
    assert_eq!(titles(&mentions(&clone_with(&all), "GIT:diff", 40)), ["@diff", "@diff:branch"]);
    assert_eq!(titles(&mentions(&clone_with(&all), "git:diff:", 40)), ["@diff:branch"]);
}

#[test]
fn what_is_typed_after_git_ranks_a_commit_by_its_hash_and_by_what_it_said_and_a_branch_by_its_name() {
    let all = history();
    let sources = clone_with(&all);
    // What it said: the one that begins with it first, then the ones that have it, and a branch whose newest commit said it last.
    assert_eq!(
        titles(&mentions(&sources, "git:keep", 40)),
        ["Keep going after a row that has no fields", "Say in the docs that the parser keeps going", "feature/error-recovery"]
    );
    // The beginning of a hash, in either case.
    assert_eq!(titles(&mentions(&sources, "git:a1b2", 40)), ["Say in the docs that the parser keeps going"]);
    assert_eq!(titles(&mentions(&sources, "git:C3D4E5", 40)), ["Read the rows of a table, a line at a time"]);
    // A branch by a part of its name, and the remote's too.
    assert_eq!(titles(&mentions(&sources, "git:error", 40)), ["feature/error-recovery"]);
    assert_eq!(titles(&mentions(&sources, "git:origin", 40)), ["origin/main"]);
    // Nothing goes with it.
    assert!(mentions(&sources, "git:no such thing", 40).is_empty());
}

#[test]
fn a_clone_with_nothing_read_yet_has_the_diffs_and_where_there_is_no_clone_a_git_word_has_nothing() {
    assert_eq!(titles(&mentions(&clone_with(&[]), "git:", 40)), ["@diff", "@diff:branch"], "before the history is read there are only the diffs");
    let all = history();
    let none = Sources { git: false, history: &all, ..Sources::default() };
    assert!(mentions(&none, "git:", 40).is_empty(), "a folder that is no clone has no commits to name");
    assert!(mentions(&none, "git:fix", 40).is_empty());
}

#[test]
fn the_way_to_name_a_commit_or_a_branch_is_offered_where_the_folder_is_a_clone_and_nowhere_else() {
    let all = history();
    let sources = clone_with(&all);
    assert!(titles(&mentions(&sources, "", 8)).contains(&"@git:".to_string()), "among the ways, after the others that wait");
    assert_eq!(titles(&mentions(&sources, "gi", 8))[0], "@git:");
    assert_eq!(Offer::Hint(GIT_HINT).text(), "@git:", "a word that waits for what follows it has no space after it");
    let bare = Sources { git: false, ..Sources::default() };
    assert!(!titles(&mentions(&bare, "", 8)).contains(&"@git:".to_string()));
    assert!(!titles(&mentions(&bare, "gi", 8)).contains(&"@git:".to_string()));
}

#[test]
fn a_long_history_is_cut_to_what_the_list_holds_and_the_branches_keep_their_place() {
    let mut all: Vec<GitRef> = (0..100).map(|at| commit(&format!("{at:07x}"), &format!("Change number {at}"), "Ada \u{b7} 1h ago")).collect();
    all.extend((0..50).map(|at| branch(&format!("topic/{at}"), "Work", false)));
    let rows = mentions(&clone_with(&all), "git:", 40);
    assert_eq!(rows.len(), 40);
    let branches = rows.iter().filter(|row| matches!(row, Offer::Git(GitRef { kind: GitKind::Branch, .. }))).count();
    assert_eq!(branches, 10, "the commits are most of the list, and the branches have their ten");
    assert_eq!(titles(&rows)[2], "Change number 0", "newest first");
    let few = mentions(&clone_with(&all), "git:", 5);
    assert_eq!(few.len(), 5);
    assert_eq!(titles(&few)[2..], ["Change number 0", "Change number 1", "topic/0"], "a short list has commits before branches, and still has a branch");
}
