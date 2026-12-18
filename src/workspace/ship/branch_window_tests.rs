//! The chip over the field and the Branch view, in windows of GPUI's test platform: a Thread in a folder of the test's own (real git, so the
//! graph and the probe are what git says), a stand-in `gh` that keeps every call it gets (the real `gh` is never run and GitHub is never
//! reached: `gitops::use_gh_in_tests` puts the stand-in where `program()` finds it), and the window's own poll of the folder. What is pinned:
//! the chip says where the branch stands and a folder is asked once however many Threads are in it; no chip where GitHub cannot be asked
//! or the folder is no repository; the chip opens the Branch view in the panel where the panel has room and as a popover from itself where
//! it has not; each state has the one button that its door is, and `Merge` is never there while anything holds the pull request back.

use super::*;
use crate::chat_ui::BranchChip;
#[cfg(unix)]
use crate::chat_ui::BranchTone;
use crate::gitops::{Check, CheckState, Checks, Mergeable, PrState};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, spots};
#[cfg(unix)]
use crate::workspace::tasks::Dialog;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, point, size};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

const PANE: PaneId = 61;
#[cfg(unix)]
const SECOND: PaneId = 62;

// How the popover from the chip is put away: a press beside it, the chip pressed again, a wheel (`fix150`, b471).
#[path = "branch_popover_press_tests.rs"]
mod popover_press_tests;

// ---- a stand-in gh ---------------------------------------------------------------------------------------------------------------------

/// What `gh pr view --json statusCheckRollup` prints for a check run.
#[cfg(unix)]
fn run_of(name: &str, status: &str, conclusion: &str) -> String {
    format!(
        r#"{{"__typename":"CheckRun","completedAt":"2026-10-21T08:03:00Z","conclusion":"{conclusion}","detailsUrl":"https://github.com/o/r/actions/runs/1/job/{name}","name":"{name}","startedAt":"2026-10-21T08:00:00Z","status":"{status}","workflowName":"CI"}}"#
    )
}

/// What `gh pr view` prints for pull request `number` of the branch `head`.
#[cfg(unix)]
fn view_of(number: u64, head: &str, mergeable: &str, checks: &[String]) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"{head}","isDraft":false,"mergeable":"{mergeable}","number":{number},"reviewDecision":"","state":"OPEN","statusCheckRollup":[{}],"title":"Rename parse to read","url":"https://github.com/o/r/pull/{number}"}}"#,
        checks.join(",")
    )
}

#[cfg(unix)]
fn passed() -> Vec<String> {
    ["build", "test", "clippy"].map(|name| run_of(name, "COMPLETED", "SUCCESS")).to_vec()
}

/// A `gh` of the test's own, in a folder of its own: `pr view` prints what the file `view` has, or says what `view-err` has and ends with 1
/// (and where there is neither, that there is no pull request), and anything else is refused. Every call is kept, a call to a line.
#[cfg(unix)]
struct StandIn {
    dir: PathBuf,
}

#[cfg(unix)]
impl StandIn {
    #[cfg(unix)]
    fn new(name: &str) -> StandIn {
        let dir = temp().join(format!("cursio-branch-gh-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let script = [
            "#!/bin/sh",
            "D=\"$(dirname \"$0\")/..\"",
            "echo \"$*\" >> \"$D/calls\"",
            "case \"$1 $2\" in",
            "  \"pr view\")",
            "    [ -f \"$D/view\" ] && { cat \"$D/view\"; exit 0; }",
            "    [ -f \"$D/view-err\" ] && { cat \"$D/view-err\" >&2; exit 1; }",
            "    echo 'no pull requests found for branch \"feature\"' >&2; exit 1 ;;",
            // `pr ready` says what `ready-err` has and ends with 1, or makes `view-after` what `pr view` prints from then on.
            "  \"pr ready\")",
            "    [ -f \"$D/ready-err\" ] && { cat \"$D/ready-err\" >&2; exit 1; }",
            "    [ -f \"$D/view-after\" ] && cp \"$D/view-after\" \"$D/view\"",
            "    exit 0 ;;",
            // `pr edit` keeps what came to it on standard input (`edit-input`, where the call names `--body-file=-`) and then acts as `pr ready` does, with `edit-err`.
            "  \"pr edit\")",
            "    case \"$*\" in *--body-file=-*) cat > \"$D/edit-input\" ;; esac",
            "    [ -f \"$D/edit-err\" ] && { cat \"$D/edit-err\" >&2; exit 1; }",
            "    [ -f \"$D/view-after\" ] && cp \"$D/view-after\" \"$D/view\"",
            "    exit 0 ;;",
            "esac",
            "echo \"stand-in gh: not supported: $*\" >&2",
            "exit 2",
            "",
        ]
        .join("\n");
        crate::testkit::stage::executable(&dir.join("bin/gh"), script);
        crate::testkit::gitops::use_gh_in_tests(Some(dir.join("bin/gh")));
        StandIn { dir }
    }

    fn view(&self, json: &str) {
        fs::write(self.dir.join("view"), json).unwrap();
    }

    /// Each call the stand-in has had, as one line of its arguments.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn looks(&self) -> usize {
        self.calls().iter().filter(|call| call.starts_with("pr view")).count()
    }

    /// What `pr view` prints once `pr ready` has gone through.
    fn after(&self, json: &str) {
        fs::write(self.dir.join("view-after"), json).unwrap();
    }

    /// From now on `pr ready` is refused with these words.
    fn refuse_ready(&self, words: &str) {
        fs::write(self.dir.join("ready-err"), words).unwrap();
    }

    /// The calls that told GitHub to change the draft state.
    fn readies(&self) -> Vec<String> {
        self.calls().into_iter().filter(|call| call.starts_with("pr ready")).collect()
    }

    /// The calls that told GitHub to change the title or the description.
    fn edits(&self) -> Vec<String> {
        self.calls().into_iter().filter(|call| call.starts_with("pr edit")).collect()
    }

    /// What the last of them sent as the description.
    fn edit_input(&self) -> Option<String> {
        fs::read_to_string(self.dir.join("edit-input")).ok()
    }

    /// From now on `pr edit` is refused with these words.
    fn refuse_edit(&self, words: &str) {
        fs::write(self.dir.join("edit-err"), words).unwrap();
    }

    /// From now on `pr edit` goes through again.
    fn allow_edit(&self) {
        let _ = fs::remove_file(self.dir.join("edit-err"));
    }
}

#[cfg(unix)]
impl Drop for StandIn {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A machine that has no `gh` at all.
struct NoGh;

impl NoGh {
    fn new() -> NoGh {
        crate::testkit::gitops::use_gh_in_tests(None);
        NoGh
    }
}

impl Drop for NoGh {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
    }
}

// ---- folders ---------------------------------------------------------------------------------------------------------------------------

/// The folder of the temp area with its links resolved: the window finds a folder by the path it is given, and the temp folder of a Mac is a
/// link. (`os_fs::canonical`: on Windows `canonicalize` puts `\\?\` in front of the drive, which git reads as the name of a host in the place of a remote.)
fn temp() -> PathBuf {
    crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir())
}

/// Runs git for a test's own setup, as nobody in particular and with no hooks of whoever runs the tests, and no signing of a commit or of a tag (a
/// person whose tags are all signed has `git tag` ask for a message, b988).
fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project on `main` with the branch `feature` one commit ahead of it, checked out. With `clash` the base has a commit too, after the
/// fork, that changes the same line of `a.txt` the other way, so that the two do not merge.
fn project(name: &str, clash: bool) -> PathBuf {
    let dir = temp().join(format!("cursio-branch-view-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["switch", "-q", "-c", "feature"]);
    fs::write(dir.join("a.txt"), "two\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "Change the line"]);
    if clash {
        git(&dir, &["switch", "-q", "main"]);
        fs::write(dir.join("a.txt"), "three\n").unwrap();
        git(&dir, &["commit", "-q", "-am", "Change the same line the other way"]);
        git(&dir, &["switch", "-q", "feature"]);
    }
    dir
}

/// A project on `main` and a task of Cursio's in it: a linked worktree on `cursio/fix-parser` with two commits of its own (the name of the
/// branch is how `worktree::made_in` knows a task). Gives the folder everything is in, and the task.
#[cfg(unix)]
fn task(name: &str) -> (PathBuf, PathBuf) {
    let base = temp().join(format!("cursio-branch-task-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let (project, task) = (base.join("project"), base.join("task"));
    fs::create_dir_all(&project).unwrap();
    git(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("a.txt"), "one\n").unwrap();
    git(&project, &["add", "a.txt"]);
    git(&project, &["commit", "-q", "-m", "Start"]);
    git(&project, &["worktree", "add", "-q", "-b", "cursio/fix-parser", &task.display().to_string()]);
    for step in 1..=2 {
        fs::write(task.join("a.txt"), format!("step {step}\n")).unwrap();
        git(&task, &["commit", "-q", "-am", &format!("Step {step}")]);
    }
    (base, task)
}

// ---- a window with Threads --------------------------------------------------------------------------------------------------------------

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

/// What a program that began a conversation in `cwd` would have told: the pane shows a Thread. What a Thread has written is kept under its
/// session, so each has its own and the tests do not read each other's words.
fn conversation(pane: PaneId, cwd: &Path) -> [crate::chat::Event; 2] {
    let name = cwd.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready: true, session: Some(format!("branch-view-{pane}-{name}")) },
    ]
}

/// A window of `window` points with one tab that holds a Thread for each of `threads`, all in `folder`. `polling` lets the window ask GitHub
/// and git for the folder, as it does; without it the test says what the window knows (`tell`).
fn scene(cx: &mut TestAppContext, window: (f32, f32), folder: &Path, threads: &[PaneId], polling: bool) -> Scene {
    let guard = crate::probe::lock_window();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(gpui_kit::px(0.0), gpui_kit::px(0.0)), size(gpui_kit::px(window.0), gpui_kit::px(window.1))))),
        ..Default::default()
    };
    let ids = threads.to_vec();
    let nowhere = temp().join("cursio-branch-view-no-such-folder").display().to_string();
    let (handle, workspace) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                // The scan of the window must not read the folders of the Mac the test runs on, nor what it remembers of its projects.
                ws.config.project_roots = vec![nowhere];
                ws.projects.recents = projects::Recents::new(&[]);
                ws.files.card.ship.branches_on = polling;
                tab_of(&mut ws, &ids, "work", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update(|cx| {
        for id in threads {
            let terminal = workspace.read(cx).panes[id].terminal.clone();
            let cwd = folder.to_path_buf();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&conversation(*id, &cwd), cx);
                terminal.cwd = Some(cwd);
            });
        }
    });
    cx.run_until_parked();
    Scene { _guard: guard, handle, workspace }
}

/// One frame of the window, a little time after the last one, and what was asked away from the window comes back.
fn frame(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Frames until `done` says so: the folder of a pane is found, then asked, and each comes back between frames.
fn until(cx: &mut TestAppContext, scene: &Scene, what: &str, done: impl Fn(&Workspace) -> bool) {
    for _ in 0..16 {
        frame(cx, scene);
        if cx.update(|cx| done(scene.workspace.read(cx))) {
            return;
        }
    }
    panic!("{what}");
}

/// Frames until the control of this name is drawn, and what is drawn under its prefix then.
fn show(cx: &mut TestAppContext, scene: &Scene, prefix: &str, name: &str) -> BTreeMap<String, [f32; 4]> {
    for _ in 0..16 {
        frame(cx, scene);
        let found = spots(cx, scene.handle, prefix);
        if found.contains_key(name) {
            return found;
        }
    }
    panic!("{name} is not drawn; what is: {:?}", drawn(cx, scene.handle, prefix));
}

fn chip_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<BranchChip> {
    cx.update(|cx| scene.workspace.read(cx).branch_chip_of(pane))
}

/// What the window says is the folder of the Thread.
fn folder_of(cx: &mut TestAppContext, scene: &Scene) -> PathBuf {
    cx.update(|cx| scene.workspace.read(cx).branch_folder_of(PANE)).expect("the Thread is in a git folder")
}

/// The chip over the field is pressed, as the mouse does it.
fn press_chip(cx: &mut TestAppContext, scene: &Scene) {
    click(cx, scene.handle, "chat-above-", "chat-above-branch");
    cx.run_until_parked();
}

#[cfg(unix)]
fn press(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    click(cx, scene.handle, "branch-", name);
    cx.run_until_parked();
}

/// What is written on the line of the Thread in `pane`.
#[cfg(unix)]
fn line_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> String {
    cx.update(|cx| scene.workspace.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_else(|| "(no thread)".to_string()))
}

/// How many things the Thread has in it: a line that was sent would be one more.
#[cfg(unix)]
fn items_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> usize {
    cx.update(|cx| scene.workspace.read(cx).panes[&pane].terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

/// The three buttons that the foot of the Branch view can have, of those that are drawn.
fn buttons(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    drawn(cx, scene.handle, "branch-").into_iter().filter(|name| matches!(name.as_str(), "branch-create" | "branch-resolve" | "branch-merge")).collect()
}

// ---- what the window knows, said by the test -------------------------------------------------------------------------------------------

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.into(), state, workflow: None, url: None }
}

fn pr(number: u64, head: &str, checks: Vec<Check>) -> Pr {
    Pr {
        number,
        state: PrState::Open,
        url: format!("https://github.com/o/r/pull/{number}"),
        title: "Rename parse to read".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: head.into(),
        base: "main".into(),
        checks: Checks::of(checks),
        head_sha: String::new(),
    }
}

fn green() -> Vec<Check> {
    vec![check("build", CheckState::Passed), check("test", CheckState::Passed)]
}

/// Two commits of his, and the commit where the branch left `main`.
fn graph(branch: &str) -> Graph {
    let row = |oid: &str, subject: &str, lane: &str, fork: bool| {
        json!({ "oid": oid, "short": oid, "subject": subject, "author": "A", "time": 1_800_000_000, "lane": lane, "parents": [], "refs": [], "fork": fork })
    };
    let rows = vec![row("aaa1111", "Rename the entry points", "branch", false), row("bbb2222", "Fix whitespace", "branch", false), row("ccc3333", "Start", "base", true)];
    serde_json::from_value(json!({ "base": "main", "branch": branch, "rows": rows, "earlier": 0, "capped": false })).unwrap()
}

#[cfg(unix)]
fn clashing() -> Probe {
    serde_json::from_value(json!({
        "state": "conflicts", "base": "main", "hunks": 1, "many": false,
        "files": [{ "path": "a.txt", "hunks": 1, "sides": [{ "line": 1, "branch": "two", "base": "three" }] }],
    }))
    .unwrap()
}

/// The window is told what GitHub, the graph and the probe say of the folder of the Thread, as the poll would have told it.
fn tell(cx: &mut TestAppContext, scene: &Scene, pr: Option<Pr>, graph: Graph, probe: Option<Probe>) {
    let root = folder_of(cx, scene);
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let mut folder = Folder::new(graph.branch.clone());
            folder.pr = Some(Ok(pr));
            folder.graph = Some(Ok(graph));
            folder.probe = probe.map(Ok);
            ws.files.card.ship.folders.insert(root, folder);
            cx.notify();
        })
    });
}

// ---- the chip ---------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn the_chip_over_the_field_says_where_the_branch_stands_and_a_folder_is_asked_once_for_two_threads_in_it(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("chip"), project("chip", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", ""), run_of("clippy", "QUEUED", "")]));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE, SECOND], true);

    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());

    let said = chip_of(cx, &scene, PANE).expect("a chip");
    assert_eq!(said, BranchChip { words: "#13 \u{b7} 2 checks running".to_string(), tone: Some(BranchTone::Waiting) });
    assert_eq!(chip_of(cx, &scene, SECOND), Some(said), "the other Thread of the folder says the same");
    assert_eq!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.len()), 1, "one folder has one entry however many Threads are in it");
    assert_eq!(gh.looks(), 1, "and GitHub is asked once for it: {:?}", gh.calls());
    assert!(gh.calls().iter().all(|call| call.starts_with("pr view")), "it only looks: {:?}", gh.calls());
    // The chain is the words of the pane's head now (the owner's A1395), under the name that it had in the line under the card. (Its pin of 20 points, the height of that line, is deleted:
    // the line is gone, and a size of the head is a look.)
    show(cx, &scene, "chat-above-", "chat-above-branch");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_with_no_pull_request_offers_one_in_the_chip(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("offer"), project("offer", false));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);

    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());

    assert_eq!(chip_of(cx, &scene, PANE), Some(BranchChip { words: "Create pull request".to_string(), tone: None }));
    assert_eq!(gh.looks(), 1);
    let _ = fs::remove_dir_all(&repo);
}

#[gpui_kit::test]
fn there_is_no_chip_where_there_is_no_gh(cx: &mut TestAppContext) {
    let (_no_gh, repo) = (NoGh::new(), project("no-gh", false));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);

    // The folder is asked, and what comes back is that GitHub cannot be asked: the panel says why, the chip says nothing.
    until(cx, &scene, "the folder was never asked", |ws| ws.files.card.ship.folders.values().any(|folder| folder.at.is_some()));

    assert_eq!(chip_of(cx, &scene, PANE), None);
    let heard = cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.values().next().and_then(|folder| folder.pr.clone()));
    assert!(matches!(heard, Some(Err(gitops::Error::GhMissing))), "{heard:?}");
    // What the chip said of the pull request is none, and the place where the Thread works is not GitHub's: the chain stands in the head, and nothing else is named over the field.
    let over: Vec<String> = spots(cx, scene.handle, "chat-above-").into_keys().collect();
    assert_eq!(over, ["chat-above-branch"], "only the chain is named, and it is the head's");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn there_is_no_chip_and_nothing_is_asked_in_a_folder_that_is_no_repository(cx: &mut TestAppContext) {
    let (gh, plain) = (StandIn::new("plain"), temp().join(format!("cursio-branch-plain-{}", std::process::id())));
    let _ = fs::remove_dir_all(&plain);
    fs::create_dir_all(&plain).unwrap();
    gh.view(&view_of(13, "feature", "MERGEABLE", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &plain, &[PANE], true);

    for _ in 0..6 {
        frame(cx, &scene);
    }

    assert_eq!(chip_of(cx, &scene, PANE), None);
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.is_empty()), "no folder is followed");
    assert!(gh.calls().is_empty(), "GitHub is not asked about a folder that has no repository: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&plain);
}

// ---- where the Branch view opens --------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn the_chip_opens_the_branch_view_in_the_panel_where_the_panel_has_room_and_the_panel_asks_github_in_its_place(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("panel"), project("panel", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.open), "the panel is shut to begin with");

    press_chip(cx, &scene);

    let (open, view, scope, popover) = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        (ws.files.open, ws.files.card.view, ws.files.card.changes_scope, ws.files.card.ship.popover.is_some())
    });
    assert!(open, "the panel is opened");
    assert_eq!(view, card::View::Changes);
    assert_eq!(scope, card::ReviewScope::BranchVsBase, "on the branch's own scope");
    assert!(!popover, "and there is no popover where the panel is");
    let names = show(cx, &scene, "branch-", "branch-view");
    for part in ["branch-head", "branch-verdict", "branch-row-0"] {
        assert!(names.contains_key(part), "{part} is drawn; what is: {:?}", names.keys().collect::<Vec<_>>());
    }
    let at = names["branch-view"];
    assert!(at[0] >= 0.0 && at[0] + at[2] <= 1280.5, "the block is inside the window: {at:?}");
    // The rows of the list under the block are laid out by the height that the plan says, so the block must be that tall.
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("the plan that the block was drawn from");
    let told = crate::workspace::card::branch_view::height(&plan);
    assert!((at[3] - told).abs() < 1.0, "the block is as tall as the list under it was told ({told}): {at:?}");
    assert!(buttons(cx, &scene).is_empty(), "no button while the checks run: {:?}", buttons(cx, &scene));
    // While the panel is open on the folder it is the panel's poll that asks GitHub, and the folder is not asked twice for it.
    for _ in 0..4 {
        frame(cx, &scene);
    }
    assert!(gh.looks() <= 2, "one look before the panel and one by the panel, and no more: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn in_a_window_too_narrow_for_the_panel_the_chain_opens_a_popover_with_the_same_block_over_itself_and_the_panel_stays_shut(cx: &mut TestAppContext) {
    // The chain is the door in the pane's head (the owner's A1395: it stood in the line under the card from a pane of 420 points, and the head says it at every width that has room for its
    // words); a window of 480 points has no room for the panel at the right.
    let (gh, repo) = (StandIn::new("popover"), project("popover", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    let scene = scene(cx, (480.0, 700.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    let chip = show(cx, &scene, "chat-above-", "chat-above-branch")["chat-above-branch"];

    press_chip(cx, &scene);

    let (open, popover) = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        (ws.files.open, ws.files.card.ship.popover.is_some())
    });
    assert!(popover, "the Branch view is a popover from the chip");
    assert!(!open, "the panel is not opened where it would not fit");
    let names = show(cx, &scene, "branch-", "branch-view");
    assert!(names.contains_key("branch-head") && names.contains_key("branch-verdict"), "the same block: {:?}", names.keys().collect::<Vec<_>>());
    let at = names["branch-view"];
    assert!(at[0] >= 0.0 && at[0] + at[2] <= 480.5, "the popover is inside the window: {at:?}");
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("the plan that the block was drawn from");
    // The popover is a card since b123: its block has no gap of its own at the foot (the card's 12 points are there), so it is the plan's
    // height less that gap, and the card (`branch_card_window_tests`) is as tall as `card_height` says.
    let told = crate::workspace::card::branch_view::height(&plan) - 8.0;
    assert!((at[3] - told).abs() < 1.0, "the block of the popover is as tall as the plan says ({told}): {at:?}");
    // Mended to the new fact: the chip is in the head of the pane, high in the window, so there is no room over it for the card and it hangs under the chip (`card::branch_block::stand`).
    // This used to say "over the chip", and the card stood there, drawn out of the top of the window, since only its width was looked at.
    assert!(at[1] >= chip[1] + chip[3] - 0.5 && at[1] + at[3] <= 700.5, "and hangs under the chip it opened from, in the window: {at:?} under {chip:?}");

    // Escape puts it away, and the chip is where it was.
    let escape = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.ship_key(&escape, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "Escape puts the popover away");
    assert!(chip_of(cx, &scene, PANE).is_some());
    let _ = fs::remove_dir_all(&repo);
}

// ---- the one button of each state ------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn create_pull_request_in_the_panel_opens_the_sheet_that_makes_one_and_makes_none_itself(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("create"), project("create", false));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-create");
    assert_eq!(buttons(cx, &scene), ["branch-create"], "one button");

    press(cx, &scene, "branch-create");

    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.sheet.is_some()), "the sheet of the pull request is open");
    assert!(gh.calls().iter().all(|call| !call.starts_with("pr create")), "nothing is created by the press: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn resolve_conflicts_fills_the_line_of_the_agent_with_the_folder_and_never_sends_it(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("resolve"), project("resolve", true));
    gh.view(&view_of(15, "feature", "CONFLICTING", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    assert_eq!(chip_of(cx, &scene, PANE), Some(BranchChip { words: "#15 \u{b7} conflicts with main".to_string(), tone: Some(BranchTone::Waiting) }));
    let before = items_of(cx, &scene, PANE);
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-resolve");
    assert_eq!(buttons(cx, &scene), ["branch-resolve"], "one button");
    // The probe read the files: what the count says when it is rested on is both sides of the place.
    let root = folder_of(cx, &scene);
    let (title, body) = cx.update(|cx| scene.workspace.read(cx).branch_conflict_tip(&root)).expect("a hover on the count");
    assert_eq!(title, "1 conflict with main");
    assert!(body.contains("a.txt:1 yours \"two\" against main \"three\""), "{body}");
    assert!(drawn(cx, scene.handle, "branch-").contains(&"branch-conflicts".to_string()), "the count is the thing that is rested on");

    press(cx, &scene, "branch-resolve");

    let line = line_of(cx, &scene, PANE);
    assert!(line.contains(&format!("Work in {}, which is on feature.", repo.display())), "the folder is named: {line}");
    assert!(line.contains("merge main in") && line.contains("Do not push"), "{line}");
    assert!(!line.contains('{'), "no word is left as it was written: {line}");
    assert_eq!(items_of(cx, &scene, PANE), before, "the line is filled and not sent");
    assert!(gh.calls().iter().all(|call| call.starts_with("pr view")), "{:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn merge_opens_the_sheet_of_the_board_that_asks_once_more_and_merges_nothing_itself(cx: &mut TestAppContext) {
    let (gh, (base, folder)) = (StandIn::new("merge"), task("merge"));
    gh.view(&view_of(12, "cursio/fix-parser", "MERGEABLE", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &folder, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    assert_eq!(chip_of(cx, &scene, PANE), Some(BranchChip { words: "#12 \u{b7} ready to merge".to_string(), tone: Some(BranchTone::Done) }));
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-merge");
    assert_eq!(buttons(cx, &scene), ["branch-merge"], "one button");

    press(cx, &scene, "branch-merge");

    assert!(cx.update(|cx| matches!(scene.workspace.read(cx).task, Some(Dialog::Merge(_)))), "the sheet that asks once more is open");
    assert!(gh.calls().iter().all(|call| !call.starts_with("pr merge")), "the press merges nothing: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[gpui_kit::test]
fn each_state_of_the_pull_request_has_the_one_button_that_it_has_and_merge_is_never_there_while_anything_holds_it_back(cx: &mut TestAppContext) {
    let (gh, (base, folder)) = (StandIn::new("states"), task("states"));
    gh.view(&view_of(12, "cursio/fix-parser", "MERGEABLE", &passed()));
    let scene = scene(cx, (480.0, 700.0), &folder, &[PANE], false);
    until(cx, &scene, "the folder of the Thread was never found", |ws| ws.branch_folder_of(PANE).is_some());
    let head = "cursio/fix-parser";
    tell(cx, &scene, None, graph(head), None);
    frame(cx, &scene);
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-view");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "the popover is where the states are read");

    let with = |edit: &dyn Fn(&mut Pr)| {
        let mut pull = pr(12, head, green());
        edit(&mut pull);
        Some(pull)
    };
    let table: Vec<(&str, Option<Pr>, Option<Probe>, &str)> = vec![
        ("no pull request yet", None, None, "branch-create"),
        ("checks are running", Some(pr(13, head, vec![check("build", CheckState::Passed), check("test", CheckState::Pending), check("clippy", CheckState::Pending)])), None, ""),
        ("a check failed", Some(pr(14, head, vec![check("build", CheckState::Passed), check("test", CheckState::Failed)])), None, ""),
        ("conflicts", with(&|pull| pull.mergeable = Mergeable::Conflicting), Some(clashing()), "branch-resolve"),
        ("conflicts, and a check running", with(&|pull| {
            pull.mergeable = Mergeable::Conflicting;
            pull.checks = Checks::of(vec![check("test", CheckState::Pending)]);
        }), Some(clashing()), ""),
        ("changes requested", with(&|pull| pull.review = Some(crate::gitops::Review::ChangesRequested)), None, ""),
        ("a review is needed", with(&|pull| pull.review = Some(crate::gitops::Review::Required)), None, ""),
        ("a draft", with(&|pull| pull.draft = true), None, ""),
        ("GitHub is still looking for conflicts", with(&|pull| {
            pull.mergeable = Mergeable::Unknown;
            pull.checks = Checks::of(Vec::new());
        }), None, ""),
        ("merged", with(&|pull| pull.state = PrState::Merged), None, ""),
        ("closed", with(&|pull| pull.state = PrState::Closed), None, ""),
        ("nothing holds it back", with(&|_| {}), Some(Probe::Clean { base: "main".into() }), "branch-merge"),
    ];
    for (state, pull, probe, wanted) in table {
        tell(cx, &scene, pull, graph(head), probe);
        frame(cx, &scene);
        spots(cx, scene.handle, "branch-");
        assert_eq!(buttons(cx, &scene).join(","), wanted, "{state}");
    }

    // In the popover there is no panel for the sheet of a pull request to stand over, so there the button fills the line of the agent.
    tell(cx, &scene, None, graph(head), None);
    frame(cx, &scene);
    show(cx, &scene, "branch-", "branch-create");
    let before = items_of(cx, &scene, PANE);
    press(cx, &scene, "branch-create");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_none()), "the popover goes when a button was pressed");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.sheet.is_some()), "no sheet where there is no panel");
    let line = line_of(cx, &scene, PANE);
    assert!(!line.is_empty() && !line.contains('{'), "the line of the agent says what to do: {line}");
    assert_eq!(items_of(cx, &scene, PANE), before, "and is not sent");
    let _ = fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn a_folder_that_is_no_task_has_no_merge_button_even_where_nothing_holds_the_pull_request_back(cx: &mut TestAppContext) {
    let repo = project("plain-merge", false);
    let scene = scene(cx, (480.0, 700.0), &repo, &[PANE], false);
    until(cx, &scene, "the folder of the Thread was never found", |ws| ws.branch_folder_of(PANE).is_some());
    tell(cx, &scene, Some(pr(12, "feature", green())), graph("feature"), Some(Probe::Clean { base: "main".into() }));
    frame(cx, &scene);
    press_chip(cx, &scene);
    show(cx, &scene, "branch-", "branch-verdict");

    assert_eq!(buttons(cx, &scene), Vec::<String>::new(), "the Board's sheet is for the tasks Cursio made: there is no button here");
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");
    assert_eq!(plan.foot, None, "and no foot line: the row above says `ready`");
    let _ = fs::remove_dir_all(&repo);
}

#[path = "branch_mark_window_tests.rs"]
mod mark_window_tests;

#[path = "branch_card_window_tests.rs"]
mod card_window_tests;

#[path = "branch_line_window_tests.rs"]
mod line_window_tests;

#[path = "branch_loop_window_tests.rs"]
mod loop_window_tests;
#[path = "branch_door_window_tests.rs"]
mod door_window_tests;

// The line over the field that offers the next step of git (`build95_git_where_the_thread_is`) uses the stand-ins of this file.
#[path = "git_bar_window_tests.rs"]
mod git_bar_window_tests;
// The chips of the links to the project's own issues and pull requests (`g5`) use the same stand-ins and a few of that file's helpers.
#[path = "issue_chips_window_tests.rs"]
mod issue_chips_window_tests;
// The card of what a turn did in git (`b2072`) is read in windows of the same stand-ins.
#[path = "git_card_window_tests.rs"]
mod git_card_window_tests;
// The line of how the checks of that pull request ended (`b2073`).
#[path = "git_ci_window_tests.rs"]
mod git_ci_window_tests;
// The line that says whether the pull request is a draft, and its two buttons.
#[path = "branch_draft_window_tests.rs"]
mod draft_window_tests;
// The sheet in which the title and the description of the pull request are changed.
#[path = "branch_edit_window_tests.rs"]
mod edit_window_tests;
// The pull request on the row of a tab in the vertical list, and the slow look that asks for it (`b2765`).
#[path = "row_pr_window_tests.rs"]
mod row_pr_window_tests;
// The page of a commit in the Branch view and the base that the view is compared with (`b2766`).
#[path = "commit_window_tests.rs"]
mod commit_window_tests;
// The notes of a failing check under the line about the checks (b3396), read from a `gh` of their own.
#[path = "branch_notes_window_tests.rs"]
mod notes_window_tests;

#[path = "compare_window_tests.rs"]
mod compare_window_tests;
