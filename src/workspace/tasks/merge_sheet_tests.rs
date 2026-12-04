//! The sheet before a merge, in windows of GPUI's test platform, against a stand-in `gh` that keeps every call it gets (the real `gh` is
//! never run and GitHub is never reached: `gitops::use_gh_in_tests` puts the stand-in where `program()` finds it). What is pinned is that
//! the merge is asked of GitHub from one place only, the sheet's `Merge into main`, once, as one squash and with no other word; that a
//! pull request that anything holds back, or that is not the task's own, is never merged; that GitHub's own refusal is shown and nothing
//! else is tried; that the branch and the worktree are left alone; and that the card follows what GitHub says after the merge.

use super::*;
#[cfg(unix)]
use crate::gitops::{Checks, Mergeable, Pr, PrState};
use crate::workspace::door_tests::quiet_workspace;
#[cfg(unix)]
use crate::workspace::overview::Act;
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::process::Command;
use std::rc::Rc;

// ---- a stand-in gh -------------------------------------------------------------------------------------------------------------------

/// What `gh pr view --json statusCheckRollup` prints for a check run.
#[cfg(unix)]
fn run_of(name: &str, status: &str, conclusion: &str) -> String {
    format!(
        r#"{{"__typename":"CheckRun","completedAt":"2026-10-21T08:03:00Z","conclusion":"{conclusion}","detailsUrl":"https://github.com/o/r/actions/runs/1/job/{name}","name":"{name}","startedAt":"2026-10-21T08:00:00Z","status":"{status}","workflowName":"CI"}}"#
    )
}

/// What `gh pr view` prints for pull request `number` of the branch `cursio/fix-parser`.
#[cfg(unix)]
fn view_of(number: u64, state: &str, mergeable: &str, checks: &[String]) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"cursio/fix-parser","isDraft":false,"mergeable":"{mergeable}","number":{number},"reviewDecision":"","state":"{state}","statusCheckRollup":[{}],"title":"Keep going after a parse error","url":"https://github.com/o/r/pull/{number}"}}"#,
        checks.join(",")
    )
}

/// Open, three checks passed, merges cleanly: the pull request that nothing holds back.
#[cfg(unix)]
pub(super) fn ready_view(number: u64) -> String {
    view_of(number, "OPEN", "MERGEABLE", &["build", "test", "clippy"].map(|name| run_of(name, "COMPLETED", "SUCCESS")))
}

/// The same once it is merged.
#[cfg(unix)]
pub(super) fn merged_view(number: u64) -> String {
    view_of(number, "MERGED", "UNKNOWN", &["build", "test", "clippy"].map(|name| run_of(name, "COMPLETED", "SUCCESS")))
}

/// The same, with a check that fails.
#[cfg(unix)]
fn failing_view(number: u64) -> String {
    view_of(number, "OPEN", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("clippy", "COMPLETED", "FAILURE")])
}

/// A `gh` of the test's own, in a folder of its own: `pr view` prints what the file `view` has (and, once a merge went through, what
/// `view-after` has, when there is one), `pr merge` says what `merge-err` has and ends as `merge-code` says, and anything else is refused.
/// Every call is kept, a call to a line.
#[cfg(unix)]
pub(super) struct StandIn {
    dir: PathBuf,
}

#[cfg(unix)]
impl StandIn {
    #[cfg(unix)]
    pub(super) fn new(name: &str) -> StandIn {
        let dir = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-merge-sheet-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let script = [
            "#!/bin/sh",
            "D=\"$(dirname \"$0\")/..\"",
            "echo \"$*\" >> \"$D/calls\"",
            "case \"$1 $2\" in",
            "  \"pr view\") cat \"$D/view\"; exit 0 ;;",
            "  \"pr merge\") [ -f \"$D/view-after\" ] && cp \"$D/view-after\" \"$D/view\"; [ -f \"$D/merge-err\" ] && { cat \"$D/merge-err\" >&2; exit \"$(cat \"$D/merge-code\")\"; }; exit 0 ;;",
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

    pub(super) fn view(&self, json: &str) {
        fs::write(self.dir.join("view"), json).unwrap();
    }

    pub(super) fn after_the_merge(&self, json: &str) {
        fs::write(self.dir.join("view-after"), json).unwrap();
    }

    fn refuses(&self, words: &str) {
        fs::write(self.dir.join("merge-err"), words).unwrap();
        fs::write(self.dir.join("merge-code"), "1").unwrap();
    }

    /// Each call the stand-in has had, as one line of its arguments.
    pub(super) fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    pub(super) fn merges(&self) -> Vec<String> {
        self.calls().into_iter().filter(|call| call.starts_with("pr merge")).collect()
    }
}

#[cfg(unix)]
impl Drop for StandIn {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

// ---- a window with the sheet ------------------------------------------------------------------------------------------------------------

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) workspace: Entity<Workspace>,
    /// What the window told the person in a line at the foot (`WorkspaceEvent::Tell`).
    #[cfg(unix)]
    told: Rc<RefCell<Vec<String>>>,
}

fn opened(cx: &mut TestAppContext) -> Opened {
    opened_with(cx, |_| {})
}

/// A window of a quiet workspace that `tweak` has changed before anything is opened in it.
fn opened_with(cx: &mut TestAppContext, tweak: impl FnOnce(&mut Workspace) + 'static) -> Opened {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tweak(&mut ws);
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
    Opened { _guard: guard, handle, workspace, #[cfg(unix)] told }
}

/// Puts the sheet in the window as it is when it has looked (or not) at the task in `root`. A test has ONE window: a second one opened while
/// the first is alive waits for the window lock that the first holds, for ever, so a test that wants several sheets calls this again.
#[cfg(unix)]
fn show(cx: &mut TestAppContext, window: &Opened, root: &Path, facts: Option<Result<MergeFacts, String>>) {
    let here = worktree::Here { root: root.to_path_buf(), name: "fix-parser".to_string(), branch: Some("cursio/fix-parser".to_string()) };
    window
        .handle
        .update(cx, |_, _, cx| {
            window.workspace.update(cx, |ws, cx| {
                let ask = MergeTask { here, facts, working: false, problem: None, focus: cx.focus_handle(), work: None };
                ws.task = Some(Dialog::Merge(Box::new(ask)));
                cx.notify();
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

#[cfg(unix)]
pub(super) fn open_sheet(cx: &mut TestAppContext, root: &Path, facts: Option<Result<MergeFacts, String>>) -> Opened {
    let window = opened(cx);
    show(cx, &window, root, facts);
    window
}

#[cfg(unix)]
pub(super) fn pr_of(number: u64) -> Pr {
    let checks = ["build", "test", "clippy"].map(|name| gitops::Check { name: name.to_string(), state: gitops::CheckState::Passed, workflow: None, url: None });
    Pr {
        number,
        state: PrState::Open,
        url: format!("https://github.com/o/r/pull/{number}"),
        title: "Keep going after a parse error".to_string(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/fix-parser".to_string(),
        base: "main".to_string(),
        checks: Checks::of(checks.to_vec()),
        head_sha: String::new(),
    }
}

#[cfg(unix)]
fn state(changed: usize, alone: usize, ahead: usize) -> worktree::State {
    worktree::State { branch: Some("cursio/fix-parser".to_string()), base: "main".to_string(), changed, ahead, alone, merged: false, ..Default::default() }
}

#[cfg(unix)]
pub(super) fn looked(pr: Option<Pr>) -> Option<Result<MergeFacts, String>> {
    Some(Ok(MergeFacts { pr, state: state(0, 0, 3) }))
}

#[cfg(unix)]
fn key(cx: &mut TestAppContext, window: &Opened, name: &str) {
    let event = gpui_kit::KeyDownEvent { keystroke: crate::testkit::keys::parse(name).expect("a key"), is_held: false, prefer_character_input: false };
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.task_key(&event, window_, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The sheet's `Merge into main` as the click on it does it.
#[cfg(unix)]
pub(super) fn confirm(cx: &mut TestAppContext, window: &Opened) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.merge_now(window_, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What a click beside the sheet, and Cancel, do.
#[cfg(unix)]
fn close(cx: &mut TestAppContext, window: &Opened) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.close_task(window_, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, window: &Opened) -> String {
    cx.update(|cx| window.workspace.read(cx).task_report(cx))
}

#[cfg(unix)]
fn is_open(cx: &mut TestAppContext, window: &Opened) -> bool {
    cx.update(|cx| matches!(window.workspace.read(cx).task, Some(Dialog::Merge(_))))
}

#[cfg(unix)]
fn merged_pull(cx: &mut TestAppContext, window: &Opened, root: &Path) -> Option<u64> {
    cx.update(|cx| window.workspace.read(cx).board_merged_pull(root, Some("cursio/fix-parser")))
}

/// A folder for the sheet that the merge is asked from: `gh` is run in it, and nothing else is.
#[cfg(unix)]
pub(super) fn folder(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("merge-folder-{name}"));
    let dir = crate::os_fs::canonical(&dir).unwrap_or(dir);
    fs::write(dir.join("kept.txt"), "the worktree's own file").unwrap();
    dir
}

/// Runs git for a test's own setup, as nobody in particular and with no hooks of whoever runs the tests.
#[cfg(unix)]
fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project on `main` with a bare origin, and a task of Cursio's in it: a linked worktree on the branch `cursio/fix-parser` with three
/// commits that were pushed (that is how `worktree::made_in` knows a task, and how git counts what is not in the pull request).
/// Gives the folder everything is in, the project and the task.
#[cfg(unix)]
fn project_with_task(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-merge-project-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let (origin, project, task) = (base.join("origin.git"), base.join("project"), base.join("task"));
    git(&base, &["init", "-q", "--bare", "origin.git"]);
    git(&base, &["init", "-q", "-b", "main", "project"]);
    git(&project, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&project, &["remote", "add", "origin", &origin.display().to_string()]);
    git(&project, &["push", "-q", "origin", "main"]);
    git(&project, &["worktree", "add", "-q", "-b", "cursio/fix-parser", &task.display().to_string()]);
    for step in 1..=3 {
        git(&task, &["commit", "-q", "--allow-empty", "-m", &format!("step {step}")]);
    }
    git(&task, &["push", "-q", "origin", "cursio/fix-parser"]);
    (base, project, task)
}

// ---- the tests ------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn the_press_on_a_card_only_opens_the_sheet_for_the_task_the_tab_is_in_and_the_sheets_confirm_merges_its_own_pull_request(cx: &mut TestAppContext) {
    let (gh, (base, project, task)) = (StandIn::new("press"), project_with_task("press"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let roots = base.join("no-such-folder").display().to_string();
    let window = opened_with(cx, move |ws| {
        // The window must not read the folders of the Mac the test runs on: it looks nowhere.
        ws.config.project_roots = vec![roots];
        ws.projects.recents = projects::Recents::new(&[]);
    });
    window
        .handle
        .update(cx, |_, window_, cx| {
            window.workspace.update(cx, |ws, cx| {
                ws.open_tab(Some(task.clone()), None, window_, cx);
                // The press that the card's `Merge` makes: the tab comes to the front and the sheet opens over it.
                ws.board_do(Act::Merge, 0, window_, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();

    assert!(is_open(cx, &window), "the card's Merge opens the sheet");
    let shown = report(cx, &window);
    assert!(shown.contains("task merge: task, ready"), "{shown}");
    assert!(shown.contains("title: Merge #12 into main?") && shown.contains("Keep going after a parse error"), "{shown}");
    assert!(shown.contains("3 commits of cursio/fix-parser go into main on GitHub as one commit (squash). It is never forced."), "{shown}");
    assert!(!shown.contains("after the last push") && !shown.contains("not committed"), "what git says of a pushed, clean task: {shown}");
    assert!(gh.merges().is_empty(), "the card's press alone merges nothing: {:?}", gh.calls());
    assert!(gh.calls().iter().all(|call| call.starts_with("pr view")), "it only looked: {:?}", gh.calls());

    key(cx, &window, "enter");

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());
    assert!(!is_open(cx, &window));
    assert_eq!(merged_pull(cx, &window, &task), Some(12));
    // The branch and the worktree are where they were.
    assert!(task.join(".git").exists(), "the worktree is not taken away");
    assert_eq!(git(&project, &["rev-parse", "--verify", "--quiet", "refs/heads/cursio/fix-parser"]).len(), 40, "the branch is not deleted");
    assert!(git(&project, &["worktree", "list", "--porcelain"]).contains("cursio/fix-parser"));
    let _ = fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_sheet_merges_the_pull_request_it_shows_once_as_one_squash_and_the_card_follows_what_github_says_after(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("ok"), folder("ok"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    let shown = report(cx, &sheet);
    assert!(shown.contains("task merge: fix-parser, ready"), "{shown}");
    assert!(shown.contains("button: Merge into main"), "{shown}");
    assert!(gh.calls().is_empty(), "opening the sheet from what it was given asks nothing and merges nothing: {:?}", gh.calls());

    confirm(cx, &sheet);

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "one squash and no other word: {:?}", gh.calls());
    for call in gh.calls() {
        assert!(call.starts_with("pr view") || call == "pr merge 12 --squash", "nothing but a look and the merge is asked of GitHub: {call}");
    }
    assert!(!is_open(cx, &sheet), "the sheet goes when GitHub took the merge");
    assert_eq!(merged_pull(cx, &sheet, &root), Some(12), "the Board keeps what GitHub said when it was asked again, and the card follows it");
    assert_eq!(sheet.told.borrow().as_slice(), ["#12 was merged into main. The branch and the worktree stay until you archive the task."]);
    assert!(root.join("kept.txt").exists(), "the folder of the task is left where it was");
}

/// When the poll of the Changes panel would next ask GitHub about its pull request, as the panel's watcher says it.
#[cfg(unix)]
fn next_look_of_the_panel(cx: &mut TestAppContext, window: &Opened) -> std::time::Duration {
    cx.update(|cx| window.workspace.read(cx).files.card.ship.prs.watcher.next_in(std::time::Instant::now())).expect("the window is shown")
}

/// The panel read the pull request a moment ago, with its checks done: its next look is the quiet one (`gitops::watcher::QUIET`, two minutes).
#[cfg(unix)]
fn the_panel_has_read(cx: &mut TestAppContext, window: &Opened, pr: Pr) {
    window
        .handle
        .update(cx, |_, _, cx| window.workspace.update(cx, |ws, _| ws.files.card.ship.prs.watcher.record(std::time::Instant::now(), &Ok(Some(pr)))))
        .expect("the window is open");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_end_of_a_merge_asks_the_poll_of_the_changes_panel_to_look_again_and_does_not_leave_its_pull_request_open_for_two_minutes(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("poll"), folder("poll"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    the_panel_has_read(cx, &sheet, pr_of(12));
    let before = next_look_of_the_panel(cx, &sheet);
    assert!(before > gitops::watcher::BUSY, "its next look is the quiet one, two minutes after its last: {before:?}");

    confirm(cx, &sheet);

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());
    let after = next_look_of_the_panel(cx, &sheet);
    assert!(
        after <= gitops::watcher::BUSY,
        "the line `ship pr:` of the panel and its chip would say open until its next look; the merge's end nudges the poll: {after:?}"
    );
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_merge_that_github_refused_leaves_the_poll_of_the_changes_panel_as_it_was(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("poll-refused"), folder("poll-refused"));
    gh.view(&ready_view(12));
    gh.refuses("X Pull request #12 is not mergeable: the base branch policy prohibits the merge.");
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    the_panel_has_read(cx, &sheet, pr_of(12));

    confirm(cx, &sheet);

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());
    assert!(is_open(cx, &sheet), "the sheet stays over a refusal");
    let wait = next_look_of_the_panel(cx, &sheet);
    assert!(wait > gitops::watcher::BUSY, "nothing changed on GitHub, so the panel is not asked to look again: {wait:?}");
}

/// What the Changes panel says of the pull request of its folder: the state of the one it last heard of.
#[cfg(unix)]
pub(super) fn panel_says(cx: &mut TestAppContext, window: &Opened) -> Option<PrState> {
    cx.update(|cx| window.workspace.read(cx).files.card.ship.pr().map(|pr| pr.state))
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_panel_that_is_open_on_the_folder_of_the_task_says_merged_at_the_end_of_the_merge_when_github_says_so(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("panel-line"), folder("panel-line"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    // The panel is open on the folder and read the open pull request a minute ago: its own next look is a minute off.
    let a_minute_ago = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(60)).expect("the machine has been up for a minute");
    sheet
        .handle
        .update(cx, |_, _, cx| {
            sheet.workspace.update(cx, |ws, _| {
                ws.files.tree = Some(crate::files::Tree::far(root.clone()));
                ws.files.open = true;
                let prs = &mut ws.files.card.ship.prs;
                prs.root = Some(root.clone());
                prs.last = Some(Ok(Some(pr_of(12))));
                prs.watcher.record(a_minute_ago, &Ok(Some(pr_of(12))));
            })
        })
        .expect("the window is open");
    assert_eq!(panel_says(cx, &sheet), Some(PrState::Open));

    confirm(cx, &sheet);

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());
    assert_eq!(
        panel_says(cx, &sheet),
        Some(PrState::Merged),
        "the line `ship pr:` of the panel follows what GitHub says, and does not say open for two minutes after the merge: {:?}",
        gh.calls()
    );
}

#[cfg(unix)]
#[gpui_kit::test]
fn nothing_but_the_sheets_own_confirm_merges_and_cancel_escape_a_click_beside_it_and_enter_over_a_held_one_do_not(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("only"), folder("only"));
    gh.view(&ready_view(12));
    // Cancel and a click beside the sheet are `close_task`, and Escape is the key: the sheet goes and nothing is asked.
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    close(cx, &sheet);
    assert!(!is_open(cx, &sheet));
    show(cx, &sheet, &root, looked(Some(pr_of(12))));
    key(cx, &sheet, "escape");
    assert!(!is_open(cx, &sheet));
    assert!(gh.calls().is_empty(), "{:?}", gh.calls());

    // Enter over a sheet that holds the merge back, or has not looked yet, or could not, is not the confirm: it is not live.
    let held: Vec<(&str, Option<Result<MergeFacts, String>>)> = vec![
        ("still looking", None),
        ("could not look", Some(Err("gh said: not signed in".to_string()))),
        ("no pull request", looked(None)),
        ("a draft", looked(Some(Pr { draft: true, ..pr_of(12) }))),
        ("a conflict", looked(Some(Pr { mergeable: Mergeable::Conflicting, ..pr_of(12) }))),
        ("a check that runs", looked(Some(Pr { checks: Checks::of(vec![gitops::Check { name: "build".into(), state: gitops::CheckState::Pending, workflow: None, url: None }]), ..pr_of(12) }))),
        ("a check that failed", looked(Some(Pr { checks: Checks::of(vec![gitops::Check { name: "build".into(), state: gitops::CheckState::Failed, workflow: None, url: None }]), ..pr_of(12) }))),
        ("merged already", looked(Some(Pr { state: PrState::Merged, ..pr_of(12) }))),
        ("closed", looked(Some(Pr { state: PrState::Closed, ..pr_of(12) }))),
    ];
    for (why, facts) in held {
        show(cx, &sheet, &root, facts);
        key(cx, &sheet, "enter");
        confirm(cx, &sheet);
        assert!(is_open(cx, &sheet), "{why}: the sheet stays");
        assert!(report(cx, &sheet).contains(", held"), "{why}: {}", report(cx, &sheet));
        assert!(gh.calls().is_empty(), "{why}: nothing is asked of GitHub: {:?}", gh.calls());
    }
    assert_eq!(gh.merges().len(), 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn enter_is_the_sheets_confirm_and_merges_a_ready_pull_request_once(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("enter"), folder("enter"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    key(cx, &sheet, "enter");
    assert_eq!(gh.merges(), ["pr merge 12 --squash"]);
    assert!(!is_open(cx, &sheet));
    // The sheet is gone: a second Enter finds nothing to confirm.
    key(cx, &sheet, "enter");
    assert_eq!(gh.merges().len(), 1);
}

#[cfg(unix)]
#[gpui_kit::test]
fn when_github_refuses_its_own_sentence_is_shown_the_button_stays_and_no_other_way_is_tried(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("refused"), folder("refused"));
    gh.view(&ready_view(12));
    gh.refuses("X Pull request #12 is not mergeable: the base branch policy prohibits the merge.\nTo use administrator privileges to immediately merge the pull request, add the `--admin` flag.");
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    confirm(cx, &sheet);
    assert!(is_open(cx, &sheet), "the sheet stays over a refusal");
    let shown = report(cx, &sheet);
    assert!(shown.contains("problem: gh said: X Pull request #12 is not mergeable: the base branch policy prohibits the merge."), "{shown}");
    assert!(shown.contains("task merge: fix-parser, ready") && shown.contains("button: Merge into main"), "the button is still the one to press: {shown}");
    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "one try, as a squash, and not `--admin`, `--auto`, `--merge` or `--rebase`: {:?}", gh.calls());
    assert_eq!(merged_pull(cx, &sheet, &root), None, "the card says nothing of a merge that was refused");
    assert!(sheet.told.borrow().is_empty());
    // Pressed again, it is the same one word to GitHub, never a stronger one.
    confirm(cx, &sheet);
    assert_eq!(gh.merges(), ["pr merge 12 --squash", "pr merge 12 --squash"]);
    assert!(root.join("kept.txt").exists());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_that_changed_since_the_sheet_looked_is_not_merged_over_and_the_sheet_says_how_it_stands_now(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("changed"), folder("changed"));
    // The sheet looked when it was ready; now a check of it fails.
    gh.view(&failing_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    confirm(cx, &sheet);
    assert_eq!(gh.merges().len(), 0, "gh is never told to merge what is held back now: {:?}", gh.calls());
    assert!(is_open(cx, &sheet));
    let shown = report(cx, &sheet);
    assert!(shown.contains("problem: it is not ready to merge: "), "{shown}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn only_the_pull_request_of_the_tasks_own_branch_is_merged(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("own"), folder("own"));
    // GitHub says the branch's pull request is another one than the sheet showed.
    gh.view(&ready_view(99));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    confirm(cx, &sheet);
    assert_eq!(gh.merges().len(), 0, "{:?}", gh.calls());
    let shown = report(cx, &sheet);
    assert!(shown.contains("#12 is not the pull request of this branch"), "{shown}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_merge_that_github_only_queued_is_not_said_to_be_done(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("queue"), folder("queue"));
    gh.view(&ready_view(12));
    // The pull request is still open when GitHub is asked again: a merge queue holds it.
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    confirm(cx, &sheet);
    assert_eq!(gh.merges(), ["pr merge 12 --squash"]);
    assert_eq!(merged_pull(cx, &sheet, &root), None, "the card does not say merged until GitHub does");
    assert_eq!(sheet.told.borrow().as_slice(), ["GitHub took the merge of #12, but does not say it is merged yet: it may be waiting in a merge queue."]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_sheet_is_not_put_away_while_github_is_asked(cx: &mut TestAppContext) {
    let (_gh, root) = (StandIn::new("working"), folder("working"));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    sheet
        .handle
        .update(cx, |_, _, cx| {
            sheet.workspace.update(cx, |ws, _| {
                if let Some(Dialog::Merge(ask)) = &mut ws.task {
                    ask.working = true;
                }
            })
        })
        .expect("the window is open");
    close(cx, &sheet);
    key(cx, &sheet, "escape");
    assert!(is_open(cx, &sheet), "what GitHub was asked cannot be taken back, so the sheet waits for the answer");
    let shown = report(cx, &sheet);
    assert!(shown.contains(", merging") && shown.contains("button: Merging\u{2026}"), "{shown}");
}

#[gpui_kit::test]
fn the_question_of_an_archive_is_calm_for_a_task_whose_pull_request_was_merged(cx: &mut TestAppContext) {
    let window = opened(cx);
    let asked = |cx: &mut TestAppContext, state: worktree::State, merged_pr: Option<u64>| {
        window
            .handle
            .update(cx, |_, _, cx| {
                window.workspace.update(cx, |ws, cx| {
                    let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
                    let ask = ArchiveTask { here, standing: Some(Ok((state, None))), working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr };
                    ws.task = Some(Dialog::Archive(Box::new(ask)));
                })
            })
            .expect("the window is open");
        cx.run_until_parked();
        report(cx, &window)
    };
    let in_fix = |changed, alone, ahead| worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), changed, alone, ahead, ..Default::default() };
    // GitHub merged it, and its branch there is gone: the commits are only here, and that is no loss.
    let calm = asked(cx, in_fix(0, 3, 3), Some(12));
    assert!(calm.contains("merged as #12"), "{calm}");
    assert!(calm.contains("Merged into main as #12. 3 commits of cursio/fix are only here, and it keeps them."), "{calm}");
    assert!(calm.contains("button: Archive and remove Worktree\n") && !calm.contains("something would be lost"), "{calm}");
    // The same task with no word from GitHub is what it was: the red button.
    let alarmed = asked(cx, in_fix(0, 3, 3), None);
    assert!(alarmed.contains("3 commits exist only here; cursio/fix keeps them."), "{alarmed}");
    assert!(alarmed.contains("button: Archive and remove Worktree anyway") && alarmed.contains("something would be lost"), "{alarmed}");
    // What is not committed is lost whatever GitHub merged.
    let files = asked(cx, in_fix(2, 0, 3), Some(12));
    assert!(files.contains("2 uncommitted files will be lost.") && files.contains("button: Archive and remove Worktree anyway"), "{files}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn commits_after_the_last_push_and_files_not_committed_are_said_in_a_line_each_and_do_not_hold_the_button(cx: &mut TestAppContext) {
    let (gh, (base, _project, task)) = (StandIn::new("warn"), project_with_task("warn"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    // What the pull request does not have: two commits made after the push, and three files that no commit has.
    for step in 1..=2 {
        git(&task, &["commit", "-q", "--allow-empty", "-m", &format!("after the push {step}")]);
    }
    for note in 1..=3 {
        fs::write(task.join(format!("note-{note}.txt")), "not committed").unwrap();
    }
    let roots = base.join("no-such-folder").display().to_string();
    let window = opened_with(cx, move |ws| {
        ws.config.project_roots = vec![roots];
        ws.projects.recents = projects::Recents::new(&[]);
    });
    window
        .handle
        .update(cx, |_, window_, cx| {
            window.workspace.update(cx, |ws, cx| {
                ws.open_tab(Some(task.clone()), None, window_, cx);
                ws.board_do(Act::Merge, 0, window_, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();

    let shown = report(cx, &window);
    assert!(shown.contains("task merge: task, ready"), "the warnings do not hold the button: {shown}");
    assert!(shown.contains("button: Merge into main"), "{shown}");
    assert!(shown.contains("2 commits after the last push are not in it."), "{shown}");
    assert!(shown.contains("3 files in the worktree are not committed."), "{shown}");
    assert!(
        shown.contains("3 commits of cursio/fix-parser go into main on GitHub as one commit (squash). It is never forced."),
        "only the three that GitHub has are counted: {shown}"
    );
    assert!(gh.merges().is_empty(), "{:?}", gh.calls());

    key(cx, &window, "enter");

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "still one squash: {:?}", gh.calls());
    // The merge took nothing of the worktree: the files and the commits that GitHub has not are where they were.
    assert!((1..=3).all(|note| task.join(format!("note-{note}.txt")).exists()), "the files are not touched");
    assert_eq!(git(&task, &["rev-list", "--count", "main..HEAD"]), "5", "the commits are not touched");
    let _ = fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[gpui_kit::test]
fn after_the_sheet_merged_it_the_question_of_archiving_that_task_knows_and_is_calm_about_the_commits_only_the_worktree_has(cx: &mut TestAppContext) {
    let (gh, (base, _project, task)) = (StandIn::new("then-archive"), project_with_task("then-archive"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    // Once GitHub has merged a pull request it takes the branch away over there: no remote has the three commits any more, and git alone
    // would call taking the worktree away a loss (a squash merge does not make the branch an ancestor of main either).
    git(&task, &["update-ref", "-d", "refs/remotes/origin/cursio/fix-parser"]);
    let roots = base.join("no-such-folder").display().to_string();
    let window = opened_with(cx, move |ws| {
        ws.config.project_roots = vec![roots];
        ws.projects.recents = projects::Recents::new(&[]);
    });
    window
        .handle
        .update(cx, |_, window_, cx| {
            window.workspace.update(cx, |ws, cx| {
                ws.open_tab(Some(task.clone()), None, window_, cx);
                ws.board_do(Act::Merge, 0, window_, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    key(cx, &window, "enter");
    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());

    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.open_archive_task(window_, cx))).expect("the window is open");
    cx.run_until_parked();

    let asked = report(cx, &window);
    assert!(asked.contains("task archive: task, merged as #12"), "what the Board read of the pull request reaches the question: {asked}");
    assert!(asked.contains("Merged into main as #12. 3 commits of cursio/fix-parser are only here, and it keeps them."), "{asked}");
    assert!(asked.contains("button: Archive and remove Worktree\n") && !asked.contains("something would be lost"), "the plain button, not the red one: {asked}");
    let _ = fs::remove_dir_all(&base);
}

// ---- the commit the sheet showed (b857) -----------------------------------------------------------------------------------------------

/// The commit that the sheet looked at, and the name of one that a push made after it.
#[cfg(unix)]
const SHOWN: &str = "1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d";
#[cfg(unix)]
const PUSHED: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c";

/// What `ready_view` prints, with the commit that the branch is at (`headRefOid`) in it.
#[cfg(unix)]
fn ready_view_at(number: u64, oid: &str) -> String {
    ready_view(number).replacen("\"headRefName\"", &format!("\"headRefOid\":\"{oid}\",\"headRefName\""), 1)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_push_after_the_sheet_looked_is_not_merged_under_the_lines_it_showed_and_the_sheet_looks_again_and_merges_the_commit_it_shows_then(cx: &mut TestAppContext) {
    let (gh, (base, _project, task)) = (StandIn::new("head_moved"), project_with_task("head_moved"));
    gh.view(&ready_view_at(12, SHOWN));
    gh.after_the_merge(&merged_view(12));
    let roots = base.join("no-such-folder").display().to_string();
    let window = opened_with(cx, move |ws| {
        ws.config.project_roots = vec![roots];
        ws.projects.recents = projects::Recents::new(&[]);
    });
    window
        .handle
        .update(cx, |_, window_, cx| {
            window.workspace.update(cx, |ws, cx| {
                ws.open_tab(Some(task.clone()), None, window_, cx);
                ws.board_do(Act::Merge, 0, window_, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    assert!(report(cx, &window).contains("task merge: task, ready"), "{}", report(cx, &window));
    assert!(gh.merges().is_empty(), "the press alone merges nothing: {:?}", gh.calls());

    // A commit was pushed while the sheet stood open, and its checks passed too: GitHub now has a pull request that the person did not see.
    gh.view(&ready_view_at(12, PUSHED));
    key(cx, &window, "enter");

    assert!(gh.merges().is_empty(), "what was shown is not what GitHub has: nothing is merged: {:?}", gh.calls());
    assert!(is_open(cx, &window), "the sheet stays");
    let shown = report(cx, &window);
    assert!(shown.contains("problem: A new commit landed after you looked. Look again, then merge."), "{shown}");
    assert!(shown.contains("task merge: task, ready") && shown.contains("button: Merge into main"), "it looked again, and the button is back: {shown}");
    assert!(gh.calls().iter().filter(|call| call.starts_with("pr view")).count() >= 3, "it was asked again after the refusal: {:?}", gh.calls());

    // Now the sheet shows the newer commit, and the next press merges THAT one, and asks GitHub to match it.
    key(cx, &window, "enter");
    assert_eq!(gh.merges(), [format!("pr merge 12 --squash --match-head-commit {PUSHED}")], "{:?}", gh.calls());
    assert!(!is_open(cx, &window), "the sheet goes when GitHub took the merge");
    let _ = fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_that_github_has_not_given_a_commit_for_is_merged_as_before_with_no_word_about_a_commit(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("head_none"), folder("head_none"));
    // `ready_view` carries no `headRefOid` (an older `gh`, a stand-in): the merge is the one of the first days.
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    confirm(cx, &sheet);
    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());
    assert!(!is_open(cx, &sheet));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_push_after_the_sheet_looked_asks_the_poll_of_the_changes_panel_to_read_the_pull_request_again(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("head_poll"), folder("head_poll"));
    gh.view(&ready_view_at(12, PUSHED));
    let shown = Pr { head_sha: SHOWN.to_string(), ..pr_of(12) };
    let sheet = open_sheet(cx, &root, looked(Some(shown.clone())));
    the_panel_has_read(cx, &sheet, shown);
    let before = next_look_of_the_panel(cx, &sheet);
    assert!(before > gitops::watcher::BUSY, "its next look is the quiet one, two minutes after its last: {before:?}");

    confirm(cx, &sheet);

    assert!(gh.merges().is_empty(), "{:?}", gh.calls());
    let after = next_look_of_the_panel(cx, &sheet);
    assert!(after <= gitops::watcher::BUSY, "the panel drew the old commit, and is asked to read the pull request again: {after:?}");
}
