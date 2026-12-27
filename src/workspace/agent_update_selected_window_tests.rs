//! The end of a tab that `Open in Terminal` typed an update line into is told for the program that a Thread of the agent runs (`update_check/thread_program.rs`), in a window of GPUI's test platform. The
//! scene is `agent_update_window_tests`': one row of a newer Claude Code, a tab whose shell is a stand-in, a copy of the agent in a folder of the test's own that says the version a file holds, and the
//! clock moved by hand. The program that the person named for their Threads is a second stand-in of the test's own, which the test says is named (`fake_update::hear`: no environment is read). A tab that is
//! cancelled, and an end that arrives after a second press, are played here; no agent, no installer, no account and no program of the person's is started.

#[cfg(unix)]
use super::agent_update_window_tests::{Scene, follows, in_front, open_versions, pass, press, says, settled, stage_of, the_tab};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::{fake_update, stage};
#[cfg(unix)]
use crate::update_check::follow::{self, Ending, Stage};
#[cfg(unix)]
use crate::update_check::{Record, agents};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::path::{Path, PathBuf};

/// The word of the person's environment that names the program that a Thread of Claude Code runs.
#[cfg(unix)]
const NAMES: &str = "CLAUDE_CODE_EXECUTABLE";

/// A Claude Code stand-in of the person's own, in a folder of the test's own beside the one that the places have, saying `version` from a file of its own: what the person names for their Threads.
#[cfg(unix)]
fn named_in(dir: &Path, version: &str) -> PathBuf {
    let folder = dir.join("named");
    std::fs::create_dir_all(&folder).unwrap();
    named_says(dir, version);
    let program = stage::executable(&folder.join("claude"), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then cat '{}/version'; fi\n", folder.display()));
    // The system looks at a program the first time it is run, which takes a moment under load: that run is made here, and not by the window.
    stage::first_run(&program);
    program
}

/// What the program that the person named says from now on, as an update of it would leave it.
#[cfg(unix)]
fn named_says(dir: &Path, version: &str) {
    std::fs::write(dir.join("named").join("version"), format!("{version} (Claude Code)\n")).unwrap();
}

/// The version that the window keeps for the agent (the row's, and the file's), as the one that the line was said to have come to.
#[cfg(unix)]
fn kept(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    scene.2.read_with(cx, |ws, _| ws.update.record.agents.iter().map(|look| look.installed.clone()).collect())
}

/// The tab of the update is closed, as a person cancels it.
#[cfg(unix)]
fn close_the_tab(cx: &mut TestAppContext, scene: &Scene, pane: crate::layout::PaneId) {
    let workspace = scene.2.clone();
    scene.1.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_of_test(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_cancelled_tab_is_not_ended_as_updated_while_the_program_that_a_thread_runs_stays_on_the_old_version(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "selected-cancelled", false, "2.1.3", "2.1.9");
    let named = named_in(&scene.3, "2.1.3");
    let _heard = fake_update::hear(&[(NAMES, named.as_os_str())]);
    press(cx, &scene, 0);
    let (pane, _) = the_tab(cx, &scene);
    close_the_tab(cx, &scene, pane);
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Closed), "the tab was cancelled");
    // The line ran in the tab all the same and changed the copy that the places have. The program that the person named, which a Thread runs, is still on the old version.
    says(&scene.3, "2.1.9");
    pass(cx, follow::POLL_EVERY);
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Closed), "a version that the program of the Thread does not say puts nothing right");
    assert_eq!(kept(cx, &scene), ["2.1.3"], "and the window keeps no new version for it");
    pass(cx, follow::POLL_EVERY);
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Closed), "the poll goes on and still says nothing");
    // Later that program is on the new version too: the poll puts the end right, as it does for any tab that was cancelled too early.
    named_says(&scene.3, "2.1.9");
    pass(cx, follow::POLL_EVERY);
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    assert_eq!(kept(cx, &scene), ["2.1.9"]);
    assert_eq!(Record::load(&scene.3.join("update.json")).agents.iter().map(|look| look.installed.clone()).collect::<Vec<_>>(), ["2.1.9"], "and so does the file");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_ends_in_the_tab_is_told_for_the_program_that_a_thread_runs_and_a_version_that_is_not_proven_for_it_is_not_told(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "selected-ends", false, "2.1.3", "2.1.9");
    let named = named_in(&scene.3, "2.1.3");
    let _heard = fake_update::hear(&[(NAMES, named.as_os_str())]);
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    // The line changed the copy that the places have, and the shell is back.
    says(&scene.3, "2.1.9");
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Unread { why: agents::OTHER_COPY.to_string() }), "neither an update that took nor one that did not");
    assert_eq!(kept(cx, &scene), ["2.1.3"], "the window keeps no new version");
    assert!(!scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "and does not keep that the version was tried: nothing of it is proven");
    let said = scene.2.read_with(cx, |ws, _| ws.agent_update_said());
    assert!(matches!(&said[..], [one] if one.key == "claude" && one.status == follow::Status::Failed), "the page is told that the end could not be told: {said:?}");
    // The program that the person named is updated at last: the poll, which goes on after an end that was not told, puts it right.
    named_says(&scene.3, "2.1.9");
    pass(cx, follow::POLL_EVERY);
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    assert_eq!(kept(cx, &scene), ["2.1.9"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_changed_the_program_that_a_thread_runs_and_not_the_copy_that_was_read_is_not_told_as_one_that_did_not_take(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "selected-other-took", false, "2.1.3", "2.1.9");
    let named = named_in(&scene.3, "2.1.3");
    let _heard = fake_update::hear(&[(NAMES, named.as_os_str())]);
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    // The shell of the tab runs the program that the person named, which the line updated; the copy that the places have stays where it was.
    named_says(&scene.3, "2.1.9");
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Unread { why: agents::OTHER_COPY.to_string() }), "the copy that was read says what the row showed, and a Thread runs another");
    assert!(!scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "nothing is kept as tried: the update may well have taken for the Thread");
    assert_eq!(kept(cx, &scene), ["2.1.3"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_program_that_a_thread_runs_and_that_says_the_new_version_leaves_the_end_of_the_tab_as_it_was(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "selected-agrees", false, "2.1.3", "2.1.9");
    let named = named_in(&scene.3, "2.1.9");
    let _heard = fake_update::hear(&[(NAMES, named.as_os_str())]);
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    says(&scene.3, "2.1.9");
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }), "the program that a Thread runs says the version that the copy that was read says");
    assert_eq!(kept(cx, &scene), ["2.1.9"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_end_of_the_first_tab_that_arrives_after_a_second_press_is_not_the_end_of_the_second(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "selected-second-press", false, "2.1.3", "2.1.9");
    press(cx, &scene, 0);
    let (first_pane, first) = the_tab(cx, &scene);
    in_front(cx, &first, "claude");
    // The line of the first tab changed the agent, and its shell is back: the end is heard and the version is to be read, which has not been run yet.
    says(&scene.3, "2.1.9");
    first.update(cx, |terminal, cx| {
        terminal.process = Some("zsh".to_string());
        cx.emit(TerminalEvent::Title);
    });
    assert_eq!(stage_of(cx, &scene), Stage::Reading, "the first tab's line is over and its reading waits");
    // The second press comes before the reading did.
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_terminal_press(0, window, cx))).expect("the window is open");
    let (second_pane, _) = the_tab(cx, &scene);
    assert_ne!(first_pane, second_pane);
    cx.run_until_parked();
    assert_eq!(follows(cx, &scene), [("claude", second_pane, Stage::Typed)], "what the first tab was reading is of no follow any more: the second tab's line has only been typed");
    assert_eq!(kept(cx, &scene), ["2.1.3"], "and the window keeps nothing of it");
    assert!(!scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")));
    // The second follow is its own: its own poll tells the agent's version when the period is over.
    pass(cx, follow::POLL_EVERY);
    assert_eq!(follows(cx, &scene), [("claude", second_pane, Stage::Over(Ending::Took { now: "2.1.9".into() }))]);
    assert_eq!(kept(cx, &scene), ["2.1.9"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_press_while_the_first_end_waits_leaves_a_program_that_a_thread_runs_as_the_one_that_is_told(cx: &mut TestAppContext) {
    let scene = open_versions(cx, "selected-second-named", false, "2.1.3", "2.1.9");
    let named = named_in(&scene.3, "2.1.3");
    let _heard = fake_update::hear(&[(NAMES, named.as_os_str())]);
    press(cx, &scene, 0);
    let (_, first) = the_tab(cx, &scene);
    in_front(cx, &first, "claude");
    says(&scene.3, "2.1.9");
    first.update(cx, |terminal, cx| {
        terminal.process = Some("zsh".to_string());
        cx.emit(TerminalEvent::Title);
    });
    assert_eq!(stage_of(cx, &scene), Stage::Reading);
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_terminal_press(0, window, cx))).expect("the window is open");
    let (second_pane, second) = the_tab(cx, &scene);
    cx.run_until_parked();
    // The second tab's line is run and ends: its reading is for the program that a Thread runs, which is on the old version.
    in_front(cx, &second, "claude");
    in_front(cx, &second, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Unread { why: agents::OTHER_COPY.to_string() }));
    assert_eq!(follows(cx, &scene).iter().map(|follow| follow.1).collect::<Vec<_>>(), [second_pane]);
    assert_eq!(kept(cx, &scene), ["2.1.3"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn reopening_uses_the_named_copy_and_a_failed_read_can_be_retried(cx: &mut TestAppContext) {
    use crate::update_check::reread;
    let scene = open_versions(cx, "selected-reopen", false, "2.1.3", "2.1.9");
    let named = named_in(&scene.3, "2.1.3");
    let _heard = fake_update::hear(&[(NAMES, named.as_os_str())]);
    let (path, dirs, config, mut record) = scene.2.read_with(cx, |ws, _| {
        (ws.update.path.clone(), ws.update.dirs.clone(), ws.config.clone(), ws.update.record.clone())
    });
    let scan = |record: &Record| {
        let readings = super::agent_update::reread_selected(record, &dirs, &[], &config);
        reread::apply(record.clone(), &readings)
    };
    says(&scene.3, "2.1.9");
    record.by_hand("claude", "2.1.9");
    record = scan(&record);
    assert_eq!(record.agents[0].installed, "2.1.3");
    assert!(record.keeps("claude", &reread::Stamp::of(&named).unwrap()));
    record.by_hand("claude", "2.1.9");
    record.save(&path);
    named_says(&scene.3, "unreadable");
    let reopened = scan(&Record::load(&path));
    assert_eq!(reopened, record);
    named_says(&scene.3, "2.1.9");
    let recovered = scan(&reopened);
    assert_eq!(recovered.agents[0].installed, "2.1.9");
    assert!(agents::newer(&recovered).is_empty());
    assert_eq!(scan(&recovered), recovered);
}
