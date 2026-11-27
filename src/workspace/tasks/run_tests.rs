//! Run it, in a window of GPUI's test platform with a real project and a real Task in a scratch folder (b1720): the palette lists a task's own commands where the project has them and
//! nowhere else, a Run types the project's command with the Task's port into a new tab behind the one in front, a second start goes into the same tab on the same port, two Tasks do not
//! take one port, the Browser opens beside the pane that asked when the server listens and the person stays where they were, and Stop ends it. The facts themselves are read beside their
//! code (`worktree/run_tests.rs`).

use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit::window;
use crate::worktree::run::{self, Action, Run};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::fs;
use std::process::Command as Process;
use std::rc::Rc;

/// The pane that stands in the project, and the one that stands in the task.
const IN_PROJECT: PaneId = 50;
const IN_TASK: PaneId = 51;

const ALL_THREE: &str = r#"{"scripts": {"dev": "vite", "test": "vitest", "build": "vite build"}}"#;
const TASK_COMMANDS: [Command; 4] = [Command::RunTask, Command::TestTask, Command::BuildTask, Command::StopTaskRun];

/// What a Run types for the dev command of `ALL_THREE` on `port`: the command with `PORT` set for it, in the words of the shell that a pane starts (`os_shell::typed_form`): a POSIX shell says
/// `env PORT=30412 npm run dev`, `cmd` says `set "PORT=30412" && npm run dev`. How each shell says it is read beside the code (`worktree/run_tests.rs`); this file reads which line is typed.
fn dev_line(port: u16) -> String {
    use crate::os_shell::Typed as _;
    crate::os_shell::typed_form().with_variable("PORT", &port.to_string(), "npm run dev").expect("the dev command has a spelling in the shell of the pane")
}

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

/// A project on `main` whose `package.json` says `manifest` (none when it is empty), and a task of Cursio's in it, `fix`. Gives the project's folder and the task's.
fn project_with_task(base: &Path, manifest: &str) -> (PathBuf, PathBuf) {
    git(base, &["init", "-q", "-b", "main", "project"]);
    let project = crate::os_fs::canonical(base.join("project")).expect("the project");
    if !manifest.is_empty() {
        fs::write(project.join("package.json"), manifest).unwrap();
    }
    fs::write(project.join("main.js"), "// start\n").unwrap();
    git(&project, &["add", "."]);
    git(&project, &["commit", "-q", "-m", "start"]);
    let task = base.join("project-worktrees").join("fix");
    git(&project, &["worktree", "add", "-q", "-b", "cursio/fix", &task.display().to_string()]);
    (project, crate::os_fs::canonical(&task).expect("the task"))
}

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    told: Rc<RefCell<Vec<String>>>,
    task: PathBuf,
}

/// A big window with a tab in the project and a tab in the task (the one in front), and what the window said in a line at its foot. The Browser is as it is in the first moments of a
/// window that wants it: nothing looks for the person's own browser, and a page that is asked for is kept for it.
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
                ws.browser_being_reached();
            })
        })
        .expect("the window is open");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(800.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    Opened { _guard: guard, handle, workspace, told, task: task.to_path_buf() }
}

fn run_command(cx: &mut TestAppContext, window: &Opened, command: Command) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.run_command(command, window_, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Which of the task's four commands the palette lists, in its order.
fn listed(cx: &mut TestAppContext, window: &Opened) -> Vec<Command> {
    cx.update(|cx| {
        window
            .workspace
            .read(cx)
            .palette_entries(cx)
            .iter()
            .filter_map(|entry| match entry.choice {
                Choice::Command(command) if TASK_COMMANDS.contains(&command) => Some(command),
                _ => None,
            })
            .collect()
    })
}

fn said(window: &Opened) -> Vec<String> {
    window.told.borrow().clone()
}

fn the_run(cx: &mut TestAppContext, window: &Opened, action: Action) -> Option<Run> {
    cx.update(|cx| window.workspace.read(cx).task_runs.get(&window.task, action).cloned())
}

/// The line that the pane was made with.
fn typed(cx: &mut TestAppContext, window: &Opened, pane: PaneId) -> Option<String> {
    cx.update(|cx| window.workspace.read(cx).panes.get(&pane).and_then(|held| held.terminal.read(cx).initial_command().map(str::to_string)))
}

fn tab_names(cx: &mut TestAppContext, window: &Opened) -> Vec<Option<String>> {
    cx.update(|cx| window.workspace.read(cx).tabs.iter().map(|tab| tab.name.clone()).collect())
}

/// The pane that has the keyboard in the tab in front, and how many tabs there are.
fn in_front(cx: &mut TestAppContext, window: &Opened) -> (PaneId, usize) {
    cx.update(|cx| {
        let ws = window.workspace.read(cx);
        (ws.tabs[ws.active].focused, ws.tabs.len())
    })
}

/// The number after `port ` in the line that said a start.
fn port_of(words: &str) -> u16 {
    let after = words.split("port ").nth(1).expect("the line names a port");
    after.chars().take_while(char::is_ascii_digit).collect::<String>().parse().expect("a number")
}

/// The window is told that the pane `pane` listens on `ports`, as the server's look at its programs would, and the clock goes on for one look.
fn listens(cx: &mut TestAppContext, window: &Opened, pane: PaneId, ports: &[u16]) {
    let ports = ports.to_vec();
    cx.update(|cx| window.workspace.update(cx, |ws, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.ports = ports)));
    cx.executor().advance_clock(run::LOOK_EVERY);
    cx.run_until_parked();
    settle(cx, window.handle);
}

fn browser_panes(cx: &mut TestAppContext, window: &Opened) -> usize {
    cx.update(|cx| {
        let ws = window.workspace.read(cx);
        ws.panes.keys().filter(|id| ws.is_browser_pane(**id)).count()
    })
}

#[gpui_kit::test]
fn the_palette_lists_a_tasks_commands_where_the_project_has_them_and_stop_only_while_a_server_is_up(cx: &mut TestAppContext) {
    let base = Scratch::new("run-palette");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    assert_eq!(listed(cx, &window), [Command::RunTask, Command::TestTask, Command::BuildTask], "the three that the project has, and no Stop: nothing runs");
    run_command(cx, &window, Command::RunTask);
    assert_eq!(listed(cx, &window), TASK_COMMANDS, "a dev server is coming up: Stop is there too");
    run_command(cx, &window, Command::StopTaskRun);
    assert_eq!(listed(cx, &window), [Command::RunTask, Command::TestTask, Command::BuildTask], "stopped: it is gone again");
}

#[gpui_kit::test]
fn a_project_that_has_only_some_of_the_commands_lists_only_those(cx: &mut TestAppContext) {
    let base = Scratch::new("run-some");
    let (project, task) = project_with_task(base.create(), r#"{"scripts": {"start": "node main.js", "lint": "eslint ."}}"#);
    let window = opened(cx, &project, &task);
    assert_eq!(listed(cx, &window), [Command::RunTask], "`start` is a dev command, and the project has no test and no build");
}

#[gpui_kit::test]
fn a_tab_that_is_in_no_task_lists_none_of_them_and_says_so_if_one_is_run(cx: &mut TestAppContext) {
    let base = Scratch::new("run-project");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| {
        ws.active = 0;
        ws.focus_current(window_, cx);
    })).unwrap();
    assert!(listed(cx, &window).is_empty(), "a tab in the project is in no task");
    run_command(cx, &window, Command::RunTask);
    assert_eq!(said(&window).last().map(String::as_str), Some("This tab is not in a task that Cursio made."));
    assert_eq!(in_front(cx, &window).1, 2, "nothing was started");
}

#[gpui_kit::test]
fn a_task_whose_project_has_no_dev_command_is_told_so_and_nothing_starts(cx: &mut TestAppContext) {
    let base = Scratch::new("run-none");
    let (project, task) = project_with_task(base.create(), r#"{"scripts": {"lint": "eslint ."}}"#);
    let window = opened(cx, &project, &task);
    assert!(listed(cx, &window).is_empty(), "nothing to run is nothing to list");
    run_command(cx, &window, Command::RunTask);
    assert_eq!(
        said(&window).last().map(String::as_str),
        Some("There is no dev command in this project: a script, target or service named dev, start or serve gives one")
    );
    assert_eq!(in_front(cx, &window).1, 2, "no tab was made, and nothing was typed anywhere");
    assert!(the_run(cx, &window, Action::Run).is_none());
}

#[gpui_kit::test]
fn a_run_types_the_dev_command_with_the_ports_of_the_task_into_a_new_tab_behind_the_one_in_front(cx: &mut TestAppContext) {
    let base = Scratch::new("run-start");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let words = said(&window).last().cloned().expect("the window said what it started");
    let port = port_of(&words);
    assert_eq!(words, format!("Started dev in fix on port {port}"));
    assert!((run::PORT_FIRST..run::PORT_FIRST + run::PORT_SLOTS).contains(&port), "a port of the block for tasks: {port}");
    assert_eq!(in_front(cx, &window), (IN_TASK, 3), "a tab was made, and the person is where they were, in the same tab with the keyboard in the same pane");
    assert!(tab_names(cx, &window).contains(&Some("dev \u{b7} fix".to_string())), "the tab says the command and the task: {:?}", tab_names(cx, &window));
    let started = the_run(cx, &window, Action::Run).expect("the window kept the start");
    assert_eq!((started.port, started.from, started.waiting, started.service.as_str()), (Some(port), IN_TASK, true, "dev"));
    assert_eq!(typed(cx, &window, started.pane).as_deref(), Some(format!("{}\r", dev_line(port)).as_str()), "the project's own command, with the task's port in PORT");
    let folder = cx.update(|cx| window.workspace.read(cx).panes[&started.pane].terminal.read(cx).cwd.clone());
    assert_eq!(folder.as_deref(), Some(window.task.as_path()), "it runs in the task's own Worktree and not in the project");
}

#[gpui_kit::test]
fn a_second_run_goes_into_the_same_tab_after_ctrl_c_on_the_same_port(cx: &mut TestAppContext) {
    let base = Scratch::new("run-again");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let first = the_run(cx, &window, Action::Run).expect("a start");
    run_command(cx, &window, Command::RunTask);
    let again = the_run(cx, &window, Action::Run).expect("a start");
    assert_eq!((again.pane, again.port), (first.pane, first.port), "the same tab and the same port: the person's bookmark of the page is still the page");
    assert_eq!(in_front(cx, &window).1, 3, "no second tab");
    let port = first.port.expect("a port");
    let written = cx.update(|cx| window.workspace.read(cx).panes[&first.pane].terminal.read(cx).written_bytes());
    assert_eq!(written.last().map(Vec::as_slice), Some(format!("\x03{}\r", dev_line(port)).as_bytes()), "Ctrl-C, and the line again");
    assert_eq!(said(&window).last().cloned(), Some(format!("Restarted dev in fix on port {port}")));
}

#[gpui_kit::test]
fn test_and_build_start_the_commands_as_they_are_in_tabs_of_their_own_with_no_port(cx: &mut TestAppContext) {
    let base = Scratch::new("run-test-build");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::TestTask);
    run_command(cx, &window, Command::BuildTask);
    let (test, build) = (the_run(cx, &window, Action::Test).expect("a test run"), the_run(cx, &window, Action::Build).expect("a build run"));
    assert_eq!(typed(cx, &window, test.pane).as_deref(), Some("npm run test\r"));
    assert_eq!(typed(cx, &window, build.pane).as_deref(), Some("npm run build\r"));
    assert_eq!((test.port, build.port, test.waiting, build.waiting), (None, None, false, false), "no port, and nothing waits for a page");
    assert_ne!(test.pane, build.pane, "each has a tab of its own");
    let names = tab_names(cx, &window);
    assert!(names.contains(&Some("test \u{b7} fix".to_string())) && names.contains(&Some("build \u{b7} fix".to_string())), "{names:?}");
    assert_eq!(said(&window).last().map(String::as_str), Some("Started build in fix"));
    assert_eq!(in_front(cx, &window), (IN_TASK, 4), "the person is where they were");
}

#[gpui_kit::test]
fn a_task_keeps_off_the_port_that_another_task_has(cx: &mut TestAppContext) {
    let base = Scratch::new("run-ports");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    let own = run::PORT_FIRST + run::slot_of(&task);
    // Another task's dev server is up on this task's own port, in a tab that is there.
    let other = PathBuf::from("/work/other-task");
    cx.update(|cx| {
        window.workspace.update(cx, |ws, _| {
            ws.task_runs.put(other, Action::Run, Run { pane: IN_PROJECT, from: IN_PROJECT, port: Some(own), service: "dev".to_string(), waiting: false });
        })
    });
    run_command(cx, &window, Command::RunTask);
    let port = the_run(cx, &window, Action::Run).and_then(|started| started.port).expect("a port");
    assert_ne!(port, own, "the port of the other task is not taken");
    assert!((run::PORT_FIRST..run::PORT_FIRST + run::PORT_SLOTS).contains(&port));
}

#[gpui_kit::test]
fn the_browser_opens_beside_the_pane_that_asked_when_the_server_listens_and_the_person_stays_where_they_were(cx: &mut TestAppContext) {
    let base = Scratch::new("run-browser");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let started = the_run(cx, &window, Action::Run).expect("a start");
    let port = started.port.expect("a port");
    assert_eq!(browser_panes(cx, &window), 0);
    listens(cx, &window, started.pane, &[]);
    assert_eq!(browser_panes(cx, &window), 0, "it does not listen yet: the page waits");
    listens(cx, &window, started.pane, &[port]);
    assert_eq!(browser_panes(cx, &window), 1, "it listens: the page is open");
    assert_eq!(said(&window).last().cloned(), Some(format!("fix is up on port {port}: opened in the Browser")));
    assert_eq!(in_front(cx, &window).0, IN_TASK, "the keyboard is where it was: the person may have been typing");
    assert_eq!(cx.update(|cx| window.workspace.read(cx).active), 1, "and so is the tab");
    assert!(!the_run(cx, &window, Action::Run).expect("the start").waiting, "once for each start");
    listens(cx, &window, started.pane, &[port]);
    assert_eq!(browser_panes(cx, &window), 1, "no second page");
}

#[gpui_kit::test]
fn a_server_that_does_not_read_port_is_opened_on_the_port_it_listens_on(cx: &mut TestAppContext) {
    let base = Scratch::new("run-vite");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let started = the_run(cx, &window, Action::Run).expect("a start");
    listens(cx, &window, started.pane, &[24678, 5173]);
    assert_eq!(said(&window).last().map(String::as_str), Some("fix is up on port 5173: opened in the Browser"), "the lowest port that the server listens on");
    assert_eq!(browser_panes(cx, &window), 1);
}

#[gpui_kit::test]
fn a_server_that_is_up_on_its_port_before_the_pane_has_listed_it_is_found_there(cx: &mut TestAppContext) {
    let base = Scratch::new("run-found");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let started = the_run(cx, &window, Action::Run).expect("a start");
    let port = started.port.expect("a port");
    let _server = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the task's port is free to listen on");
    listens(cx, &window, started.pane, &[]);
    assert_eq!(browser_panes(cx, &window), 1, "the pane's list of ports is empty, and a connection is taken on the port that was asked for");
    assert_eq!(said(&window).last().cloned(), Some(format!("fix is up on port {port}: opened in the Browser")));
}

#[gpui_kit::test]
fn the_browser_is_not_opened_over_another_tab_that_the_person_went_to(cx: &mut TestAppContext) {
    let base = Scratch::new("run-away");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let started = the_run(cx, &window, Action::Run).expect("a start");
    let port = started.port.expect("a port");
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.select_tab_at(0, window_, cx))).unwrap();
    listens(cx, &window, started.pane, &[port]);
    assert_eq!(browser_panes(cx, &window), 0, "nothing is opened over what the person is doing");
    assert_eq!(said(&window).last().cloned(), Some(format!("fix is up on port {port}: open localhost:{port} in the Browser")));
    assert_eq!(cx.update(|cx| window.workspace.read(cx).active), 0, "and the person was not moved");
}

#[gpui_kit::test]
fn stop_ends_the_dev_server_with_ctrl_c_and_nothing_waits_for_it_after(cx: &mut TestAppContext) {
    let base = Scratch::new("run-stop");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    run_command(cx, &window, Command::RunTask);
    let started = the_run(cx, &window, Action::Run).expect("a start");
    run_command(cx, &window, Command::StopTaskRun);
    let written = cx.update(|cx| window.workspace.read(cx).panes[&started.pane].terminal.read(cx).written_bytes());
    assert_eq!(written.last().map(Vec::as_slice), Some(&b"\x03"[..]), "Ctrl-C into the tab of the server");
    assert_eq!(said(&window).last().map(String::as_str), Some("Stopped dev in fix"));
    assert!(!the_run(cx, &window, Action::Run).expect("the start").waiting, "the page is not waited for any more");
    listens(cx, &window, started.pane, &[started.port.expect("a port")]);
    assert_eq!(browser_panes(cx, &window), 0, "a server that comes up after it was stopped is not opened");
    // The server has ended: the pane lists no port any more, and a second Stop has nothing to end.
    listens(cx, &window, started.pane, &[]);
    let typed_before = cx.update(|cx| window.workspace.read(cx).panes[&started.pane].terminal.read(cx).written_bytes().len());
    run_command(cx, &window, Command::StopTaskRun);
    assert_eq!(said(&window).last().map(String::as_str), Some("Nothing runs in fix from here"), "a second Stop with nothing up says so");
    let typed_after = cx.update(|cx| window.workspace.read(cx).panes[&started.pane].terminal.read(cx).written_bytes().len());
    assert_eq!(typed_after, typed_before, "and types nothing");
}

#[gpui_kit::test]
fn the_menu_of_a_pane_in_a_task_has_a_line_for_each_command_and_a_press_starts_it(cx: &mut TestAppContext) {
    let base = Scratch::new("run-menu");
    let (project, task) = project_with_task(base.create(), ALL_THREE);
    let window = opened(cx, &project, &task);
    let keys = |cx: &mut TestAppContext, pane: PaneId| -> Vec<String> {
        cx.update(|cx| {
            window.workspace.read(cx).header_menu_rows(pane, cx).into_iter().map(|(_, key, _, _)| key).filter(|key| key.starts_with("task-")).collect()
        })
    };
    assert_eq!(keys(cx, IN_TASK), ["task-run", "task-test", "task-build"], "a line for each command that the project has, and no Stop");
    assert!(keys(cx, IN_PROJECT).is_empty(), "a pane in the project is in no task");
    window
        .handle
        .update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.header_menu_do(pane_view::HeaderMenuDo::RunTask(Action::Run), IN_TASK, window_, cx)))
        .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(in_front(cx, &window).1, 3, "the line started the dev server in a tab of its own");
    assert_eq!(keys(cx, IN_TASK), ["task-run", "task-test", "task-build", "task-stop"], "and Stop is there while it is up");
    window
        .handle
        .update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.header_menu_do(pane_view::HeaderMenuDo::StopTaskRun, IN_TASK, window_, cx)))
        .expect("the window is open");
    assert_eq!(said(&window).last().map(String::as_str), Some("Stopped dev in fix"));
}
