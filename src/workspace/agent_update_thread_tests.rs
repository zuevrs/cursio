//! `/upgrade` in a Thread, at the window's end (`agent_update_from_thread`, `agent_update_ran`): the Thread asks for the update of its agent's card and the window runs the line that the Agents page's `Update` runs,
//! in place, and says in the Thread how it began and how it came out, once each. Stand-in programs stand for the agents (`agent_update_in_place_tests`): nothing real is updated, and no model is asked.

use super::agent_update_in_place_tests::{CLAUDE, ends, finish, open_agents, ran, runs_of, tabs_of};
use super::agent_update_window_tests::Scene;
use super::*;
use crate::agent_update_run::State;
use crate::chat::{Event, Item};
use crate::chat_ui::ChatEvent;
use gpui_kit::TestAppContext;

/// The pane `pane` of the scene shows a Thread of `who`, as it does once its program has begun a conversation.
pub(super) fn a_thread(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, who: &str) {
    let terminal = scene.2.read_with(cx, |ws, _| ws.panes[&pane].terminal.clone());
    let events = vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("upgrade-test-{pane}")) },
    ];
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The Thread of `pane` asks the window for the update of the card with this key, as `/upgrade` does, and nothing is waited for: a line that goes off the window's thread is seen going.
fn ask_and_look(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, key: &'static str) {
    let chat = scene.2.read_with(cx, |ws, _| ws.panes[&pane].chat.clone().expect("the pane shows a Thread"));
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::UpdateAgent(key))));
}

/// As `ask_and_look`, and the window is let to settle what the ask began (the test platform waits for the line itself here).
fn ask(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, key: &'static str) {
    ask_and_look(cx, scene, pane, key);
    cx.run_until_parked();
}

/// The line of a stand-in that was set to end `slow` is let go: it ends as a line does that has run its course.
fn let_it_end(scene: &Scene) {
    std::fs::write(scene.3.join("claude.go"), "").expect("the stand-in's folder is writable");
}

/// The plain notes that the Thread of `pane` holds, in order.
pub(super) fn notes(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Vec<String> {
    scene.2.read_with(cx, |ws, cx| {
        let log = ws.panes[&pane].terminal.read(cx).chat().expect("a conversation");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, bad: false } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The line that the Thread says for an update of `name` that stands as `state`: the agent's name and the words of the state that the Agents page's row has for it.
fn said(name: &str, state: &State) -> String {
    let mut result = state.sentence().expect("a state that has words");
    if matches!(state, State::Done { .. }) {
        result.push(' ');
        result.push_str(tr!("Open sessions keep the old version until they restart."));
    }
    tr_f!("{agent}: {said}", agent = name, said = result)
}

#[gpui_kit::test]
fn upgrade_runs_the_cards_line_in_place_and_the_thread_says_that_it_began_and_how_it_came_out_once_each(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-ok", &[CLAUDE]);
    // The stand-in's line waits for a file before it ends, so that the run is seen going whatever the speed of the machine.
    ends(&scene.3, "claude", "slow");
    a_thread(cx, &scene, 1, "Claude Code");
    let tabs = tabs_of(cx, &scene);
    let before = notes(cx, &scene, 1);
    ask_and_look(cx, &scene, 1, "claude");
    assert_eq!(runs_of(cx, &scene), [("claude", State::Running)], "the update runs where it was asked, as the page's Update runs it");
    assert_eq!(notes(cx, &scene, 1)[before.len()..], [said("Claude Code", &State::Running)], "and the Thread says that it began");
    let_it_end(&scene);
    finish(cx, &scene);
    let runs = runs_of(cx, &scene);
    let [("claude", came)] = &runs[..] else { panic!("one run that came to an end: {runs:?}") };
    assert!(matches!(came, State::Done { .. }), "{came:?}");
    assert_eq!(ran(&scene.3), ["claude"], "the card's own line ran, once");
    assert_eq!(notes(cx, &scene, 1)[before.len()..], [said("Claude Code", &State::Running), said("Claude Code", came)], "and how it came out, once");
    assert_eq!(tabs_of(cx, &scene), tabs, "no tab opened for it");
}

#[gpui_kit::test]
fn a_second_upgrade_while_one_goes_begins_no_second_run_and_the_result_is_said_once(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-twice", &[CLAUDE]);
    ends(&scene.3, "claude", "slow");
    a_thread(cx, &scene, 1, "Claude Code");
    let before = notes(cx, &scene, 1).len();
    ask_and_look(cx, &scene, 1, "claude");
    ask_and_look(cx, &scene, 1, "claude");
    let_it_end(&scene);
    finish(cx, &scene);
    assert_eq!(ran(&scene.3), ["claude"], "one line ran for both asks");
    let runs = runs_of(cx, &scene);
    let [("claude", came)] = &runs[..] else { panic!("{runs:?}") };
    let result = said("Claude Code", came);
    let notes = notes(cx, &scene, 1);
    assert_eq!(notes[before..].iter().filter(|note| **note == result).count(), 1, "how it came out is said once: {notes:?}");
    assert_eq!(notes.last(), Some(&result), "and it is the last thing said");
}

#[gpui_kit::test]
fn a_line_that_fails_is_said_in_the_thread_as_the_row_of_the_page_says_it(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-fail", &[CLAUDE]);
    ends(&scene.3, "claude", "fail");
    a_thread(cx, &scene, 1, "Claude Code");
    ask(cx, &scene, 1, "claude");
    finish(cx, &scene);
    let runs = runs_of(cx, &scene);
    let [("claude", came)] = &runs[..] else { panic!("{runs:?}") };
    assert!(matches!(came, State::Failed { .. }), "{came:?}");
    assert_eq!(notes(cx, &scene, 1).last(), Some(&said("Claude Code", came)), "the same words, in one line");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.record.agents[0].installed.clone()), "2.1.2", "nothing was learnt of a version");
}

#[gpui_kit::test]
fn an_update_that_needs_the_person_says_so_and_the_next_upgrade_types_its_line_into_a_tab(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-password", &[CLAUDE]);
    ends(&scene.3, "claude", "password");
    a_thread(cx, &scene, 1, "Claude Code");
    ask(cx, &scene, 1, "claude");
    finish(cx, &scene);
    let runs = runs_of(cx, &scene);
    let [("claude", came)] = &runs[..] else { panic!("{runs:?}") };
    assert!(came.needs_the_person(), "{came:?}");
    assert_eq!(notes(cx, &scene, 1).last(), Some(&said("Claude Code", came)));
    // The page's own way for a run that needs the person is a tab with the line typed into it: the same button, the same way.
    let (tabs, said_before) = (tabs_of(cx, &scene), notes(cx, &scene, 1).len());
    ask(cx, &scene, 1, "claude");
    assert_eq!(tabs_of(cx, &scene), tabs + 1, "the line is typed into a tab of its own, for the person to run");
    assert_eq!(ran(&scene.3), ["claude"], "and nothing more is run for it here");
    let notes = notes(cx, &scene, 1);
    assert_eq!(notes.len(), said_before + 1, "and the Thread says one line of it: {notes:?}");
    assert!(notes.last().is_some_and(|note| note.contains("Claude Code")), "{notes:?}");
}

#[gpui_kit::test]
fn a_thread_on_another_computer_runs_nothing_here_and_is_told_to_update_it_there(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-far", &[CLAUDE]);
    scene.2.update(cx, |ws, _| ws.machine = Some("Studio".to_string()));
    a_thread(cx, &scene, 1, "Claude Code");
    let (tabs, before) = (tabs_of(cx, &scene), notes(cx, &scene, 1).len());
    ask(cx, &scene, 1, "claude");
    finish(cx, &scene);
    assert!(runs_of(cx, &scene).is_empty(), "no update is begun on this Mac for an agent that lives elsewhere");
    assert!(ran(&scene.3).is_empty(), "and no line is run");
    assert_eq!(tabs_of(cx, &scene), tabs, "nor typed into a tab");
    let notes = notes(cx, &scene, 1);
    assert_eq!(notes.len(), before + 1, "one line says where to do it: {notes:?}");
    assert!(notes.last().is_some_and(|note| note.contains("Claude Code")), "{notes:?}");
}

#[gpui_kit::test]
fn a_key_that_is_no_card_asks_nothing_and_says_nothing(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-nokey", &[CLAUDE]);
    a_thread(cx, &scene, 1, "Claude Code");
    let before = notes(cx, &scene, 1);
    ask(cx, &scene, 1, "no-such-agent");
    assert!(runs_of(cx, &scene).is_empty());
    assert_eq!(notes(cx, &scene, 1), before);
}

#[gpui_kit::test]
fn switching_assistants_during_upgrade_does_not_send_the_end_to_the_new_thread(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "thread-switched", &[CLAUDE]);
    ends(&scene.3, "claude", "slow");
    a_thread(cx, &scene, 1, "Claude Code");
    ask_and_look(cx, &scene, 1, "claude");
    a_thread(cx, &scene, 1, "Codex");
    let before = notes(cx, &scene, 1);
    let_it_end(&scene);
    finish(cx, &scene);
    assert!(matches!(runs_of(cx, &scene).as_slice(), [("claude", State::Done { .. })]));
    assert_eq!(notes(cx, &scene, 1), before);
}
