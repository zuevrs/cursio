//! The run that an agent keeps with `cursio workflow` (b2778), in the card over the field of its Thread: the chip `Agents` stays where the agent started no helper, the row of the run is the first
//! thing in the list with its phases under it, `Continue` is for a run that a restart cut and `Stop` for one that is not over, and a press does what it says (`Stop` is a word to the window, `Continue`
//! is the person's own message to the agent). No agent runs and no server: the window is told the bar by hand, as the workspace tells it at every drawing (what the session keeps and tells is its own tests').

use super::composer_and_bar::frames_of;
use super::edit_and_revert::click_named;
use super::*;
use crate::chat_ui::foot_row::Dot;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use crate::wire::{WorkflowCall, WorkflowPhase, WorkflowRun};
use crate::workflow_run::{State, Step};
use std::cell::RefCell;
use std::rc::Rc;

const AGENTS: &str = "chat-foot-chip-agents";

/// A run of an agent in the pane 1, named `Release`, with its phases at these steps and one helper that it started in the second.
fn run(id: u64, state: State, steps: &[Step]) -> WorkflowRun {
    let names = ["Plan", "Build", "Ship"];
    WorkflowRun {
        id,
        title: "Release".into(),
        state,
        pane: Some(1),
        phases: steps.iter().enumerate().map(|(at, step)| WorkflowPhase { title: names[at].into(), step: *step }).collect(),
        calls: vec![WorkflowCall { pane: None, name: "builder".into(), agent: None, phase: Some(1), how: None, said: None }],
        began: 10,
        ended: None,
        said: None,
    }
}

const STEPS: [Step; 3] = [Step::Done, Step::Running, Step::Waiting];

fn working(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Working, said: Some("Writing the settings page".into()), offers: None, how: None, mark: None, held: None }
}

/// The window is told this bar, as the workspace tells it at every drawing.
fn tell(view: &Entity<ChatView>, bar: Bar, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

fn names_of(boxes: &super::edit_and_revert::Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-family")).collect()
}

#[gpui_kit::test]
fn the_run_of_an_agent_that_started_no_helper_has_its_chip_and_its_row_with_the_phases_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Running, &STEPS)]), cx);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        for name in ["chat-family-card", "chat-family-list", "chat-family-run-2", "chat-family-run-word-2", "chat-family-run-says-2", "chat-family-run-phases-2", "chat-family-run-stop-2"] {
            assert!(boxes.contains_key(name), "{name} is drawn: {:?}", names_of(&boxes));
        }
        assert!(!boxes.contains_key("chat-family-run-continue-2"), "a run that works has nothing to continue: {:?}", names_of(&boxes));
        assert!(!names_of(&boxes).iter().any(|name| name.starts_with("chat-family-row-")), "no helper row: {:?}", names_of(&boxes));
        // The phases stand under the row of the run, inside the list.
        let (list, block, word, phases) = (boxes["chat-family-list"], boxes["chat-family-run-2"], boxes["chat-family-run-word-2"], boxes["chat-family-run-phases-2"]);
        assert!(phases.1 > word.1 + word.3 - 0.5, "the phases are under the line of the run: {phases:?} and {word:?}");
        assert!(block.1 >= list.1 - 0.5 && block.1 + block.3 <= list.1 + list.3 + 0.5, "the run is in the list: {block:?} in {list:?}");
        // The chip is there with the dot of work, though no helper was started, and what a script reads of the card says the run.
        let (_, dot) = view.read(cx).agents_chip(cx).expect("the chip is planned for a run that works");
        assert_eq!(dot, Some(Dot::Working));
        let said = view.read(cx).family_describe(cx);
        assert!(said.contains(&"family bar run: 2 | Release | running | phases: Plan done, Build running, Ship waiting | helpers: 1".to_string()), "{said:?}");
        assert!(said.contains(&"family bar list: open".to_string()), "{said:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_run_that_a_restart_cut_offers_continue_and_the_dot_of_the_chip_waits_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Interrupted, &STEPS)]), cx);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        for name in ["chat-family-run-continue-2", "chat-family-run-stop-2"] {
            assert!(boxes.contains_key(name), "{name} is drawn for a run that is cut: {:?}", names_of(&boxes));
        }
        assert_eq!(view.read(cx).agents_chip(cx).map(|(_, dot)| dot), Some(Some(Dot::Waiting)), "a run that waits to be taken up is a dot that waits");

        // The agent took it up: the run works, and the word that offered the way is gone from the card at once, not left where it was.
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Running, &STEPS)]), cx);
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-family-run-continue-2"), "Continue is gone with the cut: {:?}", names_of(&boxes));
        assert!(boxes.contains_key("chat-family-run-stop-2"));
        assert_eq!(view.read(cx).agents_chip(cx).map(|(_, dot)| dot), Some(Some(Dot::Working)));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_run_that_is_over_brings_no_card_of_its_own_and_is_shown_in_the_card_that_the_helpers_bring(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        // Alone, a run that is done is no chip and no card.
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Done, &[Step::Done, Step::Done, Step::Done])]), cx);
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key(AGENTS), "no chip: {:?}", boxes.keys().filter(|name| name.starts_with("chat-foot")).collect::<Vec<_>>());
        assert!(view.read(cx).family_describe(cx).is_empty());
        assert_eq!(view.read(cx).agents_chip(cx), None);

        // With a helper in the card, the run that ended is in it, with no button: there is nothing left to stop or to continue.
        tell(&view, Bar::new(vec![working(4, "builder")], None).with_runs(vec![run(2, State::Done, &[Step::Done, Step::Done, Step::Done])]), cx);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        assert!(boxes.contains_key("chat-family-run-2") && boxes.contains_key("chat-family-row-4"), "{:?}", names_of(&boxes));
        assert!(!boxes.contains_key("chat-family-run-stop-2") && !boxes.contains_key("chat-family-run-continue-2"), "{:?}", names_of(&boxes));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_run_comes_before_the_helpers_it_started_and_the_head_counts_the_helpers(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let bar = Bar::new(vec![working(4, "builder"), working(5, "tester")], None).with_runs(vec![run(2, State::Running, &STEPS)]);
    let head = bar.head();
    assert_eq!(head, Bar::new(vec![working(4, "builder"), working(5, "tester")], None).head(), "a run changes nothing of how the helpers are counted");
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, bar, cx);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let (run, first) = (boxes["chat-family-run-2"], boxes["chat-family-row-4"]);
        assert!(run.1 + run.3 <= first.1 + 0.5, "the run stands over the helpers: {run:?} over {first:?}");
        let said = view.read(cx).family_describe(cx);
        assert_eq!(said[0], format!("family bar: {head}"), "{said:?}");
        assert_eq!(view.read(cx).agents_chip(cx).map(|(_, dot)| dot), Some(Some(Dot::Working)));
    })
    .unwrap();
}

#[gpui_kit::test]
fn stop_on_the_row_of_a_run_asks_the_window_to_say_so_in_its_record_and_continue_tells_the_agent_to_take_it_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let stopped: Rc<RefCell<Vec<u64>>> = Rc::default();
    let log = stopped.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::WorkflowStop(id) = event {
                log.borrow_mut().push(*id);
            }
        })
        .detach()
    });
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Interrupted, &STEPS)]), cx);
        let _ = frames_with_card(window, cx, &view, AGENTS);
        click_named(window, cx, "chat-family-run-continue-2");
    })
    .unwrap();
    // What a press says to the window is heard when the turn of the window ends.
    let said: Vec<String> = said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 1, "one message to the agent: {said:?}");
    assert!(said[0].contains("cursio workflow resume 2") && said[0].contains("Release"), "it names the run and the way to take it up: {said:?}");
    assert!(stopped.borrow().is_empty(), "Continue stops nothing");

    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        click_named(window, cx, "chat-family-run-stop-2");
    })
    .unwrap();
    assert_eq!(*stopped.borrow(), [2], "Stop is the window's to carry out, for the run it names");
    assert_eq!(said_so().len(), 1, "and tells the agent nothing");
}

#[gpui_kit::test]
fn continue_tells_nobody_when_the_run_is_not_cut_any_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Interrupted, &STEPS)]), cx);
        let _ = frames_with_card(window, cx, &view, AGENTS);
        // The agent took the run up between the frame and the press: the window's list says so by the time the press is heard.
        tell(&view, Bar::new(Vec::new(), None).with_runs(vec![run(2, State::Running, &STEPS)]), cx);
        view.update(cx, |view, cx| view.workflow_continue(2, cx));
    })
    .unwrap();
    assert!(said_so().is_empty(), "nothing is told for a run that is not cut: {:?}", said_so());
}
