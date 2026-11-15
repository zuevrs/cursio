//! `@git:` (the commits and the branches of a clone, `chat_offer::GIT_HINT`): the way to name them among the ways of an `@` where the folder is a clone and nowhere else, the list
//! that follows the word, and what a chosen row becomes: a chip over the field and a block that goes along under the words, with no word of it left in the field. What the list shows is
//! given by hand (`set_history_source`); what a chosen row reads is a real repository of this run's own, in a folder of its own.

use super::*;
use crate::chat_offer::{GitKind, GitRef};
use std::sync::Arc;

fn commit(short: &str, subject: &str, about: &str) -> GitRef {
    GitRef { kind: GitKind::Commit, rev: format!("{short}{}", "0".repeat(33)), name: short.to_string(), subject: subject.to_string(), about: about.to_string(), current: false }
}

fn branch(name: &str, subject: &str, current: bool) -> GitRef {
    GitRef { kind: GitKind::Branch, rev: name.to_string(), name: name.to_string(), subject: subject.to_string(), about: "2d ago".to_string(), current }
}

fn history() -> Vec<GitRef> {
    vec![
        commit("a1b2c3d", "Keep going after a row that has no fields", "Ada \u{b7} 1h ago"),
        commit("b2c3d4e", "Read the rows of a table, a line at a time", "Grace \u{b7} 3d ago"),
        branch("main", "Read the rows of a table, a line at a time", true),
        branch("fix/empty-input", "Read an empty file", false),
    ]
}

/// A project that is a clone as far as the window can tell (`.git` is there), given the history by hand.
fn clone_window(cx: &mut TestAppContext, name: &str, given: Vec<GitRef>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    let dir = a_project(name);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    made.2.update(cx, |terminal, _| terminal.cwd = Some(dir));
    made.3.update(cx, |view, _| view.set_history_source(Arc::new(move |_| given.clone())));
    made
}

/// What is in the field, as a hand has typed it: the whole text and the caret after it, and the offers made for it.
fn type_all(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered: {:?}", offered(cx, view)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

fn block_of(cx: &mut TestAppContext, view: &Entity<ChatView>, at: usize) -> String {
    let path = cx.update(|cx| view.read(cx).files[at].path.clone());
    std::fs::read_to_string(path).unwrap()
}

#[gpui_kit::test]
fn the_way_to_name_a_commit_is_among_the_ways_of_an_at_in_a_clone(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = clone_window(cx, "at-git-way", Vec::new());
    type_all(cx, handle, &view, "see @");
    assert_eq!(offered(cx, &view), ["@diff", "@diff:branch", "@folder:", "@symbol:", "@url:", "@git:", "README.md", "lib.rs"]);
    type_all(cx, handle, &view, "see @gi");
    assert_eq!(offered(cx, &view)[0], "@git:");
}

#[gpui_kit::test]
fn a_folder_that_is_no_clone_has_no_git_word_and_nothing_after_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(a_project("at-git-none")));
    view.update(cx, |view, _| view.set_history_source(Arc::new(|_| history())));
    type_all(cx, handle, &view, "see @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "README.md", "lib.rs"]);
    type_all(cx, handle, &view, "see @git:");
    assert!(offered(cx, &view).is_empty(), "a folder with no clone in it has no commits to name, and the files are not what the word asks for");
}

#[gpui_kit::test]
fn a_git_word_lists_the_diffs_the_commits_and_the_branches_and_what_follows_it_narrows_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = clone_window(cx, "at-git-list", history());
    type_all(cx, handle, &view, "see @git:");
    assert_eq!(offered(cx, &view), ["@diff", "@diff:branch", "Keep going after a row that has no fields", "Read the rows of a table, a line at a time", "main", "fix/empty-input"]);
    cx.update(|cx| {
        let rows = &view.read(cx).offering.as_ref().unwrap().rows;
        assert!(chat_offer::Section::parted(rows), "a head stands over the commits and another over the branches");
        assert_eq!(rows[2].note(), "a1b2c3d \u{b7} Ada \u{b7} 1h ago");
        assert_eq!((rows[4].note(), rows[4].badge()), ("Branch \u{b7} 2d ago".to_string(), Some("Current")));
    });
    type_all(cx, handle, &view, "see @git:fix");
    assert_eq!(offered(cx, &view), ["fix/empty-input"]);
    type_all(cx, handle, &view, "see @GIT:a1b2");
    assert_eq!(offered(cx, &view), ["Keep going after a row that has no fields"]);
    type_all(cx, handle, &view, "see @git:nothing of the kind");
    assert!(offered(cx, &view).is_empty());
    // The row that waits for its end is chosen as the other words that wait are: it is put in the field, and the list that follows is the history.
    type_all(cx, handle, &view, "see @gi");
    choose(cx, handle, &view, "@git:");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "see @git:"));
    assert_eq!(offered(cx, &view).len(), 6);
}

fn run_git(dir: &Path, args: &[&str]) -> String {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

#[gpui_kit::test]
fn a_commit_that_is_chosen_is_a_chip_and_a_block_of_what_it_changed_and_a_branch_is_what_it_has_that_main_has_not(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("at-git-chip");
    run_git(&dir, &["init", "-q"]);
    run_git(&dir, &["add", "."]);
    run_git(&dir, &["commit", "-q", "-m", "Start the project"]);
    run_git(&dir, &["checkout", "-q", "-b", "fix/empty-input"]);
    std::fs::write(dir.join("README.md"), "hello again").unwrap();
    run_git(&dir, &["commit", "-q", "-am", "Say hello twice"]);
    let short = run_git(&dir, &["rev-parse", "--short", "HEAD"]);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));

    type_all(cx, handle, &view, "see @git:");
    choose(cx, handle, &view, "Say hello twice");
    cx.update(|cx| {
        let view = view.read(cx);
        // The word that names it stays in the field, as `@symbol:` does, and the chip is what goes along with it.
        assert_eq!(view.draft(cx), format!("see @git:{short} "));
        assert_eq!(view.files.len(), 1);
        let pill = view.files[0].pill.clone().expect("a chip");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Git, short.as_str()));
        assert!(crate::os_paths::with_slashes(&view.files[0].path).contains("cursio-context/git-"), "{}", view.files[0].path);
        assert!(view.mentions.reading.is_empty(), "nothing is waited for any more");
        assert!(notes(&terminal, cx).is_empty(), "nothing went wrong: {:?}", notes(&terminal, cx));
    });
    let block = block_of(cx, &view, 0);
    assert!(block.starts_with(&format!("# Commit {short}: Say hello twice\n# 1 file, +1 -1\n")), "{block}");
    assert!(block.contains("diff --git a/README.md b/README.md") && block.contains("+hello again"), "{block}");

    // A branch: the commits it has that the trunk has not, and the change they make.
    type_all(cx, handle, &view, "and @git:fix");
    choose(cx, handle, &view, "fix/empty-input");
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.files.len(), 2);
        let pill = view.files[1].pill.clone().expect("a chip");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Git, "fix/empty-input"));
        assert_eq!(view.draft(cx), "and @git:fix/empty-input ");
        assert!(notes(&terminal, cx).is_empty(), "nothing went wrong: {:?}", notes(&terminal, cx));
    });
    let block = block_of(cx, &view, 1);
    assert!(block.starts_with("# Branch fix/empty-input: what it has that main has not\n# 1 file, +1 -1\n\n## Commits, newest first\n\n"), "{block}");
    assert!(block.contains("Say hello twice") && !block.contains("Start the project"), "only what main has not: {block}");
    // The same commit chosen again is the one chip.
    type_all(cx, handle, &view, "again @git:say");
    choose(cx, handle, &view, "Say hello twice");
    cx.update(|cx| assert_eq!(view.read(cx).files.len(), 2));
}
