//! The agents' half of the pass as the window runs it (`update_notice.rs`; the pure and the programs' side is `update_check/agents_tests.rs`):
//! when it looks, who it waits for, what it keeps. The windows are GPUI's test platform with plain panes. `curl` and the agents are stand-in
//! scripts of the test's own, staged by `testkit::stage`; the repository, the file and the places that agents are searched in are given to
//! the window (`update_check_with`), so nothing here starts a real agent, reads the environment or touches the data folder of the person
//! who runs the tests.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::update_check::{self, Record, agents};
#[cfg(unix)]
use crate::wire::{AgentState, PaneStatus};
#[cfg(unix)]
use gpui_kit::TestAppContext;

#[cfg(unix)]
const REPO: &str = "cursio-dev/cursio";
#[cfg(unix)]
const INSTALLED: &str = "0.1.0-alpha.1";

/// A folder of this test's own: `bin` has its agents.
#[cfg(unix)]
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-update-agents-window-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    assert!(!dir.to_string_lossy().contains('\''), "the scripts below quote the folder in single quotes");
    dir
}

/// A `curl` that writes down that it was started (a line in `calls`, with the address it was asked) and says what the address has in
/// `answers`: the head of a release for the app's, a page for Claude Code's.
#[cfg(unix)]
fn curl(dir: &Path) -> PathBuf {
    let here = dir.display();
    let head = format!("HTTP/2 302 \\r\\nlocation: https://github.com/{REPO}/releases/tag/v0.1.0-alpha.2\\r\\n\\r\\n");
    stage::executable(
        &dir.join("curl"),
        format!(
            "#!/bin/sh\nfor last; do :; done\necho \"$last\" >> '{here}/calls'\ncase \"$last\" in\n\
             https://github.com/*) printf '{head}';;\nhttps://registry.npmjs.org/@google/gemini-cli/latest) echo '{{\"version\":\"0.63.1\"}}';;\n\
             https://registry.npmjs.org/@xai-official/grok/latest) echo '{{\"version\":\"1.0.89\"}}';;\n\
             https://downloads.claude.ai/*) echo 2.1.9;;\n*) exit 22;;\nesac\n"
        ),
    )
}

/// An agent in `bin` that says `line` for `--version` (and for the word `version`, which is how Grok is asked) and writes down that it was started.
#[cfg(unix)]
fn agent(dir: &Path, name: &str, line: &str) {
    let here = dir.display();
    stage::executable(
        &dir.join("bin").join(name),
        format!(
            "#!/bin/sh\nprintf '%s %s\\n' {name} \"$*\" >> '{here}/agent-runs'\nif [ \"$1\" = \"--version\" ] || [ \"$1\" = \"version\" ]; then echo '{line}'; fi\n"
        ),
    );
}

/// The addresses that the stand-in was asked for, in order.
#[cfg(unix)]
fn asked(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("calls")).map_or_else(|_| Vec::new(), |calls| calls.lines().map(str::to_string).collect())
}

#[cfg(unix)]
fn agent_runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("agent-runs")).map_or(0, |runs| runs.lines().count())
}

#[cfg(unix)]
const CLAUDE_PAGE: &str = "https://downloads.claude.ai/claude-code-releases/latest";
#[cfg(unix)]
const GEMINI_PAGE: &str = "https://registry.npmjs.org/@google/gemini-cli/latest";
#[cfg(unix)]
const GROK_PAGE: &str = "https://registry.npmjs.org/@xai-official/grok/latest";
#[cfg(unix)]
const APP_PAGE: &str = "https://github.com/cursio-dev/cursio/releases/latest";

/// Starts the check of this window, as the app does but with stand-ins, a file of the test's own and these places for agents.
#[cfg(unix)]
fn start(cx: &mut TestAppContext, workspace: &Entity<Workspace>, dir: &Path, places: Vec<PathBuf>) {
    let (program, path) = (dir.join("curl"), dir.join("update.json"));
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.installed = INSTALLED.to_string();
            // What these tests count is what the stand-in is asked: a newer version is told, not downloaded (`update_download_window_tests.rs` downloads).
            ws.config.download_updates = Some(false);
            ws.update_check_with(Some(REPO.to_string()), program.into(), path, places, cx);
        })
    });
    cx.run_until_parked();
}

/// The pause between two agents passes and what waited for it goes on.
#[cfg(unix)]
fn a_pause(cx: &mut TestAppContext) {
    super::update_now_window_tests::after(cx, agents::PAUSE);
}

/// A minute passes and what waited for it looks again.
#[cfg(unix)]
fn a_minute(cx: &mut TestAppContext) {
    super::update_now_window_tests::after(cx, update_check::WAIT);
}

#[cfg(unix)]
fn kept(dir: &Path) -> Record {
    Record::load(&dir.join("update.json"))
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

/// A window with one agent in a pane that is not at work yet; `set_work` puts it to work or ends it.
#[cfg(unix)]
fn agent_window(cx: &mut TestAppContext, working: bool) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.status = working.then(at_work));
        ws
    });
    (guard, workspace)
}

#[cfg(unix)]
fn set_work(cx: &mut TestAppContext, workspace: &Entity<Workspace>, working: bool) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = working.then(at_work))
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_window_looks_at_each_installed_agent_once_in_a_day_and_keeps_what_it_found(cx: &mut TestAppContext) {
    let dir = folder("once");
    curl(&dir);
    agent(&dir, "claude", "2.1.2 (Claude Code)");
    agent(&dir, "gemini", "0.60.0");
    agent(&dir, "grok", "0.1.0");
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    // The window pauses before each agent after the first: Gemini after one pause, and Grok after the next.
    a_pause(cx);
    a_pause(cx);
    assert_eq!(
        asked(&dir),
        [APP_PAGE, CLAUDE_PAGE, GEMINI_PAGE, GROK_PAGE],
        "the app's place, then the agents' in the order of the Agents page, one request each"
    );
    let record = cx.update(|cx| workspace.read(cx).update.record.clone());
    assert_eq!(
        record.agents.iter().map(|look| (look.key.as_str(), look.installed.as_str(), look.newest.as_str())).collect::<Vec<_>>(),
        [("claude", "2.1.2", "2.1.9"), ("gemini", "0.60.0", "0.63.1"), ("grok", "0.1.0", "1.0.89")],
        "Grok is looked at as the others are since its card names a package and the word that asks for its version (mended to that fact, 2026-11-19)"
    );
    assert_ne!(record.agents_answered, 0);
    assert_eq!(kept(&dir), record, "and it is kept for the next start");
    assert_eq!(agent_runs(&dir), 3, "each program was run once, for its version");
    // The next start the same day: nothing is asked and no agent is run.
    let second = cx.update_window(handle, |_, window, cx| cx.new(|cx| quiet_workspace(window, cx))).expect("the window is open");
    start(cx, &second, &dir, vec![dir.join("bin")]);
    a_pause(cx);
    assert_eq!(asked(&dir).len(), 4, "a second start inside 24 hours starts no curl");
    assert_eq!(agent_runs(&dir), 3, "and runs no agent");
    assert_eq!(cx.update(|cx| second.read(cx).update.record.agents.len()), 3, "what was found comes back from the file");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_is_given_no_place_for_agents_looks_at_none_and_a_test_never_reaches_the_agents_of_the_mac(cx: &mut TestAppContext) {
    let dir = folder("none");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Vec::new());
    a_pause(cx);
    assert_eq!(asked(&dir), [APP_PAGE], "the app's place only");
    assert_eq!(agent_runs(&dir), 0, "no place, no agent run");
    let record = cx.update(|cx| workspace.read(cx).update.record.clone());
    assert!(record.agents.is_empty() && record.agents_answered != 0, "nothing to look at is a day's answer, and the next start does not look again");
}

/// A window that is told no repository and these places for agents, with the pass that follows run to its end.
#[cfg(unix)]
fn no_repo_window(cx: &mut TestAppContext, dir: &Path, places: Vec<PathBuf>) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (guard, _handle, workspace) = window(cx, quiet_workspace);
    let (program, path) = (dir.join("curl"), dir.join("update.json"));
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.download_updates = Some(false);
            ws.update_check_with(None, program.into(), path, places, cx)
        })
    });
    cx.run_until_parked();
    a_pause(cx);
    (guard, workspace)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_is_told_no_repository_still_offers_the_card_of_an_agent_that_is_behind_and_asks_nothing_of_the_apps_half(cx: &mut TestAppContext) {
    // Mended to the new fact: this test said that a window with no repository "asks nothing and looks at no agent whatever places it is given". The
    // agents' half reads each agent's own `--version` and asks the agent's own place, and needs no repository; only the app's half, the ask for the newest
    // Cursio, is behind it.
    let dir = folder("no-repo");
    curl(&dir);
    agent(&dir, "claude", "2.1.2 (Claude Code)");
    let (_guard, workspace) = no_repo_window(cx, &dir, vec![dir.join("bin")]);
    assert_eq!(asked(&dir), [CLAUDE_PAGE], "the agent's own place is asked, and the page of Cursio's releases never");
    assert_eq!(agent_runs(&dir), 1, "its version was read once");
    let (rows, card, waiting) = notice_of(cx, &workspace);
    assert_eq!((rows, card, waiting), (vec!["Claude Code".to_string()], vec!["Claude Code".to_string()], false), "the card is for the agent that is behind, and no row is Cursio's");
    assert_eq!(cx.update(|cx| workspace.read(cx).update_mark_count()), 1, "the mark stands for it");
    let record = kept(&dir);
    assert_eq!((record.answered, record.newest.as_str()), (0, ""), "nothing of the app's half is in the file");
    assert_ne!(record.agents_answered, 0, "the agents' half has its answer, and a start the same day does not look again");
    assert_eq!(record.agents.iter().map(|look| (look.key.as_str(), look.newest.as_str())).collect::<Vec<_>>(), [("claude", "2.1.9")]);
    // What the window showed is kept in the file, so that a restart does not bring the card again: the file is written though no repository is told.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            let card = ws.update.card.clone();
            ws.update.mark_shown(&card);
        })
    });
    assert_eq!(kept(&dir).agents_shown, ["claude 2.1.9"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_is_told_no_repository_and_no_place_for_agents_asks_nothing_and_starts_no_task(cx: &mut TestAppContext) {
    // What a window of a test, a script or a picture is: the app's half has no repository and the agents' has no place to look in, so nothing is
    // asked, nothing is run and no task is started (`start_update_check` gives it no place unless the run is a person's own).
    let dir = folder("no-repo-no-place");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    let (_guard, workspace) = no_repo_window(cx, &dir, Vec::new());
    assert!(asked(&dir).is_empty() && agent_runs(&dir) == 0, "nothing is asked and no agent is run");
    assert!(cx.update(|cx| workspace.read(cx).update.task.is_none()), "no task was started");
    assert_eq!(kept(&dir), Record::default(), "and no file is written");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_check_off_with_no_repository_lets_go_of_what_the_agents_look_found(cx: &mut TestAppContext) {
    let dir = folder("no-repo-off");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    let path = dir.join("update.json");
    Record { agents_answered: 1, agents: vec![agents::AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }], ..Record::default() }.save(&path);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.check_updates = Some(false);
        ws
    });
    let program = dir.join("curl");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_check_with(None, program.into(), path.clone(), vec![dir.join("bin")], cx)));
    a_pause(cx);
    assert!(asked(&dir).is_empty() && agent_runs(&dir) == 0, "off: no curl and no agent");
    assert_eq!(Record::load(&path), Record::default(), "what was found of the agents is dropped from the file");
    assert!(notice_of(cx, &workspace).0.is_empty(), "and nothing is shown");
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_check_off_no_agent_is_looked_at_and_what_was_found_of_them_is_let_go(cx: &mut TestAppContext) {
    let dir = folder("off");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    let path = dir.join("update.json");
    Record { agents_answered: 1, agents: vec![agents::AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }], ..Record::default() }.save(&path);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.check_updates = Some(false);
        ws
    });
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    a_pause(cx);
    assert!(asked(&dir).is_empty() && agent_runs(&dir) == 0, "off: no curl and no agent");
    assert_eq!(Record::load(&path), Record::default(), "what was found of the agents is dropped from the file with the rest");
}

#[cfg(unix)]
#[gpui_kit::test]
fn check_now_finds_agents_after_enabling_checks_without_restarting(cx: &mut TestAppContext) {
    let dir = folder("press-after-off");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    agent(&dir, "gemini", "0.60.0");
    let (_guard, workspace) = agent_window(cx, false);
    let switch = |cx: &mut TestAppContext, on| {
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&Config { check_updates: Some(on), ..ws.config.clone() }, cx)));
        cx.run_until_parked();
    };
    let press = |cx: &mut TestAppContext| {
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.check_for_updates_now(cx)));
        cx.run_until_parked();
    };
    switch(cx, false);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    press(cx);
    switch(cx, true);
    assert!(asked(&dir).is_empty() && agent_runs(&dir) == 0, "off and switching on alone ask nothing");
    set_work(cx, &workspace, true);
    press(cx);
    assert!(asked(&dir).is_empty() && agent_runs(&dir) == 0, "the running agent holds both checks");
    set_work(cx, &workspace, false);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.look_for_updates_again(cx)));
    cx.run_until_parked();
    assert_eq!(asked(&dir), [APP_PAGE], "a retry of the app check alone asks no agent");
    press(cx);
    press(cx);
    a_pause(cx);
    press(cx);
    assert_eq!(asked(&dir), [APP_PAGE, CLAUDE_PAGE, GEMINI_PAGE], "one pass despite the press during the pause and the press after it");
    assert_eq!(agent_runs(&dir), 2);
    assert_eq!(kept(&dir).agents.len(), 2);
    assert_eq!(cx.update(|cx| workspace.read(cx).update_mark_count()), 3, "the mark includes both agents and the app");
    switch(cx, false);
    assert_eq!(cx.update(|cx| workspace.read(cx).update_mark_count()), 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_holds_the_look_at_the_agents_as_it_holds_the_apps_ask(cx: &mut TestAppContext) {
    let dir = folder("working");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    let (_guard, workspace) = agent_window(cx, true);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    for _ in 0..3 {
        a_minute(cx);
    }
    assert!(asked(&dir).is_empty() && agent_runs(&dir) == 0, "an agent is at work: neither the app's place nor an agent's is asked, no program is run");
    set_work(cx, &workspace, false);
    a_minute(cx);
    a_pause(cx);
    assert_eq!(asked(&dir), [APP_PAGE, CLAUDE_PAGE], "at the next look both are made");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_starts_work_while_the_one_before_was_looked_at_holds_the_next_look(cx: &mut TestAppContext) {
    let dir = folder("between");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    agent(&dir, "gemini", "0.60.0");
    let (_guard, workspace) = agent_window(cx, false);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    assert_eq!(asked(&dir), [APP_PAGE, CLAUDE_PAGE], "the first agent is looked at, and the window pauses before the second");
    set_work(cx, &workspace, true);
    a_pause(cx);
    assert_eq!(asked(&dir).len(), 2, "an agent began to work in the pause: the second look waits");
    a_minute(cx);
    assert_eq!(asked(&dir).len(), 2, "and a minute later it still waits");
    set_work(cx, &workspace, false);
    a_minute(cx);
    assert_eq!(asked(&dir), [APP_PAGE, CLAUDE_PAGE, GEMINI_PAGE], "when the work ends the second is looked at");
    let record = cx.update(|cx| workspace.read(cx).update.record.clone());
    assert_eq!(record.agents.len(), 2, "and the pass is written once, whole");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_through_all_the_waits_leaves_the_look_to_the_next_start_and_leaves_no_trace(cx: &mut TestAppContext) {
    let dir = folder("giveup");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    agent(&dir, "gemini", "0.60.0");
    let (_guard, workspace) = agent_window(cx, false);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    set_work(cx, &workspace, true);
    for _ in 0..update_check::MOST_WAITS + 2 {
        a_minute(cx);
    }
    set_work(cx, &workspace, false);
    for _ in 0..3 {
        a_minute(cx);
    }
    assert_eq!(asked(&dir).len(), 2, "the second look was given up: it is not made after the tenth wait");
    let record = kept(&dir);
    assert_eq!((record.agents_answered, record.agents.len()), (0, 0), "a pass that was given up is not an answer, so the next start makes it again");
    assert_ne!(record.answered, 0, "the app's own answer, which came before the wait, is kept");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_turned_off_while_the_window_waits_between_two_looks_drops_the_rest_of_the_pass(cx: &mut TestAppContext) {
    let dir = folder("waiting-off");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    agent(&dir, "gemini", "0.60.0");
    let (_guard, workspace) = agent_window(cx, false);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let off = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    a_pause(cx);
    a_minute(cx);
    assert_eq!(asked(&dir).len(), 2, "the second agent is not looked at once the switch is off");
    assert_eq!(kept(&dir), Record::default(), "and nothing of the pass is kept");
    assert!(!cx.update(|cx| workspace.read(cx).update.waiting), "the card does not wait for a pass that was dropped");
}

/// What the notice of this window says: the names of its rows, the names of its card, and whether the card waits for the pass.
#[cfg(unix)]
fn notice_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Vec<String>, Vec<String>, bool) {
    cx.update(|cx| {
        let notice = &workspace.read(cx).update;
        (notice.rows.iter().map(|row| row.name.clone()).collect(), notice.card.iter().map(|row| row.name.clone()).collect(), notice.waiting)
    })
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_card_waits_for_the_agents_part_of_the_pass_and_is_one_card_for_all_of_it(cx: &mut TestAppContext) {
    let dir = folder("one-card");
    curl(&dir);
    agent(&dir, "claude", "2.1.2 (Claude Code)");
    agent(&dir, "gemini", "0.60.0");
    let (_guard, workspace) = agent_window(cx, false);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    // The app's answer is in, the first agent is looked at, and the window pauses before the second.
    assert_eq!(asked(&dir), [APP_PAGE, CLAUDE_PAGE]);
    let (rows, card, waiting) = notice_of(cx, &workspace);
    assert_eq!((rows.len(), card.len(), waiting), (1, 0, true), "the mark has what is known and the card waits for the rest of the pass: {rows:?}");
    // The pass ends: ONE card for what the whole pass found, Cursio first and then the agents in the order of the Agents page.
    a_pause(cx);
    assert_eq!(asked(&dir), [APP_PAGE, CLAUDE_PAGE, GEMINI_PAGE]);
    let (rows, card, waiting) = notice_of(cx, &workspace);
    assert_eq!(rows, ["Cursio", "Claude Code", "Gemini CLI"]);
    assert_eq!((card, waiting), (rows, false), "all three are on the card, which no longer waits");
    // A start the same day has what was shown kept and no card.
    let record = cx.update(|cx| workspace.read(cx).update.record.clone());
    assert!(record.agents_answered != 0 && record.answered != 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pass_that_gives_up_lets_the_card_come_for_what_it_found_and_leaves_the_rest_to_the_next_start(cx: &mut TestAppContext) {
    let dir = folder("giveup-card");
    curl(&dir);
    agent(&dir, "claude", "2.1.2");
    agent(&dir, "gemini", "0.60.0");
    let (_guard, workspace) = agent_window(cx, false);
    start(cx, &workspace, &dir, vec![dir.join("bin")]);
    assert_eq!(notice_of(cx, &workspace), (vec!["Cursio".to_string()], Vec::new(), true), "while the pass goes on the card waits");
    set_work(cx, &workspace, true);
    for _ in 0..update_check::MOST_WAITS + 2 {
        a_minute(cx);
    }
    let (rows, card, waiting) = notice_of(cx, &workspace);
    assert_eq!((rows, card, waiting), (vec!["Cursio".to_string()], vec!["Cursio".to_string()], false), "the pass gave up: the card is made for what it had");
}
