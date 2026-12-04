//! The window's clean-up of a merged Task's Worktree (b872, `auto_clean.rs`; the rule is `worktree/clean.rs` and is pinned there against real
//! repositories). Here a window has a project with a Task that GitHub merged eight days ago (a stand-in `gh` says so: no network is reached),
//! and the pass that the window starts cleans it away, tells it in ONE line and writes the history; says once why a Task stays; asks GitHub for
//! nothing when the setting is off; and comes round by itself while the window is open. The time is handed in, and the window's own clock is
//! pinned where a test reads it.

use super::auto_clean::looks_by_itself;
use super::auto_clean::{EVERY, FIRST_LOOK};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// The day GitHub merged the pull request of the Task `fix`, and the day the window looks: eight days after.
const MERGED_ON: &str = "2026-11-04T00:00:00Z";
const LOOKS_ON: &str = "2026-11-12T00:00:00Z";

/// The pane of the window's one tab.
const PANE: PaneId = 40;

fn at(stamp: &str) -> i64 {
    crate::limits::rfc3339(stamp).expect("a time that is written whole")
}

/// Runs git for the test's own setup: nobody in particular, with no hooks and no signing of whoever runs the tests.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    crate::testkit::git::hermetic(&mut command)
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .arg("-c")
        .arg(format!("core.hooksPath={}", crate::os_paths::null_device()))
        .args(args);
    let said = command.output().expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A window whose one project has one Task of Cursio's, `fix`: pushed (what the last fetch left of its branch) and squashed into `main`, which is
/// what GitHub's merge does and why the branch is "not merged" for git.
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    base: Scratch,
    project: PathBuf,
    task: PathBuf,
    tip: String,
}

impl Drop for Scene {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
    }
}

/// `days` is the setting; `signed_in` is whether the stand-in `gh` lists the merged pull request or says that nobody is signed in.
fn scene(cx: &mut TestAppContext, name: &str, days: u32, signed_in: bool) -> Scene {
    let base = Scratch::new(name);
    let root = crate::os_fs::canonical(base.create()).expect("the folder of the test");
    git(&root, &["init", "-q", "-b", "main", "project"]);
    let project = crate::os_fs::canonical(root.join("project")).expect("the project");
    git(&project, &["commit", "-q", "--allow-empty", "-m", "start"]);
    let task = root.join("project-worktrees").join("fix");
    git(&project, &["worktree", "add", "-q", "-b", "cursio/fix", &task.display().to_string()]);
    let task = crate::os_fs::canonical(&task).expect("the task");
    fs::write(task.join("work.txt"), "work\n").unwrap();
    git(&task, &["add", "."]);
    git(&task, &["commit", "-q", "-m", "work"]);
    let tip = git(&task, &["rev-parse", "HEAD"]);
    git(&project, &["update-ref", "refs/remotes/origin/cursio/fix", &tip]);
    git(&project, &["commit", "-q", "--allow-empty", "-m", "squash of fix"]);

    let bin = root.join("gh-bin");
    fs::create_dir_all(&bin).unwrap();
    let json = format!(r#"[{{"number":12,"headRefName":"cursio/fix","headRefOid":"{tip}","baseRefName":"main","mergedAt":"{MERGED_ON}"}}]"#);
    fs::write(bin.join("merged.json"), json).unwrap();
    // The stand-in is a script on a Unix and a batch file on Windows (`stage_windows::program`), and says the same: a line in `calls` for each time it is run, the merged
    // pull request for `pr list`, and, signed out, the words that `gh` says before it asks for a sign-in.
    let (unix, windows) = if signed_in {
        (
            "#!/bin/sh\nD=\"$(dirname \"$0\")\"\necho \"$*\" >> \"$D/calls\"\ncase \"$1 $2\" in\n  \"pr list\") cat \"$D/merged.json\"; exit 0 ;;\nesac\necho \"stand-in gh: not supported: $*\" >&2\nexit 2\n",
            "echo called>>\"%~dp0calls\"\nif \"%~1 %~2\"==\"pr list\" (\n  type \"%~dp0merged.json\"\n  exit /b 0\n)\necho stand-in gh: not supported 1>&2\nexit /b 2\n",
        )
    } else {
        (
            "#!/bin/sh\nD=\"$(dirname \"$0\")\"\necho \"$*\" >> \"$D/calls\"\necho 'To get started with GitHub CLI, please run:  gh auth login' >&2\nexit 4\n",
            "echo called>>\"%~dp0calls\"\necho To get started with GitHub CLI, please run:  gh auth login 1>&2\nexit /b 4\n",
        )
    };
    crate::testkit::gitops::use_gh_in_tests(Some(crate::testkit::stage_windows::program(&bin, "gh", unix, windows)));

    let history = root.join("worktree-clean.jsonl");
    let known = vec![project.clone()];
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.worktree_clean_days = days;
        ws.projects.recents = projects::Recents::new(&known);
        ws.auto_clean.file = Some(history);
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws.active = 0;
        ws
    });
    let scene = Scene { _guard: guard, handle, workspace, base, project, task, tip };
    let project = scene.project.clone();
    scene.pane_in(cx, &project);
    scene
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
    fn look(&self, cx: &mut TestAppContext, now: i64) {
        self.with(cx, |ws, _, cx| ws.clean_merged_now(now, cx));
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

    fn is_out(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.workspace.read(cx).auto_clean.is_out())
    }

    /// What was asked of `gh`, a line for each time.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.base.path().join("gh-bin/calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn history_file(&self) -> PathBuf {
        self.base.path().join("worktree-clean.jsonl")
    }

    /// The history, a line for each, as the objects that the file holds.
    fn history(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.history_file()).unwrap_or_default().lines().map(|line| serde_json::from_str(line).expect("a line that is json")).collect()
    }

    fn branch_tip(&self) -> String {
        git(&self.project, &["rev-parse", "refs/heads/cursio/fix"])
    }
}

#[gpui_kit::test]
fn a_merged_task_whose_days_are_over_is_cleaned_away_by_the_window_and_the_line_and_the_history_say_so(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-cleans", 7, true);
    scene.look(cx, at(LOOKS_ON));
    assert!(!scene.task.exists(), "the folder of the Task is gone");
    assert_eq!(scene.branch_tip(), scene.tip, "the branch is kept, with its commit");
    assert!(scene.project.join(".git").is_dir(), "and the project is as it was");
    assert_eq!(
        scene.line(cx),
        "window notice: \"Cleaned the Worktree of fix: its pull request #12 was merged 8 days ago. The branch is kept.\"\n",
        "ONE line, which says which Task and why"
    );
    assert!(!scene.is_out(cx), "the pass is over");
    assert_eq!(scene.calls().len(), 1, "GitHub was asked once: {:?}", scene.calls());

    let history = scene.history();
    assert_eq!(history.len(), 1, "a line of the history for the one Task: {history:?}");
    assert_eq!(history[0]["event"], "cleaned");
    assert_eq!(history[0]["task"], "fix");
    assert_eq!(history[0]["pull_request"], 12);
    assert_eq!(history[0]["merged_days_ago"], 8);
    let words = history[0]["words"].as_str().expect("words");
    assert!(words.starts_with("The Worktree of fix was cleaned away: its pull request #12 was merged 8 days ago"), "{words}");
    // A mode is read where the system has one to read; a file on Windows is open to whoever its folder is open to.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(scene.history_file()).unwrap().permissions().mode() & 0o777, 0o600, "the history is the person's alone");
    }
}

#[gpui_kit::test]
fn with_the_setting_off_nothing_is_asked_of_github_and_nothing_is_cleaned_or_written(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-off", 0, true);
    scene.look(cx, at(LOOKS_ON));
    assert!(scene.task.is_dir(), "the Task stays until it is archived, as it always did");
    assert!(scene.calls().is_empty(), "GitHub is not asked: {:?}", scene.calls());
    assert_eq!(scene.line(cx), "");
    assert!(!scene.history_file().exists());
    assert!(!scene.is_out(cx));
}

#[gpui_kit::test]
fn a_task_whose_days_are_not_over_is_left_alone_and_nothing_is_said(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-waits", 7, true);
    scene.look(cx, at("2026-11-08T00:00:00Z"));
    assert!(scene.task.is_dir(), "four days after the merge, of seven");
    assert_eq!(scene.line(cx), "", "nothing is said of a Task that only waits");
    assert!(!scene.history_file().exists());
    // The very moment that the seventh day is over, it is cleaned.
    scene.look(cx, at("2026-11-11T00:00:00Z"));
    assert!(!scene.task.exists());
}

#[gpui_kit::test]
fn a_look_that_is_out_is_not_started_again_and_the_window_of_a_computer_does_not_look_at_all(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-one", 7, true);
    let now = at(LOOKS_ON);
    scene.with(cx, |ws, _, cx| {
        ws.clean_merged_now(now, cx);
        ws.clean_merged_now(now, cx);
        assert!(ws.auto_clean.is_out(), "the first is out");
    });
    cx.run_until_parked();
    assert_eq!(scene.calls().len(), 1, "one pass, one question: {:?}", scene.calls());

    // One window at a time: the first lets go of the window lock before the second asks for it (the lock is not taken twice by one thread).
    drop(scene);
    let there = self::scene(cx, "auto-clean-there", 7, true);
    there.with(cx, |ws, _, _| ws.machine = Some("elsewhere".to_string()));
    there.look(cx, now);
    assert!(there.task.is_dir() && there.calls().is_empty(), "the folders of a Computer are not here: {:?}", there.calls());
}

#[gpui_kit::test]
fn a_task_with_a_tab_open_in_it_stays_and_says_so_once_and_is_cleaned_when_the_tab_is_gone(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-open", 7, true);
    let now = at(LOOKS_ON);
    let task = scene.task.clone();
    scene.pane_in(cx, &task);
    scene.look(cx, now);
    assert!(scene.task.is_dir(), "a tab is in it");
    assert_eq!(scene.line(cx), "window notice: \"The Worktree of fix stays: a tab is open in it.\"\n");
    assert_eq!(scene.history().len(), 1);
    assert_eq!(scene.history()[0]["event"], "stays");
    assert_eq!(scene.history()[0]["why"], "open");

    // The same reason at the next look is not told again, and is not written again.
    scene.put_the_line_away(cx);
    scene.look(cx, now + 1_800);
    assert!(scene.task.is_dir());
    assert_eq!(scene.line(cx), "", "said once");
    assert_eq!(scene.history().len(), 1);

    // The tab goes to the project: the next look cleans the Worktree and says so, which is always said.
    let project = scene.project.clone();
    scene.pane_in(cx, &project);
    scene.look(cx, now + 3_600);
    assert!(!scene.task.exists());
    assert!(scene.line(cx).starts_with("window notice: \"Cleaned the Worktree of fix: its pull request #12 was merged 8 days ago."), "{}", scene.line(cx));
    assert_eq!(scene.history().len(), 2);
    assert_eq!(scene.history()[1]["event"], "cleaned");
}

/// A program of the person's that is no pane of this window and works in `folder`: an agent of another window, of a trial window or of a terminal that is not Cursio's.
/// It sleeps there, and is ended when this goes out of scope (a failed test too).
#[cfg(unix)]
struct Elsewhere(std::process::Child);

#[cfg(unix)]
impl Elsewhere {
    fn working_in(folder: &Path) -> Elsewhere {
        Elsewhere(Command::new("sleep").arg("30").current_dir(folder).spawn().expect("a program that sleeps"))
    }
}

#[cfg(unix)]
impl Drop for Elsewhere {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_task_that_a_program_outside_this_window_works_in_stays_and_is_cleaned_when_that_program_has_ended(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-outside", 7, true);
    let now = at(LOOKS_ON);
    // No pane of this window is in the Task (the one pane is in the project), and a program that is no pane of it is: it is due by its days and its merge.
    let program = Elsewhere::working_in(&scene.task);
    scene.look(cx, now);
    assert!(scene.task.is_dir(), "a program is working in it, though no tab of this window is");
    assert_eq!(scene.line(cx), "window notice: \"The Worktree of fix stays: a tab is open in it.\"\n");
    assert_eq!(scene.history().len(), 1);
    assert_eq!(scene.history()[0]["event"], "stays");
    assert_eq!(scene.history()[0]["why"], "open");

    // The program ends: the next look cleans the Worktree, which is always said.
    drop(program);
    scene.put_the_line_away(cx);
    scene.look(cx, now + 3_600);
    assert!(!scene.task.exists(), "nothing works in it any more");
    assert_eq!(scene.history().len(), 2);
    assert_eq!(scene.history()[1]["event"], "cleaned");
}

#[gpui_kit::test]
fn a_task_with_a_file_that_is_not_committed_stays_as_it_was_and_says_why(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-dirty", 7, true);
    fs::write(scene.task.join("notes.txt"), "not saved anywhere else\n").unwrap();
    scene.look(cx, at(LOOKS_ON));
    assert_eq!(fs::read_to_string(scene.task.join("notes.txt")).unwrap(), "not saved anywhere else\n", "the file is there, as it was");
    assert_eq!(scene.branch_tip(), scene.tip);
    assert_eq!(scene.line(cx), "window notice: \"The Worktree of fix stays: 1 file in it is not committed.\"\n");
    assert_eq!(scene.history()[0]["why"], "changed");
}

#[gpui_kit::test]
fn when_github_cannot_be_asked_nothing_is_cleaned_or_said_and_the_next_look_asks_again(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-signed-out", 7, false);
    let now = at(LOOKS_ON);
    scene.look(cx, now);
    assert!(scene.task.is_dir(), "nothing is cleaned on a guess");
    assert_eq!(scene.line(cx), "", "and the person is not told of a thing that is not theirs to mend");
    assert!(!scene.history_file().exists());
    assert!(!scene.is_out(cx), "the pass is over, so that the next look can start");
    scene.look(cx, now + 1_800);
    assert_eq!(scene.calls().len(), 2, "asked again at the next look: {:?}", scene.calls());
}

#[gpui_kit::test]
fn the_look_comes_round_by_itself_a_while_after_the_window_starts_and_every_half_hour_after(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-round", 7, true);
    // A tab is open in the Task, so that it stays at each look and the project still has a Worktree to ask GitHub about at the next one.
    let task = scene.task.clone();
    scene.pane_in(cx, &task);
    let _clock = crate::testkit::sessions::pin_wall_in_test(UNIX_EPOCH + Duration::from_secs(at(LOOKS_ON) as u64));
    scene.with(cx, |ws, _, cx| ws.start_clean_merged(cx));
    assert!(cx.update(|cx| scene.workspace.read(cx).auto_clean.is_looking()), "started");
    cx.run_until_parked();
    assert!(scene.calls().is_empty(), "not at once: the first minute of a window has enough to do: {:?}", scene.calls());

    cx.executor().advance_clock(FIRST_LOOK + Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(scene.calls().len(), 1, "the first look asked GitHub: {:?}", scene.calls());
    assert_eq!(scene.line(cx), "window notice: \"The Worktree of fix stays: a tab is open in it.\"\n");

    // Not before the half hour is over, and then again.
    cx.executor().advance_clock(EVERY - Duration::from_secs(60));
    cx.run_until_parked();
    assert_eq!(scene.calls().len(), 1, "no look before the half hour: {:?}", scene.calls());
    cx.executor().advance_clock(Duration::from_secs(120));
    cx.run_until_parked();
    assert_eq!(scene.calls().len(), 2, "and again half an hour after: {:?}", scene.calls());
    assert!(scene.task.is_dir(), "the tab is still in it");
}

#[gpui_kit::test]
fn the_look_is_not_started_in_the_window_of_a_computer(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-computer", 7, true);
    scene.with(cx, |ws, _, cx| {
        // The look that the window began with (it is a window of this Mac when it is made) is put away, and the window becomes a Computer's.
        ws.auto_clean = Default::default();
        ws.machine = Some("elsewhere".to_string());
        ws.start_clean_merged(cx);
    });
    assert!(!cx.update(|cx| scene.workspace.read(cx).auto_clean.is_looking()));
}

/// The window's settings are the general ones in `general` and a table of the scene's project that says `own`, as a file says them (b1554: a project's own days over the general ones).
fn say(scene: &Scene, cx: &mut TestAppContext, general: &str, own: &str) {
    let text = format!("{general}\n[projects.\"{}\"]\n{own}\n", crate::testkit::in_toml(&scene.project));
    scene.with(cx, |ws, _, _| ws.config = crate::config::Config::parse(&text).unwrap_or_else(|error| panic!("{error}\n{text}")));
}

#[gpui_kit::test]
fn a_projects_own_days_after_a_merge_count_in_its_folder_while_the_general_setting_is_off(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-own-days", 0, true);
    say(&scene, cx, "", "worktree_clean_days = 7");
    scene.look(cx, at(LOOKS_ON));
    assert!(!scene.task.exists(), "eight days after the merge is over for the project that says a week");
    assert_eq!(scene.calls().len(), 1, "GitHub was asked about the project: {:?}", scene.calls());
}

#[gpui_kit::test]
fn a_project_that_says_no_days_is_left_alone_and_github_is_not_asked_while_the_general_setting_is_on(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-own-off", 7, true);
    say(&scene, cx, "worktree_clean_days = 7", "worktree_clean_days = 0");
    scene.look(cx, at(LOOKS_ON));
    assert!(scene.task.is_dir(), "the project that says 0 keeps its Task, whatever the general setting says");
    assert!(scene.calls().is_empty(), "and GitHub is not asked about it: {:?}", scene.calls());
    assert_eq!(scene.line(cx), "");
}

#[gpui_kit::test]
fn a_project_that_waits_longer_than_the_general_setting_keeps_its_task_until_its_own_days_are_over(cx: &mut TestAppContext) {
    let scene = scene(cx, "auto-clean-own-later", 7, true);
    say(&scene, cx, "worktree_clean_days = 7", "worktree_clean_days = 30");
    scene.look(cx, at(LOOKS_ON));
    assert!(scene.task.is_dir(), "eight days is not thirty");
    assert_eq!(scene.line(cx), "");
    scene.look(cx, at(LOOKS_ON) + 23 * 86_400);
    assert!(!scene.task.exists(), "thirty-one days after the merge it is");
}

#[test]
fn a_window_looks_by_itself_only_where_it_is_this_macs_and_is_no_scripted_run() {
    assert!(looks_by_itself(false, false));
    assert!(!looks_by_itself(true, false), "a Computer's folders are not here");
    assert!(!looks_by_itself(false, true), "a script or a golden holds the clock still and has folders of its own");
    assert!(!looks_by_itself(true, true));
}
