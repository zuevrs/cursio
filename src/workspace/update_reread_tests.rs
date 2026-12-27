//! The window reads the versions of the agents' programs again where the file that a version was read from is not the program that runs (`update_reread.rs`): when the Updates page opens, when a record that
//! offers an update arrives, and when the window comes back after a minute away. The agents are stand-in programs in a folder of the test's own (`agent_update_in_place_tests`); the program under a kept version
//! is changed as an update that the person ran by another road would change it, and what the rows, the mark and the file say is read. No real agent runs and no feed is asked.

#[cfg(unix)]
use super::agent_update_in_place_tests::{CLAUDE, open_agents};
#[cfg(unix)]
use super::agent_update_window_tests::Scene;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::terminal::TerminalEvent;
#[cfg(unix)]
use crate::update_check::Record;
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::time::{Duration, Instant};

/// The program that the stand-in of Claude Code is, changed as an update of another road would change it: it says `says` now and notes each start in the file `read` of the test's folder. It is run once
/// here so that the system's first look at it is not paid by the read, and that start is not counted.
#[cfg(unix)]
fn changed(scene: &Scene, says: &str) {
    let note = scene.3.join("read");
    let program = stage::executable(&scene.3.join("bin").join("claude"), format!("#!/bin/sh\necho run >> '{}'\necho '{says} (Claude Code)'\n", note.display()));
    stage::first_run(&program);
    let _ = std::fs::remove_file(note);
}

/// How many times the program has been started since `changed`.
#[cfg(unix)]
fn starts(scene: &Scene) -> usize {
    std::fs::read_to_string(scene.3.join("read")).map_or(0, |text| text.lines().count())
}

/// Waits for the read that the window has on its way, off its own thread.
#[cfg(unix)]
fn settled(cx: &mut TestAppContext, scene: &Scene) {
    // A deadline that only ends a hang, stretched on a machine that is busy (testkit/slack.rs), not a count of turns.
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < by {
        cx.run_until_parked();
        if scene.2.read_with(cx, |ws, _| ws.update.reread.is_none()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the versions were not read again in five seconds");
}

#[cfg(unix)]
fn marks(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.2.read_with(cx, |ws, _| ws.update_mark_count())
}

#[cfg(unix)]
fn read_again(cx: &mut TestAppContext, scene: &Scene) {
    scene.1.update(cx, |_, _, cx| scene.2.update(cx, |ws, cx| ws.read_versions_again(cx))).expect("the window is open");
    settled(cx, scene);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_opening_reads_a_program_that_was_changed_under_its_kept_version_and_the_offer_for_it_goes(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-page", &[CLAUDE]);
    assert_eq!(marks(cx, &scene), 1, "2.1.2 runs and 2.1.9 is out");
    let answered = scene.2.read_with(cx, |ws, _| ws.update.record.agents_answered);
    // The person ran the update by another road (Homebrew, a Terminal of their own): the program says the newest now.
    changed(&scene, "2.1.9");
    read_again(cx, &scene);
    assert_eq!(starts(&scene), 1, "the program was asked its version once");
    assert_eq!(marks(cx, &scene), 0, "the program is on the newest: no row, and no mark");
    let record = scene.2.read_with(cx, |ws, _| ws.update.record.clone());
    assert_eq!(record.agents[0].installed, "2.1.9");
    assert_eq!(record.agents[0].newest, "2.1.9", "the newest that the feed named is what it was");
    assert_eq!(record.agents_answered, answered, "the day of the look at the feed is not touched");
    assert_eq!(Record::load(&scene.3.join("update.json")).agents, record.agents, "and the file has it, so that a start does not offer the update that was made");
    // With the offer resolved the next visit can reuse the stamp.
    read_again(cx, &scene);
    assert_eq!(starts(&scene), 1, "a program whose file did not change is not asked again");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_comes_back_after_a_minute_reads_again_and_one_that_was_away_for_a_moment_does_not(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-front", &[CLAUDE]);
    changed(&scene, "2.1.9");
    let away = |cx: &mut TestAppContext, left: Duration| {
        scene
            .1
            .update(cx, |_, _, cx| {
                scene.2.update(cx, |ws, cx| {
                    ws.window_front(false, cx);
                    ws.update.left_at = Instant::now().checked_sub(left);
                    ws.window_front(true, cx);
                })
            })
            .expect("the window is open");
        settled(cx, &scene);
    };
    away(cx, Duration::from_secs(5));
    assert_eq!(marks(cx, &scene), 1, "a moment away reads nothing: the offer stands");
    assert_eq!(starts(&scene), 0);
    away(cx, Duration::from_secs(61));
    assert_eq!(marks(cx, &scene), 0, "a minute away: what was changed meanwhile is read, and the offer goes");
    assert_eq!(starts(&scene), 1);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_record_that_offers_an_update_is_held_to_the_file_as_it_is_now_where_it_arrives(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-learn", &[CLAUDE]);
    changed(&scene, "2.1.9");
    let record = scene.2.read_with(cx, |ws, _| ws.update.record.clone());
    scene.1.update(cx, |_, _, cx| scene.2.update(cx, |ws, cx| ws.update_learn(record, false, cx))).expect("the window is open");
    settled(cx, &scene);
    assert_eq!(marks(cx, &scene), 0, "the card is not made for a version that the program is on");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_was_given_no_places_reads_nothing(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-none", &[CLAUDE]);
    changed(&scene, "2.1.9");
    scene.2.update(cx, |ws, _| ws.update.dirs.clear());
    scene.1.update(cx, |_, _, cx| scene.2.update(cx, |ws, cx| ws.read_versions_again(cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(scene.2.read_with(cx, |ws, _| ws.update.reread.is_none()), "a window that was given no places starts no program");
    assert_eq!(starts(&scene), 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_change_after_the_pass_read_the_file_gets_one_more_look_when_that_pass_returns(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-overlap", &[CLAUDE]);
    assert_eq!(marks(cx, &scene), 1);
    // The first pass saw the original file and has an empty result waiting on the window thread.
    scene.2.update(cx, |ws, _| ws.update.reread = Some(gpui_kit::Task::ready(())));
    changed(&scene, "2.1.9");
    scene.2.update(cx, |ws, cx| {
        ws.read_versions_again(cx);
        ws.read_versions_again(cx);
        assert!(ws.update.reread_pending);
        ws.update_reread_finished(Vec::new(), cx);
        assert!(!ws.update.reread_pending);
        assert!(ws.update.reread.is_some());
    });
    settled(cx, &scene);
    assert_eq!(starts(&scene), 1);
    assert_eq!(marks(cx, &scene), 0);
}

/// The shell of the pane in front says that its command is over (`OSC 133;D`), as it does at the end of each command that a person runs there.
#[cfg(unix)]
fn command_ends(cx: &mut TestAppContext, scene: &Scene) {
    let pane = scene.2.read_with(cx, |ws, _| ws.active_pane_of_test()).expect("a tab is open");
    let terminal = scene.2.read_with(cx, |ws, _| ws.terminal_of(pane)).expect("it has its terminal");
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::CommandEnded));
    settled(cx, scene);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_updated_by_hand_in_a_pane_of_the_open_window_loses_its_mark_when_the_command_ends(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-command", &[CLAUDE]);
    assert_eq!(marks(cx, &scene), 1, "2.1.2 runs and 2.1.9 is out: the window was opened with the mark");
    // The window is away for a moment, then the person updates the agent in one of its panes and the pane's shell says that the command is over. Nothing else is done: the window does not leave the
    // front for a minute and the Updates page is not opened.
    scene.1.update(cx, |_, _, cx| scene.2.update(cx, |ws, cx| ws.window_front(false, cx))).expect("the window is open");
    changed(&scene, "2.1.9");
    command_ends(cx, &scene);
    assert_eq!(starts(&scene), 1, "the program was asked its version once");
    assert_eq!(marks(cx, &scene), 0, "the program is on the newest: no row and no mark, though the window was never back in front");
    // A command that ends with the programs as they were reads no version again.
    command_ends(cx, &scene);
    assert_eq!(starts(&scene), 1, "a program whose file did not change is not asked again");
}

#[cfg(unix)]
#[gpui_kit::test]
fn reopening_updates_follows_a_package_change_behind_the_same_launcher(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reread-package", &[CLAUDE]);
    read_again(cx, &scene);
    let (key, label, old, target) = CLAUDE;
    let version = scene.3.join(format!("{key}.version"));
    std::fs::write(&version, "").unwrap();
    read_again(cx, &scene);
    assert_eq!(marks(cx, &scene), 1);
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.record.agents[0].installed.clone()), old);
    std::fs::write(version, format!("{target} ({label})\n")).unwrap();
    read_again(cx, &scene);
    assert_eq!(marks(cx, &scene), 0);
    assert_eq!(Record::load(&scene.3.join("update.json")).agents[0].installed, target);
}
