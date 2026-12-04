//! The sizes in the Archive Task sheet and `Clear build output` (t7 to t9 of `build99_back_forward_and_worktree_clean`), in a window of GPUI's
//! test platform with a real project and a real Task in a scratch folder: the quiet line, the button and what it takes away, the refusal while an
//! agent is at work, a press that comes twice, a folder that is gone, the palette's command and a Worktree on a Computer. The measuring and the
//! clearing themselves are read beside their code (`worktree/size_tests.rs`).

use super::*;
use crate::palette::{Choice, Command};
use std::fs;
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::process::Command as Process;
use std::rc::Rc;
use crate::testkit::small::working;

/// The pane that stands in the project, and the one that stands in the task.
const IN_PROJECT: PaneId = 50;
const IN_TASK: PaneId = 51;

/// Runs git for the test's own setup: nobody in particular, with no hooks and no signing of whoever runs the tests.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Process::new("git");
    crate::testkit::git::hermetic(&mut command)
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main", "-c", "core.hooksPath=/dev/null"])
        .args(args);
    let said = command.output().expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project on `main` whose `.gitignore` names `target/`, `.next/` and `node_modules/`, and a task of Cursio's in it, `fix`, which has a build
/// in it: `target` with 300 000 bytes in three files, `node_modules` with one, and the source. Gives the project's folder and the task's.
fn project_with_built_task(base: &Path) -> (PathBuf, PathBuf) {
    git(base, &["init", "-q", "-b", "main", "project"]);
    let project = crate::os_fs::canonical(base.join("project")).expect("the project");
    fs::write(project.join(".gitignore"), "target/\n.next/\nnode_modules/\n").unwrap();
    fs::write(project.join("main.rs"), "fn main() {}\n").unwrap();
    git(&project, &["add", "."]);
    git(&project, &["commit", "-q", "-m", "start"]);
    let task = base.join("project-worktrees").join("fix");
    git(&project, &["worktree", "add", "-q", "-b", "cursio/fix", &task.display().to_string()]);
    let task = crate::os_fs::canonical(&task).expect("the task");
    fs::create_dir_all(task.join("target/debug")).unwrap();
    for name in ["a", "b", "c"] {
        fs::write(task.join("target/debug").join(name), vec![7u8; 100_000]).unwrap();
    }
    fs::create_dir_all(task.join("node_modules/dep")).unwrap();
    fs::write(task.join("node_modules/dep/index.js"), vec![1u8; 50_000]).unwrap();
    (project, task)
}

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    told: Rc<RefCell<Vec<String>>>,
}

/// A window with a tab in the project and a tab in the task (the one in front), and what the window said in a line at its foot.
fn opened(cx: &mut TestAppContext, project: &Path, task: &Path) -> Opened {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[IN_PROJECT], "project", window, cx);
        tab_of(&mut ws, &[IN_TASK], "fix", window, cx);
        ws.active = 1;
        ws
    });
    let told = Rc::new(RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&IN_PROJECT].terminal.update(cx, |terminal, _| terminal.cwd = Some(project.to_path_buf()));
                ws.panes[&IN_TASK].terminal.update(cx, |terminal, _| terminal.cwd = Some(task.to_path_buf()));
            })
        })
        .expect("the window is open");
    Opened { _guard: guard, handle, workspace, told }
}

/// The sheet is opened from the tab in the task, git has said how it stands, and the sizes are measured.
fn ask(cx: &mut TestAppContext, window: &Opened) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.open_archive_task(window_, cx))).expect("the window is open");
    cx.run_until_parked();
    let looked = cx.update(|cx| matches!(&window.workspace.read(cx).task, Some(Dialog::Archive(ask)) if matches!(ask.standing, Some(Ok(_)))));
    assert!(looked, "the sheet is open and git has looked at the task");
}

fn report(cx: &mut TestAppContext, window: &Opened) -> String {
    cx.update(|cx| window.workspace.read(cx).task_report(cx))
}

fn press(cx: &mut TestAppContext, window: &Opened) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.clear_build_pressed(window_, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn drawn(cx: &mut TestAppContext, window: &Opened) -> Vec<String> {
    spots(cx, window.handle, "worktree-").into_keys().collect()
}

#[gpui_kit::test]
fn the_sheet_says_how_much_room_the_worktree_takes_and_has_the_button_where_there_is_build_output(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-sheet");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    let said = report(cx, &window);
    let line = said.lines().find(|line| line.trim_start().starts_with("sizes: ")).unwrap_or_else(|| panic!("the sheet has no line of sizes: {said}"));
    assert!(line.contains("Worktree ") && line.contains(", build output "), "{line}");
    let names = drawn(cx, &window);
    assert!(names.iter().any(|name| name == "worktree-size"), "the quiet line is drawn: {names:?}");
    assert!(names.iter().any(|name| name == "worktree-clear-build"), "and so is the button, for there is a build to clear: {names:?}");
}

#[gpui_kit::test]
fn a_task_with_no_build_output_has_the_sizes_and_no_button(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-none");
    let (project, task) = project_with_built_task(base.create());
    fs::remove_dir_all(task.join("target")).unwrap();
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    let said = report(cx, &window);
    let line = said.lines().find(|line| line.trim_start().starts_with("sizes: ")).unwrap_or_else(|| panic!("no sizes: {said}"));
    assert!(!line.contains("build output"), "{line}");
    let names = drawn(cx, &window);
    assert!(names.iter().any(|name| name == "worktree-size") && !names.iter().any(|name| name == "worktree-clear-build"), "{names:?}");
}

#[gpui_kit::test]
fn the_button_takes_the_build_output_away_and_says_how_much_and_leaves_what_is_not_build_output(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-press");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    press(cx, &window);
    assert!(!task.join("target").exists(), "the build output is gone");
    assert!(task.join("node_modules/dep/index.js").exists(), "node_modules is not build output: a reinstall costs the network");
    assert!(task.join("main.rs").exists() && task.join(".gitignore").exists(), "and nothing that git has is touched");
    let said = report(cx, &window);
    assert!(said.contains("clear-build: Cleared "), "{said}");
    assert!(said.contains(" of build output."), "{said}");
    let names = drawn(cx, &window);
    assert!(names.iter().any(|name| name == "worktree-clear-said"), "what it did is in the sheet: {names:?}");
    assert!(!names.iter().any(|name| name == "worktree-clear-build"), "and there is no build left to offer the button for: {names:?}");
    assert!(window.told.borrow().is_empty(), "the sheet says it, the window's line does not: {:?}", window.told.borrow());
    assert!(cx.update(|cx| window.workspace.read(cx).task.is_some()), "the sheet stays open: the person was archiving, not clearing");
}

#[gpui_kit::test]
fn an_agent_at_work_in_the_worktree_is_refused_by_the_button_and_nothing_is_touched(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-refused");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| ws.panes[&IN_TASK].terminal.update(cx, |terminal, _| terminal.status = Some(working())))).unwrap();
    press(cx, &window);
    assert!(task.join("target/debug/a").exists(), "not a file of it was touched");
    let said = report(cx, &window);
    assert!(said.contains("clear-build: An agent is at work in this Worktree: clear its build output when it is done."), "{said}");
    // When the agent is done the same button works, with nothing asked.
    window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| ws.panes[&IN_TASK].terminal.update(cx, |terminal, _| terminal.status = None))).unwrap();
    press(cx, &window);
    assert!(!task.join("target").exists());
    assert!(report(cx, &window).contains("clear-build: Cleared "), "{}", report(cx, &window));
}

#[gpui_kit::test]
fn a_press_that_comes_twice_is_one_clearing_and_a_press_after_it_says_there_is_nothing(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-twice");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    window
        .handle
        .update(cx, |_, window_, cx| {
            window.workspace.update(cx, |ws, cx| {
                ws.clear_build_pressed(window_, cx);
                assert!(ws.build.busy(), "the first press began it");
                ws.clear_build_pressed(window_, cx);
            })
        })
        .unwrap();
    cx.run_until_parked();
    assert!(!task.join("target").exists());
    assert!(report(cx, &window).contains("clear-build: Cleared "), "{}", report(cx, &window));
    press(cx, &window);
    assert!(report(cx, &window).contains("clear-build: There was no build output to clear."), "{}", report(cx, &window));
}

#[gpui_kit::test]
fn a_worktree_that_is_gone_is_told_in_plain_words_and_nothing_breaks(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-gone");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    fs::remove_dir_all(&task).unwrap();
    press(cx, &window);
    let said = report(cx, &window);
    assert!(said.contains("clear-build: That folder is not a Worktree that Cursio made."), "{said}");
}

#[gpui_kit::test]
fn the_palette_clears_the_worktree_of_the_tab_in_front_and_tells_it_in_the_windows_line(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-palette");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    let listed = cx.update(|cx| window.workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::ClearBuildOutput)));
    assert!(listed, "the tab in front is in a task: the command is offered");
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.run_command(Command::ClearBuildOutput, window_, cx))).unwrap();
    cx.run_until_parked();
    assert!(!task.join("target").exists());
    assert!(task.join("node_modules").exists());
    let told = window.told.borrow().clone();
    assert!(told.last().is_some_and(|words| words.starts_with("fix: Cleared ") && words.ends_with(" of build output.")), "{told:?}");
}

#[gpui_kit::test]
fn the_palette_does_not_offer_the_command_in_a_tab_that_is_in_no_task_and_says_so_if_it_is_run(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-project");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| {
        ws.active = 0;
        ws.focus_current(window_, cx);
    })).unwrap();
    let listed = cx.update(|cx| window.workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::ClearBuildOutput)));
    assert!(!listed, "a tab in the project is in no task");
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.run_command(Command::ClearBuildOutput, window_, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(window.told.borrow().last().map(String::as_str), Some("This tab is not in a task that Cursio made."));
    assert!(task.join("target").exists(), "nothing was touched");
}

#[gpui_kit::test]
fn a_worktree_on_a_computer_is_refused_with_a_plain_line_that_says_where_to_do_it(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-computer");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| {
        ws.machine = Some("devbox".to_string());
        ws.run_command(Command::ClearBuildOutput, window_, cx);
    })).unwrap();
    cx.run_until_parked();
    let told = window.told.borrow().clone();
    assert_eq!(
        told.last().map(String::as_str),
        Some("A Worktree on the Computer devbox is cleared from there: run cursio worktree clear-build NAME --machine devbox in a terminal.")
    );
    assert!(task.join("target").exists(), "nothing was touched");
}

#[gpui_kit::test]
fn the_russian_line_for_a_worktree_on_a_computer_names_the_same_command_and_puts_no_marks_round_it(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let base = Scratch::new("clear-computer-ru");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| {
        ws.machine = Some("devbox".to_string());
        ws.run_command(Command::ClearBuildOutput, window_, cx);
    })).unwrap();
    cx.run_until_parked();
    let told = window.told.borrow().clone();
    let words = told.last().expect("the line is told");
    // The command is what a person types, the same in both languages, and a line of the window has no marks round it for the terminal to take as a part of it.
    assert!(words.contains("cursio worktree clear-build NAME --machine devbox"), "{words}");
    assert!(!words.contains('`'), "{words}");
    assert!(words.chars().any(|letter| matches!(letter, '\u{430}'..='\u{44f}')), "the line is in Russian: {words}");
    assert!(task.join("target").exists(), "nothing was touched");
}

#[gpui_kit::test]
fn the_card_of_a_task_has_its_sizes_after_one_look_and_a_folder_that_is_no_task_has_none(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-card");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| {
        ws.build_look(&task, cx);
        ws.build_look(&project, cx);
        assert!(ws.build_card_line(&task).is_none(), "nothing is known before the measuring ends: drawing never measures");
    })).unwrap();
    cx.run_until_parked();
    let (of_task, of_project) = cx.update(|cx| {
        let ws = window.workspace.read(cx);
        (ws.build_card_line(&task), ws.build_card_line(&project))
    });
    assert!(of_task.as_deref().is_some_and(|line| line.starts_with("Worktree ") && line.contains(", build output ")), "{of_task:?}");
    assert_eq!(of_project, None, "the project is no Task's Worktree");
}

/// What the poll of the window would have told of the branch of `root`: two commits of its own and no pull request, so that the Branch view has
/// its one line, and a list of the files that the branch changed (empty: the line is there with no file in it).
fn tell_branch(ws: &mut Workspace, root: &Path) {
    let row = |oid: &str, subject: &str, lane: &str, fork: bool| {
        serde_json::json!({ "oid": oid, "short": oid, "subject": subject, "author": "A", "time": 1_800_000_000, "lane": lane, "parents": [], "refs": [], "fork": fork })
    };
    let rows = vec![row("aaa1111", "Fix the build", "branch", false), row("ccc3333", "Start", "base", true)];
    let graph: crate::gitops::Graph =
        serde_json::from_value(serde_json::json!({ "base": "main", "branch": "cursio/fix", "rows": rows, "earlier": 0, "capped": false })).unwrap();
    let mut folder = ship::branch::Folder::new(Some("cursio/fix".to_string()));
    folder.pr = Some(Ok(None));
    folder.graph = Some(Ok(graph));
    ws.files.card.ship.folders.insert(root.to_path_buf(), folder);
    let status = crate::gitops::Status { branch: crate::gitops::Branch::default(), files: Vec::new(), more: 0 };
    let changes = crate::gitops::BranchChanges { base: "main".to_string(), merge_base: "ccc3333".to_string(), files: Vec::new(), more: 0, counts: None };
    ws.files.card.ship.read =
        Some(ship::Read { root: root.to_path_buf(), status, branch_changes: Some(changes), at: std::time::Instant::now(), of: Vec::new(), settled: Vec::new() });
}

#[gpui_kit::test]
fn the_card_draws_the_room_under_the_branch_views_one_line_for_a_task_and_nothing_for_the_project(cx: &mut TestAppContext) {
    let base = Scratch::new("clear-card-drawn");
    let (project, task) = project_with_built_task(base.create());
    let window = opened(cx, &project, &task);
    window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| {
        ws.build_look(&task, cx);
        ws.build_look(&project, cx);
    })).unwrap();
    cx.run_until_parked();
    // The panel at the right shows the Branch scope of the folder that it is given, which the window has already heard the branch of.
    let mut show = |root: &Path| {
        window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| {
            ws.files.tree = Some(files::Tree::new(root.to_path_buf()));
            ws.files.open = true;
            ws.files.card.view = card::View::Changes;
            ws.files.card.changes_scope = card::ReviewScope::BranchVsBase;
            tell_branch(ws, root);
            cx.notify();
        })).expect("the window is open");
        cx.run_until_parked();
        spots(cx, window.handle, "worktree-size-card")
    };
    let of_task = show(&task);
    let row = of_task.get("worktree-size-card").unwrap_or_else(|| panic!("the card of the task has its row: {of_task:?}"));
    assert!(row[2] > 100.0 && row[3] > 10.0, "a quiet row that has room for its words: {row:?}");
    let of_project = show(&project);
    assert!(of_project.is_empty(), "the project's folder is no Task's Worktree and has no row: {of_project:?}");
}
