//! `Check for Updates` as the window does it (`update_now.rs`, `build135_updates_download` t1): a press asks at once whatever day the last answer
//! came, at most once a minute, never while an agent of the window is at work and never while the switch is off, and each press ends in ONE
//! sentence (a `Tell` for the note and an `UpdateChecked` for the About page). The windows are GPUI's test platform; `curl` is a stand-in script of
//! the test's own, staged by `testkit::stage` (it writes a line to `calls` each time it starts), the repository and the file are given to the
//! window, so nothing here reads the environment, starts the real `curl` or touches the person's data folder.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::update_notice::{Action, Newer};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::update_check::{self, Record};
#[cfg(unix)]
use crate::wire::{AgentState, PaneStatus};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::cell::RefCell;
#[cfg(unix)]
use std::rc::Rc;

#[cfg(unix)]
pub(super) const REPO: &str = "cursio-dev/cursio";
#[cfg(unix)]
pub(super) const INSTALLED: &str = "0.1.0-alpha.3";

/// What the window said, in order: `tell ...` for the note and `checked ...` for the About page.
#[cfg(unix)]
pub(super) type Said = Rc<RefCell<Vec<String>>>;

#[cfg(unix)]
pub(super) fn folder(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("update-now-window-{name}"));
    assert!(!dir.to_string_lossy().contains('\''), "the script below quotes the folder in single quotes");
    dir
}

/// A `curl` that writes down that it was started and gives the head of a release that has this tag, or ends in this error.
#[cfg(unix)]
fn curl(dir: &Path, tag: &str, exit: i32) -> PathBuf {
    let here = dir.display();
    let head = if exit == 0 { format!("HTTP/2 302 \\r\\nlocation: https://github.com/{REPO}/releases/tag/{tag}\\r\\n\\r\\n") } else { String::new() };
    stage::executable(&dir.join("curl"), format!("#!/bin/sh\necho started >> '{here}/calls'\nprintf '{head}'\nexit {exit}\n"))
}

#[cfg(unix)]
pub(super) fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().count())
}

#[cfg(unix)]
pub(super) fn cursio_row(newest: &str) -> Newer {
    Newer {
        name: "Cursio".to_string(),
        installed: INSTALLED.to_string(),
        newest: newest.to_string(),
        action: Action::OpenPage(format!("https://github.com/{REPO}/releases/latest")),
    }
}

/// The system asked for less motion, for as long as it is held: the dot of an agent at work then sits still. These tests let minutes of the clock go by
/// with an agent at work in the window, and the dot breathes in a repeating animation whose every tick draws the whole window: ONE simulated minute held
/// 720 of those draws, and a test of ten waits ran for 200 seconds at opt-level 0 (the gate's longest window tests, `pack_gate_long_tests`). What they ask is
/// when the window looks and what it keeps, never how a dot moves, so a wait is made with the dots still, and the flag is given back when it is over,
/// while the test still holds the window lock (b667).
#[cfg(unix)]
pub(super) struct DotsStill;

#[cfg(unix)]
impl DotsStill {
    pub(super) fn take(cx: &mut TestAppContext) -> DotsStill {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        DotsStill
    }
}

#[cfg(unix)]
impl Drop for DotsStill {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// The clock goes forward by `wait` and what waited for it goes on, with the dots still (`DotsStill`).
#[cfg(unix)]
pub(super) fn after(cx: &mut TestAppContext, wait: std::time::Duration) {
    let _still = DotsStill::take(cx);
    cx.run_until_parked();
    cx.executor().advance_clock(wait);
    cx.run_until_parked();
}

#[cfg(unix)]
pub(super) fn at_work() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Look for updates".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// Starts the check as the app does, with a stand-in program and a file of the test's own. The record of the file says the last answer came just
/// now, so the start asks nothing by itself: what asks is the press. A newer version that a look finds is not downloaded here (these tests count
/// what the stand-in is asked); `start_downloading` is the start with the download on, as the app has it.
#[cfg(unix)]
pub(super) fn start(cx: &mut TestAppContext, workspace: &Entity<Workspace>, dir: &Path, repo: Option<&str>) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.download_updates = Some(false)));
    start_downloading(cx, workspace, dir, repo);
}

#[cfg(unix)]
pub(super) fn start_downloading(cx: &mut TestAppContext, workspace: &Entity<Workspace>, dir: &Path, repo: Option<&str>) {
    let (program, path) = (dir.join("curl"), dir.join("update.json"));
    if !path.exists() {
        Record { answered: update_check::now(), newest: INSTALLED.to_string(), ..Record::default() }.save(&path);
    }
    let repo = repo.map(str::to_string);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.installed = INSTALLED.to_string();
            ws.update_check_with(repo, program.into(), path, Vec::new(), cx);
        })
    });
    cx.run_until_parked();
}

/// What the window tells its shell from now on, of this look.
#[cfg(unix)]
pub(super) fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Said {
    let said: Said = Rc::default();
    let log = said.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| match event {
            WorkspaceEvent::Tell(text) => log.borrow_mut().push(format!("tell {text}")),
            WorkspaceEvent::UpdateChecked(text) => log.borrow_mut().push(format!("checked {text}")),
            WorkspaceEvent::CheckForUpdates => log.borrow_mut().push("handed on".to_string()),
            _ => {}
        })
        .detach();
    });
    said
}

#[cfg(unix)]
pub(super) fn press(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.check_for_updates_now(cx)));
    cx.run_until_parked();
}

#[cfg(unix)]
pub(super) fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Newer> {
    cx.update(|cx| workspace.read(cx).update.rows.clone())
}

/// The two ways a sentence goes out, as the log has them.
#[cfg(unix)]
fn both(sentence: &str) -> Vec<String> {
    vec![format!("tell {sentence}"), format!("checked {sentence}")]
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_asks_at_once_even_when_the_day_has_its_answer_and_says_what_it_found(cx: &mut TestAppContext) {
    let dir = folder("press");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0, "the day has its answer, so the start asks nothing");
    assert!(rows(cx, &workspace).is_empty());
    press(cx, &workspace);
    assert_eq!(runs(&dir), 1, "the press asked, whatever the day");
    assert_eq!(*said.borrow(), both("0.1.0-alpha.4 is out"), "one sentence, to the note and to the About page");
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.4")], "the version it found has its row, as one the day's check found");
    assert_eq!(Record::load(&dir.join("update.json")).newest, "0.1.0-alpha.4", "and it is kept for the next start");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_that_finds_no_newer_version_says_it_is_up_to_date_with_the_version_it_asked_about(cx: &mut TestAppContext) {
    let dir = folder("up-to-date");
    curl(&dir, "v0.1.0-alpha.3", 0);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    assert_eq!(runs(&dir), 1);
    assert_eq!(*said.borrow(), both("Cursio is up to date (0.1.0-alpha.3)"));
    assert!(rows(cx, &workspace).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_press_within_a_minute_asks_nothing_and_says_the_same_and_a_press_after_it_asks_again(cx: &mut TestAppContext) {
    let dir = folder("minute");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    press(cx, &workspace);
    press(cx, &workspace);
    assert_eq!(runs(&dir), 1, "three presses inside the minute, one ask");
    let first = both("0.1.0-alpha.4 is out");
    assert_eq!(*said.borrow(), [first.clone(), first.clone(), first].concat(), "and the same sentence three times: never silent");
    // A minute and a second later.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.update.pressed = ws.update.pressed.map(|at| at - 61)));
    press(cx, &workspace);
    assert_eq!(runs(&dir), 2, "the minute is over");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_is_told_so_and_nothing_is_asked_until_it_is_done(cx: &mut TestAppContext) {
    let dir = folder("working");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(at_work()));
        ws
    });
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    assert_eq!(runs(&dir), 0, "an agent is at work: the press did not ask");
    assert_eq!(*said.borrow(), both(update_check::now::WORKING), "and it said so, in the About row and in the note");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None)
    });
    said.borrow_mut().clear();
    press(cx, &workspace);
    assert_eq!(runs(&dir), 1, "when the work is done the press asks");
    assert_eq!(*said.borrow(), both("0.1.0-alpha.4 is out"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_switch_off_a_press_says_updates_are_off_and_asks_nothing(cx: &mut TestAppContext) {
    let dir = folder("off");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.check_updates = Some(false);
        ws
    });
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    assert_eq!(runs(&dir), 0, "off asks nothing, the press too");
    assert_eq!(*said.borrow(), both("Updates are off"));
    assert!(rows(cx, &workspace).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_turned_off_while_the_ask_is_out_drops_what_it_found(cx: &mut TestAppContext) {
    let dir = folder("off-while-out");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.check_for_updates_now(cx)));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.check_updates = Some(false)));
    cx.run_until_parked();
    assert_eq!(*said.borrow(), both("Updates are off"), "the answer came after the switch was turned: it is not shown");
    assert!(rows(cx, &workspace).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_with_no_repository_says_this_build_does_not_look_and_starts_nothing(cx: &mut TestAppContext) {
    let dir = folder("no-repo");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, None);
    press(cx, &workspace);
    assert_eq!(runs(&dir), 0);
    assert_eq!(*said.borrow(), both("This build does not look for updates"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_look_that_failed_says_why_and_is_not_counted_against_the_days_asks(cx: &mut TestAppContext) {
    let dir = folder("failed");
    curl(&dir, "", 7);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    let before = Record::load(&dir.join("update.json"));
    press(cx, &workspace);
    // MENDED to the new fact: a look whose road failed is asked twice more before it says so (three starts), and the sentence says which way it went and what to do next.
    assert_eq!(runs(&dir), 1 + 2);
    assert_eq!(
        *said.borrow(),
        both("Could not reach GitHub: the connection was refused (direct). Try again in a moment"),
        "curl's own words, in lower case, with no number, the way it went, and one next step"
    );
    assert_eq!(Record::load(&dir.join("update.json")), before, "the file is as it was: the next start asks as it would have");
    assert!(rows(cx, &workspace).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_window_of_a_computer_hands_the_press_to_this_macs_window(cx: &mut TestAppContext) {
    let dir = folder("computer");
    curl(&dir, "v0.1.0-alpha.4", 0);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = Some("far".to_string());
        ws
    });
    let said = listen(cx, &workspace);
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    assert_eq!(runs(&dir), 0, "the app is on this Mac: a window of another computer asks nothing itself");
    assert_eq!(*said.borrow(), ["handed on"], "it tells the shell, which gives the press to this Mac's window");
}

/// A `curl` that writes down the address it was asked for (the last word of its line) and answers as GitHub does: the feed of the releases for
/// `releases.atom`, the head of a redirect to the release that has this tag for the page of the latest one.
#[cfg(unix)]
fn curl_for_both(dir: &Path, tag: &str) -> PathBuf {
    let here = dir.display();
    let feed = format!("<feed><entry><link href=\"https://github.com/{REPO}/releases/tag/{tag}\"/></entry></feed>");
    let head = format!("HTTP/2 302 \\r\\nlocation: https://github.com/{REPO}/releases/tag/{tag}\\r\\n\\r\\n");
    let script = format!("#!/bin/sh\nfor last; do :; done\necho \"$last\" >> '{here}/asked'\ncase \"$last\" in\n*/releases.atom) printf '%s' '{feed}' ;;\n*) printf '{head}' ;;\nesac\n");
    stage::executable(&dir.join("curl"), script)
}

/// One press on the channel that the config names: what the program was asked for, and what the window said.
#[cfg(unix)]
fn press_on(cx: &mut TestAppContext, name: &str, channel: Option<crate::config::UpdateChannel>) -> (Vec<String>, Vec<String>) {
    let dir = folder(name);
    curl_for_both(&dir, "v0.1.0-alpha.4");
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let said = listen(cx, &workspace);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.update_channel = channel));
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    let asked = std::fs::read_to_string(dir.join("asked")).map_or_else(|_| Vec::new(), |text| text.lines().map(str::to_string).collect());
    let said = said.borrow().clone();
    (asked, said)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_the_stable_channel_asks_for_the_page_of_the_latest_release_and_nothing_else(cx: &mut TestAppContext) {
    let (asked, said) = press_on(cx, "stable", None);
    assert_eq!(asked, [format!("https://github.com/{REPO}/releases/latest")], "one request, for the head of the page that GitHub calls the latest");
    assert_eq!(said, both("0.1.0-alpha.4 is out"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_the_preview_channel_asks_for_the_list_of_the_releases_and_says_the_same_words(cx: &mut TestAppContext) {
    let (asked, said) = press_on(cx, "preview", Some(crate::config::UpdateChannel::Preview));
    assert_eq!(asked, [format!("https://github.com/{REPO}/releases.atom")], "one request, for the feed of the releases of the same repository");
    assert_eq!(said, both("0.1.0-alpha.4 is out"), "the sentence is the one of the other channel");
}
