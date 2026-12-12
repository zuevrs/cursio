//! A look that got no answer is never the last word (`update_now.rs`, `update_look_later`): a window whose first check found no network looks again by itself after a pause, a press after it asks at
//! once, and a look of the window's own says nothing of itself but to the page of the updates. The windows are GPUI's test platform; `curl` is a stand-in script of the test's own, staged by
//! `testkit::stage`, that is down for its first starts and then answers (it writes a line to `calls` each time it starts), so nothing here reads the environment or asks a network.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::update_now_window_tests::{INSTALLED, REPO, Said, after, at_work, cursio_row, folder, listen, press, rows, runs, start};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::update_check::{self, Answer, Record, now as words};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::time::Duration;

/// How many starts of the stand-in make one ask: the request and the two more tries after a failure of the road.
#[cfg(unix)]
const ONE_ASK: usize = 3;

/// A `curl` that is down (no address for the host, exit 6) for its first `down` starts and then gives the head of a release that has this tag.
#[cfg(unix)]
fn flaky_curl(dir: &Path, down: usize, tag: &str) -> PathBuf {
    let here = dir.display();
    let head = format!("HTTP/2 302 \\r\\nlocation: https://github.com/{REPO}/releases/tag/{tag}\\r\\n\\r\\n");
    let script = format!("#!/bin/sh\necho started >> '{here}/calls'\nn=$(grep -c started '{here}/calls')\nif [ \"$n\" -le {down} ]; then exit 6; fi\nprintf '{head}'\n");
    stage::executable(&dir.join("curl"), script)
}

/// The window, started with a file that has no answer in it, so that its check asks at once; `down` starts of the stand-in fail. What it tells its shell from then on is the second thing given back.
#[cfg(unix)]
fn started_down(cx: &mut TestAppContext, workspace: &Entity<Workspace>, name: &str, down: usize) -> (PathBuf, Said) {
    let dir = folder(name);
    flaky_curl(&dir, down, "v0.1.0-alpha.4");
    Record::default().save(&dir.join("update.json"));
    let said = listen(cx, workspace);
    start(cx, workspace, &dir, Some(REPO));
    (dir, said)
}

/// What the sentence of a look that found this version is: the one the window says, as the page reads it.
#[cfg(unix)]
fn found(version: &str) -> String {
    words::said(&Answer::Newest(version.to_string()), None, INSTALLED)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_check_that_found_no_network_at_the_start_is_made_again_by_itself_and_finds_the_version(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (dir, said) = started_down(cx, &workspace, "again-by-itself", ONE_ASK);
    assert_eq!(runs(&dir), ONE_ASK, "the start asked, and the network was down for all of it");
    assert!(rows(cx, &workspace).is_empty());
    assert_eq!(Record::load(&dir.join("update.json")).failed.len(), 1, "the failed ask is counted against the day, as it always was");
    // The pause goes by, and the window looks again without being asked.
    after(cx, update_check::look_again_after(0));
    assert_eq!(runs(&dir), ONE_ASK + 1, "one more look, by itself");
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.4")], "and the version it found has its row, as one that the day's check found");
    assert_eq!(Record::load(&dir.join("update.json")).newest, "0.1.0-alpha.4", "and it is kept for the next start");
    assert!(said.borrow().iter().all(|line| !line.starts_with("tell ")), "a look of its own makes no note: {:?}", said.borrow());
    // A look that has its answer ends the waiting: nothing is asked again.
    after(cx, Duration::from_secs(3600));
    assert_eq!(runs(&dir), ONE_ASK + 1);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_look_that_the_page_asks_for_makes_good_a_failed_one_and_tells_the_page_and_not_the_note(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (dir, said) = started_down(cx, &workspace, "again-asked", ONE_ASK);
    assert_eq!(runs(&dir), ONE_ASK);
    // The page of the updates was opened with no answer on it: the window is asked, with no press.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.look_for_updates_again(cx)));
    cx.run_until_parked();
    assert_eq!(runs(&dir), ONE_ASK + 1, "it asked at once, with no pause to wait for");
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.4")]);
    assert_eq!(*said.borrow(), [format!("checked {}", found("0.1.0-alpha.4"))], "the page is told its sentence, and no note is made");
    after(cx, Duration::from_secs(3600));
    assert_eq!(runs(&dir), ONE_ASK + 1, "the answer ended the waiting");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_after_a_failed_check_asks_at_once_says_it_in_the_note_and_ends_the_waiting(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (dir, said) = started_down(cx, &workspace, "again-pressed", ONE_ASK);
    press(cx, &workspace);
    assert_eq!(runs(&dir), ONE_ASK + 1, "a look that reached nothing leaves no minute to wait: the press asked");
    let sentence = found("0.1.0-alpha.4");
    assert_eq!(*said.borrow(), [format!("tell {sentence}"), format!("checked {sentence}")], "a press says it twice, in the note and to the page");
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.4")]);
    after(cx, Duration::from_secs(3600));
    assert_eq!(runs(&dir), ONE_ASK + 1, "the answer ended the waiting");
}

#[cfg(unix)]
#[gpui_kit::test]
fn looks_that_fail_again_are_quiet_come_after_longer_pauses_and_are_not_counted_against_the_day(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (dir, said) = started_down(cx, &workspace, "again-quiet", 1000);
    assert_eq!(runs(&dir), ONE_ASK);
    after(cx, update_check::look_again_after(0));
    assert_eq!(runs(&dir), 2 * ONE_ASK, "the first pause is over: one look");
    // Shorter than the next pause: nothing yet.
    after(cx, update_check::look_again_after(1) - Duration::from_secs(1));
    assert_eq!(runs(&dir), 2 * ONE_ASK, "the second pause is longer than the first");
    after(cx, Duration::from_secs(1));
    assert_eq!(runs(&dir), 3 * ONE_ASK, "and then the look is made");
    let told = said.borrow().clone();
    assert_eq!(told.len(), 2, "each look told the page: {told:?}");
    assert!(told.iter().all(|line| line.starts_with("checked ")), "and none made a note: {told:?}");
    assert_eq!(Record::load(&dir.join("update.json")).failed.len(), 1, "only the check of the start is counted: the next start asks as it would have");
    assert!(rows(cx, &workspace).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_holds_a_look_of_its_own_and_the_waiting_goes_on_to_the_next_pause(cx: &mut TestAppContext) {
    let dir = folder("again-at-work");
    flaky_curl(&dir, ONE_ASK, "v0.1.0-alpha.4");
    Record::default().save(&dir.join("update.json"));
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws
    });
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), ONE_ASK);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = Some(at_work()))
    });
    after(cx, update_check::look_again_after(0));
    assert_eq!(runs(&dir), ONE_ASK, "an agent is at work: the look is not made, and nothing is said of it");
    assert!(said.borrow().is_empty(), "{:?}", said.borrow());
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None)
    });
    after(cx, update_check::look_again_after(1));
    assert_eq!(runs(&dir), ONE_ASK + 1, "the work is over: the look at the next pause finds the version");
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.4")]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_that_found_no_network_is_not_the_last_word_either(cx: &mut TestAppContext) {
    let dir = folder("again-after-press");
    flaky_curl(&dir, ONE_ASK, "v0.1.0-alpha.4");
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    // The file has the day's answer, so the start asks nothing: what asks is the press.
    start(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0);
    press(cx, &workspace);
    assert_eq!(runs(&dir), ONE_ASK, "the press asked, and the network was down for all of it");
    let told = said.borrow().clone();
    assert_eq!(told.len(), 2, "a press says it twice, in the note and to the page: {told:?}");
    assert!(told[0].starts_with("tell ") && told[1].starts_with("checked "), "{told:?}");
    assert!(words::is_offline(told[1].trim_start_matches("checked ")), "and it says that GitHub was not reached: {told:?}");
    assert!(rows(cx, &workspace).is_empty());
    // The network is back by the time the pause is over: the window finds the version by itself.
    after(cx, update_check::look_again_after(0));
    assert_eq!(runs(&dir), ONE_ASK + 1);
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.4")]);
    let told = said.borrow().clone();
    assert_eq!(told.len(), 3, "the look of its own told the page and made no note: {told:?}");
    assert_eq!(told[2], format!("checked {}", found("0.1.0-alpha.4")));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_look_of_its_own_asks_nothing_and_says_nothing_while_the_switch_is_off(cx: &mut TestAppContext) {
    let dir = folder("again-switch-off");
    flaky_curl(&dir, 0, "v0.1.0-alpha.4");
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let off = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.look_for_updates_again(cx)));
    cx.run_until_parked();
    assert_eq!(runs(&dir), 0, "the switch is off: nothing is asked");
    assert!(said.borrow().is_empty(), "and nothing is said where a press would say that updates are off: {:?}", said.borrow());
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_switch_turned_off_ends_the_waiting(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (dir, _said) = started_down(cx, &workspace, "again-off", 1000);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let off = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    after(cx, update_check::look_again_after(0));
    assert_eq!(runs(&dir), ONE_ASK, "the switch is looked at when the pause is over: no look");
}
