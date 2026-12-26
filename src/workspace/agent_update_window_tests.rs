//! The row of an agent's update follows the tab that `Open in Terminal` typed its line into (`agent_update.rs`, build139), in a window of GPUI's test
//! platform. (`Update` itself runs the line in place now: `agent_update_in_place_tests.rs`.) The row of a newer Claude Code is given to the notice by hand and nothing is asked of a network:
//! `Open in Terminal` opens a tab whose shell is a stand-in (the session is closed), and what a program does in it is played by what its terminal says is in front of the shell, as the server
//! tells it, and by the shell's word that its command is over. The agent is a stand-in program of the test's own that says the version a file of
//! the test holds, so that the test changes it as an update would; no real agent runs. The ten minutes are GPUI's own clock, moved by hand:
//! nothing here waits.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::spots;
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::update_check::agents::AgentLook;
#[cfg(unix)]
use crate::update_check::agents;
#[cfg(unix)]
use crate::update_check::follow::{Ending, Stage};
#[cfg(unix)]
use crate::update_check::follow;
#[cfg(unix)]
use crate::update_check::{self, Record};
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
const REPO: &str = "cursio-dev/cursio";
#[cfg(unix)]
const INSTALLED: &str = "0.1.0-alpha.1";

#[cfg(unix)]
pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf);

/// The row of a newer Claude Code: it runs `installed` and `newest` is out.
#[cfg(unix)]
fn record_of(installed: &str, newest: &str) -> Record {
    let look = AgentLook { key: "claude".to_string(), installed: installed.to_string(), newest: newest.to_string() };
    Record { agents_answered: update_check::now(), agents: vec![look], ..Record::default() }
}

/// What Claude Code stand-in says when it is asked for its version: the file `version` of the test's folder, which an update changes.
#[cfg(unix)]
pub(super) fn says(dir: &std::path::Path, version: &str) {
    std::fs::write(dir.join("version"), format!("{version} (Claude Code)\n")).unwrap();
}

/// A window with that one row (Claude Code on 2.1.2, 2.1.9 out), given by hand, a file of the test's own for what the notice keeps, and a Claude Code
/// stand-in in a place of the test's own that the notice reads the version from. `press` is the switch that has Update press Return.
#[cfg(unix)]
fn open_with(cx: &mut TestAppContext, name: &str, press: bool) -> Scene {
    open_versions(cx, name, press, "2.1.2", "2.1.9")
}

/// `open_with` for a Claude Code that runs `installed` while `newest` is out.
#[cfg(unix)]
pub(super) fn open_versions(cx: &mut TestAppContext, name: &str, press: bool, installed: &str, newest: &str) -> Scene {
    let dir = std::env::temp_dir().join(format!("cursio-agent-update-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    says(&dir, installed);
    let record = record_of(installed, newest);
    let program = stage::executable(&dir.join("bin").join("claude"), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then cat '{}/version'; fi\n", dir.display()));
    // The system looks at a program the first time it is run, which takes a moment under load: that run is made here, and not by the notice.
    stage::first_run(&program);
    let places = vec![dir.join("bin")];
    let kept = dir.clone();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.config.agent_update_return = press.then_some(true);
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = kept.join("update.json");
        ws.update.dirs = places;
        ws.update.learn(record);
        ws
    });
    (guard, handle, workspace, dir)
}

#[cfg(unix)]
pub(super) fn open(cx: &mut TestAppContext, name: &str) -> Scene {
    open_with(cx, name, false)
}

/// `Open in Terminal` on the row at `at`, as the list's button does it: what `Update` was before it ran in place (the line is typed into a new tab, and the tab is followed).
#[cfg(unix)]
pub(super) fn press(cx: &mut TestAppContext, scene: &Scene, at: usize) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_terminal_press(at, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the window follows: the card's key, the pane and the stage of each.
#[cfg(unix)]
pub(super) fn follows(cx: &mut TestAppContext, scene: &Scene) -> Vec<(&'static str, crate::layout::PaneId, Stage)> {
    scene.2.read_with(cx, |ws, _| ws.update.follows.iter().map(|follow| (follow.key, follow.pane, follow.stage.clone())).collect())
}

/// The stage of the one follow there is.
#[cfg(unix)]
pub(super) fn stage_of(cx: &mut TestAppContext, scene: &Scene) -> Stage {
    let all = follows(cx, scene);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].2.clone()
}

/// The tab that `Update` opened: its pane and its terminal.
#[cfg(unix)]
pub(super) fn the_tab(cx: &mut TestAppContext, scene: &Scene) -> (crate::layout::PaneId, Entity<Terminal>) {
    let pane = scene.2.read_with(cx, |ws, _| ws.active_pane_of_test()).expect("a tab is open");
    let terminal = scene.2.read_with(cx, |ws, _| ws.terminal_of(pane)).expect("it has its terminal");
    (pane, terminal)
}

/// What the server tells of a pane: `process` is what is in front of it now. A name that is not a shell is a program.
#[cfg(unix)]
pub(super) fn in_front(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str) {
    terminal.update(cx, |terminal, cx| {
        terminal.process = Some(process.to_string());
        cx.emit(TerminalEvent::Title);
    });
    cx.run_until_parked();
}

/// The words of the row of Claude Code in the list: its second line, and whether its button is there.
#[cfg(unix)]
pub(super) fn row(cx: &mut TestAppContext, scene: &Scene) -> (String, bool) {
    scene.2.read_with(cx, |ws, _| {
        let row = ws.update.rows.iter().find(|row| row.name == "Claude Code").expect("the row of Claude Code");
        (ws.update_versions_line(row), ws.agent_update_button("claude"))
    })
}

#[cfg(unix)]
pub(super) fn pass(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

/// The version was read again: waits for it, and gives the stage that came of it.
#[cfg(unix)]
pub(super) fn settled(cx: &mut TestAppContext, scene: &Scene) -> Stage {
    // A deadline that only ends a hang, stretched on a machine that is busy (testkit/slack.rs), not a count of turns.
    let by = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    while std::time::Instant::now() < by {
        cx.run_until_parked();
        let now = stage_of(cx, scene);
        if now != Stage::Reading {
            return now;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the version was not read in three seconds");
}

#[cfg(unix)]
#[gpui_kit::test]
fn open_in_terminal_types_the_line_into_a_new_tab_follows_it_and_the_row_says_updating_only_while_a_program_of_it_runs(cx: &mut TestAppContext) {
    let scene = open(cx, "runs");
    assert_eq!(row(cx, &scene), ("2.1.2 \u{2192} 2.1.9".to_string(), true), "the row before Update");
    press(cx, &scene, 0);
    let (pane, terminal) = the_tab(cx, &scene);
    // The line is typed and not run: Return is the person's (the switch that presses it is `agent_update_return`, off).
    let typed = terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string));
    assert_eq!(typed.as_deref(), Some("claude update"));
    assert_eq!(follows(cx, &scene), [("claude", pane, Stage::Typed)], "the row remembers the tab");
    assert_eq!(row(cx, &scene), ("2.1.2 \u{2192} 2.1.9".to_string(), true), "nothing runs yet, and the row says what it said");

    // The shell is up and waits for Return as long as the person takes; then the program is in front.
    in_front(cx, &terminal, "zsh");
    assert_eq!(stage_of(cx, &scene), Stage::Typed);
    in_front(cx, &terminal, "claude");
    assert_eq!(stage_of(cx, &scene), Stage::Running);
    assert_eq!(row(cx, &scene), ("Updating\u{2026}".to_string(), false), "while it runs the row says so and has no button");
    let described = scene.2.read_with(cx, |ws, cx| ws.describe_update(cx)).expect("the notice has a row");
    assert!(described.contains("Claude Code 2.1.2 -> 2.1.9 [Updating\u{2026}]"), "{described}");

    // The shell is back: the version is read again, and the agent still says 2.1.2.
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }));
    // Mended to the new fact (a line typed in a tab that changed nothing is remembered as tried, as one that ran here is): the pair is kept at once, and with no list open the rows are made again
    // without it, so the mark counts nothing and the press that is left is the Terminal's. The old pin said that the row stayed, `may be pressed again` with the line that had just done nothing.
    assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "the window keeps that this version was tried");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "and does not count it");
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "the press for it is the Terminal's");
    let said = scene.2.read_with(cx, |ws, _| ws.agent_update_said());
    assert!(matches!(&said[..], [one] if one.key == "claude" && one.status == follow::Status::NeedsYou), "the page is told that the button it has is the Terminal's: {said:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_took_says_now_on_the_new_version_and_keeps_it_in_the_record_and_the_row_goes_when_it_is_the_newest(cx: &mut TestAppContext) {
    let scene = open(cx, "took");
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    // The update changes what the agent says, and then the program ends.
    says(&scene.3, "2.1.9");
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    assert_eq!(row(cx, &scene), ("Now on 2.1.9".to_string(), false), "the row says what the agent is on now, and has nothing left to press");
    let described = scene.2.read_with(cx, |ws, cx| ws.describe_update(cx)).expect("the row stays until it has been seen");
    assert!(described.contains("Claude Code 2.1.9 -> 2.1.9 [Now on 2.1.9]"), "{described}");

    // What the window keeps is the new version, in memory and in the file (a start does not show an update that was made).
    let kept = scene.2.read_with(cx, |ws, _| ws.update.record.agents.clone());
    assert_eq!(kept, [AgentLook { key: "claude".into(), installed: "2.1.9".into(), newest: "2.1.9".into() }]);
    assert_eq!(Record::load(&scene.3.join("update.json")).agents, kept);

    // The list is opened (the row is seen) and shut: the row is gone, because the agent is on the newest, and the mark goes with it.
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert_eq!(row(cx, &scene).0, "Now on 2.1.9", "the list shows it");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert!(follows(cx, &scene).is_empty(), "what was seen is let go");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "nothing is newer any more");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_took_part_of_the_way_leaves_the_row_with_the_version_it_is_on_and_its_button_back_once_it_was_seen(cx: &mut TestAppContext) {
    let scene = open(cx, "partly");
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    says(&scene.3, "2.1.5");
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Took { now: "2.1.5".into() }));
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert_eq!(row(cx, &scene), ("2.1.5 \u{2192} 2.1.9".to_string(), true), "the newest is still out: the row is as it was, with the new version");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 1);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_fails_at_once_is_over_by_the_shells_own_word_before_any_program_was_seen_and_the_version_is_still_read(cx: &mut TestAppContext) {
    let scene = open(cx, "fails");
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "zsh");
    assert_eq!(stage_of(cx, &scene), Stage::Typed);
    terminal.update(cx, |terminal, cx| terminal.command_over(Some(1), cx));
    cx.run_until_parked();
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_version_that_cannot_be_read_is_told_with_the_reason_and_runs_nothing_else(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        // The agent is not in the places that were given (an update moved it, or it was taken away).
        let scene = open(cx, "unread-gone");
        std::fs::remove_file(scene.3.join("bin").join("claude")).unwrap();
        press(cx, &scene, 0);
        let (_, terminal) = the_tab(cx, &scene);
        in_front(cx, &terminal, "claude");
        in_front(cx, &terminal, "zsh");
        assert_eq!(settled(cx, &scene), Stage::Over(Ending::Unread { why: "it is not there".into() }));
        assert_eq!(row(cx, &scene), ("The version could not be read: it is not there".to_string(), true));
    }
    {
        // The agent is there and ends with an error when it is asked.
        let scene = open(cx, "unread-fails");
        let program = stage::executable(&scene.3.join("bin").join("claude"), "#!/bin/sh\nexit 3\n");
        stage::first_run(&program);
        press(cx, &scene, 0);
        let (_, terminal) = the_tab(cx, &scene);
        in_front(cx, &terminal, "claude");
        in_front(cx, &terminal, "zsh");
        assert_eq!(settled(cx, &scene), Stage::Over(Ending::Unread { why: agents::FAILED.into() }));
        assert_eq!(row(cx, &scene), ("The version could not be read: it ended with an error".to_string(), true));
    }
    {
        // A window that was told no place to look in (a test that starts the notice by hand) reads no agent: nothing is started.
        let scene = open(cx, "unread-places");
        scene.2.update(cx, |ws, _| ws.update.dirs.clear());
        press(cx, &scene, 0);
        let (_, terminal) = the_tab(cx, &scene);
        in_front(cx, &terminal, "claude");
        in_front(cx, &terminal, "zsh");
        assert_eq!(settled(cx, &scene), Stage::Over(Ending::Unread { why: "it is not there".into() }));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_closed_tab_ends_the_follow_with_the_tab_was_closed_whether_the_line_ran_or_not(cx: &mut TestAppContext) {
    for runs in [false, true] {
        let scene = open(cx, if runs { "closed-runs" } else { "closed-typed" });
        press(cx, &scene, 0);
        let (pane, terminal) = the_tab(cx, &scene);
        if runs {
            in_front(cx, &terminal, "claude");
            assert_eq!(stage_of(cx, &scene), Stage::Running);
        }
        let workspace = scene.2.clone();
        scene.1.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_of_test(pane, window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert!(!scene.2.read_with(cx, |ws, _| ws.has_pane(pane)), "the tab is closed");
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Closed), "runs: {runs}");
        assert_eq!(row(cx, &scene), ("The tab was closed".to_string(), true), "the row says so and may be pressed again");
        // What the closed tab's terminal says after that (something may hold it) is not heard.
        in_front(cx, &terminal, "zsh");
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Closed));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn ten_minutes_after_a_program_was_seen_the_row_says_the_update_did_not_end(cx: &mut TestAppContext) {
    let scene = open(cx, "bound");
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    pass(cx, follow::BOUND - Duration::from_secs(1));
    assert_eq!(stage_of(cx, &scene), Stage::Running, "a second short of ten minutes");
    assert_eq!(row(cx, &scene).0, "Updating\u{2026}");
    pass(cx, Duration::from_secs(2));
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::NotEnded));
    assert_eq!(row(cx, &scene), ("Update did not end: look at the tab".to_string(), true), "no spinner that never stops, and the tab is where to look");
    // A program that comes to its end after that changes nothing: the row has said what it had to say, and nothing is read.
    in_front(cx, &terminal, "zsh");
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::NotEnded));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_ten_minutes_of_the_line_begin_when_it_is_seen_running_and_a_return_that_nobody_pressed_says_that_the_line_was_not_run(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        let scene = open(cx, "begin");
        press(cx, &scene, 0);
        let (_, terminal) = the_tab(cx, &scene);
        // Nine minutes with the line waiting for Return, then it runs: it has its own ten minutes.
        pass(cx, follow::BOUND - Duration::from_secs(60));
        assert_eq!(stage_of(cx, &scene), Stage::Typed);
        in_front(cx, &terminal, "claude");
        pass(cx, follow::BOUND - Duration::from_secs(60));
        assert_eq!(stage_of(cx, &scene), Stage::Running, "nineteen minutes since the press and nine since the program began");
        pass(cx, Duration::from_secs(61));
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::NotEnded));
    }
    {
        // A line that was never run: ten minutes of the shell at its prompt. Mended on purpose with b916: the follow used to be let go in silence and the
        // row was as it was; it now says once that the line was not run (`agent_update_not_run_window_tests` has the list, the page and the once).
        let scene = open(cx, "never");
        press(cx, &scene, 0);
        pass(cx, follow::BOUND + Duration::from_secs(1));
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::NotRun), "nobody ran it, and the row says so");
        assert_eq!(row(cx, &scene), ("The update line was not run".to_string(), true));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_press_follows_the_new_tab_and_the_tab_before_it_is_only_a_tab(cx: &mut TestAppContext) {
    let scene = open(cx, "twice");
    press(cx, &scene, 0);
    let (first_pane, first) = the_tab(cx, &scene);
    press(cx, &scene, 0);
    let (second_pane, second) = the_tab(cx, &scene);
    assert_ne!(first_pane, second_pane);
    assert_eq!(follows(cx, &scene), [("claude", second_pane, Stage::Typed)], "one update of an agent is followed at a time");
    // What the first tab does is not heard any more.
    in_front(cx, &first, "claude");
    assert_eq!(stage_of(cx, &scene), Stage::Typed);
    in_front(cx, &second, "claude");
    assert_eq!(stage_of(cx, &scene), Stage::Running);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_running_installer_keeps_its_tab_on_a_repeat_press(cx: &mut TestAppContext) {
    let scene = open(cx, "repeat-running");
    press(cx, &scene, 0);
    let (pane, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    let tabs = scene.2.read_with(cx, |ws, _| ws.tabs.len());
    press(cx, &scene, 0);
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.tabs.len()), tabs);
    assert_eq!(follows(cx, &scene), [("claude", pane, Stage::Running)]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_window_follows_no_tab_it_did_not_open_for_an_update(cx: &mut TestAppContext) {
    let scene = open(cx, "others");
    let before = scene.2.read_with(cx, |ws, _| ws.panes.get(&1).map(|pane| pane.terminal.clone())).expect("the tab of the test");
    in_front(cx, &before, "claude");
    in_front(cx, &before, "zsh");
    assert!(follows(cx, &scene).is_empty());
    // The tab of an update is one among tabs; a program that ends in another pane is no end of its line.
    press(cx, &scene, 0);
    let (_, update) = the_tab(cx, &scene);
    in_front(cx, &update, "claude");
    in_front(cx, &before, "zsh");
    assert_eq!(stage_of(cx, &scene), Stage::Running);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_row_of_an_update_that_ended_without_a_change_is_said_while_the_list_is_open_and_is_not_made_again_for_that_version_once_it_is_shut(cx: &mut TestAppContext) {
    // Mended to the new fact (the name said that `the next opening has the row as it was`, with the line that had just changed nothing offered again): the list that is open keeps the row with what
    // happened, and the list that is shut lets it go, and the row is not made again for the version that the line could not take (`Record::is_stuck`).
    let scene = open(cx, "once");
    let (handle, workspace) = (scene.1, scene.2.clone());
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    runs_ended_without_a_change(cx, &scene, &terminal);
    assert_eq!(row(cx, &scene), ("Still on 2.1.2: it did not take".to_string(), true), "the list that was open keeps the row, with the Terminal's button to press");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert!(scene.2.read_with(cx, |ws, _| ws.update.rows.is_empty()), "the row is let go of with the words, and is not made again");
    assert!(follows(cx, &scene).is_empty(), "what was seen is let go");
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "the pair stays: the press for it is the Terminal's");
}

/// The line runs and ends with the agent saying the version it said before.
#[cfg(unix)]
fn runs_ended_without_a_change(cx: &mut TestAppContext, scene: &Scene, terminal: &Entity<Terminal>) {
    in_front(cx, terminal, "claude");
    in_front(cx, terminal, "zsh");
    assert_eq!(settled(cx, scene), Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_agents_page_opens_the_terminal_by_the_cards_key_and_an_agent_with_no_line_opens_no_tab_and_runs_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, "by-key");
    let (handle, workspace) = (scene.1, scene.2.clone());
    // The page's own `Update` runs the line in place (`agent_update_in_place_tests.rs`); the Terminal is the way of a row that needs the person, by the same key.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_open_in_terminal("claude", true, window, cx))).unwrap();
    cx.run_until_parked();
    let (pane, terminal) = the_tab(cx, &scene);
    assert_eq!(terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string)).as_deref(), Some("claude update"));
    assert_eq!(follows(cx, &scene), [("claude", pane, Stage::Typed)]);
    let before = scene.2.read_with(cx, |ws, _| ws.update.follows[0].before.clone());
    assert_eq!(before.as_deref(), Some("2.1.2"), "the version that the check found is the one that is compared with");
    // A key that no card has: nothing is opened, nothing is followed. (Grok was in this list until its card took the line `grok update` from its CLI reference, 2026-11-19, and
    // Gemini CLI and dsh until theirs took the npm way of getting them, 2026-12-02: their `Update` runs that line in place as every other agent's does, and the lines are pinned in
    // `vendors::update_feed_tests`. Mended to the new fact: they are no longer asked here, for pressing `Update` of theirs in this window would run a real `npm`, where a stand-in of the test's own is
    // what `agent_update_in_place_tests.rs` runs.)
    let tabs = scene.2.read_with(cx, |ws, _| ws.tabs.len());
    let key = "nobody";
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key(key, true, window, cx))).unwrap();
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.tabs.len()), tabs, "{key}: no tab");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.runs.is_empty()), "{key}: nothing runs");
    assert_eq!(follows(cx, &scene).len(), 1);
}

/// The line that the new tab was opened with, as the terminal holds it.
#[cfg(unix)]
fn typed_in_the_new_tab(cx: &mut TestAppContext, scene: &Scene) -> String {
    let (_, terminal) = the_tab(cx, scene);
    terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string)).expect("the tab has its line")
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_switch_off_return_is_never_pressed_and_with_it_on_it_is_pressed_in_the_tab_that_was_just_opened_and_selected(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        let scene = open_with(cx, "switch-off", false);
        press(cx, &scene, 0);
        assert_eq!(typed_in_the_new_tab(cx, &scene), "claude update", "off: the line is typed and Return is the person's");
    }
    {
        let scene = open_with(cx, "switch-on", true);
        let before = scene.2.read_with(cx, |ws, _| ws.active_pane_of_test());
        press(cx, &scene, 0);
        assert_eq!(typed_in_the_new_tab(cx, &scene), "claude update\r", "on: the line and Return");
        let (pane, _) = the_tab(cx, &scene);
        assert_ne!(Some(pane), before, "the tab that runs it is a new one, and it is the one that is selected");
        assert_eq!(follows(cx, &scene), [("claude", pane, Stage::Typed)], "and it is the one that is followed");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_switch_presses_return_only_where_the_tab_is_seen_and_for_a_line_of_plain_words(cx: &mut TestAppContext) {
    let scene = open_with(cx, "guards", true);
    let (handle, workspace) = (scene.1, scene.2.clone());
    let typed = |cx: &mut TestAppContext, line: &'static str, seen: bool| -> String {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update("claude", line, None, seen, window, cx))).unwrap();
        cx.run_until_parked();
        typed_in_the_new_tab(cx, &scene)
    };
    // A window that is not in front, as the settings of a Computer's window ask for the local one: typed, never run.
    assert_eq!(typed(cx, "claude update", false), "claude update");
    assert_eq!(typed(cx, "claude update", true), "claude update\r");
    // A line that holds more than a word to a shell is typed and left, whatever the switch says.
    for hostile in ["claude update; rm -rf ~", "claude update $(whoami)", "claude update\nrm x", "claude update | sh", "claude 'update'", "claude update && x", "claude update `id`", "FOO=1 claude update"] {
        assert_eq!(typed(cx, hostile, true), hostile, "{hostile:?} is typed and never run for the person");
    }
    // A window of a Computer is never one that runs a line for the person, even if it were asked.
    scene.2.update(cx, |ws, _| ws.machine = Some("far".to_string()));
    assert_eq!(typed(cx, "claude update", true), "claude update");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_of_a_computer_has_no_row_of_an_agent_so_no_update_is_followed_there(cx: &mut TestAppContext) {
    let scene = open(cx, "computer");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_rows().len()), 1, "this Mac's window has the row of the newer agent");
    // The agents that are looked at are the ones of this Mac: the window of a Computer says nothing of them, so there is no row whose Update could be followed
    // and no computer for a follow to keep (`update_rows` is empty there, and the check is not started: `start_update_check`).
    scene.2.update(cx, |ws, _| ws.machine = Some("far".to_string()));
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_rows().len()), 0, "a Computer's window has no rows");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "and no mark");
    assert!(follows(cx, &scene).is_empty());
}

/// The height of the row of Claude Code in the open list, after the frames have come.
#[cfg(unix)]
fn row_height(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let all = spots(cx, scene.1, "");
    all.get("update-list-row-claude").unwrap_or_else(|| panic!("the list has the row of Claude Code: {:?}", all.keys().collect::<Vec<_>>()))[3]
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_words_of_a_followed_update_wrap_where_two_versions_are_cut_so_the_reason_after_the_colon_is_read(cx: &mut TestAppContext) {
    let scene = open(cx, "wrap");
    let (handle, workspace) = (scene.1, scene.2.clone());
    // The list is open for what is measured; the press of an Update puts it away, and it is opened again after it.
    let show = |cx: &mut TestAppContext| {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| if !ws.update.list { ws.toggle_update_list(window, cx) })).unwrap();
    };
    show(cx);
    let plain = row_height(cx, &scene);
    press(cx, &scene, 0);
    show(cx);
    let ends = |cx: &mut TestAppContext, ending: Ending| {
        workspace.update(cx, |ws, cx| {
            ws.update.follows[0].stage = Stage::Over(ending);
            cx.notify();
        });
    };
    // Words that fit on a line beside the button leave the row as high as it was (the test platform's letters are wider than the app's, so the
    // shortest words there are are the ones to try).
    ends(cx, Ending::Closed);
    let fits = row_height(cx, &scene);
    assert!((fits - plain).abs() < 1.0, "`The tab was closed` is one line: {fits} against {plain}");
    // A reason that does not is not cut with an ellipsis: the words come to a second line and the row grows by it.
    ends(cx, Ending::Unread { why: "it did not answer in 5 seconds and was stopped".into() });
    let wraps = row_height(cx, &scene);
    assert!(wraps >= plain + 10.0, "`The version could not be read: ...` takes a second line: {wraps} against {plain}");
}

/// What the stand-in of Claude Code becomes when an update puts a new program in the place of the old one: a program that says `version` and adds a line
/// to the file `reads` of the test's folder each time it is asked, so that the test can say how many times the window asked. It is put there whole, by a
/// rename, and its first run is made here (`stage`), as the first stand-in's is.
#[cfg(unix)]
fn becomes(dir: &std::path::Path, version: &str) {
    let script = format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo x >> '{0}/reads'; echo '{version} (Claude Code)'; fi\n", dir.display());
    stage::first_run(&stage::executable(&dir.join("bin").join("claude"), script));
}

/// How many times the program that `becomes` has been asked for its version.
#[cfg(unix)]
fn reads(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join("reads")).map_or(0, |text| text.lines().count())
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_update_that_no_sight_of_the_tab_showed_is_told_by_the_programs_own_version_and_the_row_and_the_file_say_it(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "polled", false, "2.1.3", "2.1.9");
    press(cx, &scene, 0);
    // The tab says nothing at all: no program is seen in front of its shell, no mark comes and nothing is printed. The line is run where the window sees
    // none of it, and the program is on the new version, as an update leaves it.
    assert_eq!(stage_of(cx, &scene), Stage::Typed);
    becomes(&scene.3, "2.1.9");
    // A second short of the poll's period nothing has been asked, and the row is as it was.
    pass(cx, follow::POLL_EVERY - Duration::from_secs(1));
    assert_eq!((reads(&scene.3), stage_of(cx, &scene)), (0, Stage::Typed));
    assert_eq!(row(cx, &scene), ("2.1.3 \u{2192} 2.1.9".to_string(), true));
    // The period: the program is asked for its version, says 2.1.9, and the row says what it is on.
    pass(cx, Duration::from_secs(2));
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    assert_eq!(row(cx, &scene), ("Now on 2.1.9".to_string(), false), "the row says what the agent is on now, and has nothing left to press");
    // What the window keeps is the new version, in memory and in the file (a start does not show an update that was made).
    let kept = scene.2.read_with(cx, |ws, _| ws.update.record.agents.clone());
    assert_eq!(kept, [AgentLook { key: "claude".into(), installed: "2.1.9".into(), newest: "2.1.9".into() }]);
    assert_eq!(Record::load(&scene.3.join("update.json")).agents, kept);
    // The poll ended with it: the ten minutes go by, the program is asked no more, and the tab's own ten minutes change nothing.
    pass(cx, follow::BOUND);
    assert_eq!(reads(&scene.3), 1, "one reading found it, and none came after");
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    // The list is opened (the row is seen) and shut: the row is gone, because the agent is on the newest, and the mark goes with it.
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert_eq!(row(cx, &scene).0, "Now on 2.1.9", "the list shows it");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert!(follows(cx, &scene).is_empty(), "what was seen is let go");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "nothing is newer any more");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_program_that_keeps_saying_the_old_version_leaves_the_row_as_it_was_and_is_asked_once_each_period_until_the_bound(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "polled-same", false, "2.1.3", "2.1.9");
    becomes(&scene.3, "2.1.3");
    press(cx, &scene, 0);
    // One reading each period, and each leaves the row as it was: the poll never says that an update did not take.
    for asked in 1..follow::POLLS as usize {
        pass(cx, follow::POLL_EVERY);
        assert_eq!(reads(&scene.3), asked, "one reading each period");
        assert_eq!(stage_of(cx, &scene), Stage::Typed, "after {asked} readings");
        assert_eq!(row(cx, &scene), ("2.1.3 \u{2192} 2.1.9".to_string(), true), "after {asked} readings");
    }
    // The last one is at the bound, where the tab's own ten minutes end a line that nobody ran: that is the tab's word, and the poll adds none.
    pass(cx, follow::POLL_EVERY);
    assert_eq!(reads(&scene.3), follow::POLLS as usize);
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::NotRun));
    // Then it stops: another ten minutes ask nothing.
    pass(cx, follow::BOUND);
    assert_eq!(reads(&scene.3), follow::POLLS as usize, "the poll stopped at the bound");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_end_that_came_too_early_is_put_right_when_the_program_is_found_on_the_new_version(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        // The tab was closed before the line was over, and the line ran to its end all the same.
        let scene = open_versions(cx, "early-closed", false, "2.1.3", "2.1.9");
        press(cx, &scene, 0);
        let (pane, _) = the_tab(cx, &scene);
        let workspace = scene.2.clone();
        scene.1.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_of_test(pane, window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Closed));
        becomes(&scene.3, "2.1.9");
        pass(cx, follow::POLL_EVERY);
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
        assert_eq!(row(cx, &scene), ("Now on 2.1.9".to_string(), false));
    }
    {
        // The shell came back before the update had changed anything (a program of the shell's own start was taken for the line), and the version that
        // was read then was the old one.
        let scene = open_versions(cx, "early-did-not-take", false, "2.1.3", "2.1.9");
        press(cx, &scene, 0);
        let (_, terminal) = the_tab(cx, &scene);
        in_front(cx, &terminal, "claude");
        in_front(cx, &terminal, "zsh");
        assert_eq!(settled(cx, &scene), Stage::Over(Ending::DidNotTake { still: "2.1.3".into() }));
        assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "the end that was read too early is remembered as it is read");
        becomes(&scene.3, "2.1.9");
        pass(cx, follow::POLL_EVERY);
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
        // Mended to the new fact: the pair that was kept for the early end is let go of when the agent is found on the new version (`Record::unstick`), and with no list open the rows are made again,
        // so there is no row of an agent that is on the newest: the page is told what happened (the old pin read `Now on 2.1.9` in the row of the list).
        assert!(!scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "the agent took: nothing is remembered as tried");
        assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "nothing is newer");
        let said = scene.2.read_with(cx, |ws, _| ws.agent_update_said());
        assert!(matches!(&said[..], [one] if one.key == "claude" && one.status == follow::Status::Took), "the page says that it took: {said:?}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_reading_that_fails_and_a_row_that_did_not_know_its_version_say_nothing_and_only_a_new_version_does(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        // An update moves the program (for a moment it is not there), then it ends with an error: neither is told, and the next reading looks again.
        let scene = open_versions(cx, "polled-fails", false, "2.1.3", "2.1.9");
        press(cx, &scene, 0);
        std::fs::remove_file(scene.3.join("bin").join("claude")).unwrap();
        pass(cx, follow::POLL_EVERY);
        assert_eq!(stage_of(cx, &scene), Stage::Typed, "the program is not there: nothing is said");
        stage::first_run(&stage::executable(&scene.3.join("bin").join("claude"), "#!/bin/sh\nexit 3\n"));
        pass(cx, follow::POLL_EVERY);
        assert_eq!(stage_of(cx, &scene), Stage::Typed, "it ended with an error: nothing is said");
        assert_eq!(row(cx, &scene), ("2.1.3 \u{2192} 2.1.9".to_string(), true));
        becomes(&scene.3, "2.1.9");
        pass(cx, follow::POLL_EVERY);
        assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    }
    {
        // A row that did not know its version (the Agents page asks so when the check has not looked) has nothing to compare with: the program is on
        // another version than none, and that tells nothing.
        let scene = open_versions(cx, "polled-unknown", false, "2.1.3", "2.1.9");
        let (handle, workspace) = (scene.1, scene.2.clone());
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update("claude", "claude update", None, true, window, cx))).unwrap();
        cx.run_until_parked();
        becomes(&scene.3, "2.1.9");
        pass(cx, follow::BOUND - Duration::from_secs(1));
        assert_eq!(stage_of(cx, &scene), Stage::Typed, "no version to compare with: the poll says nothing");
        assert_eq!(row(cx, &scene), ("2.1.3 \u{2192} 2.1.9".to_string(), true));
    }
}
