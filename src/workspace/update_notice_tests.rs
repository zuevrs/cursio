//! The notice that a newer Cursio is out, as the window holds it (`update_notice.rs`): what it learns from the check, what it keeps for the
//! next start, when it asks and when it does not. The windows are GPUI's test platform with plain panes. `curl` is a stand-in script of the
//! test's own, staged by `testkit::stage`; the repository and the file are given to the window (`update_check_with`), so nothing here reads
//! the environment, starts the real `curl` or touches the data folder of the person who runs the tests.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
use super::update_notice::{Action, Newer, Notice};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
use crate::update_check::agents::AgentLook;
use crate::update_check::Record;
#[cfg(unix)]
use crate::update_check;
#[cfg(unix)]
use crate::wire::{AgentState, PaneStatus};
#[cfg(unix)]
use gpui_kit::TestAppContext;

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";

/// A folder of this test's own: new and empty, and gone when the test ends, whether it passed or failed.
#[cfg(unix)]
fn folder(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("update-window-{name}"));
    assert!(!dir.to_string_lossy().contains('\''), "the script below quotes the folder in single quotes");
    dir
}

/// A `curl` that writes down that it was started (a line in `calls`) and gives the head of a release that has this tag.
#[cfg(unix)]
fn curl(dir: &Path, tag: &str) -> PathBuf {
    let here = dir.display();
    let head = format!("HTTP/2 302 \\r\\nlocation: https://github.com/{REPO}/releases/tag/{tag}\\r\\n\\r\\n");
    stage::executable(&dir.join("curl"), format!("#!/bin/sh\necho started >> '{here}/calls'\nprintf '{head}'\n"))
}

/// How many times the stand-in was started.
#[cfg(unix)]
fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().count())
}

#[cfg(unix)]
fn at_work() -> PaneStatus {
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

fn cursio_row(newest: &str) -> Newer {
    Newer {
        name: "Cursio".to_string(),
        installed: INSTALLED.to_string(),
        newest: newest.to_string(),
        action: Action::OpenPage(format!("https://github.com/{REPO}/releases/latest")),
    }
}

/// Starts the check of this window, as the app does but with a stand-in program and a file of the test's own.
#[cfg(unix)]
fn start(cx: &mut TestAppContext, workspace: &Entity<Workspace>, dir: &Path) {
    let (program, path) = (dir.join("curl"), dir.join("update.json"));
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.installed = INSTALLED.to_string();
            // What these tests count is what the stand-in is asked: a newer version is told, not downloaded (`update_download_window_tests.rs` downloads).
            ws.config.download_updates = Some(false);
            ws.update_check_with(Some(REPO.to_string()), program.into(), path, Vec::new(), cx);
        })
    });
    cx.run_until_parked();
}

#[cfg(unix)]
fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Newer> {
    cx.update(|cx| workspace.read(cx).update.rows.clone())
}

#[test]
fn a_record_gives_one_row_for_cursio_when_its_version_is_newer_than_the_one_that_runs_and_none_otherwise() {
    let mut notice = Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), ..Notice::default() };
    let record = |newest: &str| Record { answered: 1_800_000_000, newest: newest.to_string(), ..Record::default() };
    notice.learn(record("0.1.0-alpha.2"));
    assert_eq!(notice.rows, [cursio_row("0.1.0-alpha.2")]);
    assert_eq!(notice.looked, Some(1_800_000_000));
    // The same version, an older one and none: nothing is newer.
    for newest in [INSTALLED, "0.1.0-alpha.0", ""] {
        notice.learn(record(newest));
        assert!(notice.rows.is_empty(), "{newest:?} is not newer than {INSTALLED}");
    }
    // What was never answered says no time.
    notice.learn(Record::default());
    assert_eq!(notice.looked, None);
    // A window with no repository has no row of Cursio's, whatever a file says: the app's half is the one behind the repository.
    let mut never = Notice { installed: INSTALLED.to_string(), ..Notice::default() };
    never.learn(record("9.9.9"));
    assert!(never.rows.is_empty());
    // The agents' half needs no repository, so a record that holds an agent that is behind gives its row there, and still not Cursio's.
    let behind = Record { answered: 1_800_000_000, newest: "9.9.9".into(), agents: vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }], ..Record::default() };
    never.learn(behind.clone());
    assert_eq!(never.rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Claude Code"], "an agent's row and none of Cursio's");
    let mut told = Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), ..Notice::default() };
    told.learn(behind);
    assert_eq!(told.rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Cursio", "Claude Code"], "with a repository told both halves have their rows, Cursio's first");
}

#[test]
fn an_agent_whose_newest_version_is_one_its_card_knows_not_to_work_has_no_row_in_the_notice_and_one_whose_newest_is_outside_the_window_has() {
    // Gemini CLI's card knows 0.66.0 up to the version before 0.72.2 not to work: an update to a version inside the window gives the same fault back, so the notice offers none.
    let window = crate::vendors::VendorId::Gemini.spec().known_bad[0];
    let mut notice = Notice { installed: INSTALLED.to_string(), ..Notice::default() };
    let behind = |installed: &str, newest: &str| Record { answered: 1_800_000_000, agents: vec![AgentLook { key: "gemini".into(), installed: installed.into(), newest: newest.into() }], ..Record::default() };
    let seen = |notice: &Notice| notice.rows.iter().map(|row| (row.name.clone(), row.installed.clone(), row.newest.clone())).collect::<Vec<_>>();
    notice.learn(behind("0.60.0", window.from));
    assert!(notice.rows.is_empty(), "behind, and the newest is the first version of the window: {:?}", seen(&notice));
    notice.learn(behind(window.from, "0.72.1"));
    assert!(notice.rows.is_empty(), "behind inside the window, and the newest is inside it too: {:?}", seen(&notice));
    notice.learn(behind(window.from, window.before));
    assert_eq!(seen(&notice), [("Gemini CLI".to_string(), window.from.to_string(), window.before.to_string())], "the first version out of the window is one to offer");
    // The same two versions for an agent that has no window are a row, so the check above is the card's and not a rule of the notice.
    notice.learn(Record { answered: 1_800_000_000, agents: vec![AgentLook { key: "claude".into(), installed: "0.5.0".into(), newest: window.from.into() }], ..Record::default() });
    assert_eq!(notice.rows.len(), 1, "{:?}", seen(&notice));
}

#[test]
fn a_window_keeps_a_file_when_either_half_of_the_check_runs_in_it_and_not_when_neither_does() {
    // `mark_shown`, `forget` and the end of an agent's update write `update.json` only where a half of the check is the window's, so that a window that
    // asks nothing never writes the data folder of whoever runs it.
    assert!(!Notice::default().keeps_file(), "a window that was never started has no file to keep");
    assert!(Notice { repo: Some(REPO.to_string()), ..Notice::default() }.keeps_file(), "the app's half");
    assert!(Notice { dirs: vec![std::path::PathBuf::from("/agents")], ..Notice::default() }.keeps_file(), "the agents' half, with no repository");
}

#[test]
fn what_the_window_showed_is_its_own_and_an_answer_does_not_take_it_away() {
    let mut notice = Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), ..Notice::default() };
    notice.learn(Record { newest: "0.1.0-alpha.2".into(), shown: "0.1.0-alpha.2".into(), ..Record::default() });
    assert_eq!(notice.record.shown, "0.1.0-alpha.2", "what the file said was shown");
    // An answer that was asked for with a record that had been copied before the card was drawn does not say it.
    notice.learn(Record { answered: 5, newest: "0.1.0-alpha.2".into(), ..Record::default() });
    assert_eq!(notice.record.shown, "0.1.0-alpha.2");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_window_learns_what_the_check_found_and_a_second_start_the_same_day_asks_nothing(cx: &mut TestAppContext) {
    let dir = folder("learns");
    curl(&dir, "v0.1.0-alpha.2");
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    assert!(rows(cx, &workspace).is_empty(), "nothing is known before the check has run");
    start(cx, &workspace, &dir);
    assert_eq!(rows(cx, &workspace), [cursio_row("0.1.0-alpha.2")], "the answer came to the window");
    assert_eq!(runs(&dir), 1);
    let kept = Record::load(&dir.join("update.json"));
    assert_eq!((kept.newest.as_str(), kept.answered != 0), ("0.1.0-alpha.2", true), "and it is kept for the next start");
    // The list says when the look was made, and the look is the app's answer and the agents' (which ends a moment after, a second later now and
    // then): the later of the two.
    assert_eq!(cx.update(|cx| workspace.read(cx).update.looked), Some(kept.answered.max(kept.agents_answered)));
    // The next start, the same day: the row comes back from the file and the program is not started.
    let second = cx.update_window(handle, |_, window, cx| cx.new(|cx| quiet_workspace(window, cx))).expect("the window is open");
    start(cx, &second, &dir);
    assert_eq!(rows(cx, &second), [cursio_row("0.1.0-alpha.2")]);
    assert_eq!(runs(&dir), 1, "a second start inside 24 hours starts no curl");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_is_told_no_repository_never_starts_the_program_and_knows_nothing(cx: &mut TestAppContext) {
    let dir = folder("no-repo");
    curl(&dir, "v9.9.9");
    Record { answered: 1, newest: "9.9.9".into(), ..Record::default() }.save(&dir.join("update.json"));
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (program, path) = (dir.join("curl"), dir.join("update.json"));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_check_with(None, program.into(), path, Vec::new(), cx)));
    cx.run_until_parked();
    assert_eq!(runs(&dir), 0);
    assert!(rows(cx, &workspace).is_empty(), "no repository, no row, whatever the file says");
    // No repository AND no place to look at agents in (what the window of a test, a script or a picture has): not even a task is started. A window that is
    // given places looks at the agents and asks nothing for the app: `update_agents_tests`.
    assert!(cx.update(|cx| workspace.read(cx).update.task.is_none()), "no task was started");
    // And the window of the app itself, in a test, has none told: the environment of the tests has no repository.
    assert_eq!(update_check::release_repo(), None);
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_check_off_nothing_is_asked_and_what_an_earlier_start_found_is_let_go(cx: &mut TestAppContext) {
    let dir = folder("off");
    curl(&dir, "v9.9.9");
    let path = dir.join("update.json");
    Record { answered: 1, newest: "9.9.9".into(), shown: "9.9.9".into(), ..Record::default() }.save(&path);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.check_updates = Some(false);
        ws
    });
    start(cx, &workspace, &dir);
    assert_eq!(runs(&dir), 0, "off: no curl");
    assert!(rows(cx, &workspace).is_empty(), "and nothing is shown");
    assert_eq!(Record::load(&path), Record::default(), "what was found is dropped from the file");
}

#[cfg(unix)]
#[gpui_kit::test]
fn turning_the_switch_off_takes_the_row_and_the_file_at_once_and_an_answer_on_its_way_is_dropped(cx: &mut TestAppContext) {
    let dir = folder("switch");
    curl(&dir, "v0.1.0-alpha.2");
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir);
    assert_eq!(rows(cx, &workspace).len(), 1);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let off = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    assert!(rows(cx, &workspace).is_empty(), "the row goes with the switch");
    assert_eq!(Record::load(&dir.join("update.json")), Record::default(), "and what was found is let go");
    // An answer that was on its way when the switch was turned is not shown.
    let late = Record { answered: update_check::now(), newest: "9.9.9".into(), ..Record::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_learn(late, true, cx)));
    assert!(rows(cx, &workspace).is_empty());
    // Turned on again it asks nothing by itself: the next start does.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let on = Config { check_updates: Some(true), ..ws.config.clone() };
            ws.apply_config(&on, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(runs(&dir), 1);
}

/// A window with one agent at work in a pane; `end` puts the work away.
#[cfg(unix)]
fn at_work_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(at_work()));
        ws
    });
    (guard, workspace)
}

#[cfg(unix)]
fn end_work(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None)
    });
}

/// A minute passes and what waited for it looks again.
#[cfg(unix)]
fn a_minute(cx: &mut TestAppContext) {
    super::update_now_window_tests::after(cx, update_check::WAIT);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_holds_the_ask_and_it_is_made_at_the_look_after_the_work_ends(cx: &mut TestAppContext) {
    let dir = folder("working");
    curl(&dir, "v0.1.0-alpha.2");
    let (_guard, workspace) = at_work_window(cx);
    start(cx, &workspace, &dir);
    assert_eq!(runs(&dir), 0, "an agent is at work: no ask");
    for _ in 0..3 {
        a_minute(cx);
        assert_eq!(runs(&dir), 0, "and none a minute later");
    }
    end_work(cx, &workspace);
    assert_eq!(runs(&dir), 0, "the work ends between two looks: nothing is asked in between");
    a_minute(cx);
    assert_eq!(runs(&dir), 1, "at the next look it is asked");
    assert_eq!(rows(cx, &workspace).len(), 1);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_for_ten_looks_leaves_the_ask_to_the_next_start(cx: &mut TestAppContext) {
    let dir = folder("giveup");
    curl(&dir, "v0.1.0-alpha.2");
    let (_guard, workspace) = at_work_window(cx);
    start(cx, &workspace, &dir);
    for _ in 0..update_check::MOST_WAITS + 1 {
        a_minute(cx);
    }
    end_work(cx, &workspace);
    for _ in 0..3 {
        a_minute(cx);
    }
    assert_eq!(runs(&dir), 0, "it gave up: there is no look after the tenth wait");
    assert!(rows(cx, &workspace).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_turned_off_while_the_window_waits_is_the_end_of_the_wait(cx: &mut TestAppContext) {
    let dir = folder("waiting-off");
    curl(&dir, "v0.1.0-alpha.2");
    let (_guard, workspace) = at_work_window(cx);
    start(cx, &workspace, &dir);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let off = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    end_work(cx, &workspace);
    a_minute(cx);
    a_minute(cx);
    assert_eq!(runs(&dir), 0, "the switch is looked at again at each look");
}
