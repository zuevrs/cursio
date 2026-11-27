//! The table over the agents that are asked for their sessions, started from the SCREEN (his A1135b).
//!
//! The earlier table of the switch (`switch_back_every_agent_tests.rs`) starts from a Thread and goes to the screen and back, so it never meets the lookup that
//! a screen with no named conversation needs: the agent is asked which conversation the screen was in, and the Thread waits for the answer
//! (`Workspace::lookup_switched_session`). Here every agent whose card says that it can be asked (`VendorSpec::asked_sessions`, read from the cards, so a tenth is
//! in the table the day its card has the fact) has a screen in a folder of its own with a line sent into it twenty seconds ago, and a stand-in that says its
//! conversation four seconds after it is asked: the press of Show Thread must end in a Thread that goes back to that conversation. The agents that did not are named.

use super::switch_lookup_slow_tests::{FIRST, Ground, WRITTEN_AGO, open, outcome, press};
use super::switch_unwritten_tests::{goes_back_to, with};
use super::*;
use crate::sessions::Product;
use crate::testkit::slow_list;
use gpui_kit::TestAppContext;
use std::path::PathBuf;

/// The agents whose card says that they can be asked for the sessions of a folder.
fn asked_products() -> Vec<Product> {
    Product::all().iter().copied().filter(|product| product.spec().asked_sessions.is_some()).collect()
}

/// The conversation that the stand-in of `product` names.
fn named_by(product: Product) -> String {
    format!("{}-the-screens-own", product.key())
}

#[cfg(unix)]
#[gpui_kit::test]
fn every_agent_that_is_asked_for_its_sessions_goes_back_from_its_own_screen_to_the_conversation_it_names_after_four_seconds(cx: &mut TestAppContext) {
    let products = asked_products();
    assert!(products.len() >= 9, "the nine agents that are asked (Antigravity, Cursor Agent, Devin, Droid, dsh, Gemini CLI, Hermes, Grok, OpenCode) are in the table: {products:?}");
    let grounds: Vec<Ground> = products
        .iter()
        .map(|&product| Ground::new("table", product, |dir, root| slow_list::answers_late(dir, root, Duration::from_secs(4), &[(named_by(product).as_str(), WRITTEN_AGO)])))
        .collect();
    let scene = open(cx, &grounds.iter().collect::<Vec<_>>());
    let mut wrong: Vec<String> = Vec::new();
    for (n, ground) in grounds.iter().enumerate() {
        let (product, want) = (ground.product, named_by(ground.product));
        let new = press(cx, &scene, FIRST + n as PaneId);
        cx.run_until_parked();
        let ended = outcome(cx, &scene, new);
        if ended.session.as_deref() != Some(want.as_str()) {
            wrong.push(format!("{}: the Thread is in {:?}, not in {want}", product.name(), ended.session));
        } else if ended.anew {
            wrong.push(format!("{}: the Thread found {want} and says that it began anew", product.name()));
        } else if !goes_back_to(&ended.command, &want) {
            wrong.push(format!("{}: the Thread is started with {:?}, which does not go back to {want}", product.name(), ended.command));
        }
    }
    assert!(wrong.is_empty(), "these agents did not go back from their own screen to the conversation that they named four seconds after they were asked:\n{}", wrong.join("\n"));
}

/// Two screens of one agent in one folder: what the agent says it has cannot tell whose conversation is which screen's, so no agent is asked (`Workspace::has_rival`),
/// the Thread does not wait for one, and it begins anew and says so as it always did.
#[cfg(unix)]
#[gpui_kit::test]
fn two_screens_of_one_agent_in_one_folder_ask_nobody_and_the_thread_begins_anew(cx: &mut TestAppContext) {
    let mut stand_in = PathBuf::new();
    let ground = Ground::new("rival", Product::Antigravity, |dir, root| {
        stand_in = slow_list::answers_late(dir, root, Duration::from_secs(4), &[("antigravity-which-screen", WRITTEN_AGO)]);
        stand_in.clone()
    });
    let scene = open(cx, &[&ground, &ground]);
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session, None, "a screen that has a rival goes back to nothing that the agent said");
    assert!(ended.anew, "the Thread says that it began anew");
    assert!(!ended.command.contains("--resume"), "and it is not started to go back to anything: {}", ended.command);
    assert!(!slow_list::was_asked(&stand_in), "no agent was asked which conversation was whose");
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        let terminal = ws.panes[&new].terminal.read(cx);
        assert!(!terminal.is_held_for_stagger(), "nothing is looked for, so the Thread is not held");
        assert!(!terminal.was_unanswered(), "nobody was asked, so nobody failed to answer: the Thread says what it always said");
    });
}
