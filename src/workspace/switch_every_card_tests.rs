//! The lookup that the press of `Show Thread` makes on an agent's own screen, case by case, for every agent that is asked what it has (his A1137e, «я хочу по всем агентам рабочее»).
//!
//! `switch_lookup_table_tests` walks the case that his picture was, the agent that names the screen's conversation four seconds after it is asked, for the nine agents. A screen has more ways
//! to come back than that one: the agent names the conversation at once, it says it has none, it says nothing until the ceiling, it has no list at all (Gemini CLI answers `initialize`
//! with no `sessionCapabilities`), another screen of the same agent stands in the folder. Each is run here for all nine cards (the cards are read, so a tenth is in every table the day its card
//! has `asked_sessions`), one screen for each, each press let to end before the next. What is read is the session that the Thread is in, whether it says that it began anew, whether the agent
//! is told apart as one that did not say, the line that was typed, and how long the press took: no word of the window is named.

use super::switch_lookup_slow_tests::{FIRST, Ground, WRITTEN_AGO, open, outcome, press};
use super::switch_unwritten_tests::{Scene, goes_back_to, with};
use super::*;
use crate::sessions::Product;
use crate::switch_timeline::{Carried, Why};
use crate::workspace::switch_timeline::{Seen as Looked, record_now};
use crate::testkit::{slack_below, slow_list, stage};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What the row of the start of `pane` says of the earlier messages, as the window would write it when the Thread is ready: read once, for the row is written then.
fn carry_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<(Carried, Why)> {
    with(cx, scene.1, &scene.2, |_, _, _| record_now(pane, Looked { rows: true, ready: true, field: true, ..Looked::default() })).and_then(|record| record.carry())
}

/// Why the Thread of `pane` says that it began anew (`Terminal::why_anew`), as the window reads it to choose the sentence.
fn why_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<Why> {
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&pane].terminal.read(cx).why_anew())
}

/// The agents whose card says that they can be asked for the sessions of a folder.
fn asked_products() -> Vec<Product> {
    Product::all().iter().copied().filter(|product| product.spec().asked_sessions.is_some()).collect()
}

/// The conversation that the stand-in of `product` names.
fn named_by(product: Product) -> String {
    format!("{}-the-screens-own", product.key())
}

/// A ground of `case` for each of `products`, with the program that `make` stages as its stand-in (given the product, the folder of the case and the root of its project) beside it.
fn grounds(case: &str, products: &[Product], make: impl Fn(Product, &Path, &Path) -> PathBuf) -> Vec<(Ground, PathBuf)> {
    products
        .iter()
        .map(|&product| {
            let mut program = PathBuf::new();
            let ground = Ground::new(case, product, |dir, root| {
                program = make(product, dir, root);
                program.clone()
            });
            (ground, program)
        })
        .collect()
}

/// The screens of `made`, the first of each `step` of them, pressed one after the other and let to end before the next: the pane that each press made and how long it took.
fn press_each(cx: &mut TestAppContext, scene: &Scene, count: usize, step: usize) -> Vec<(PaneId, Duration)> {
    (0..count)
        .map(|n| {
            let began = Instant::now();
            let new = press(cx, scene, FIRST + (n * step) as PaneId);
            cx.run_until_parked();
            (new, began.elapsed())
        })
        .collect()
}

/// The window of `made`: a screen for each ground, and two for each when `twins` says so.
fn window_of(cx: &mut TestAppContext, made: &[(Ground, PathBuf)], twins: bool) -> Scene {
    let grounds: Vec<&Ground> = made.iter().flat_map(|(ground, _)| std::iter::repeat_n(ground, if twins { 2 } else { 1 })).collect();
    open(cx, &grounds)
}

/// Gemini CLI as 0.68.0 answered `initialize` (`acp/tests/gemini_real_list.rs`: no `sessionCapabilities` at all), and says nothing to anything else.
fn gemini_with_no_list(dir: &Path) -> PathBuf {
    let init = serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}}});
    stage::executable(
        &dir.join("no-list.sh"),
        format!("#!/bin/sh\nwhile IFS= read -r line; do\n  case \"$line\" in\n    *'\"method\":\"initialize\"'*) printf '%s\\n' '{init}' ;;\n  esac\ndone\n"),
    )
}

#[cfg(unix)]
#[gpui_kit::test]
fn every_asked_agent_that_names_the_conversation_at_once_goes_back_to_it_at_once(cx: &mut TestAppContext) {
    let products = asked_products();
    assert!(products.len() >= 9, "the nine agents that are asked are in the table: {products:?}");
    let made = grounds("named", &products, |product, dir, root| slow_list::answers_late(dir, root, Duration::ZERO, &[(named_by(product).as_str(), WRITTEN_AGO)]));
    let scene = window_of(cx, &made, false);
    let mut wrong: Vec<String> = Vec::new();
    for ((ground, _), (new, took)) in made.iter().zip(press_each(cx, &scene, made.len(), 1)) {
        let (product, want) = (ground.product, named_by(ground.product));
        let ended = outcome(cx, &scene, new);
        if ended.session.as_deref() != Some(want.as_str()) {
            wrong.push(format!("{}: the Thread is in {:?}, not in {want} (begins anew {}, did not say {})", product.name(), ended.session, ended.anew, ended.unanswered));
        } else if ended.anew {
            wrong.push(format!("{}: the Thread found {want} and says that it began anew", product.name()));
        } else if !goes_back_to(&ended.command, &want) {
            wrong.push(format!("{}: the Thread is started with {:?}, which does not go back to {want}", product.name(), ended.command));
        } else if took >= slack_below(Duration::from_secs(5), crate::asked::WITHIN_SWITCH) {
            wrong.push(format!("{}: the agent named it at once and the press took {took:?}", product.name()));
        }
        let row = carry_of(cx, &scene, new);
        if row != Some((Carried::Yes, Why::Found)) {
            wrong.push(format!("{}: the row of the start says {row:?}, and the Thread went back", product.name()));
        }
    }
    assert!(wrong.is_empty(), "these agents did not go back at once to the conversation that they named at once:\n{}", wrong.join("\n"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn every_asked_agent_that_says_it_has_none_begins_the_thread_anew_and_is_not_blamed_for_a_silence(cx: &mut TestAppContext) {
    let products = asked_products();
    let made = grounds("none", &products, |_, dir, root| slow_list::answers_late(dir, root, Duration::ZERO, &[]));
    let scene = window_of(cx, &made, false);
    let mut wrong: Vec<String> = Vec::new();
    for ((ground, _), (new, _)) in made.iter().zip(press_each(cx, &scene, made.len(), 1)) {
        let ended = outcome(cx, &scene, new);
        if ended.session.is_some() || !ended.anew || ended.unanswered || ended.command.contains("--resume") {
            wrong.push(format!("{}: session {:?}, begins anew {}, did not say {}, typed {:?}", ground.product.name(), ended.session, ended.anew, ended.unanswered, ended.command));
        }
        let row = carry_of(cx, &scene, new);
        if row != Some((Carried::No, Why::AgentSaidNone)) {
            wrong.push(format!("{}: the row of the start says {row:?} for an agent that named none", ground.product.name()));
        }
        let said = why_of(cx, &scene, new);
        if said != Some(Why::AgentSaidNone) {
            wrong.push(format!("{}: the Thread says {said:?} of why it begins anew, for an agent that named none", ground.product.name()));
        }
    }
    assert!(wrong.is_empty(), "these agents did not begin a new Thread for an answer that said none:\n{}", wrong.join("\n"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn every_asked_agent_that_says_nothing_is_waited_for_to_the_ceiling_and_is_one_that_did_not_say(cx: &mut TestAppContext) {
    let ceiling = Duration::from_secs(2);
    let _ceiling = ceiling_for_test(ceiling);
    let products = asked_products();
    let made = grounds("silent", &products, |_, dir, _| slow_list::never_answers(dir));
    let scene = window_of(cx, &made, false);
    let mut wrong: Vec<String> = Vec::new();
    for ((ground, _), (new, took)) in made.iter().zip(press_each(cx, &scene, made.len(), 1)) {
        let ended = outcome(cx, &scene, new);
        if ended.session.is_some() || !ended.anew || !ended.unanswered {
            wrong.push(format!("{}: session {:?}, begins anew {}, did not say {}", ground.product.name(), ended.session, ended.anew, ended.unanswered));
        } else if took < ceiling {
            wrong.push(format!("{}: the agent was not given the whole ceiling, the press took {took:?}", ground.product.name()));
        } else if took >= slack_below(Duration::from_secs(30), Duration::from_secs(600)) {
            wrong.push(format!("{}: the wait did not end at the ceiling, it took {took:?}", ground.product.name()));
        }
        let row = carry_of(cx, &scene, new);
        if row != Some((Carried::No, Why::NoAnswerInTime)) {
            wrong.push(format!("{}: the row of the start says {row:?} for an agent that did not say in time", ground.product.name()));
        }
        let said = why_of(cx, &scene, new);
        if said != Some(Why::NoAnswerInTime) {
            wrong.push(format!("{}: the Thread says {said:?} of why it begins anew, for an agent that did not say in time", ground.product.name()));
        }
    }
    assert!(wrong.is_empty(), "these agents were not told apart as ones that did not say:\n{}", wrong.join("\n"));
}

/// Two screens of one agent in one folder: what the agent says it has cannot tell whose conversation is which screen's, so nobody is asked and the Thread begins anew without waiting.
#[cfg(unix)]
#[gpui_kit::test]
fn two_screens_of_each_asked_agent_in_one_folder_ask_nobody_and_the_thread_begins_anew(cx: &mut TestAppContext) {
    let products = asked_products();
    let made = grounds("rival", &products, |product, dir, root| slow_list::answers_late(dir, root, Duration::ZERO, &[(named_by(product).as_str(), WRITTEN_AGO)]));
    let scene = window_of(cx, &made, true);
    let mut wrong: Vec<String> = Vec::new();
    for ((ground, program), (new, _)) in made.iter().zip(press_each(cx, &scene, made.len(), 2)) {
        let ended = outcome(cx, &scene, new);
        let asked = slow_list::was_asked(program);
        if ended.session.is_some() || !ended.anew || ended.unanswered || asked {
            wrong.push(format!("{}: session {:?}, begins anew {}, did not say {}, asked {asked}", ground.product.name(), ended.session, ended.anew, ended.unanswered));
        }
        let row = carry_of(cx, &scene, new);
        if row != Some((Carried::No, Why::Rival)) {
            wrong.push(format!("{}: the row of the start says {row:?} for two screens of one agent in one folder", ground.product.name()));
        }
        let said = why_of(cx, &scene, new);
        if said != Some(Why::Rival) {
            wrong.push(format!("{}: the Thread says {said:?} of why it begins anew, for two screens of one agent in one folder", ground.product.name()));
        }
    }
    assert!(wrong.is_empty(), "these agents were asked, or did not begin a new Thread:\n{}", wrong.join("\n"));
}

/// Gemini CLI never lists its sessions (the lister stops at what its `initialize` says), so the press of its screen cannot be given a conversation: the Thread begins anew at the end of that
/// agent's answer and does not wait for a ceiling, and it is one that answered (it said what it can), not one that did not.
#[cfg(unix)]
#[gpui_kit::test]
fn the_screen_of_an_agent_that_has_no_list_begins_a_new_thread_at_once_and_it_is_not_one_that_did_not_answer(cx: &mut TestAppContext) {
    let ground = Ground::new("nolist", Product::Gemini, |dir, _| gemini_with_no_list(dir));
    let scene = open(cx, &[&ground]);
    let began = Instant::now();
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let took = began.elapsed();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session, None, "an agent with no list names no conversation");
    assert!(ended.anew, "the Thread that found nothing says that it began anew");
    assert!(!ended.unanswered, "the agent answered what it can: it has no list, which is not a silence");
    assert!(!ended.command.contains("--resume"), "and it is not started to go back to anything: {}", ended.command);
    assert!(took < slack_below(Duration::from_secs(8), crate::asked::WITHIN_SWITCH), "an agent that says at once that it has no list is not waited for to the ceiling: {took:?}");
    assert_eq!(carry_of(cx, &scene, new), Some((Carried::No, Why::AgentSaidNone)), "its row says that the agent named none, which is what it did");
    assert_eq!(why_of(cx, &scene, new), Some(Why::AgentSaidNone), "and the Thread says the same reason in its own words");
}
