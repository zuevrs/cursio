//! The update of an agent that runs where `Update` is pressed (`agent_update.rs`, `agent_update_run.rs`), in a window of GPUI's test platform. The agents are stand-in programs of the
//! test's own in a folder of the test's own: `update` changes what one says its version is, as an update would, or fails, or asks for a password, as the test has said in the file
//! beside it; no real agent runs, and no shell of whoever runs the test is read (the way is a plain `sh` whose PATH is that folder and the system's two). The moments that `Done` is
//! said for are GPUI's own clock, moved by hand: nothing here waits for them.

#[cfg(unix)]
use super::agent_update_window_tests::{Scene, follows, pass, the_tab};
#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use crate::agent_update_run::{Needs, State, Way};
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::update_check::agents::AgentLook;
#[cfg(unix)]
use crate::update_check::follow::{Stage, Status};
#[cfg(unix)]
use crate::update_check::{self, Record};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::time::Duration;

/// A stand-in agent: the key of its card, the name after its version, the version it runs and the newest that is out.
#[cfg(unix)]
pub(super) type Stand = (&'static str, &'static str, &'static str, &'static str);

#[cfg(unix)]
pub(super) const CLAUDE: Stand = ("claude", "Claude Code", "2.1.2", "2.1.9");
#[cfg(unix)]
const CODEX: Stand = ("codex", "Codex", "0.162.0", "0.164.0");

/// What a stand-in does when it is asked for its version, and when it is asked to `update`: the file `KEY.mode` of the test's folder says how that ends (`ok` is the default).
#[cfg(unix)]
fn script(dir: &Path, key: &str, label: &str, newest: &str) -> String {
    let d = dir.display();
    format!(
        r#"#!/bin/sh
case "$1" in
  --version) cat '{d}/{key}.version' ;;
  update|upgrade)
    echo '{key}' >> '{d}/ran'
    case "$(cat '{d}/{key}.mode' 2>/dev/null)" in
      partway) echo '2.1.5 ({label})' > '{d}/{key}.version' ;;
      same) ;;
      slow) n=0; while [ ! -f '{d}/{key}.go' ] && [ "$n" -lt 400 ]; do sleep 0.05; n=$((n+1)); done; echo '{newest} ({label})' > '{d}/{key}.version' ;;
      fail) echo 'error: no space left on device' >&2; exit 1 ;;
      password) echo '[sudo] password for someone:' >&2; exit 1 ;;
      denied) echo 'EACCES: permission denied, open /usr/lib/node_modules' >&2; exit 243 ;;
      question) echo 'Proceed? [y/N]'; exit 1 ;;
      *) echo '{newest} ({label})' > '{d}/{key}.version' ;;
    esac ;;
esac
"#
    )
}

/// How the update of the stand-in with this key ends.
#[cfg(unix)]
pub(super) fn ends(dir: &Path, key: &str, mode: &str) {
    std::fs::write(dir.join(format!("{key}.mode")), mode).unwrap();
}

/// The keys of the stand-ins whose `update` was run, in the order they were.
#[cfg(unix)]
pub(super) fn ran(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("ran")).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// A window with a row for each of these stand-ins, in a folder of the test's own that the notice reads the versions from, and the way that runs `update` there. `way` is that way
/// unless a test gives another (none is the one a test is given when it names nothing, which refuses every program).
#[cfg(unix)]
fn open_with(cx: &mut TestAppContext, name: &str, agents: &[Stand], own_way: bool) -> Scene {
    let dir = std::env::temp_dir().join(format!("cursio-update-in-place-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let mut looks = Vec::new();
    for (key, label, installed, newest) in agents {
        std::fs::write(dir.join(format!("{key}.version")), format!("{installed} ({label})\n")).unwrap();
        let binary = crate::vendors::by_key(key).expect("a card").spec().tui_binary;
        let program = stage::executable(&dir.join("bin").join(binary), script(&dir, key, label, newest));
        // The system looks at a program the first time it is run, which takes a moment under load: that run is made here, and not by the window.
        stage::first_run(&program);
        let _ = std::fs::remove_file(dir.join("ran"));
        looks.push(AgentLook { key: key.to_string(), installed: installed.to_string(), newest: newest.to_string() });
    }
    let record = Record { agents_answered: update_check::now(), agents: looks, ..Record::default() };
    let (places, kept) = (vec![dir.join("bin")], dir.clone());
    let way = own_way.then(|| Way::stand_in("/bin/sh", &["-c"], Duration::from_secs(30)).with_path(&dir.join("bin")));
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.update.installed = "0.1.0-alpha.1".to_string();
        ws.update.repo = Some("cursio-dev/cursio".to_string());
        ws.update.path = kept.join("update.json");
        ws.update.dirs = places;
        if let Some(way) = way {
            ws.update.way = way;
        }
        ws.update.learn(record);
        ws
    });
    (guard, handle, workspace, dir)
}

#[cfg(unix)]
pub(super) fn open_agents(cx: &mut TestAppContext, name: &str, agents: &[Stand]) -> Scene {
    open_with(cx, name, agents, true)
}

/// `Update` on the row at `at`, as the list's button does it; nothing is run yet, since the line goes on off the window's thread.
#[cfg(unix)]
fn press_update(cx: &mut TestAppContext, scene: &Scene, at: usize) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_press(at, window, cx))).expect("the window is open");
}

/// `Update all` of the list.
#[cfg(unix)]
fn press_all(cx: &mut TestAppContext, scene: &Scene) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.update_all(cx))).expect("the window is open");
}

/// `Open in Terminal` on the row at `at`.
#[cfg(unix)]
fn press_terminal(cx: &mut TestAppContext, scene: &Scene, at: usize) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_terminal_press(at, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The list opened or shut by the mark.
#[cfg(unix)]
fn toggle_list(cx: &mut TestAppContext, scene: &Scene) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The run of each agent that has one, in the order they were begun.
#[cfg(unix)]
pub(super) fn runs_of(cx: &mut TestAppContext, scene: &Scene) -> Vec<(&'static str, State)> {
    scene.2.read_with(cx, |ws, _| ws.update.runs.iter().map(|run| (run.key, run.state.clone())).collect())
}

/// The second line of the row of this agent in the list, and whether its `Update` is there.
#[cfg(unix)]
fn row_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> (String, bool) {
    scene.2.read_with(cx, |ws, _| {
        let row = ws.update.rows.iter().find(|row| row.name == name).expect("the row");
        (ws.update_versions_line(row), ws.agent_update_button(row.action.agent().expect("an agent's row")))
    })
}

#[cfg(unix)]
pub(super) fn tabs_of(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.2.read_with(cx, |ws, _| ws.tabs.len())
}

/// The lines go on off the window's thread: waits until no run is going and no `Update all` has an agent left.
#[cfg(unix)]
pub(super) fn finish(cx: &mut TestAppContext, scene: &Scene) {
    // A deadline that only ends a hang, stretched on a machine that is busy (testkit/slack.rs), not a count of turns.
    let by = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while std::time::Instant::now() < by {
        cx.run_until_parked();
        if !scene.2.read_with(cx, |ws, _| ws.update.runs.iter().any(|run| run.state.is_running()) || ws.update.batch.is_some()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the updates did not end in five seconds");
}

#[cfg(unix)]
#[gpui_kit::test]
fn update_runs_its_line_where_it_is_pressed_and_the_row_says_updating_and_then_updated_to_the_new_version_and_no_tab_opens(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "in-place", &[CLAUDE]);
    let tabs = tabs_of(cx, &scene);
    assert_eq!(row_of(cx, &scene, "Claude Code"), ("2.1.2 \u{2192} 2.1.9".to_string(), true), "the row before Update");
    press_update(cx, &scene, 0);
    // The line goes: the row keeps its versions and has no button, and what a script reads of it says so.
    assert_eq!(runs_of(cx, &scene), [("claude", State::Running)]);
    assert_eq!(row_of(cx, &scene, "Claude Code"), ("2.1.2 \u{2192} 2.1.9".to_string(), false));
    let described = scene.2.read_with(cx, |ws, cx| ws.describe_update(cx)).expect("the notice has a row");
    assert!(described.contains("Claude Code 2.1.2 -> 2.1.9 [Updating\u{2026}]"), "{described}");
    finish(cx, &scene);
    assert_eq!(runs_of(cx, &scene), [("claude", State::Done { now: "2.1.9".into() })]);
    assert_eq!(row_of(cx, &scene, "Claude Code").0, "Updated to 2.1.9");
    assert_eq!(ran(&scene.3), ["claude"], "its own line ran, once");
    assert_eq!(tabs_of(cx, &scene), tabs, "no tab opened");
    assert!(follows(cx, &scene).is_empty(), "no tab is followed");
    // What the window keeps is the new version, in memory and in the file (a start does not show an update that was made).
    let kept = scene.2.read_with(cx, |ws, _| ws.update.record.agents.clone());
    assert_eq!(kept, [AgentLook { key: "claude".into(), installed: "2.1.9".into(), newest: "2.1.9".into() }]);
    assert_eq!(Record::load(&scene.3.join("update.json")).agents, kept);
}

#[cfg(unix)]
#[gpui_kit::test]
fn what_an_update_took_is_said_for_a_few_moments_and_then_the_row_goes_because_the_agent_is_on_the_newest(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "moments", &[CLAUDE]);
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    pass(cx, Duration::from_secs(2));
    assert_eq!(runs_of(cx, &scene).len(), 1, "still said two seconds on");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 1, "the row is there while it is said");
    pass(cx, Duration::from_secs(2));
    assert!(runs_of(cx, &scene).is_empty(), "let go of after its moments");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "nothing is newer any more: the row, and the mark with it, are gone");
    assert!(!scene.2.read_with(cx, |ws, _| ws.update.list), "a list with no row is put away");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_update_that_took_part_of_the_way_leaves_the_row_with_the_version_it_is_on_and_its_button_back(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "partway", &[CLAUDE]);
    ends(&scene.3, "claude", "partway");
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    assert_eq!(runs_of(cx, &scene), [("claude", State::Done { now: "2.1.5".into() })]);
    pass(cx, Duration::from_secs(4));
    assert!(runs_of(cx, &scene).is_empty());
    assert_eq!(row_of(cx, &scene, "Claude Code"), ("2.1.5 \u{2192} 2.1.9".to_string(), true), "the newest is still out: the row is as it was, with the new version");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 1);
}

// Mended to the new fact (the update that could never take and was offered again and again): the end that changed nothing is `State::Stayed`, which says what the failure said, and the
// window keeps that the newest version was tried (`agents_stuck` of the file), so that the row does not come back for it.
#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_ends_well_and_changes_nothing_says_what_the_agent_is_still_on_and_is_not_offered_again_for_that_version(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "same", &[CLAUDE]);
    ends(&scene.3, "claude", "same");
    toggle_list(cx, &scene);
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    let runs = runs_of(cx, &scene);
    assert!(matches!(&runs[..], [("claude", State::Stayed { still, .. })] if still == "2.1.2"), "{runs:?}");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.record.agents[0].installed.clone()), "2.1.2", "nothing was learnt");
    // Mended to the new sentence (`Still on 2.1.2: the update did not change it`): the pin of the old words `Update failed: it is still on 2.1.2` is now the fact that the row names the version the
    // agent is on and has no Update beside it, while the list that was open shows it.
    let said = row_of(cx, &scene, "Claude Code");
    assert!(said.0.contains("2.1.2") && !said.1, "the row says where the agent is, with no Update: {said:?}");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "and the window keeps that this version was tried");
    // The list is shut: what it showed has been seen, the row is let go of and is not made again from the record, for the version that cannot be taken.
    toggle_list(cx, &scene);
    assert!(runs_of(cx, &scene).is_empty());
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update_mark_count()), 0, "the mark does not count it");
    let kept = update_check::Record::load(&scene.3.join("update.json"));
    assert!(kept.is_stuck("claude", "2.1.9"), "the file has it, so that a start does not offer it again: {:?}", kept.agents_stuck);
    assert!(!kept.is_stuck("claude", "2.2.0"), "a newer one that comes later is offered");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_fails_says_why_and_one_that_needs_the_person_says_what_it_needs(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    for (mode, needs) in [("fail", None), ("password", Some(Needs::Password)), ("denied", Some(Needs::Permission)), ("question", Some(Needs::Question))] {
        let scene = open_agents(cx, &format!("ends-{mode}"), &[CLAUDE]);
        ends(&scene.3, "claude", mode);
        press_update(cx, &scene, 0);
        finish(cx, &scene);
        let runs = runs_of(cx, &scene);
        match needs {
            None => assert!(matches!(&runs[..], [("claude", State::Failed { why })] if why.contains("no space left on device")), "{mode}: {runs:?}"),
            Some(needs) => assert_eq!(runs, [("claude", State::NeedsTerminal(needs))], "{mode}"),
        }
        assert!(!row_of(cx, &scene, "Claude Code").1, "{mode}: the row has no Update: it has Open in Terminal");
        assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.record.agents[0].installed.clone()), "2.1.2", "{mode}: nothing was learnt");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failure_is_said_until_the_list_that_showed_it_is_shut_and_the_list_stays_open_while_update_is_pressed_in_it(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "seen", &[CLAUDE]);
    ends(&scene.3, "claude", "fail");
    toggle_list(cx, &scene);
    press_update(cx, &scene, 0);
    assert!(scene.2.read_with(cx, |ws, _| ws.update.list), "the list that was open stays open: the row says how it goes");
    finish(cx, &scene);
    assert!(scene.2.read_with(cx, |ws, _| ws.update.list));
    // DELETED (b5345, rule 8: a pin of a word of the window): `starts_with("Update failed: ")`. What stays is the logic: the failure is said in the place of the versions, with no Update beside it.
    let row = row_of(cx, &scene, "Claude Code");
    assert!(!row.1 && row.0 != "2.1.2 \u{2192} 2.1.9", "a failure is said in the place of the versions, with no Update (it has Open in Terminal): {row:?}");
    toggle_list(cx, &scene);
    assert!(runs_of(cx, &scene).is_empty(), "what was seen is let go of");
    // Mended to the new fact (the message said `the row has its Update again`, and the same line that had just failed was offered to run in place again): the row is back with the versions, and its
    // button is the Terminal's for this version, as the line that ran needed the person (`Record::by_hand`).
    assert_eq!(row_of(cx, &scene, "Claude Code"), ("2.1.2 \u{2192} 2.1.9".to_string(), true), "the row is back with its versions and a button");
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "the button is the Terminal's: the same line is not run in place again");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.rows.iter().any(|row| matches!(row.action, super::update_notice::Action::InTerminal { .. }))), "the row says so from the start");
    assert_eq!(ran(&scene.3), ["claude"]);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_on_the_card_opens_the_list_so_that_the_row_is_in_sight_and_the_card_goes(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "card", &[CLAUDE]);
    assert!(!scene.2.read_with(cx, |ws, _| ws.update.list));
    press_update(cx, &scene, 0);
    assert!(scene.2.read_with(cx, |ws, _| ws.update.list), "the list is open");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.card.is_empty()), "the card is put away");
    finish(cx, &scene);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_press_while_the_line_goes_does_nothing(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "twice", &[CLAUDE]);
    press_update(cx, &scene, 0);
    press_update(cx, &scene, 0);
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key("claude", true, window, cx))).expect("the window is open");
    finish(cx, &scene);
    assert_eq!(ran(&scene.3), ["claude"], "the line was run once");
}

#[cfg(unix)]
#[gpui_kit::test]
fn open_in_terminal_does_what_update_did_before_it_ran_in_place_the_line_is_typed_into_a_new_tab_and_the_tab_is_followed(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "terminal", &[CLAUDE]);
    ends(&scene.3, "claude", "password");
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    assert_eq!(runs_of(cx, &scene), [("claude", State::NeedsTerminal(Needs::Password))]);
    let tabs = tabs_of(cx, &scene);
    press_terminal(cx, &scene, 0);
    assert_eq!(tabs_of(cx, &scene), tabs + 1, "a tab opened");
    let (pane, terminal) = the_tab(cx, &scene);
    let typed = terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string));
    assert_eq!(typed.as_deref(), Some("claude update"), "the card's line is typed, and Return is the person's");
    assert_eq!(follows(cx, &scene), [("claude", pane, Stage::Typed)], "the tab is followed");
    assert!(runs_of(cx, &scene).is_empty(), "the run that asked for it is let go of");
    assert_eq!(ran(&scene.3), ["claude"], "nothing ran in the tab: it only waits for Return");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_of_the_agents_runs_in_place_too_and_opens_a_terminal_only_for_a_run_that_needs_the_person(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "page", &[CLAUDE]);
    ends(&scene.3, "claude", "denied");
    let (handle, workspace) = (scene.1, scene.2.clone());
    let by_key = |cx: &mut TestAppContext| {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key("claude", true, window, cx))).expect("the window is open");
    };
    let tabs = tabs_of(cx, &scene);
    by_key(cx);
    finish(cx, &scene);
    assert_eq!(tabs_of(cx, &scene), tabs, "no tab opened");
    assert_eq!(runs_of(cx, &scene), [("claude", State::NeedsTerminal(Needs::Permission))]);
    // What the page is told: the words of the row, and that it stands as one that needs the person, whose button is the Terminal's.
    let said = scene.2.read_with(cx, |ws, _| ws.agent_update_said());
    assert_eq!(said.len(), 1);
    assert!(said[0].key == "claude" && said[0].status == Status::NeedsYou && !said[0].words.is_empty(), "{said:?}");
    by_key(cx);
    assert_eq!(tabs_of(cx, &scene), tabs + 1, "the same button is the Terminal's now");
}

#[cfg(unix)]
#[gpui_kit::test]
fn update_all_runs_the_rows_one_after_the_other_in_the_order_of_the_list_and_a_failure_does_not_stop_the_next(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "all", &[CLAUDE, CODEX]);
    ends(&scene.3, "claude", "fail");
    press_all(cx, &scene);
    // The first goes and the second waits for it, and the head says where it has got to.
    assert_eq!(runs_of(cx, &scene), [("claude", State::Running)]);
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_waits("codex") && !ws.agent_update_waits("claude")));
    // The page is told the same of the one that waits: the list's own word and that it waits, which has no button, so that the page does not offer the press that the list does not.
    let said = scene.2.read_with(cx, |ws, _| ws.agent_update_said());
    assert!(said.iter().any(|said| said.key == "codex" && said.words == tr!(crate::update_check::follow::WAITS) && said.status == Status::Waits), "{said:?}");
    assert!(said.iter().all(|said| said.key != "claude" || said.status != Status::Waits), "the one that goes is not told as waiting: {said:?}");
    let described = scene.2.read_with(cx, |ws, cx| ws.describe_update(cx)).expect("the notice has rows");
    assert!(described.contains("update all: 1 of 2\n"), "{described}");
    assert!(described.contains("Codex 0.162.0 -> 0.164.0 [Waiting]"), "{described}");
    // A second press while it goes does nothing.
    press_all(cx, &scene);
    finish(cx, &scene);
    assert_eq!(ran(&scene.3), ["claude", "codex"], "one after the other, in the order of the list, each once");
    let runs = runs_of(cx, &scene);
    assert!(matches!(&runs[..], [("claude", State::Failed { .. }), ("codex", State::Done { now })] if now == "0.164.0"), "{runs:?}");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.batch.is_none()), "the batch is over with its last agent");
}

#[cfg(unix)]
#[gpui_kit::test]
fn shutting_the_list_does_not_stop_update_all(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "all-shut", &[CLAUDE, CODEX]);
    toggle_list(cx, &scene);
    press_all(cx, &scene);
    toggle_list(cx, &scene);
    finish(cx, &scene);
    assert_eq!(ran(&scene.3), ["claude", "codex"]);
    let runs = runs_of(cx, &scene);
    assert!(matches!(&runs[..], [("claude", State::Done { .. }), ("codex", State::Done { .. })]), "{runs:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_names_no_way_reaches_no_program_and_says_that_it_needs_a_terminal(cx: &mut TestAppContext) {
    // The stand-in is where the versions are read from, and it is not on the PATH of the line: the way of a test refuses every program, so that no test runs an agent of whoever runs it.
    let scene = open_with(cx, "no-way", &[CLAUDE], false);
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    assert_eq!(runs_of(cx, &scene), [("claude", State::NeedsTerminal(Needs::Program))]);
    assert!(ran(&scene.3).is_empty(), "nothing was run");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_dim_line_about_open_sessions_is_for_a_row_that_took_while_a_pane_of_the_agent_runs(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "sessions", &[CLAUDE]);
    let line = |cx: &mut TestAppContext| scene.2.read_with(cx, |ws, cx| ws.agent_update_sessions_line("claude", cx));
    assert_eq!(line(cx), None, "nothing was updated");
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    assert_eq!(line(cx), None, "it took, and no pane runs the agent");
    let terminal = scene.2.read_with(cx, |ws, _| ws.terminal_of(1)).expect("the pane of the tab");
    terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
    assert!(line(cx).is_some(), "a pane that runs the agent was started before the update");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failed_update_leaves_a_notice_of_its_own_so_that_it_is_not_lost_with_the_list(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "notice", &[CLAUDE]);
    ends(&scene.3, "claude", "fail");
    press_update(cx, &scene, 0);
    finish(cx, &scene);
    let said: Vec<String> = scene.2.read_with(cx, |ws, _| ws.notices_list.list.newest_first().map(|notice| notice.words.clone()).collect());
    assert!(said.iter().any(|words| words.contains("Claude Code") && words.contains("failed")), "{said:?}");
}

/// OpenCode on its 1 line with a 2 out, and on its 2 line with a newer 2 out: the first has the card's own way across (`opencode upgrade --major`), the second the ordinary line.
#[cfg(unix)]
const OPENCODE_ONE: Stand = ("opencode", "OpenCode", "1.19.6", "2.4.4");
#[cfg(unix)]
const OPENCODE_TWO: Stand = ("opencode", "OpenCode", "2.3.0", "2.4.4");

/// The line that the new tab was opened with, as its terminal holds it.
#[cfg(unix)]
fn typed_in_the_tab(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    let (_, terminal) = the_tab(cx, scene);
    terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string))
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_newer_major_line_says_what_the_agents_own_line_will_do_and_is_typed_into_a_tab_and_never_run_whatever_the_switch_says(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "major", &[OPENCODE_ONE]);
    // The switch that presses Return for a plain line is ON: the jump removes the old version, so it stays the person's.
    scene.2.update(cx, |ws, _| ws.config.agent_update_return = Some(true));
    assert_eq!(
        row_of(cx, &scene, "OpenCode").0,
        "1.19.6 \u{2192} 2.4.4 \u{b7} `opencode upgrade --major` will upgrade to OpenCode 2 and remove OpenCode 1.",
        "the row names the line and says what it does in the agent's words"
    );
    let tabs = tabs_of(cx, &scene);
    // The list's own button is the Terminal's for this row, and so is a press that asks for the update.
    press_update(cx, &scene, 0);
    cx.run_until_parked();
    assert!(runs_of(cx, &scene).is_empty(), "nothing runs in place for a jump of lines");
    assert_eq!(tabs_of(cx, &scene), tabs + 1, "a tab opened");
    let (pane, _) = the_tab(cx, &scene);
    assert_eq!(typed_in_the_tab(cx, &scene).as_deref(), Some("opencode upgrade --major"), "typed with no Return, though the switch that presses one is on");
    assert_eq!(follows(cx, &scene), [("opencode", pane, Stage::Typed)], "the tab is followed, as any typed line is");
    assert!(ran(&scene.3).is_empty(), "no program of the agent was run by the window");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_page_of_the_agents_types_the_jump_too_and_a_newer_version_of_the_same_line_runs_in_place_as_before(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        let scene = open_agents(cx, "major-page", &[OPENCODE_ONE]);
        let (handle, workspace) = (scene.1, scene.2.clone());
        let tabs = tabs_of(cx, &scene);
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key("opencode", true, window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(tabs_of(cx, &scene), tabs + 1, "the page's Update opens the tab for a jump");
        assert_eq!(typed_in_the_tab(cx, &scene).as_deref(), Some("opencode upgrade --major"));
        assert!(runs_of(cx, &scene).is_empty() && ran(&scene.3).is_empty(), "nothing ran");
    }
    {
        let scene = open_agents(cx, "major-same-line", &[OPENCODE_TWO]);
        assert_eq!(row_of(cx, &scene, "OpenCode"), ("2.3.0 \u{2192} 2.4.4".to_string(), true), "no line across: the row is the ordinary one");
        press_update(cx, &scene, 0);
        finish(cx, &scene);
        assert_eq!(runs_of(cx, &scene), [("opencode", State::Done { now: "2.4.4".into() })]);
        assert_eq!(ran(&scene.3), ["opencode"], "its own line ran, once, in place");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_look_that_comes_later_keeps_the_versions_that_could_not_be_reached_and_offers_a_newer_one(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "stuck-kept", &[CLAUDE]);
    let looked = |newest: &str| Record {
        agents_answered: update_check::now(),
        agents: vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: newest.into() }],
        ..Record::default()
    };
    // The window was told that 2.1.9 could not be reached: the look of a later start finds 2.1.9 again, and says nothing of it; 2.2.0 is a version it did not try.
    scene.2.update(cx, |ws, _| ws.update.record.stick("claude", "2.1.9"));
    scene.2.update(cx, |ws, _| ws.update.learn(looked("2.1.9")));
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.rows.len()), 0, "no row for the version that was tried and left the agent where it was");
    assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "and the window still knows it");
    scene.2.update(cx, |ws, _| ws.update.learn(looked("2.2.0")));
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.rows.len()), 1, "a newer version brings the row back");
}

#[cfg(unix)]
#[gpui_kit::test]
fn two_local_views_share_one_attempt_and_release_it_for_a_manual_retry(cx: &mut TestAppContext) {
    use gpui_kit::AppContext as _;
    let scene = open_agents(cx, "shared-attempt", &[CLAUDE, CODEX]);
    let first = &scene.2;
    let second = scene.1.update(cx, |_, window, cx| {
        let path = first.read(cx).update.path.clone();
        let data = first.read(cx).update.record.clone();
        cx.new(|cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.update.path = path;
            ws.update.dirs = vec![scene.3.join("bin")];
            ws.update.learn(data);
            ws
        })
    }).unwrap();
    second.update(cx, |ws, cx| ws.agent_update_told(cx));
    ends(&scene.3, "claude", "denied");
    press_update(cx, &scene, 0);
    second.update(cx, |ws, cx| {
        assert!(ws.agent_update_elsewhere("claude", cx));
        assert!(!ws.agent_update_elsewhere("codex", cx));
        let line = crate::vendors::by_key("claude").unwrap().spec().update_line.unwrap();
        assert!(!ws.agent_update_in_place("claude", line, Some(CLAUDE.2.into()), cx));
    });
    finish(cx, &scene);
    assert_eq!(ran(&scene.3), ["claude"]);
    second.update(cx, |ws, cx| {
        assert!(!ws.agent_update_elsewhere("claude", cx));
        assert!(ws.agent_update_opens_a_tab("claude"));
        assert!(!ws.agent_update_opens_a_tab("codex"));
    });
    let count = tabs_of(cx, &scene);
    for _ in 0..2 {
        scene.1.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.agent_update_by_key("claude", true, window, cx))).unwrap();
    }
    assert_eq!(tabs_of(cx, &scene), count + 1);
    second.update(cx, |ws, cx| assert!(ws.agent_update_elsewhere("claude", cx)));
}
