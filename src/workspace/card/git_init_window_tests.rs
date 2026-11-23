//! The Changes of a folder that is in no git repository, and the button that starts one (b3402): the first press asks, the same press after the pause starts `git init`, the panel then
//! reads the new repository, and a start that git refused says why and has a button that asks git again. The folder is a real one on the disk and git is the real one; no agent, no
//! network. The test platform draws no pixels: what is read is which controls the frame drew and what the window tells a script.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The window with the Changes of `root` shown over its pane. Git is not asked by the test: the folder says for itself whether it is a repository.
fn changes_of(cx: &mut TestAppContext, root: &Path) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(files::Tree::new(root));
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// Frames, and what was asked away from the window comes back between them.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What a script is told of the Changes panel.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.card_describe(View::Changes, &mut out, cx);
        out
    })
}

#[gpui_kit::test]
fn the_button_asks_first_and_the_same_press_after_the_pause_starts_a_repository_that_the_panel_then_reads(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let folder = Scratch::new("git-init-button");
    let root = folder.create().to_path_buf();
    let (_guard, handle, view) = changes_of(cx, &root);
    let told = said(cx, &view);
    assert!(told.contains("changes state: Not in a git repository\n"), "{told}");
    assert!(told.contains("changes init: ready\n"), "the folder is offered the button and nothing was asked: {told}");
    assert!(spots(cx, handle, "changes-git-init").contains_key("changes-git-init"), "the button is drawn");

    // The first press asks, and nothing is made.
    click(cx, handle, "changes-git-init", "changes-git-init");
    assert!(!root.join(".git").exists(), "the first press only asks");
    assert!(said(cx, &view).contains("changes init: asked\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains(&format!("changes state line: A git repository will start in {}\n", root.file_name().unwrap().to_string_lossy())), "the line names the folder: {}", said(cx, &view));
    assert!(spots(cx, handle, "changes-git-init").contains_key("changes-git-init"), "the same button is there to answer with");

    // The same press, once the question could be read, makes the repository: `.git`, and nothing else in the folder.
    view.update(cx, |ws, _| ws.files.card.git_init.age_for_test(Duration::from_secs(1)));
    click(cx, handle, "changes-git-init", "changes-git-init");
    assert!(root.join(".git").is_dir(), "the second press started a repository");
    for _ in 0..4 {
        settle(cx, handle);
    }
    let told = said(cx, &view);
    assert!(told.contains("changes state: No changes\n"), "the panel reads the new repository: {told}");
    assert!(!told.contains("changes init:"), "and offers no button for one: {told}");
    assert!(!spots(cx, handle, "changes-git-init").contains_key("changes-git-init"), "the button is gone");
    view.read_with(cx, |ws, _| {
        assert!(!ws.files.card.git_init.working(&root));
        assert!(ws.files.card.git_init.failed(&root).is_none());
    });
}

#[gpui_kit::test]
fn a_start_that_git_refused_says_why_and_the_button_beside_it_asks_git_again(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let folder = Scratch::new("git-init-refused");
    let root = folder.create().to_path_buf();
    let (_guard, handle, view) = changes_of(cx, &root);
    let refused = gitops::Error::Failed { code: Some(128), output: "fatal: cannot mkdir .git: Permission denied".to_string() };
    view.update(cx, |ws, cx| ws.git_init_done(root.clone(), Err(refused), cx));
    settle(cx, handle);
    assert!(said(cx, &view).contains("changes init: failed\n"), "{}", said(cx, &view));
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("state-changes-init-failed"), "the failure is a block of its own: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("changes-git-init-again"), "with the button that asks again");
    assert!(!seen.contains_key("changes-git-init"), "the button of the first ask is not beside a failure");
    assert!(!root.join(".git").exists(), "nothing was made");

    // Asking again is not asked a second time: the person said yes once.
    click(cx, handle, "changes-git-init-again", "changes-git-init-again");
    assert!(root.join(".git").is_dir(), "the button asked git again, and it made the repository");
    for _ in 0..4 {
        settle(cx, handle);
    }
    assert!(said(cx, &view).contains("changes state: No changes\n"), "{}", said(cx, &view));
    assert!(!spots(cx, handle, "").contains_key("state-changes-init-failed"), "the failure is gone with the repository");
}

#[gpui_kit::test]
fn a_question_that_nobody_answers_goes_away_by_itself_and_the_press_after_it_asks_again(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let folder = Scratch::new("git-init-expires");
    let root = folder.create().to_path_buf();
    let (_guard, handle, view) = changes_of(cx, &root);
    click(cx, handle, "changes-git-init", "changes-git-init");
    assert!(said(cx, &view).contains("changes init: asked\n"));
    // The question waits for the time that a question is kept; then the panel is drawn without it.
    view.update(cx, |ws, _| ws.files.card.git_init.age_for_test(Duration::from_secs(10)));
    cx.executor().advance_clock(Duration::from_secs(7));
    cx.run_until_parked();
    assert!(said(cx, &view).contains("changes init: ready\n"), "{}", said(cx, &view));
    // A press now asks, and starts nothing: it is no answer to a question that nobody remembers.
    click(cx, handle, "changes-git-init", "changes-git-init");
    assert!(!root.join(".git").exists());
    assert!(said(cx, &view).contains("changes init: asked\n"), "{}", said(cx, &view));
}
