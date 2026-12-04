//! The Board follows the pull request, in a window of GPUI's test platform (`build144_board_follows_pr`, t3, t4 and t5): three tabs that each run
//! an agent, in folders that are git repositories of the test's own (real git), and a stand-in `gh` that keeps every call it is run with and answers
//! what the test tells it to; the real `gh` is never run and GitHub is never reached. What is pinned: nothing is asked while the Board is not open,
//! nor while the window cannot be seen; once the Board is open each folder is asked once and no faster than the watcher allows; a
//! card goes to the tray its pull request puts it in at the first answer that says so and not before (Needs you, then Review, then Done), the
//! flight it makes ends and nothing else moves, and the number on the bar's button follows it while the Board is open and is what the agents say
//! alone when it is not.

#[cfg(unix)]
use super::board::{ask_again, reads};
#[cfg(unix)]
use super::motion::ARRIVE;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::workspace::door_tests::quiet_workspace;
#[cfg(unix)]
use crate::workspace::popover_kit::window;
#[cfg(unix)]
use gpui_kit::test::TestWindowExt as _;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
#[cfg(unix)]
use gpui_kit::WindowVisibility;
#[cfg(unix)]
use std::collections::BTreeMap;
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::time::Duration;

// ---- what the stand-in gh says ---------------------------------------------------------------------------------------------------------------

/// What `gh pr view --json statusCheckRollup` prints for a check run.
#[cfg(unix)]
fn run_of(name: &str, status: &str, conclusion: &str) -> String {
    format!(
        r#"{{"__typename":"CheckRun","completedAt":"2026-10-21T08:03:00Z","conclusion":"{conclusion}","detailsUrl":"https://github.com/o/r/actions/runs/1/job/{name}","name":"{name}","startedAt":"2026-10-21T08:00:00Z","status":"{status}","workflowName":"CI"}}"#
    )
}

/// What `gh pr view` prints for pull request `number`, with its state, whether it is a draft, and its checks.
#[cfg(unix)]
fn view_of(number: u64, state: &str, draft: bool, checks: &[String]) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"feature","isDraft":{draft},"mergeable":"MERGEABLE","number":{number},"reviewDecision":"","state":"{state}","statusCheckRollup":[{}],"title":"Rename parse to read","url":"https://github.com/o/r/pull/{number}"}}"#,
        checks.join(",")
    )
}

#[cfg(unix)]
fn passed() -> Vec<String> {
    ["build", "test"].map(|name| run_of(name, "COMPLETED", "SUCCESS")).to_vec()
}

#[cfg(unix)]
fn failed() -> Vec<String> {
    vec![run_of("build", "COMPLETED", "SUCCESS"), run_of("clippy", "COMPLETED", "FAILURE")]
}

/// A `gh` of the test's own: `pr view` prints what the file `view-FOLDER` has, where FOLDER is the name of the folder it is run in, and says
/// that there is no pull request where there is none; anything else is refused. Every call is kept, a call to a line, after the folder it was
/// made in.
#[cfg(unix)]
struct StandIn {
    dir: PathBuf,
}

#[cfg(unix)]
impl StandIn {
    #[cfg(unix)]
    fn new(base: &Path) -> StandIn {
        let dir = base.join("gh");
        fs::create_dir_all(dir.join("bin")).unwrap();
        let script = [
            "#!/bin/sh",
            "D=\"$(dirname \"$0\")/..\"",
            "here=\"$(basename \"$PWD\")\"",
            "echo \"$here $*\" >> \"$D/calls\"",
            "case \"$1 $2\" in",
            "  \"pr view\")",
            "    [ -f \"$D/view-$here\" ] && { cat \"$D/view-$here\"; exit 0; }",
            "    echo 'no pull requests found for branch \"feature\"' >&2; exit 1 ;;",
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

    /// What the pull request of the folder `folder` is from now on.
    fn say(&self, folder: &str, json: String) {
        fs::write(self.dir.join(format!("view-{folder}")), json).unwrap();
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// How many times GitHub was asked for a pull request, in all, and for the folder `folder`.
    fn looks(&self) -> usize {
        self.calls().iter().filter(|call| call.contains(" pr view")).count()
    }

    fn looks_in(&self, folder: &str) -> usize {
        self.calls().iter().filter(|call| call.starts_with(&format!("{folder} pr view"))).count()
    }
}

#[cfg(unix)]
impl Drop for StandIn {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
    }
}

// ---- folders and a window ------------------------------------------------------------------------------------------------------------------

/// Runs git for the test's own setup, as nobody in particular and with no hooks of whoever runs the tests.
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

/// A repository called `name` that is on a branch of the same name, one that is not the default and so can have a pull request.
#[cfg(unix)]
fn repo(base: &Path, name: &str) -> PathBuf {
    let dir = base.join(name);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["switch", "-q", "-c", name]);
    dir
}

/// The window, its stand-in `gh` and the folders it is in. What holds the window is dropped last.
#[cfg(unix)]
struct Scene {
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    gh: StandIn,
    _folders: Scratch,
    _guard: crate::probe::WindowGuard,
}

/// A window with a tab for each of `names`, each a repository on a branch of that name with an agent in it that did no work (so its card is
/// Done by itself), and the Board not open.
#[cfg(unix)]
fn open_scene(cx: &mut TestAppContext, names: &[&str]) -> Scene {
    let tmp = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let folders = Scratch::new_in(&tmp, "board-follows-pr");
    folders.create();
    let dirs: Vec<PathBuf> = names.iter().map(|name| repo(&folders, name)).collect();
    let gh = StandIn::new(&folders);
    let nowhere = folders.join("no-such-folder").display().to_string();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The scan of the window must not read the folders of the Mac the test runs on, nor what it remembers of its projects.
        ws.config.project_roots = vec![nowhere];
        ws.projects.recents = projects::Recents::new(&[]);
        ws
    });
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                for dir in &dirs {
                    ws.open_tab(Some(dir.clone()), None, window, cx);
                }
                // An agent runs in each (the process poll names it): a tab of a plain shell has no card on the Board.
                let panes: Vec<PaneId> = ws.tabs.iter().flat_map(|tab| tab.root.leaves()).collect();
                for id in panes {
                    if let Some(pane) = ws.panes.get(&id) {
                        pane.terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
                    }
                }
            })
        })
        .expect("the window is open");
    Scene { handle, workspace, gh, _folders: folders, _guard: guard }
}

/// A frame is drawn `count` times, each after the work that came back between frames is taken in.
#[cfg(unix)]
fn frames(cx: &mut TestAppContext, scene: &Scene, count: usize) {
    for _ in 0..count {
        cx.update_window(scene.handle, |_, window, cx| {
            crate::widgets::advance_clock(Duration::from_millis(600));
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }
}

/// Frames until `done` says so: the Board asks, the answer comes back between two frames, and the card is drawn where it lies.
#[cfg(unix)]
fn until(cx: &mut TestAppContext, scene: &Scene, what: &str, done: impl Fn(&mut TestAppContext, &Scene) -> bool) {
    for _ in 0..16 {
        frames(cx, scene, 1);
        if done(cx, scene) {
            return;
        }
    }
    panic!("{what}");
}

#[cfg(unix)]
fn open_board(cx: &mut TestAppContext, scene: &Scene) {
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
}

/// The Board is put away, and the frames are drawn until it is gone.
#[cfg(unix)]
fn close(cx: &mut TestAppContext, scene: &Scene) {
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_overview(window, cx))).expect("the window is open");
    until(cx, scene, "the Board goes", |cx, scene| cx.update(|cx| scene.workspace.read(cx).overview.is_none()));
}

/// What `describe` says of each card, by the branch of its folder: column, pill and buttons, as `Needs you | #12 Failing | Open, Fix CI`.
#[cfg(unix)]
fn cards(cx: &mut TestAppContext, scene: &Scene) -> BTreeMap<String, String> {
    let text = cx.update(|cx| scene.workspace.read(cx).describe(cx));
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix("board: "))
        .map(|words| {
            let parts: Vec<&str> = words.split(" | ").collect();
            assert_eq!(parts.len(), 5, "a card line has the column, the branch, the changes, the pill and the buttons: {words}");
            (parts[1].to_string(), format!("{} | {} | {}", parts[0], parts[3], parts[4]))
        })
        .collect()
}

/// What the button of the bar counts, as the bar asks it every frame.
#[cfg(unix)]
fn alerts(cx: &mut TestAppContext, scene: &Scene) -> Alerts {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let agents = ws.agents(cx);
        ws.board_alerts(&agents, cx)
    })
}

/// The folder that the card of the tab at `ix` tells the git of.
#[cfg(unix)]
fn root_of(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> PathBuf {
    cx.update(|cx| scene.workspace.read(cx).card_root(ix).map(Path::to_path_buf)).expect("the tab is in a project")
}

// ---- the tests ------------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn the_board_reads_no_pull_request_until_it_is_open_and_then_at_the_pace_of_the_watcher(cx: &mut TestAppContext) {
    let scene = open_scene(cx, &["fix-parser", "docs-tidy", "spike"]);
    // Three branches: one whose checks fail, one with no pull request, one with a draft.
    scene.gh.say("fix-parser", view_of(12, "OPEN", false, &failed()));
    scene.gh.say("spike", view_of(13, "OPEN", true, &[]));
    // No Board: nothing is asked of GitHub, and the bar counts by what the agents do alone, though a pull request is red.
    frames(cx, &scene, 6);
    assert_eq!(scene.gh.looks(), 0, "a Board that has never been open asks nothing");
    assert_eq!(alerts(cx, &scene), Alerts { asking: 0, review: 0 });
    // The Board: each folder is asked, two in a pass.
    open_board(cx, &scene);
    until(cx, &scene, "every folder is asked", |_, scene| scene.gh.looks() >= 3);
    frames(cx, &scene, 6);
    assert_eq!(scene.gh.looks(), 3, "each folder is asked once, and not again sooner than the watcher says");
    for folder in ["fix-parser", "docs-tidy", "spike"] {
        assert_eq!(scene.gh.looks_in(folder), 1, "{folder}");
    }
    // The cards lie where their pull requests put them: the red one asks for the person, a branch with none and a draft are Done.
    let board = cards(cx, &scene);
    assert_eq!(board["fix-parser"], "Needs you | #12 Failing | Open, Fix CI");
    assert_eq!(board["docs-tidy"], "Done | no PR | Open");
    assert_eq!(board["spike"], "Done | #13 Draft | Open");
    assert_eq!(alerts(cx, &scene), Alerts { asking: 1, review: 0 });
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_card_goes_where_its_pull_request_puts_it_at_the_first_answer_that_says_so_and_not_before(cx: &mut TestAppContext) {
    let scene = open_scene(cx, &["fix-parser", "docs-tidy", "spike"]);
    scene.gh.say("fix-parser", view_of(12, "OPEN", false, &failed()));
    open_board(cx, &scene);
    until(cx, &scene, "every folder is asked", |_, scene| scene.gh.looks() >= 3);
    let root = root_of(cx, &scene, 0);
    assert_eq!(cards(cx, &scene)["fix-parser"], "Needs you | #12 Failing | Open, Fix CI");

    // GitHub now says the checks have passed, but the Board has not asked: the card stays, and nothing is asked sooner than the watcher says.
    scene.gh.say("fix-parser", view_of(12, "OPEN", false, &passed()));
    frames(cx, &scene, 6);
    assert_eq!(scene.gh.looks(), 3);
    assert_eq!(cards(cx, &scene)["fix-parser"], "Needs you | #12 Failing | Open, Fix CI", "what was not asked for has not happened to the card");
    assert_eq!(alerts(cx, &scene), Alerts { asking: 1, review: 0 });

    // The ask goes (the watcher's time is made to pass: it is read from the clock, and a test does not wait two minutes), and with its answer
    // the card moves from Needs you to Review and the bar's number follows. Only the folder that was due is asked.
    reads(None, |cache| ask_again(cache, &root));
    until(cx, &scene, "the card goes to Review", |cx, scene| cards(cx, scene)["fix-parser"].starts_with("Review"));
    assert_eq!(cards(cx, &scene)["fix-parser"], "Review | #12 Passing | Review, Ship");
    assert_eq!(scene.gh.looks(), 4);
    assert_eq!(scene.gh.looks_in("fix-parser"), 2);
    assert_eq!(alerts(cx, &scene), Alerts { asking: 0, review: 1 });
    // The card came in at its new place with the one fade that any card makes, and when that is over nothing moves and the Board asks for no frame.
    let moving = |cx: &mut TestAppContext| cx.update(|cx| scene.workspace.read(cx).overview.as_ref().is_some_and(|overview| overview.inbox.moving(crate::widgets::now())));
    assert!(moving(cx), "the card is on its way in");
    std::thread::sleep(ARRIVE + Duration::from_millis(80));
    frames(cx, &scene, 1);
    assert!(!moving(cx), "the fade is over and nothing else is moving");

    // Closed, the Board asks nothing and the bar counts by the agents alone; open again, it believes what it kept until the watcher says.
    close(cx, &scene);
    frames(cx, &scene, 6);
    assert_eq!(scene.gh.looks(), 4, "a Board that is closed asks nothing");
    assert_eq!(alerts(cx, &scene), Alerts { asking: 0, review: 0 }, "the bar counts what the agents say alone while the Board is closed");
    open_board(cx, &scene);
    frames(cx, &scene, 6);
    assert_eq!(scene.gh.looks(), 4, "what it kept is believed: nothing is asked at once");
    assert_eq!(cards(cx, &scene)["fix-parser"], "Review | #12 Passing | Review, Ship");
    assert_eq!(alerts(cx, &scene), Alerts { asking: 0, review: 1 });

    // The window cannot be seen: nothing is asked, however due, and the card stays. When it can be seen the ask goes, and the card is Done.
    scene.gh.say("fix-parser", view_of(12, "MERGED", false, &passed()));
    reads(None, |cache| ask_again(cache, &root));
    cx.simulate_window_visibility_change(scene.handle, WindowVisibility::Hidden);
    frames(cx, &scene, 6);
    assert_eq!(scene.gh.looks(), 4, "a window that cannot be seen asks nothing");
    assert_eq!(cards(cx, &scene)["fix-parser"], "Review | #12 Passing | Review, Ship");
    cx.simulate_window_visibility_change(scene.handle, WindowVisibility::Visible);
    until(cx, &scene, "the card goes to Done", |cx, scene| cards(cx, scene)["fix-parser"].starts_with("Done"));
    assert_eq!(cards(cx, &scene)["fix-parser"], "Done | #12 Merged | Open");
    assert_eq!(scene.gh.looks(), 5);
    assert_eq!(alerts(cx, &scene), Alerts { asking: 0, review: 0 });
}
