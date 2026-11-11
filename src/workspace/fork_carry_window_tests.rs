//! A fork of one answer (`Fork from here`) is the Thread going on in another tab (`fix180_thread_quality` t1, b703): it is called as the parent is,
//! the options that the person had chosen in the parent are asked for in the fork when its agent is up, and its brief waits for the person's first
//! words where the last turn ended well. The pure rule of which option is asked for is in `fork_carry`; here is the window.
//!
//! Nothing here starts an agent: the catalogue is the test's own (`sh` is a program that is here), each Thread is told what a session would tell it,
//! and what the window would have asked of the agent is read from `fork_carry::asked_in_test`.

use super::door_tests::{quiet_workspace, tab_of};
use super::fork_carry::asked_in_test;
use super::limit_continue_window_tests::{Scene, no_accounts, own, settle};
use super::popover_kit::window;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat::{Choose, Event, How, Item, Setting};
use crate::config::AcpAgentConfig;
use gpui_kit::TestAppContext;

/// The pane that shows the parent.
const PANE: PaneId = 94;

fn choice(value: &str) -> Choose {
    Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }
}

/// An option of the agent with the values that it takes, and the one it is at.
fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(|value| choice(value)).collect(), note: String::new() }
}

/// What the person had chosen in the parent: the second model, at the lowest effort.
fn chosen() -> Vec<Setting> {
    vec![option("effort", "thought_level", "low", &["low", "medium", "high"]), option("model", "model", "sol", &["sol", "ultra"])]
}

/// What a session that was made new has: the agent's own defaults.
fn defaults() -> Vec<Setting> {
    vec![option("effort", "thought_level", "high", &["low", "medium", "high"]), option("model", "model", "ultra", &["sol", "ultra"])]
}

/// A window with one tab whose pane is a Thread of Claude Code in the project folder of a made home: the person asked, the agent answered and the turn ended
/// well, the agent named the session `title` (an OSC 2) and the Thread has the options `chosen` says. The agent cannot fork, so `Fork from here` seeds a new tab.
fn after_a_turn(cx: &mut TestAppContext, name: &str, title: &str, forkable: bool) -> Scene {
    after_a_turn_with(cx, name, title, forkable, chosen())
}

/// The same, with the options that the Thread has as the test says.
fn after_a_turn_with(cx: &mut TestAppContext, name: &str, title: &str, forkable: bool, options: Vec<Setting>) -> Scene {
    let home = TestHome::new(name);
    let project = home.project();
    let entries: Vec<AcpAgentConfig> = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE)].iter().map(|(agent, command)| own(agent, command)).collect();
    let folder = project.clone();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = entries;
        // What the Mac the test runs on remembers of its own projects is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    let said = [
        Event::Reset,
        Event::Settings { items: options },
        Event::Forkable { can: forkable },
        Event::Hello { who: "Claude Code".into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some(format!("{name}-claude")) },
        Event::User { text: "17 times 23".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "391".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&said, cx);
            terminal.title_is(title, cx);
        });
    });
    settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).panes[&PANE].shows_chat()), "the pane shows a Thread");
    Scene { _guard: guard, handle, ws, _home: home }
}

/// The press on `Fork from here` under the answer: the index is the answer's own. The pane of the new tab.
fn fork_the_answer(cx: &mut TestAppContext, scene: &Scene) -> PaneId {
    let answer = cx.update(|cx| {
        let log = scene.ws.read(cx).panes[&PANE].terminal.read(cx).chat().expect("a Thread").items.iter().position(|item| matches!(item, Item::Said(_)));
        log.expect("the answer is a row")
    });
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.fork_pane_from(PANE, answer, window, cx))).unwrap();
    settle(cx, scene.handle);
    let fork = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        ws.tabs[ws.active].focused
    });
    assert_ne!(fork, PANE, "the fork is a pane of its own, in a new tab");
    fork
}

fn hear(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    settle(cx, scene.handle);
}

/// What a program that starts says: that the conversation begins (a Thread hears nothing of a program before this: it asks it to say all again, and the
/// words are let go of), its options, and that it is ready with this session.
fn comes_up(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, settings: Vec<Setting>, session: &str) {
    let cwd = scene._home.project().to_string_lossy().into_owned();
    let said = [Event::Reset, Event::Settings { items: settings }, Event::Hello { who: "Claude Code".into(), cwd, ready: true, session: Some(session.into()) }];
    hear(cx, scene, pane, &said);
}

/// What the Thread of a pane has of the program that runs in it, for the message of a test that fails: ready, over, the options it has and its rows.
fn log_state(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> String {
    cx.update(|cx| match scene.ws.read(cx).panes[&pane].terminal.read(cx).chat() {
        Some(log) => {
            let options: Vec<String> = log.settings.iter().map(|setting| format!("{}={}", setting.id, setting.current)).collect();
            format!("ready {}, over {}, rows {}, options {options:?}", log.ready, log.over, log.items.len())
        }
        None => "no Thread".to_string(),
    })
}

fn title_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).title_now().map(str::to_string))
}

/// What waits in the fork's Thread to go in front of the person's first words, and whether the brief was said to the agent at once.
fn pointer_state(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> (Option<String>, bool) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.read(cx);
        (terminal.pending_pointer().map(str::to_string), terminal.pointer_waits)
    })
}

#[gpui_kit::test]
fn a_fork_of_one_answer_is_called_as_its_parent_is_and_is_asked_for_the_options_the_person_chose(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-carry-seeded");
    let scene = after_a_turn(cx, "fork-carry-seeded", "OAK-77 Codex handoff", false);
    asked_in_test();
    let fork = fork_the_answer(cx, &scene);
    // The head says what the parent's says before the agent of the fork is up, and what the agent names its session after is not the Thread's name:
    // the first words of the brief, and its own wording of them.
    assert_eq!(title_of(cx, &scene, fork).as_deref(), Some("OAK-77 Codex handoff"), "the fork is called as the parent is");
    comes_up(cx, &scene, fork, defaults(), "fork-carry-seeded-fork");
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&fork].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.title_is("You are continuing work that was started in Claude Code, i", cx));
    });
    settle(cx, scene.handle);
    assert_eq!(title_of(cx, &scene, fork).as_deref(), Some("OAK-77 Codex handoff"), "the brief's first words are not the name of the Thread");
    for _ in 0..3 {
        settle(cx, scene.handle);
    }
    let fork_tab = cx.update(|cx| scene.ws.read(cx).tabs[scene.ws.read(cx).active].name.clone());
    assert_eq!(fork_tab.as_deref(), Some("thread (fork)"), "the tab says that it is a fork: the name of the parent's tab and the word");
    let state = log_state(cx, &scene, fork);
    assert_eq!(
        asked_in_test(),
        [(fork, "model".to_string(), "sol".to_string()), (fork, "effort".to_string(), "low".to_string())],
        "the fork is asked for what the parent had chosen, the model first, and for nothing else ({state})"
    );
}

#[gpui_kit::test]
fn a_fork_that_has_the_options_of_its_parent_is_asked_for_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-carry-same");
    let scene = after_a_turn(cx, "fork-carry-same", "Arithmetic", false);
    asked_in_test();
    let fork = fork_the_answer(cx, &scene);
    comes_up(cx, &scene, fork, chosen(), "fork-carry-same-fork");
    for _ in 0..3 {
        settle(cx, scene.handle);
    }
    assert_eq!(asked_in_test(), [], "the fork has them already");
}

#[gpui_kit::test]
fn the_brief_of_a_fork_waits_for_the_first_words_where_the_last_turn_ended_well_and_the_key_brings_the_old_way_back(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-carry-quiet");
    let scene = after_a_turn(cx, "fork-carry-quiet", "Arithmetic", false);
    let fork = fork_the_answer(cx, &scene);
    let (waits, said_at_once) = pointer_state(cx, &scene, fork);
    assert!(waits.as_deref().is_some_and(|prelude| crate::handoff::pointer_of_prelude(prelude).is_some()), "the brief waits: {waits:?}");
    assert!(!said_at_once, "and was not said to the agent");
    let shown: Vec<String> = cx.update(|cx| {
        let log = scene.ws.read(cx).panes[&fork].terminal.read(cx).chat().expect("a Thread");
        log.items
            .iter()
            .map(|item| match item {
                Item::User { text, .. } if crate::handoff::carried_from(text).is_some() => "card".to_string(),
                Item::User { text, .. } => format!("asked: {text}"),
                Item::Said(text) => format!("said: {text}"),
                Item::Footer { .. } => "end".to_string(),
                other => format!("{other:?}"),
            })
            .collect()
    });
    assert_eq!(shown, ["asked: 17 times 23", "said: 391", "end", "card"], "the old rows, and the card of the brief under them");
}

#[gpui_kit::test]
fn the_old_way_of_the_brief_of_a_fork_comes_back_with_the_key(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-carry-key");
    let scene = after_a_turn(cx, "fork-carry-key", "Arithmetic", false);
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.handoff_starts_at_once = true));
    let fork = fork_the_answer(cx, &scene);
    assert_eq!(pointer_state(cx, &scene, fork).0, None, "nothing waits: the brief is said when the agent is up");
}

#[gpui_kit::test]
fn the_fork_that_the_agent_makes_of_the_whole_session_is_called_and_set_as_its_parent_is(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-carry-native");
    let scene = after_a_turn(cx, "fork-carry-native", "OAK-77 Codex handoff", true);
    asked_in_test();
    let fork = fork_the_answer(cx, &scene);
    assert_eq!(title_of(cx, &scene, fork).as_deref(), Some("OAK-77 Codex handoff"), "the fork is called as the parent is");
    // Nothing was put in this Thread by the window: its program says that it starts, as every program of a Thread does first.
    comes_up(cx, &scene, fork, defaults(), "fork-carry-native-fork");
    for _ in 0..3 {
        settle(cx, scene.handle);
    }
    assert_eq!(
        asked_in_test(),
        [(fork, "model".to_string(), "sol".to_string()), (fork, "effort".to_string(), "low".to_string())],
        "the agent's own fork is asked for them too: what it keeps of a session is its own"
    );
}

/// What the person picks in the chip of a fork is theirs. The window carries the parent's options into the fork for a few seconds after it is up, and a value of the fork
/// that is not the parent's looked like a lag to be mended: the pick went out, and a moment later the parent's value was asked over it, so the chip said the old mode
/// (a random walk that picked a mode in the first seconds of a Thread found it). The options that the person did not touch are carried as before.
#[gpui_kit::test]
fn what_the_person_picks_in_a_fork_is_not_asked_back_to_the_parents_value_and_the_other_options_are_still_carried(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-carry-hand");
    let _link = crate::terminal::pretend_link_up();
    let mode = |current: &str| option("mode", "mode", current, &["default", "plan"]);
    let scene = after_a_turn_with(cx, "fork-carry-hand", "Arithmetic", false, [chosen(), vec![mode("default")]].concat());
    asked_in_test();
    let fork = fork_the_answer(cx, &scene);
    // The fork is up with what a new session has, and its mode is the parent's already. No look at it has come yet: the person is quicker than the first one.
    let project = scene._home.project().to_string_lossy().into_owned();
    let up = [
        Event::Reset,
        Event::Settings { items: [defaults(), vec![mode("default")]].concat() },
        Event::Hello { who: "Claude Code".into(), cwd: project, ready: true, session: Some("fork-carry-hand-fork".into()) },
    ];
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&fork].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&up, cx));
    });
    // The pick is made as a hand makes it, in the chip of the model: its menu, the row of the mode, the value.
    for name in ["chat-setting-model", "chat-model-row-mode", "chat-setting-mode-plan"] {
        super::popover_kit::click(cx, scene.handle, "chat-", name);
    }
    // The agent takes it, and says its options as they are now.
    hear(cx, &scene, fork, &[Event::Settings { items: [defaults(), vec![mode("plan")]].concat() }]);
    for _ in 0..3 {
        settle(cx, scene.handle);
    }
    let by_hand = cx.update(|cx| scene.ws.read(cx).panes[&fork].terminal.read(cx).picks_by_hand().to_vec());
    assert_eq!(by_hand, ["mode".to_string()], "the press went to the agent as the person's own ({})", log_state(cx, &scene, fork));
    assert_eq!(
        asked_in_test(),
        [(fork, "model".to_string(), "sol".to_string()), (fork, "effort".to_string(), "low".to_string())],
        "the options the person left are carried, and their mode is not asked back to the parent's ({})",
        log_state(cx, &scene, fork)
    );
}
