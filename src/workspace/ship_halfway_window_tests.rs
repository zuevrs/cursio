//! A branch switch that a hook of the person's stopped halfway, as the window tells it (b381, fix153 t2): ONE note in the Changes panel with the way back and a
//! button that copies it, the Commit button and its shortcut off while the note stands, and the note gone when a look at the folder says that it is whole.
//!
//! The project is a real folder with git in it, and the state that a stopped checkout leaves (the files of the other branch under the old branch) is made with
//! the first half of the checkout, `git read-tree -m -u HEAD other`, so that these tests ask the same on every git; what git 2.50 and newer do themselves is
//! pinned in `gitops::halfway_tests`. No agent, no network, no `gh`. GPUI's test platform draws no pixels: the picture of the note is the scene's, drawn on a Mac mini.

use super::*;
use crate::gitops::{Branch, File, Kind, Status};
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::{Duration, Instant};

fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).trim_end().to_string()
}

/// A project on `main` with the branch `other` (another `a.txt`, a `new.txt`, and no `gone.txt`), and a file of the person's own, `mine.txt`, that is staged.
fn project(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let dir = scratch.create();
    git(dir, &["init", "-q"]);
    std::fs::write(dir.join("a.txt"), "main\n").unwrap();
    std::fs::write(dir.join("gone.txt"), "only main has it\n").unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "main"]);
    git(dir, &["switch", "-q", "-c", "other"]);
    std::fs::write(dir.join("a.txt"), "other\n").unwrap();
    std::fs::write(dir.join("new.txt"), "only other has it\n").unwrap();
    git(dir, &["rm", "-q", "gone.txt"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "other"]);
    git(dir, &["switch", "-q", "main"]);
    std::fs::write(dir.join("mine.txt"), "mine\n").unwrap();
    git(dir, &["add", "mine.txt"]);
    scratch
}

/// What a checkout to `other` leaves when a hook says no to the move of HEAD at its end.
fn stopped_halfway(root: &Path) {
    git(root, &["read-tree", "-m", "-u", "HEAD", "other"]);
}

/// The window of the test platform: one pane that is a Thread in `root`, and the panel of the changes at the right over it, where git has said that
/// `mine.txt` is staged; a message is in the commit box.
fn changes_over(cx: &mut TestAppContext, root: &Path) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        let terminal = ws.panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Stand-in".into(), cwd: root.display().to_string(), ready: true, session: None }],
                cx,
            );
        });
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.open = true;
        ws.files.card.view = card::View::Changes;
        ws.files.card.ship.read = Some(Read {
            root: root.clone(),
            status: Status {
                branch: Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 },
                files: vec![File { path: "mine.txt".to_string(), from: None, index: Some(Kind::Added), worktree: None, conflict: None, untracked: false }],
                more: 0,
            },
            branch_changes: None,
            // A read is believed for six seconds of the wall clock and then git is asked again, which these tests do on purpose where they say so
            // (`stale`); a test that is held up for longer than that on a loaded machine must not have it asked on the clock's word, so the read is
            // dated ahead and is fresh for as long as the test runs.
            at: Instant::now() + Duration::from_secs(3600),
            of: Vec::new(),
            settled: Vec::new(),
        });
        ws.files.card.ship.reading = None;
        ws.files.card.ship.author = Some((root, Ok("Test <test@example.invalid>".to_string())));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    let message = view.read_with(cx, |ws, _| ws.files.card.ship.message.clone().expect("the commit box is made"));
    cx.update_window(handle, |_, window, cx| message.update(cx, |message, cx| message.set_value("Fix the parser".to_string(), window, cx))).expect("the window is open");
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the person sees ask for: frames, and what was asked away from the window comes back between them.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) {
    for _ in 0..count {
        settle(cx, handle);
    }
}

/// `git switch other` came back as the second kind of error, as `cursio git --json switch` says it for a folder that a hook stopped halfway.
fn told_halfway(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, root: &Path) {
    let root = root.to_path_buf();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.ship_did(
                root,
                Do::Switch { branch: "other".into(), create: false },
                Err(gitops::Error::Halfway { old: "main".into(), new: "other".into() }),
                window,
                cx,
            )
        });
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn blocked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<&'static str> {
    view.read_with(cx, |ws, cx| ws.ship_blocked(cx))
}

fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.ship_describe(&mut out, cx);
        out
    })
}

const WORDS: &str = "The switch stopped halfway: a hook of yours refused it. Your folder holds the files of other but the branch is still main.";

#[test]
fn the_words_of_the_note_and_the_one_command_that_puts_the_files_back() {
    let (words, command) = explain(&gitops::Error::Halfway { old: "main".into(), new: "other".into() });
    assert_eq!(words, WORDS);
    assert_eq!(command.as_deref(), Some("git read-tree -m -u other main"), "the files of the other branch are what the index holds, and the old branch is where it goes back to");
    let (_, command) = explain(&gitops::Error::Halfway { old: "it's".into(), new: "a b".into() });
    assert_eq!(command.as_deref(), Some("git read-tree -m -u 'a b' 'it'\\''s'"), "a name is one word of a shell whatever it holds");
    assert_eq!(Do::Halfway { old: "main".into(), new: "other".into() }.words(), ["halfway", "--old", "main", "--new", "other"]);
    assert_eq!(Do::Halfway { old: "-x".into(), new: "y".into() }.words(), ["halfway", "--old=-x", "--new", "y"], "a name that begins with a dash is not taken for an option");
}

#[gpui_kit::test]
fn a_switch_that_stopped_halfway_is_told_in_one_note_with_the_way_back_and_a_button_that_copies_it(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("halfway-note");
    stopped_halfway(&project);
    let (_guard, handle, view) = changes_over(cx, &project);
    assert!(!spots(cx, handle, "ship-").contains_key("ship-halfway"), "no note before anything stopped");
    told_halfway(cx, handle, &view, &project);

    let drawn = spots(cx, handle, "ship-");
    assert!(drawn.contains_key("ship-halfway"), "the note is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
    assert_eq!(drawn.keys().filter(|name| name.starts_with("ship-halfway")).count(), 1, "it is one note");
    assert_eq!(drawn.keys().filter(|name| name.as_str() == "ship-copy-command").count(), 1, "with one button that copies the way back");
    assert!(!drawn.contains_key("ship-output-toggle"), "there are no words of git to open: the note says what is the matter");
    view.read_with(cx, |ws, _| {
        assert!(ws.files.card.ship.problem.is_none(), "the note is not a problem that the next thing that is done puts away");
        assert_eq!(ws.files.card.ship.busy, None);
    });
    let said = described(cx, &view);
    assert_eq!(said.matches("ship halfway:").count(), 1, "one line says it: {said}");
    assert!(said.contains(WORDS) && said.contains("[run: git read-tree -m -u other main]"), "{said}");
    assert!(!said.contains("ship problem:"), "{said}");

    click(cx, handle, "ship-", "ship-copy-command");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("git read-tree -m -u other main"), "the button copies the command, as it is to be run");

    // The next thing that is done does not put the note away.
    view.update(cx, |ws, _| ws.files.card.ship.problem = None);
    frames(cx, handle, 3);
    assert!(spots(cx, handle, "ship-").contains_key("ship-halfway"), "it stands while the folder is halfway");
}

#[gpui_kit::test]
fn the_commit_button_and_its_shortcut_are_off_while_the_note_stands(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("halfway-commit");
    let (_guard, handle, view) = changes_over(cx, &project);
    assert_eq!(blocked(cx, &view), None, "a message and a staged file: Commit is on before the switch stopped");
    stopped_halfway(&project);
    told_halfway(cx, handle, &view, &project);
    assert_eq!(blocked(cx, &view), Some("The switch stopped halfway: put the files back first"));
    assert!(described(cx, &view).contains("blocked: The switch stopped halfway: put the files back first"), "a script's `describe` says why: {}", described(cx, &view));

    // The button does nothing, and neither does the shortcut of the box (⌘↵ asks the same function).
    click(cx, handle, "ship-", "ship-commit");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_commit(window, cx))).expect("the window is open");
    cx.run_until_parked();
    view.read_with(cx, |ws, _| {
        assert_eq!(ws.files.card.ship.busy, None, "nothing was committed");
        assert!(ws.files.card.ship.work.is_none());
        assert!(ws.files.card.ship.problem.is_none());
    });
    assert_eq!(git(&project, &["log", "--oneline", "-n", "1"]).split_once(' ').map(|(_, subject)| subject), Some("main"), "the branch has no new commit");
}

#[gpui_kit::test]
fn the_note_stands_while_the_folder_is_halfway_and_goes_when_it_is_whole_and_commit_comes_back(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("halfway-whole");
    stopped_halfway(&project);
    let (_guard, handle, view) = changes_over(cx, &project);
    told_halfway(cx, handle, &view, &project);
    for _ in 0..3 {
        view.update(cx, |ws, _| ws.files.card.ship.stale = true);
        frames(cx, handle, 2);
    }
    assert!(view.read_with(cx, |ws, _| ws.halfway_standing().is_some()), "the folder is looked at again and again, and it is still halfway: the note stays");
    assert!(spots(cx, handle, "ship-").contains_key("ship-halfway"));

    // The person puts the files back with the command that the note gave them.
    let command = gitops::way_back("main", "other");
    let words: Vec<&str> = command.strip_prefix("git ").unwrap().split(' ').collect();
    git(&project, &words);
    for _ in 0..3 {
        view.update(cx, |ws, _| ws.files.card.ship.stale = true);
        frames(cx, handle, 2);
    }
    assert!(view.read_with(cx, |ws, _| ws.halfway_standing().is_none()), "the folder is whole, and the note is gone");
    assert!(!spots(cx, handle, "ship-").contains_key("ship-halfway"));
    assert!(!described(cx, &view).contains("ship halfway:"));
    assert_eq!(blocked(cx, &view), None, "what is staged is their own file again and the message is there: Commit is on");
    assert_eq!(git(&project, &["status", "--porcelain"]), "A  mine.txt", "git says what it said before the switch");
}

#[gpui_kit::test]
fn the_note_goes_too_when_the_person_goes_on_to_the_branch_and_stays_when_git_cannot_be_asked(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("halfway-onward");
    stopped_halfway(&project);
    let (_guard, handle, view) = changes_over(cx, &project);
    told_halfway(cx, handle, &view, &project);
    // Where the look at the folder fails, nothing says that it is whole: the note stays.
    let there = view.read_with(cx, |ws, _| ws.files.card.ship.halfway.get(&project.to_path_buf()).cloned()).expect("the note stands");
    view.update(cx, |ws, cx| {
        ws.files.card.ship.halfway_reading = None;
        ws.ship_halfway_read(project.to_path_buf(), Err(gitops::Error::Failed { code: None, output: "no answer".into() }), cx);
        ws.ship_halfway_read(project.to_path_buf(), Ok(serde_json::json!({"ok": true, "halfway": "other"})), cx);
    });
    assert!(view.read_with(cx, |ws, _| ws.halfway_standing().is_some()), "a failed look and a look that says it is still halfway end nothing: {there:?}");
    // The person does the switch again with their hook out of the way: the files and the index are the branch's already, and HEAD goes there.
    git(&project, &["checkout", "-q", "other"]);
    for _ in 0..3 {
        view.update(cx, |ws, _| ws.files.card.ship.stale = true);
        frames(cx, handle, 2);
    }
    assert!(view.read_with(cx, |ws, _| ws.halfway_standing().is_none()), "HEAD is on the branch that was gone to: the folder is not halfway any more");
}

#[gpui_kit::test]
fn each_project_has_its_own_note(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let (first, second) = (project("halfway-first"), project("halfway-second"));
    stopped_halfway(&first);
    let (_guard, handle, view) = changes_over(cx, &first);
    told_halfway(cx, handle, &view, &first);
    assert!(blocked(cx, &view).is_some_and(|why| why.contains("halfway")), "the project that stopped is blocked");
    view.update(cx, |ws, _| ws.files.tree = Some(files::Tree::far(second.to_path_buf())));
    assert_eq!(view.read_with(cx, |ws, _| ws.halfway_standing().cloned()), None, "another project is shown: it has no note");
    assert!(blocked(cx, &view).is_none_or(|why| !why.contains("halfway")), "and its commit is not held back by the other's");
    view.update(cx, |ws, _| ws.files.tree = Some(files::Tree::far(first.to_path_buf())));
    assert_eq!(view.read_with(cx, |ws, _| ws.halfway_standing().cloned()), Some(Halfway { old: "main".into(), new: "other".into() }), "the first is shown again, and its note with it");
}
