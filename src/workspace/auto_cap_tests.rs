//! The window's look keeps the caps on the Worktrees of Tasks (b3715, `auto_clean.rs`; the rule is `worktree/cap.rs` and is pinned there against real repositories). Here a window has a
//! project with three Tasks of Cursio's that were pushed and used long ago: with a cap set, the pass that the window starts takes the one that was used longest ago, tells it in ONE line
//! and writes the history; a tab open in it keeps it; and with no cap set (what a file that says nothing has) the window takes nothing and writes nothing. The time is handed in.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::disk;
use crate::worktree::cap::{Cap, Caps, Taken, line_for};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// The time of the look: long after the Tasks were last used.
const NOW: i64 = 5_000_000;

/// The pane of the window's one tab.
const PANE: PaneId = 41;

fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new(disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A window whose one project `app` has the Tasks `a`, `b` and `c` (a Worktree each on `cursio/NAME`, one commit of its own, pushed as far as this repository knows), last used a million
/// seconds apart, `a` first.
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    dir: PathBuf,
    project: PathBuf,
    tasks: Vec<PathBuf>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// `count` is the cap on how many Worktrees of Tasks a Project keeps (`0`: none). Where there is no git here, the test is told so, as `SKIPPED`.
fn scene(cx: &mut TestAppContext, name: &str, count: u32) -> Option<Scene> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-auto-cap-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let top = dir.join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
    let init = Command::new(disk::git().expect("git")).arg("-C").arg(&top).args(["init", "-q"]).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_SYSTEM", "/dev/null").output().unwrap();
    if !init.status.success() {
        println!("SKIPPED: {name}: git would not make a repository here: {}", String::from_utf8_lossy(&init.stderr));
        let _ = fs::remove_dir_all(&dir);
        return None;
    }
    git(&top, &["add", "."]);
    git(&top, &["commit", "-q", "-m", "first"]);
    let dir = crate::os_fs::canonical(&dir).unwrap();
    let project = crate::os_fs::canonical(&top).unwrap();
    let mut tasks = Vec::new();
    for (at, task) in ["a", "b", "c"].iter().enumerate() {
        let folder = dir.join("app-worktrees").join(task);
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        git(&project, &["worktree", "add", "-q", "-b", &format!("cursio/{task}"), &folder.display().to_string()]);
        let folder = crate::os_fs::canonical(&folder).unwrap();
        fs::write(folder.join(format!("{task}.txt")), "work\n").unwrap();
        git(&folder, &["add", "."]);
        git(&folder, &["commit", "-q", "-m", task]);
        let tip = git(&folder, &["rev-parse", "HEAD"]);
        git(&project, &["update-ref", &format!("refs/remotes/origin/cursio/{task}"), &tip]);
        // Last used a million seconds apart: what git's folder for the Worktree says (`worktree::cap::touched`).
        let admin = project.join(".git").join("worktrees").join(task);
        for file in [admin.join("logs").join("HEAD"), admin.join("HEAD")] {
            if let Ok(open) = fs::OpenOptions::new().write(true).open(file) {
                open.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000 * (at as u64 + 1))).unwrap();
            }
        }
        tasks.push(folder);
    }
    let history = dir.join("worktree-clean.jsonl");
    let known = vec![project.clone()];
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.worktree_max_count = count;
        ws.projects.recents = projects::Recents::new(&known);
        ws.auto_clean.file = Some(history);
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws.active = 0;
        ws
    });
    let scene = Scene { _guard: guard, handle, workspace, dir, project, tasks };
    let project = scene.project.clone();
    scene.pane_in(cx, &project);
    Some(scene)
}

impl Scene {
    fn with<R>(&self, cx: &mut TestAppContext, run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
        self.handle.update(cx, |_, window, cx| self.workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
    }

    /// The pane of the tab is in `folder`, as a terminal that was started or moved there is.
    fn pane_in(&self, cx: &mut TestAppContext, folder: &Path) {
        let folder = folder.to_path_buf();
        self.with(cx, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder)));
    }

    /// The window looks, at the time that is handed in, and what it started is waited for.
    fn look(&self, cx: &mut TestAppContext) {
        self.with(cx, |ws, _, cx| ws.clean_merged_now(NOW, cx));
        cx.run_until_parked();
    }

    /// The line at the foot of the window.
    fn line(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| self.workspace.read(cx).notice_report())
    }

    /// What the foot of the window holds when the Worktree of this Task was taken because the Project has more than `count`: one line, made by the table's own words from what was taken
    /// (what the words are is not read here, only that the window says THIS Worktree and THIS cap, and says it once).
    fn told_of(&self, task: &str, count: u32) -> String {
        let at = self.tasks.iter().position(|folder| folder.ends_with(task)).expect("a Task of the scene");
        let taken = Taken { project: self.project.clone(), folder: self.tasks[at].clone(), name: task.to_string(), branch: format!("cursio/{task}"), branch_kept: true, cap: Cap::Count, bytes: None };
        format!("window notice: \"{}\"\n", line_for(&[taken], Caps { count, gb: 0 }).expect("a line"))
    }

    fn history_file(&self) -> PathBuf {
        self.dir.join("worktree-clean.jsonl")
    }

    fn history(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.history_file()).unwrap_or_default().lines().map(|line| serde_json::from_str(line).expect("a line that is json")).collect()
    }

    fn branch_is_there(&self, task: &str) -> bool {
        Command::new(disk::git().expect("git"))
            .arg("-C")
            .arg(&self.project)
            .args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/cursio/{task}")])
            .output()
            .is_ok_and(|said| said.status.success())
    }
}

#[gpui_kit::test]
fn a_look_with_a_cap_takes_the_worktree_used_longest_ago_and_the_line_and_the_history_say_so(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "takes", 2) else { return };
    scene.look(cx);
    assert!(!scene.tasks[0].exists(), "the one that was used longest ago is gone");
    assert!(scene.tasks[1].is_dir() && scene.tasks[2].is_dir(), "and the two that make the cap stay");
    assert!(scene.branch_is_there("a"), "its branch is kept, with its commit");
    assert_eq!(scene.line(cx), scene.told_of("a", 2), "ONE line, which says which Worktree and why");
    let history = scene.history();
    assert_eq!(history.len(), 1, "a line of the history for the one Worktree: {history:?}");
    assert_eq!((history[0]["event"].as_str(), history[0]["why"].as_str(), history[0]["task"].as_str()), (Some("capped"), Some("count"), Some("a")));

    // At the cap, the next look takes nothing and says nothing.
    scene.with(cx, |ws, _, _| {
        ws.notices.dismiss();
    });
    scene.look(cx);
    assert!(scene.tasks[1].is_dir() && scene.tasks[2].is_dir());
    assert_eq!(scene.line(cx), "");
    assert_eq!(scene.history().len(), 1);
}

#[gpui_kit::test]
fn a_tab_open_in_the_oldest_worktree_keeps_it_and_the_next_one_goes_in_its_place(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "open", 2) else { return };
    let oldest = scene.tasks[0].clone();
    scene.pane_in(cx, &oldest);
    scene.look(cx);
    assert!(scene.tasks[0].is_dir(), "a tab is in it");
    assert!(!scene.tasks[1].exists(), "so the one used after it goes, and the Project is at its cap");
    assert!(scene.tasks[2].is_dir());
    assert_eq!(scene.line(cx), scene.told_of("b", 2), "the line says the Worktree that went, which is the next one");
}

#[gpui_kit::test]
fn with_no_cap_set_nothing_is_taken_or_said_or_written(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "off", 0) else { return };
    scene.look(cx);
    assert!(scene.tasks.iter().all(|task| task.is_dir()), "every Task stays until it is archived, as it always did");
    assert_eq!(scene.line(cx), "");
    assert!(!scene.history_file().exists());
}
