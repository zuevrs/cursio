//! `Continue where it stopped` from the window's side (`build156_when_things_go_away`, D5): `Resume Thread` in the band of a Thread whose omp died in the middle of a
//! turn puts the offer on the Thread that takes its place (`Workspace::resume_thread_here` sets `Terminal::continue_offer`), and on no other Thread: not an omp whose
//! turn had ended before it went, and not another agent. The agents are stand-ins as in `switch_unwritten_tests.rs`: nothing is spawned, and the session each one has
//! written is written by the test into homes made for it. What the Thread shows and says once it has the offer is pinned in `chat_ui/window_tests/continue_where.rs`.

use super::popover_kit;
use super::switch_unwritten_tests::{folder, homes_in, scene, session_of, stand_in_wrote, thread_ended, with};
use super::*;
use crate::chat::{Event, How};
use crate::sessions::Product;
use gpui_kit::TestAppContext;

fn said_in_a_turn() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Said { text: "I am reading the build".into(), fresh: true }]
}

/// What the Thread was told before its program went away: a turn that began and never ended.
fn died_mid_turn() -> Vec<Event> {
    let mut told = said_in_a_turn();
    told.push(Event::Over);
    told
}

/// What it was told when the program went away after the turn had ended.
fn gone_after_a_turn() -> Vec<Event> {
    let mut told = said_in_a_turn();
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    told.push(Event::Over);
    told
}

/// The Thread of `product` is told `told` after it came up and its program is gone; `Resume Thread` is pressed in its band. Whether the pane that took its place
/// carries the offer of `Continue where it stopped`.
fn resumed_with_the_offer(cx: &mut TestAppContext, product: Product, told: Vec<Event>, pane: PaneId) -> bool {
    let dir = folder(&format!("continue-{}-{pane}", product.key()));
    let (root, session) = (dir.join("project"), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        thread_ended(ws, pane, &root, cx);
    });
    popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
    let after = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_ne!(after, pane, "{product:?}: Resume Thread puts another pane in the place of the band");
    let offered = cx.update(|cx| workspace.read(cx).panes[&after].terminal.read(cx).continue_offer);
    let _ = std::fs::remove_dir_all(&dir);
    offered
}

#[gpui_kit::test]
fn an_omp_that_died_in_a_turn_gives_the_thread_that_takes_its_place_the_offer(cx: &mut TestAppContext) {
    assert!(resumed_with_the_offer(cx, Product::Omp, died_mid_turn(), 5100), "omp went in the middle of a turn: its Thread opened again offers `Continue where it stopped`");
}

#[gpui_kit::test]
fn an_omp_whose_turn_had_ended_and_another_agent_that_died_in_a_turn_are_offered_nothing(cx: &mut TestAppContext) {
    assert!(!resumed_with_the_offer(cx, Product::Omp, gone_after_a_turn(), 5200), "the turn had a footer: nothing was left to go on from");
    for (n, product) in [Product::Claude, Product::Codex, Product::Pi].into_iter().enumerate() {
        let pane = 5300 + 10 * n as PaneId;
        assert!(!resumed_with_the_offer(cx, product, died_mid_turn(), pane), "{product:?}: the offer is for omp's Thread alone");
    }
}
