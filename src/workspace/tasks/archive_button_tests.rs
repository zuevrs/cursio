//! The way on of the Archive question says what it does (S3-9 of the third audit, the owner's call): archiving a task removes its Worktree, so
//! the button is "Archive and remove Worktree" (with "anyway" when something would be lost, and "Removing Worktree..." while it is done), and
//! the line above it goes on saying what becomes of the branch. A window of GPUI's test platform holds the question, built by hand in each
//! state that it has, and the dump that a script reads says what is drawn.

use super::*;
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

type Standing = Option<Result<(worktree::State, Option<PathBuf>), String>>;

fn state(changed: usize, alone: usize, ahead: usize, merged: bool) -> worktree::State {
    worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), changed, ahead, alone, merged, ..Default::default() }
}

fn ready(state: worktree::State) -> Standing {
    Some(Ok((state, None)))
}

/// What the dump of a window says of the question for the task `fix`, once git has said (or not) how it stands, with the removal running or not.
fn asked(cx: &mut TestAppContext, standing: Standing, working: bool) -> String {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
                let ask = ArchiveTask { here, standing, working, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
                ws.task = Some(Dialog::Archive(Box::new(ask)));
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| workspace.read(cx).task_report(cx))
}

/// The words of the button, as the dump of the question says them.
fn button_of(report: &str) -> &str {
    report.lines().find_map(|line| line.trim().strip_prefix("button: ")).expect("the dump of the question says its button")
}

#[test]
fn the_way_on_names_the_worktree_it_removes_and_says_anyway_when_something_would_be_lost() {
    assert_eq!(sheet::archive_button(false, false), "Archive and remove Worktree");
    assert_eq!(sheet::archive_button(true, false), "Archive and remove Worktree anyway");
    for risky in [false, true] {
        assert_eq!(sheet::archive_button(risky, true), "Removing Worktree\u{2026}", "while it is done it says what is being done, risky or not");
    }
}

#[gpui_kit::test]
fn every_state_of_the_question_has_a_button_that_says_what_it_does_and_the_line_above_it_is_as_it_was(cx: &mut TestAppContext) {
    // Looking, and git could not say: nothing can be pressed yet (the buttons are dim), and the words are the ones it will have.
    let looking = asked(cx, None, false);
    assert!(looking.contains("Looking at what is in it\u{2026}"), "{looking}");
    assert_eq!(button_of(&looking), "Archive and remove Worktree");
    let failed = asked(cx, Some(Err("git could not look".to_string())), false);
    assert_eq!(button_of(&failed), "Archive and remove Worktree", "{failed}");

    // All of it is in the base: the Worktree goes and the branch with it, as the line says.
    let merged = asked(cx, ready(state(0, 0, 0, true)), false);
    assert!(merged.contains("All of it is in main: the branch goes too."), "{merged}");
    assert_eq!(button_of(&merged), "Archive and remove Worktree");

    // Not merged but nothing is lost: the Worktree goes and the branch keeps its commits, as the line says.
    let kept = asked(cx, ready(state(0, 0, 3, false)), false);
    assert!(kept.contains("Nothing is lost: cursio/fix keeps its commits."), "{kept}");
    assert_eq!(button_of(&kept), "Archive and remove Worktree");
    assert!(!kept.contains("something would be lost"), "{kept}");

    // Something would be lost: the other button, which is the one that is danger-coloured, says it again.
    let uncommitted = asked(cx, ready(state(3, 0, 0, false)), false);
    assert!(uncommitted.contains("3 uncommitted files will be lost.") && uncommitted.contains("something would be lost"), "{uncommitted}");
    assert_eq!(button_of(&uncommitted), "Archive and remove Worktree anyway");
    let alone = asked(cx, ready(state(0, 2, 2, false)), false);
    assert!(alone.contains("2 commits exist only here; cursio/fix keeps them."), "{alone}");
    assert_eq!(button_of(&alone), "Archive and remove Worktree anyway");

    // The removal is running: the button says what is being done, whichever of the two was pressed.
    let removing = asked(cx, ready(state(0, 0, 0, true)), true);
    assert_eq!(button_of(&removing), "Removing Worktree\u{2026}");
    let removing_anyway = asked(cx, ready(state(3, 0, 0, false)), true);
    assert_eq!(button_of(&removing_anyway), "Removing Worktree\u{2026}");
}

#[test]
fn no_button_of_the_question_is_worded_by_itself_and_so_none_can_fall_back_to_a_plain_archive() {
    // The code of the sheet, without its tests and its comments: the words of the way on are `archive_button`'s alone.
    let code = crate::testkit::tree::read("src/workspace/tasks/sheet.rs").split("#[cfg(test)]\nmod tests").next().expect("the code of the sheet");
    let code: String = code.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for old in ["\"Archive\"", "\"Archive anyway\"", "\"Archiving\\u{2026}\"", "\"Archiving...\""] {
        assert!(!code.contains(old), "the sheet words a button of the question by itself: {old}; it is `archive_button`'s to say");
    }
}
