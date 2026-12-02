//! The line that nobody ran says so once (b916), and the Agents page of Settings is told what every follow says, in the list's own words (b918), in a
//! window of GPUI's test platform. The scene is `agent_update_window_tests`': one row of a newer Claude Code, a tab whose shell is a stand-in, a
//! stand-in agent that says the version a file of the test holds, and the ten minutes moved by hand. Nothing here waits and no real agent runs.

#[cfg(unix)]
use super::agent_update_window_tests::open;
#[cfg(unix)]
use super::agent_update_window_tests::{follows, in_front, pass, press, row, settled, stage_of, the_tab};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::update_check::follow::Said;
#[cfg(unix)]
use crate::update_check::follow::{Ending, Stage};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::cell::RefCell;
#[cfg(unix)]
use std::rc::Rc;
#[cfg(unix)]
use std::time::Duration;

/// What the window tells its shell of the updates it follows, each telling as the Agents page gets it.
#[cfg(unix)]
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Vec<Said>>>> {
    let told: Rc<RefCell<Vec<Vec<Said>>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::AgentUpdates(said) = event {
                log.borrow_mut().push(said.clone());
            }
        })
        .detach();
    });
    told
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_nobody_ran_in_ten_minutes_says_so_once_in_the_list_and_on_the_agents_page(cx: &mut TestAppContext) {
    let scene = open(cx, "not-run");
    let told = listen(cx, &scene.2);
    press(cx, &scene, 0);
    pass(cx, crate::update_check::follow::BOUND - Duration::from_secs(1));
    assert_eq!(stage_of(cx, &scene), Stage::Typed, "a second short of ten minutes the line still waits for Return");
    assert_eq!(told.borrow().last().map(Vec::len), Some(0), "and the page is told nothing to say of it");
    pass(cx, Duration::from_secs(2));
    assert_eq!(stage_of(cx, &scene), Stage::Over(Ending::NotRun));
    assert_eq!(row(cx, &scene), ("The update line was not run".to_string(), true), "the list says it, and may be pressed again");
    let said = Said { key: "claude", words: "The update line was not run".to_string(), button: true, terminal: false };
    assert_eq!(told.borrow().last(), Some(&vec![said.clone()]), "the Agents page is told the same words and the same button");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.agent_update_said()), [said]);
    // Once: the list is opened (the row is seen) and shut, and the row says what it always did.
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert_eq!(row(cx, &scene).0, "The update line was not run", "the list shows it");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_update_list(window, cx))).unwrap();
    assert!(follows(cx, &scene).is_empty(), "what was seen is let go");
    assert_eq!(row(cx, &scene), ("2.1.2 \u{2192} 2.1.9".to_string(), true), "and the row says what it always did");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_agents_page_is_told_what_the_list_says_at_every_stage_of_an_update(cx: &mut TestAppContext) {
    let scene = open(cx, "page-and-list");
    let told = listen(cx, &scene.2);
    let both = |cx: &mut TestAppContext, scene: &super::agent_update_window_tests::Scene| {
        scene.2.read_with(cx, |ws, _| (ws.agent_update_sentence("claude"), ws.agent_update_button("claude"), ws.agent_update_said()))
    };
    press(cx, &scene, 0);
    // The line waits for Return: the list says what it always did and so does the page.
    assert_eq!(both(cx, &scene), (None, true, Vec::new()));
    // A program of the tab runs: both say it, and neither has its button.
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    let running = Said { key: "claude", words: "Updating\u{2026}".to_string(), button: false, terminal: false };
    assert_eq!(both(cx, &scene), (Some(running.words.clone()), false, vec![running.clone()]));
    assert_eq!(told.borrow().last(), Some(&vec![running]));
    // It ends and the version has moved on: the words are the list's `Now on 2.1.9`, and the page holds the same ones.
    std::fs::write(scene.3.join("version"), "2.1.9 (Claude Code)\n").unwrap();
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::Took { now: "2.1.9".into() }));
    let took = Said { key: "claude", words: "Now on 2.1.9".to_string(), button: false, terminal: false };
    assert_eq!(both(cx, &scene), (Some(took.words.clone()), false, vec![took.clone()]));
    assert_eq!(told.borrow().last(), Some(&vec![took]), "the page was told when the reading ended");
}
