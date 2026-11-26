//! The window's look cleans away the Worktree of a Task that nobody has used (b1554, `auto_clean.rs`; the rule is `worktree/idle.rs` and is pinned there against real repositories). Here a
//! window has projects with Tasks of Cursio's that were pushed and used long ago: with the days set, the pass that the window starts takes the one that lay unused for them, tells it in ONE
//! line and writes the history; what would lose work stays and is told once; a tab open in a Worktree keeps it; each project's own days are the ones that count where its table says them; and
//! with no days set anywhere (what a file that says nothing has) the window takes nothing and writes nothing. The time is handed in.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::Config;
use crate::disk;
use crate::worktree::idle::{self, Outcome, What, Why};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// The time of the look: long after the Tasks were last used.
const NOW: i64 = 1_800_000_000;

/// The pane of the window's one tab.
const PANE: PaneId = 42;

const DAY: i64 = 86_400;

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

/// What git's folder for the Worktree `task` of `project` says of when it was last used (`worktree::cap::touched`): `days` days before `NOW`.
fn used(project: &Path, task: &str, days: i64) {
    let admin = project.join(".git").join("worktrees").join(task);
    let at = UNIX_EPOCH + Duration::from_secs(u64::try_from(NOW - days * DAY).expect("a time after 1970"));
    for file in [admin.join("logs").join("HEAD"), admin.join("HEAD")] {
        if let Ok(open) = fs::OpenOptions::new().write(true).open(file) {
            open.set_modified(at).unwrap();
        }
    }
}

/// A window with projects, each with Tasks of Cursio's: a Worktree on `cursio/NAME`, one commit of its own, pushed as far as this repository knows, last used the days before `NOW` that
/// its row says.
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    dir: PathBuf,
    projects: Vec<PathBuf>,
    tasks: Vec<(usize, String, PathBuf)>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// One project of a scene: its name and its Tasks, each with the days since it was used.
type Layout<'a> = (&'a str, &'a [(&'a str, i64)]);

/// The scene of `layout`, with the settings that `config` makes of the folders of its projects. Where there is no git here, the test is told so, as `SKIPPED`.
fn scene(cx: &mut TestAppContext, name: &str, layout: &[Layout], config: impl FnOnce(&[PathBuf]) -> String) -> Option<Scene> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-auto-idle-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (mut projects, mut tasks) = (Vec::new(), Vec::new());
    let dir = crate::os_fs::canonical(&dir).unwrap();
    for (at, (project_name, made)) in layout.iter().enumerate() {
        let top = dir.join(project_name);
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
        let project = crate::os_fs::canonical(&top).unwrap();
        for (task, days) in *made {
            let folder = dir.join(format!("{project_name}-worktrees")).join(task);
            fs::create_dir_all(folder.parent().unwrap()).unwrap();
            git(&project, &["worktree", "add", "-q", "-b", &format!("cursio/{task}"), &folder.display().to_string()]);
            let folder = crate::os_fs::canonical(&folder).unwrap();
            fs::write(folder.join(format!("{task}.txt")), "work\n").unwrap();
            git(&folder, &["add", "."]);
            git(&folder, &["commit", "-q", "-m", task]);
            let tip = git(&folder, &["rev-parse", "HEAD"]);
            git(&project, &["update-ref", &format!("refs/remotes/origin/cursio/{task}"), &tip]);
            used(&project, task, *days);
            tasks.push((at, task.to_string(), folder));
        }
        projects.push(project);
    }
    let text = config(&projects);
    let history = dir.join("worktree-clean.jsonl");
    let known = projects.clone();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = Config::parse(&text).unwrap_or_else(|error| panic!("{error}\n{text}"));
        ws.projects.recents = projects::Recents::new(&known);
        ws.auto_clean.file = Some(history);
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws.active = 0;
        ws
    });
    let scene = Scene { _guard: guard, handle, workspace, dir, projects, tasks };
    let first = scene.projects[0].clone();
    scene.pane_in(cx, &first);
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

    fn put_the_line_away(&self, cx: &mut TestAppContext) {
        self.with(cx, |ws, _, _| {
            ws.notices.dismiss();
        });
    }

    /// The folder of the Task `task` of the project at `at`.
    fn task(&self, at: usize, task: &str) -> &Path {
        &self.tasks.iter().find(|(project, name, _)| *project == at && name == task).expect("a Task of the scene").2
    }

    /// What the foot of the window holds when the pass found `what` for the Task `task` of the project at `at`, which had lain unused for `days`: the line is made by the table's own words from
    /// the outcome (what the words are is read in `worktree/idle_tests.rs`; here it is that the window says THIS Worktree for THIS reason, once).
    fn told_of(&self, at: usize, task: &str, days: i64, what: What) -> String {
        let outcome = Outcome { project: self.projects[at].clone(), folder: self.task(at, task).to_path_buf(), name: task.to_string(), branch: format!("cursio/{task}"), days_idle: days, what };
        format!("window notice: \"{}\"\n", idle::line_for(&[outcome]).expect("a line"))
    }

    fn history_file(&self) -> PathBuf {
        self.dir.join("worktree-clean.jsonl")
    }

    fn history(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.history_file()).unwrap_or_default().lines().map(|line| serde_json::from_str(line).expect("a line that is json")).collect()
    }

    fn branch_is_there(&self, at: usize, task: &str) -> bool {
        Command::new(disk::git().expect("git"))
            .arg("-C")
            .arg(&self.projects[at])
            .args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/cursio/{task}")])
            .output()
            .is_ok_and(|said| said.status.success())
    }
}

#[gpui_kit::test]
fn a_look_cleans_the_worktree_that_lay_unused_for_the_days_and_the_line_and_the_history_say_so(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "cleans", &[("app", &[("old", 40), ("fresh", 5)])], |_| "worktree_idle_days = 30\n".to_string()) else { return };
    scene.look(cx);
    assert!(!scene.task(0, "old").exists(), "the one that lay for the days is gone");
    assert!(scene.task(0, "fresh").is_dir(), "the one that was used lately stays");
    assert!(scene.branch_is_there(0, "old"), "its branch is kept, with its commit");
    assert_eq!(scene.line(cx), scene.told_of(0, "old", 40, What::Cleaned { branch_kept: true }), "ONE line, which says which Worktree and for how long");
    let history = scene.history();
    assert_eq!(history.len(), 1, "a line of the history for the one Worktree: {history:?}");
    assert_eq!((history[0]["event"].as_str(), history[0]["task"].as_str(), history[0]["idle_days"].as_i64()), (Some("idle-cleaned"), Some("old"), Some(40)));

    // The next look has nothing new: nothing is taken, nothing is said, nothing is written.
    scene.put_the_line_away(cx);
    scene.look(cx);
    assert!(scene.task(0, "fresh").is_dir());
    assert_eq!(scene.line(cx), "");
    assert_eq!(scene.history().len(), 1);
}

#[gpui_kit::test]
fn a_task_with_work_in_it_stays_and_the_window_says_why_once(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "stays", &[("app", &[("kept", 45)])], |_| "worktree_idle_days = 30\n".to_string()) else { return };
    fs::write(scene.task(0, "kept").join("kept.txt"), "edited since\n").unwrap();
    scene.look(cx);
    assert!(scene.task(0, "kept").is_dir(), "a file that is not committed keeps it");
    assert_eq!(scene.line(cx), scene.told_of(0, "kept", 45, What::Stays(Why::Changed(1))), "the line says which Worktree stays and why");
    let history = scene.history();
    assert_eq!((history.len(), history[0]["event"].as_str(), history[0]["why"].as_str()), (1, Some("idle-stays"), Some("changed")));

    // At the next look it is the same Worktree for the same reason: that was said, and is not said again, and not written again.
    scene.put_the_line_away(cx);
    scene.look(cx);
    assert!(scene.task(0, "kept").is_dir());
    assert_eq!(scene.line(cx), "", "said once");
    assert_eq!(scene.history().len(), 1);
}

#[gpui_kit::test]
fn a_tab_open_in_an_idle_worktree_keeps_it_and_the_line_says_so(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "open", &[("app", &[("old", 40)])], |_| "worktree_idle_days = 30\n".to_string()) else { return };
    let old = scene.task(0, "old").to_path_buf();
    scene.pane_in(cx, &old);
    scene.look(cx);
    assert!(old.is_dir(), "a tab is in it");
    assert_eq!(scene.line(cx), scene.told_of(0, "old", 40, What::Stays(Why::Open)));
}

#[gpui_kit::test]
fn each_projects_own_days_are_the_ones_that_count_where_its_table_says_them(cx: &mut TestAppContext) {
    // The general setting is a month. `quiet` says 0 (off) for itself, `slow` says a hundred days, and `plain` says nothing, so it is the general month.
    let layout: &[Layout] = &[("plain", &[("a", 40)]), ("quiet", &[("b", 400)]), ("slow", &[("c", 40)])];
    let Some(scene) = scene(cx, "per-project", layout, |projects| {
        format!(
            "worktree_idle_days = 30\n\n[projects.\"{}\"]\nworktree_idle_days = 0\n\n[projects.\"{}\"]\nworktree_idle_days = 100\n",
            crate::testkit::in_toml(&projects[1]),
            crate::testkit::in_toml(&projects[2])
        )
    }) else {
        return;
    };
    scene.look(cx);
    assert!(!scene.task(0, "a").exists(), "no table: the general month is over for 40 days");
    assert!(scene.task(1, "b").is_dir(), "the project that says 0 is left alone, however long it lay");
    assert!(scene.task(2, "c").is_dir(), "the project that waits a hundred days is not due at 40");
    assert_eq!(scene.line(cx), scene.told_of(0, "a", 40, What::Cleaned { branch_kept: true }), "only the one that was cleaned is told");
    assert_eq!(scene.history().len(), 1);
}

#[gpui_kit::test]
fn a_project_can_turn_the_rule_on_for_itself_while_the_general_setting_is_off(cx: &mut TestAppContext) {
    let layout: &[Layout] = &[("plain", &[("a", 400)]), ("eager", &[("b", 10)])];
    let Some(scene) = scene(cx, "project-on", layout, |projects| format!("[projects.\"{}\"]\nworktree_idle_days = 7\n", crate::testkit::in_toml(&projects[1]))) else { return };
    scene.look(cx);
    assert!(scene.task(0, "a").is_dir(), "no days in general and none in its table: it stays, however long it lay");
    assert!(!scene.task(1, "b").exists(), "the project that says a week has cleaned what lay for ten days");
    assert_eq!(scene.line(cx), scene.told_of(1, "b", 10, What::Cleaned { branch_kept: true }));
}

#[gpui_kit::test]
fn with_no_days_set_anywhere_nothing_is_taken_or_said_or_written(cx: &mut TestAppContext) {
    let Some(scene) = scene(cx, "off", &[("app", &[("old", 400), ("older", 900)])], |_| String::new()) else { return };
    scene.look(cx);
    assert!(scene.task(0, "old").is_dir() && scene.task(0, "older").is_dir(), "every Task stays until it is archived, as it always did");
    assert_eq!(scene.line(cx), "");
    assert!(!scene.history_file().exists());
}
