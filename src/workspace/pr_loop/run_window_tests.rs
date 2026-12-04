//! The window's side of the loop, in windows of GPUI's test platform: a Thread in a folder of the test's own (real git, so the folder is a
//! branch), a stand-in `gh` that keeps every call it gets (the real `gh` is never run and GitHub is never reached), and the window told what
//! GitHub said (`tell`), as a poll would have told it. What is pinned: a switch is kept for its pull request and nothing is done while both
//! are off; a send that the Thread refuses stops the loop and says why, and what was refused is not counted as a try; an agent that is not
//! up is waited for and nothing is stopped; the squash is made once, by the one door, and a refusal of GitHub's rules is shown as it was
//! worded and not asked again. The one thing these windows cannot see is a send that is TAKEN: the test session has no agent behind it, so
//! that is the script's (`pr_loop_gui.sh`, on a Mac mini).

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::gitops::{Check, CheckState, Checks, Mergeable};
#[cfg(unix)]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::pr_loop::terminal_agent;
#[cfg(unix)]
use crate::workspace::ship::branch::Folder;
#[cfg(unix)]
use gpui_kit::test::TestWindowExt as _;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, point, size};
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::process::Command;

#[cfg(unix)]
const PANE: PaneId = 71;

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
fn view_of(number: u64, head: &str, checks: &[String]) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"{head}","isDraft":false,"mergeable":"MERGEABLE","number":{number},"reviewDecision":"","state":"OPEN","statusCheckRollup":[{}],"title":"Mend it","url":"https://github.com/o/r/pull/{number}"}}"#,
        checks.join(",")
    )
}

#[cfg(unix)]
fn passed() -> Vec<String> {
    ["build", "test"].map(|name| run_of(name, "COMPLETED", "SUCCESS")).to_vec()
}

/// A `gh` of the test's own, in a folder of its own: `pr view` prints what the file `view` has, `pr merge` ends with 0 or, where the file
/// `merge-err` is, says what it has and ends with 1, and anything else is refused. Every call is kept, a call to a line.
#[cfg(unix)]
struct StandIn {
    dir: PathBuf,
}

#[cfg(unix)]
impl StandIn {
    #[cfg(unix)]
    fn new(name: &str) -> StandIn {
        let dir = temp().join(format!("cursio-loop-gh-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let script = [
            "#!/bin/sh",
            "D=\"$(dirname \"$0\")/..\"",
            "echo \"$*\" >> \"$D/calls\"",
            "case \"$1 $2\" in",
            "  \"pr view\")",
            "    [ -f \"$D/view\" ] && { cat \"$D/view\"; exit 0; }",
            "    echo 'no pull requests found for branch \"feature\"' >&2; exit 1 ;;",
            "  \"pr merge\")",
            "    [ -f \"$D/merge-err\" ] && { cat \"$D/merge-err\" >&2; exit 1; }",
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

    fn refuse_merge_with(&self, words: &str) {
        fs::write(self.dir.join("merge-err"), words).unwrap();
    }

    /// Each call the stand-in has had, as one line of its arguments.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn merges(&self) -> Vec<String> {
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

// ---- a folder and a window -------------------------------------------------------------------------------------------------------------

/// The folder of the temp area with its links resolved: the window finds a folder by the path it is given, and the temp folder of a Mac is a
/// link.
#[cfg(unix)]
fn temp() -> PathBuf {
    crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir())
}

#[cfg(unix)]
fn git(dir: &Path, args: &[&str]) {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
}

/// A project on the branch `feature`, one commit ahead of `main`.
#[cfg(unix)]
fn project(name: &str) -> PathBuf {
    let dir = temp().join(format!("cursio-loop-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["switch", "-q", "-c", "feature"]);
    fs::write(dir.join("a.txt"), "two\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "Change the line"]);
    dir
}

#[cfg(unix)]
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

/// A window of one tab with a Thread in `folder`, as a program that began a conversation there would have left it. The window does not ask
/// GitHub or git by itself (`tell` says what they said).
#[cfg(unix)]
fn scene(cx: &mut TestAppContext, folder: &Path, ready: bool) -> Scene {
    seated(cx, folder, Seat::Thread { ready })
}

/// What sits in the one pane of a scene.
#[cfg(unix)]
enum Seat {
    /// A Thread of an agent that began a conversation in the folder.
    Thread { ready: bool },
    /// A Terminal pane in the folder with this program running in it (none: a shell with nothing in it yet).
    Terminal(Option<&'static str>),
}

/// A window of one tab with `seat` in its pane, in `folder` (b859: the loop meets a Task whose agent has no Thread).
#[cfg(unix)]
fn seated(cx: &mut TestAppContext, folder: &Path, seat: Seat) -> Scene {
    seated_in(cx, vec![(PANE, seat, folder.to_path_buf())])
}

/// A window of one tab with a pane for each of `seats`, each in its own folder: the first holds the focus, as the first pane of a tab does
/// (build143 t2: the loop chooses among the panes of a branch).
#[cfg(unix)]
fn seated_in(cx: &mut TestAppContext, seats: Vec<(PaneId, Seat, PathBuf)>) -> Scene {
    let ids: Vec<PaneId> = seats.iter().map(|(id, _, _)| *id).collect();
    let guard = crate::probe::lock_window();
    // What a test said of the programs under a pane's shell is its own: a pane starts with none.
    for id in &ids {
        terminal_agent::set_test_words(*id, None);
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(gpui_kit::px(0.0), gpui_kit::px(0.0)), size(gpui_kit::px(1280.0), gpui_kit::px(800.0))))),
        ..Default::default()
    };
    let nowhere = temp().join("cursio-loop-no-such-folder").display().to_string();
    let (handle, workspace) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.project_roots = vec![nowhere];
                ws.projects.recents = projects::Recents::new(&[]);
                ws.files.card.ship.branches_on = false;
                tab_of(&mut ws, &ids, "work", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update(|cx| {
        for (id, seat, cwd) in seats {
            let terminal = workspace.read(cx).panes[&id].terminal.clone();
            let name = cwd.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            terminal.update(cx, |terminal, cx| {
                match seat {
                    Seat::Thread { ready } => terminal.hears(
                        &[
                            crate::chat::Event::Reset,
                            crate::chat::Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready, session: Some(format!("pr-loop-{name}-{id}")) },
                        ],
                        cx,
                    ),
                    Seat::Terminal(program) => {
                        terminal.process = program.map(str::to_string);
                        cx.notify();
                    }
                }
                terminal.cwd = Some(cwd);
            });
        }
    });
    cx.run_until_parked();
    Scene { _guard: guard, handle, workspace }
}

/// One frame of the window, a little time after the last one, and what was asked away from the window comes back.
#[cfg(unix)]
fn frame(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[cfg(unix)]
fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.into(), state, workflow: None, url: Some(format!("https://github.com/o/r/actions/runs/1/job/{name}")) }
}

/// A pull request number of this test's own (`test` is under 100): the file of the loop is shared by the tests of the process, and one
/// address is one entry. The step is 100 and no longer 10 since the tests passed nine (b859).
#[cfg(unix)]
fn number_of(test: u64) -> u64 {
    9_000_000 + (std::process::id() as u64 % 10_000) * 100 + test
}

#[cfg(unix)]
fn pr(number: u64, checks: Vec<Check>) -> Pr {
    Pr {
        number,
        state: PrState::Open,
        url: format!("https://github.com/o/loop-{}/pull/{number}", std::process::id()),
        title: "Mend it".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "feature".into(),
        base: "main".into(),
        checks: Checks::of(checks),
        head_sha: String::new(),
    }
}

#[cfg(unix)]
fn graph() -> gitops::Graph {
    let row = |oid: &str, subject: &str, lane: &str, fork: bool| {
        serde_json::json!({ "oid": oid, "short": oid, "subject": subject, "author": "A", "time": 1_800_000_000, "lane": lane, "parents": [], "refs": [], "fork": fork })
    };
    let rows = vec![row("aaa1111", "Change the line", "branch", false), row("ccc3333", "Start", "base", true)];
    serde_json::from_value(serde_json::json!({ "base": "main", "branch": "feature", "rows": rows, "earlier": 0, "capped": false })).unwrap()
}

/// The window is told what GitHub says of the folder of the Thread, as the poll would have told it. Gives the folder.
#[cfg(unix)]
fn tell(cx: &mut TestAppContext, scene: &Scene, pr: Pr) -> PathBuf {
    let root = cx.update(|cx| scene.workspace.read(cx).branch_folder_of(PANE)).expect("the Thread is in a git folder");
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let mut folder = Folder::new(Some("feature".to_string()));
            folder.pr = Some(Ok(Some(pr)));
            folder.graph = Some(Ok(graph()));
            ws.files.card.ship.folders.insert(root.clone(), folder);
            cx.notify();
        })
    });
    root
}

/// What the loop of the folder keeps, read as the window does.
#[cfg(unix)]
fn view_of_loop(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> LoopView {
    cx.update(|cx| scene.workspace.read(cx).loop_view_of(root)).expect("the loop is offered here")
}

#[cfg(unix)]
fn turn(cx: &mut TestAppContext, scene: &Scene, root: &Path, which: Which, on: bool) {
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_turn(root, which, on, cx)));
    cx.run_until_parked();
}

/// A fresh reading of the red checks, as `cursio git ci-report` would have given it, put where the loop keeps it: a window has no real
/// `gh` to read it from.
#[cfg(unix)]
fn read_red(cx: &mut TestAppContext, scene: &Scene, root: &Path, pr: &Pr, log: &str) {
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.loop_load(root, pr);
            let runs = red_runs(pr);
            let names: Vec<String> = runs.iter().map(|(name, _)| name.clone()).collect();
            let looking = ws.loop_mut(root).expect("the folder is followed");
            looking.ci = Some(Ci {
                at: Instant::now(),
                logs: names.iter().map(|name| (name.clone(), log_hash(log))).collect(),
                names,
                runs,
                text: "A check failed: build\n\nIts log:\nerror: it broke\n".to_string(),
            });
            looking.ci_tried = Some(Instant::now());
        })
    });
}

#[cfg(unix)]
fn record_of(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> Record {
    cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.get(root).map(|folder| folder.looking.record.clone())).expect("the folder is followed")
}

#[cfg(unix)]
fn said(view: &LoopView) -> String {
    view.line.as_ref().map(|line| line.words.clone()).unwrap_or_default()
}

// ---- the tests -------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_is_kept_for_its_pull_request_and_both_off_asks_nobody_and_does_nothing(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("switch"), project("switch"));
    let scene = scene(cx, &repo, true);
    let root = tell(cx, &scene, pr(number_of(1), vec![check("build", CheckState::Passed)]));

    // Nothing was turned on: nothing is said, nothing is asked, and the view offers both switches, off.
    for _ in 0..3 {
        frame(cx, &scene);
    }
    let first = view_of_loop(cx, &scene, &root);
    assert_eq!((first.switches.fix, first.switches.merge, first.line.clone()), (false, false, None));
    assert!(gh.calls().is_empty(), "both off: GitHub is not asked: {:?}", gh.calls());

    turn(cx, &scene, &root, Which::Fix, true);
    let url = cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders[&root].looking.url.clone()).unwrap();
    let on = view_of_loop(cx, &scene, &root);
    assert!(on.switches.fix && !on.switches.merge, "{on:?}");
    assert!(store::load(&url).switches.fix, "what was turned on is in the file, by the address of the pull request");
    let record = record_of(cx, &scene, &root);
    assert!(record.power.is_some(), "turning it on fixes what the Thread's agent may do");
    assert_eq!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders[&root].looking.pane), Some(PANE), "the Thread of the branch is the one asked");

    turn(cx, &scene, &root, Which::Fix, false);
    assert!(!view_of_loop(cx, &scene, &root).switches.fix);
    assert!(!store::load(&url).switches.fix, "and off is kept too");
    assert!(gh.merges().is_empty());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_send_that_the_thread_refuses_stops_the_loop_says_why_and_is_not_counted_as_a_try(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("refused"), project("refused"));
    let scene = scene(cx, &repo, true);
    let red = pr(number_of(2), vec![check("build", CheckState::Failed), check("test", CheckState::Passed)]);
    let root = tell(cx, &scene, red.clone());
    read_red(cx, &scene, &root, &red, "error: it broke");

    // The Thread is at rest and the person is not typing: the loop sends. The test session has no agent behind it, so the Thread refuses.
    turn(cx, &scene, &root, Which::Fix, true);

    let record = record_of(cx, &scene, &root);
    assert!(matches!(record.fix_stop, Some(Reason::SendRefused(ref why)) if why.contains("Reconnecting")), "{:?}", record.fix_stop);
    assert_eq!(record.tries.sent, 0, "what was refused is no try");
    let line = said(&view_of_loop(cx, &scene, &root));
    assert!(line.starts_with("Stopped: "), "{line}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let url = red.url.clone();
    assert!(matches!(store::load(&url).fix_stop, Some(Reason::SendRefused(_))), "and the stop is kept: it stands until the person turns the switch off and on");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_is_not_up_is_waited_for_and_nothing_is_stopped(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("waits"), project("waits"));
    let scene = scene(cx, &repo, false);
    let red = pr(number_of(3), vec![check("build", CheckState::Failed)]);
    let root = tell(cx, &scene, red.clone());
    read_red(cx, &scene, &root, &red, "error: it broke");

    turn(cx, &scene, &root, Which::Fix, true);

    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (None, 0), "it waits: no stop, no try");
    let line = said(&view_of_loop(cx, &scene, &root));
    assert!(line.contains("waiting"), "{line}");
    assert!(gh.calls().is_empty(), "it asks nobody for the time: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn all_green_with_merge_on_squashes_once_by_the_one_door_and_says_merged(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("merge"), project("merge"));
    let number = number_of(4);
    gh.view(&view_of(number, "feature", &passed()));
    let scene = scene(cx, &repo, true);
    let green = pr(number, vec![check("build", CheckState::Passed), check("test", CheckState::Passed)]);
    let root = tell(cx, &scene, green.clone());
    // What reviewers wrote was read a moment ago and there is nothing open.
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.loop_load(&root, &green);
            let looking = ws.loop_mut(&root).expect("the folder is followed");
            looking.record.tries.looked = true;
            looking.comments = Some(Comments { at: Instant::now(), hashes: Vec::new(), text: None });
        })
    });

    turn(cx, &scene, &root, Which::Merge, true);
    for _ in 0..3 {
        frame(cx, &scene);
    }

    assert_eq!(gh.merges(), vec![format!("pr merge {number} --squash")], "one squash, and nothing else is ever asked of `gh pr merge`");
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Merged");
    // What GitHub was asked is known at once: the chip and the Branch view must not offer the merge for the 15 seconds that two looks are apart.
    let known = cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders.get(&root).and_then(|folder| folder.pr.clone()));
    assert!(matches!(&known, Some(Ok(Some(told))) if told.state == PrState::Merged), "the folder knows it is merged: {known:?}");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_merge_that_the_rules_of_the_repository_refuse_says_what_they_said_and_is_not_asked_again(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("rules"), project("rules"));
    let number = number_of(5);
    gh.view(&view_of(number, "feature", &passed()));
    gh.refuse_merge_with("X Pull request is not mergeable: the base branch policy prohibits the merge");
    let scene = scene(cx, &repo, true);
    let green = pr(number, vec![check("build", CheckState::Passed), check("test", CheckState::Passed)]);
    let root = tell(cx, &scene, green.clone());
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.loop_load(&root, &green);
            let looking = ws.loop_mut(&root).expect("the folder is followed");
            looking.record.tries.looked = true;
            looking.comments = Some(Comments { at: Instant::now(), hashes: Vec::new(), text: None });
        })
    });

    turn(cx, &scene, &root, Which::Merge, true);
    for _ in 0..4 {
        frame(cx, &scene);
    }

    let line = said(&view_of_loop(cx, &scene, &root));
    assert!(line.starts_with("Stopped: GitHub did not merge it (") && line.contains("base branch policy"), "{line}");
    assert!(!line.contains("gh said"), "the words are the rules' own, not the program's: {line}");
    assert_eq!(gh.merges().len(), 1, "GitHub is not asked to merge again: {:?}", gh.calls());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_check_that_fails_again_in_a_new_run_is_read_again_and_not_judged_by_the_log_of_the_run_before(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("rerun"), project("rerun"));
    let scene = scene(cx, &repo, true);
    let first = pr(number_of(6), vec![check("build", CheckState::Failed)]);
    let root = tell(cx, &scene, first.clone());
    read_red(cx, &scene, &root, &first, "error: it broke");
    // The loop has asked once, for this run and this log.
    let run_before = first.checks.items[0].url.clone();
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let looking = ws.loop_mut(&root).expect("the folder is followed");
            looking.record.switches.fix = true;
            looking.record.tries.asked_fix(vec![Sent { name: "build".into(), url: run_before, log: log_hash("error: it broke") }]);
        })
    });
    // The agent pushed, and `build` is red again in a NEW run: the same name and another link.
    let mut again = first.clone();
    again.checks.items[0].url = Some("https://github.com/o/r/actions/runs/2/job/build".into());
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            ws.files.card.ship.folders.get_mut(&root).expect("the folder is followed").pr = Some(Ok(Some(again)));
            ws.loop_look(&root, cx);
        })
    });

    // Its log was never read, so nothing is said of it yet: the loop does not stop for "the same failure" by the log of the run before.
    let record = record_of(cx, &scene, &root);
    assert_eq!(record.fix_stop, None, "judged by the log of the run before: {:?}", record.fix_stop);
    let line = said(&view_of_loop(cx, &scene, &root));
    assert!(line.starts_with("Looking after it: try 1 of 3, reading"), "{line}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

// ---- the commit whose checks were read (b857) ------------------------------------------------------------------------------------------

/// The commit that the checks the loop read were of, and the name of one that a push made after it.
#[cfg(unix)]
const SEEN: &str = "1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d";
#[cfg(unix)]
const PUSHED: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c";

/// What `view_of` prints, with the commit that the branch is at (`headRefOid`) in it.
#[cfg(unix)]
fn view_at(number: u64, head: &str, checks: &[String], oid: &str) -> String {
    view_of(number, head, checks).replacen("\"headRefName\"", &format!("\"headRefOid\":\"{oid}\",\"headRefName\""), 1)
}

/// The loop with `Merge` on for a green pull request that was read at the commit `SEEN`, as the window knows it: it merges at its next look.
#[cfg(unix)]
fn merge_on_at_the_seen_commit(cx: &mut TestAppContext, scene: &Scene, number: u64) -> PathBuf {
    let mut green = pr(number, vec![check("build", CheckState::Passed), check("test", CheckState::Passed)]);
    green.head_sha = SEEN.to_string();
    let root = tell(cx, scene, green.clone());
    // What reviewers wrote was read a moment ago and there is nothing open.
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.loop_load(&root, &green);
            let looking = ws.loop_mut(&root).expect("the folder is followed");
            looking.record.tries.looked = true;
            looking.comments = Some(Comments { at: Instant::now(), hashes: Vec::new(), text: None });
        })
    });
    turn(cx, scene, &root, Which::Merge, true);
    for _ in 0..3 {
        frame(cx, scene);
    }
    root
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_loop_asks_github_to_merge_the_commit_whose_checks_it_read_and_no_other(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("merge_head"), project("merge_head"));
    let number = number_of(7);
    gh.view(&view_at(number, "feature", &passed(), SEEN));
    let scene = scene(cx, &repo, true);
    let root = merge_on_at_the_seen_commit(cx, &scene, number);
    assert_eq!(gh.merges(), vec![format!("pr merge {number} --squash --match-head-commit {SEEN}")], "{:?}", gh.calls());
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Merged");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_push_after_the_loop_read_the_checks_is_not_merged_and_is_no_refusal_of_github(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("merge_moved"), project("merge_moved"));
    let number = number_of(8);
    // GitHub is at a newer commit than the one whose checks were read (and the checks of the new one may well be green too).
    gh.view(&view_at(number, "feature", &passed(), PUSHED));
    let scene = scene(cx, &repo, true);
    let root = merge_on_at_the_seen_commit(cx, &scene, number);
    assert!(gh.merges().is_empty(), "the commit that was read is not the one GitHub has: {:?}", gh.calls());
    let record = record_of(cx, &scene, &root);
    assert_eq!(record.merge_stop, None, "a push is not GitHub's rules refusing: nothing is stopped, the next look decides again");
    let line = said(&view_of_loop(cx, &scene, &root));
    assert!(!line.starts_with("Stopped"), "{line}");
    let _ = fs::remove_dir_all(&repo);
}

// ---- the three agents a Task can have (b859) ------------------------------------------------------------------------------------------

/// A red pull request in a scene, with fixing turned on, as the person would have it: the folder, and the line under the switches.
#[cfg(unix)]
fn fix_turned_on(cx: &mut TestAppContext, scene: &Scene, number: u64) -> (PathBuf, String) {
    let red = pr(number, vec![check("build", CheckState::Failed), check("test", CheckState::Passed)]);
    let root = tell(cx, scene, red.clone());
    read_red(cx, scene, &root, &red, "error: it broke");
    turn(cx, scene, &root, Which::Fix, true);
    let line = said(&view_of_loop(cx, scene, &root));
    (root, line)
}

/// MENDED to the new fact by build143 t3. b859 pinned here that a Task whose agent runs in a Terminal pane stops at once with "this Task's agent is in
/// a Terminal pane, not a Thread", and that nothing is typed into the pane. Since build143 the loop looks after such a Task as it does after a Thread's:
/// the stop is not made any more, and what stays is the rule under it, that nothing is typed over what the loop cannot read. This agent was started
/// with `claude` and nothing else (its power is known), and the screen of its pane shows no box to read, so the loop waits and says that it cannot tell.
#[cfg(unix)]
#[gpui_kit::test]
fn a_task_whose_agent_runs_in_a_terminal_pane_waits_and_says_when_it_cannot_tell_and_nothing_is_typed_into_the_pane(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("in_terminal"), project("in_terminal"));
    let scene = seated(cx, &repo, Seat::Terminal(Some("claude")));
    terminal_agent::set_test_words(PANE, Some(&["claude"]));
    let (root, line) = fix_turned_on(cx, &scene, number_of(9));

    assert_eq!(line, "Looking after it: waiting, it cannot tell if you have words in this agent's box");
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (None, 0), "nothing was stopped and nothing was tried");
    let typed = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].terminal.read(cx).written_bytes());
    assert!(typed.is_empty(), "nothing is typed over a box that cannot be read: {typed:?}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    terminal_agent::set_test_words(PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

/// The other half of the same pin: an agent in a Terminal pane whose start line says nothing the loop can read of what it may do is one whose reach
/// it does not know, and the Task stops, in words that say so (b859 said it was in a Terminal pane). Mended to the NEW fact (build143, t6): the words
/// were the Thread's sentence for a power that moved with `(Cursio cannot tell what this agent may do)` after it, which the panel's line cut off.
#[cfg(unix)]
#[gpui_kit::test]
fn a_task_whose_agent_in_a_terminal_pane_has_a_power_that_cannot_be_read_stops_and_says_so(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("power_unread"), project("power_unread"));
    let scene = seated(cx, &repo, Seat::Terminal(Some("claude")));
    terminal_agent::set_test_words(PANE, None);
    let (root, line) = fix_turned_on(cx, &scene, number_of(12));

    assert_eq!(line, "Stopped: Cursio cannot tell what this agent may do");
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (Some(Reason::PowerUnread), 0));
    let typed = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].terminal.read(cx).written_bytes());
    assert!(typed.is_empty(), "nothing is typed into a pane whose agent's reach is not known: {typed:?}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_task_with_no_agent_at_all_is_still_told_that_the_agent_is_gone(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("no_agent"), project("no_agent"));
    // A Terminal pane in the folder, with a shell in it: no agent, and no Thread.
    let scene = seated(cx, &repo, Seat::Terminal(Some("zsh")));
    let (root, line) = fix_turned_on(cx, &scene, number_of(10));

    assert_eq!(line, "Stopped: the agent of this Thread is gone");
    assert_eq!(record_of(cx, &scene, &root).fix_stop, Some(Reason::AgentGone));
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_task_whose_agent_has_a_thread_is_neither_told_it_has_none_nor_stopped_while_the_agent_is_not_up(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("has_thread"), project("has_thread"));
    let scene = scene(cx, &repo, false);
    let (root, line) = fix_turned_on(cx, &scene, number_of(11));

    assert_eq!(line, "Looking after it: waiting for the agent to finish", "a Thread that is not up yet is waited for");
    assert_eq!(record_of(cx, &scene, &root).fix_stop, None);
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

// The pane the loop asks and how it reads it, row by row (build143 t1).
#[path = "seat_window_tests.rs"]
mod seat;

// How the loop reads an agent in a Terminal pane (build143 t3).
#[path = "terminal_window_tests.rs"]
mod terminal;

// What the loop types into a Terminal pane, and when it does not (build143 t4).
#[path = "terminal_send_window_tests.rs"]
mod terminal_send;

// A conflict with the base, told once for each head and base (build143 t5).
#[path = "conflict_window_tests.rs"]
mod conflict;
