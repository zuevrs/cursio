//! New Task stays where the person is (`open_new_task_as`, `task_places`): the sheet starts in the folder of the tab, a repository or
//! a folder with no git, and a folder with no git never turns into another repository (it used to open in the latest one). The places
//! of the sheet's project list are the repositories and the folders that were opened. A window of GPUI's test platform holds a
//! workspace with a stand-in pane whose folder the test sets; git looks at the folder away from the window, and the test lets it finish.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::process::Command;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A folder of its own in the temp folder: the one that holds the places of a test, to be removed at its end.
fn world(name: &str) -> PathBuf {
    // The temp folder of a Mac is a link (`/var` is `/private/var`): the places are told as the system tells them.
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("cursio-task-stays-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// Git, asked in `dir`, with an identity of its own (a runner has none) and no signing (a person's global settings may sign every commit
/// with a key that is not there, b988).
fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=cursio", "-c", "user.email=cursio@example.invalid", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
}

/// A repository at `dir` with a commit in it, so that a worktree can be made of it.
fn repo(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).expect("a folder");
    git(dir, &["init", "-q"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
    dir.to_path_buf()
}

/// What a sheet that was just opened is for: where it starts, the places it lists and which of them it is on, and whether it is for
/// a new worktree or for the folder itself.
#[derive(Debug, PartialEq, Eq)]
struct Sheet {
    folder: PathBuf,
    places: Vec<PathBuf>,
    on: Option<usize>,
    copy: bool,
}

/// A window with one tab, `work`, whose folder is set by the test, and in which nothing is a project yet.
fn scene(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The scan of the window must not read the folders of the Mac the test runs on: it looks nowhere.
        ws.config.project_roots = vec![std::env::temp_dir().join("cursio-task-stays-no-such-folder").display().to_string()];
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about: nothing is yet.
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// The tab of the scene is in `dir`; New Task is asked for, git looks, and the sheet is read and put away again.
fn sheet_in(cx: &mut TestAppContext, scene: &Scene, dir: &Path) -> Sheet {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&40].terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.to_path_buf()));
                ws.open_new_task(window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let read = cx.update(|cx| match &workspace.read(cx).task {
        Some(Dialog::New(form)) => {
            assert!(form.project.is_some(), "git has looked at {}", dir.display());
            Sheet { folder: form.folder.clone(), places: form.repos.clone(), on: form.repo, copy: form.copy }
        }
        _ => panic!("the sheet of a new task is not open for {}", dir.display()),
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_task(window, cx))).expect("the window is open");
    read
}

#[gpui_kit::test]
fn new_task_in_a_repository_a_folder_inside_one_a_repository_with_no_commit_and_a_folder_with_no_git_stays_in_it(cx: &mut TestAppContext) {
    let dir = world("table");
    let (app, latest, notes, bare) = (repo(&dir.join("app")), repo(&dir.join("latest")), dir.join("Notes"), dir.join("bare"));
    std::fs::create_dir_all(app.join("src/deep")).expect("a folder");
    std::fs::create_dir_all(&notes).expect("a folder");
    std::fs::create_dir_all(&bare).expect("a folder");
    git(&bare, &["init", "-q"]);
    let scene = scene(cx);
    // The latest repository is what the person worked in last: the sheet of a folder with no git must not jump there.
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.projects.recents.touch(&latest)));

    // A repository: the sheet starts in it, on its row, and is for a new worktree.
    let seen = sheet_in(cx, &scene, &app);
    assert_eq!((seen.folder.clone(), seen.on, seen.copy), (app.clone(), Some(0), true), "{seen:?}");
    assert_eq!(seen.places.first(), Some(&app));
    assert!(seen.places.contains(&latest), "the other repository is a row of the list: {seen:?}");

    // A folder inside it: the project is the repository (its row), and the sheet starts in the folder the person is in.
    let seen = sheet_in(cx, &scene, &app.join("src/deep"));
    assert_eq!((seen.folder.clone(), seen.places.first().cloned(), seen.on, seen.copy), (app.join("src/deep"), Some(app.clone()), Some(0), true), "{seen:?}");

    // A repository with no commit has nothing to make a worktree of: the sheet is for the folder itself, and it is still this one.
    let seen = sheet_in(cx, &scene, &bare);
    assert_eq!((seen.folder.clone(), seen.on, seen.copy), (bare.clone(), Some(0), false), "{seen:?}");
    assert_eq!(seen.places.first(), Some(&bare), "{seen:?}");

    // A folder with no git: the sheet starts in it, with no worktree to choose, and it did not turn into the latest repository.
    let seen = sheet_in(cx, &scene, &notes);
    assert_eq!((seen.folder.clone(), seen.on, seen.copy), (notes.clone(), Some(0), false), "{seen:?}");
    assert_eq!(seen.places.first(), Some(&notes), "its own row is the first: {seen:?}");
    assert!(seen.places.contains(&latest), "and the repository is one click away: {seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn new_task_in_a_folder_that_was_opened_lists_it_by_its_project_and_starts_where_the_person_is(cx: &mut TestAppContext) {
    let dir = world("opened");
    let (notes, latest) = (dir.join("Notes"), repo(&dir.join("latest")));
    std::fs::create_dir_all(notes.join("daily")).expect("a folder");
    let scene = scene(cx);
    cx.update(|cx| {
        scene.2.update(cx, |ws, _| {
            ws.projects.recents.touch(&latest);
            ws.projects.recents.touch(&notes);
        })
    });
    // In a folder that is in the opened one, the project is the opened folder and the sheet starts in the deeper folder.
    let seen = sheet_in(cx, &scene, &notes.join("daily"));
    assert_eq!((seen.folder.clone(), seen.places.first().cloned(), seen.on, seen.copy), (notes.join("daily"), Some(notes.clone()), Some(0), false), "{seen:?}");
    // The list holds the repository and the folder that were worked in, each once, the folder of the tab first.
    assert_eq!(seen.places, [notes.clone(), latest.clone()], "{seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn start_task_in_a_folder_with_no_git_opens_the_tab_in_the_folder_and_keeps_it_as_a_project(cx: &mut TestAppContext) {
    let dir = world("start");
    let (notes, latest) = (dir.join("Notes"), repo(&dir.join("latest")));
    std::fs::create_dir_all(&notes).expect("a folder");
    let scene = scene(cx);
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.projects.recents.touch(&latest)));
    let (_, handle, workspace) = &scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&40].terminal.update(cx, |terminal, _| terminal.cwd = Some(notes.clone()));
                ws.open_new_task(window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.create_task(window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.task.is_none(), "the sheet is gone");
        assert_eq!(ws.tabs.len(), 2, "a tab opened");
        let started = ws.panes[&ws.tabs[ws.active].focused].terminal.read(cx).cwd.clone();
        assert_eq!(started, Some(notes.clone()), "in the folder, and not in the latest repository");
        assert_eq!(ws.projects.recents.list().first(), Some(&notes), "a folder that a task was started in is a project from now on");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn new_task_in_a_window_with_no_folder_says_so_and_opens_no_sheet(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_new_task(window, cx))).expect("the window is open");
    assert!(cx.update(|cx| workspace.read(cx).task.is_none()));
    assert_eq!(*told.borrow(), ["There is no folder to make a task from."]);
}

#[test]
fn the_places_of_the_sheet_are_the_folder_first_then_what_was_worked_in_and_found_each_once_and_what_is_gone_left_out() {
    let dir = world("places");
    let (home, notes, app, found) = (dir.join("home"), dir.join("home/Notes"), repo(&dir.join("home/code/app")), repo(&dir.join("home/code/found")));
    std::fs::create_dir_all(notes.join("daily")).expect("a folder");
    std::fs::create_dir_all(app.join("sub")).expect("a folder");
    let vanished = dir.join("home/Gone");
    let recents = [vanished.clone(), notes.clone(), app.clone()];
    let scanned = [app.clone(), found.clone()];
    let places = |from: &Path| task_places(from, &recents, &scanned, Some(&home));
    // In a repository: it first, then the folder that was opened; the repository that was found; what is gone is not there.
    assert_eq!(places(&app.join("sub")), [app.clone(), notes.clone(), found.clone()]);
    // In a folder that was opened (or in one inside it): that folder first, whatever the latest repository is.
    assert_eq!(places(&notes.join("daily")), [notes.clone(), app.clone(), found.clone()]);
    // In a folder that nobody opened and that has no git: itself first, then the rest as they were.
    let plain = dir.join("home/Downloads");
    std::fs::create_dir_all(&plain).expect("a folder");
    assert_eq!(places(&plain), [plain.clone(), notes.clone(), app.clone(), found.clone()]);
    // No more than the list holds.
    let many: Vec<PathBuf> = (0..20).map(|n| dir.join(format!("home/p{n}"))).inspect(|path| std::fs::create_dir_all(path).expect("a folder")).collect();
    assert_eq!(task_places(&plain, &many, &[], Some(&home)).len(), MOST_PLACES);
    let _ = std::fs::remove_dir_all(&dir);
}
