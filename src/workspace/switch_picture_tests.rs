//! The Thread's last picture while a switch to the agent's own screen is on its way (build226, `switch_picture.rs`; since design45 nothing is laid over it: the head says the wait,
//! `switch_wait_tests.rs`). Windows of GPUI's test platform: the Thread is a stand-in pane that was told its rows, drawn once, and the agent's screen is the program that the test
//! says is in front (nothing is run). What is read is what a frame drew, by the names that the scripts know (`probe`), and what asked for a frame (`widgets::idle_frames_tests`).

use super::popover_kit;
use super::switch_cover::GOES_OUT;
use super::switch_unwritten_tests::{Scene, folder, let_card_in, scene, screen_is_up, session_of, thread_ended, with};
use super::*;
use crate::chat;
use crate::sessions::Product;
use crate::widgets::idle_frames_tests::{frames_drawn, watch};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

const PRODUCT: Product = Product::Claude;

/// The Thread of the pane `pane` in `root`, told a few rows (and at work, where `at_work` says), and drawn until its view has drawn a whole frame.
pub(super) fn drawn_thread(cx: &mut TestAppContext, pane: PaneId, root: &Path, at_work: bool) -> Scene {
    let scene = scene(cx, pane, PRODUCT, &session_of(PRODUCT), root);
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            let mut told = vec![
                chat::Event::User { text: "what does the rail do".into(), queued: false, files: Vec::new() },
                chat::Event::Said { text: "It shows which agent is waiting for you.".into(), fresh: true },
            ];
            if at_work {
                told.push(chat::Event::Started);
                told.push(chat::Event::Working { doing: Some("Reading files".into()), secs: 12 });
            }
            terminal.hears(&told, cx);
        });
    });
    for _ in 0..6 {
        cx.run_until_parked();
        popover_kit::spots(cx, scene.1, "chat");
        if has_drawn(cx, &scene, pane) {
            break;
        }
    }
    scene
}

/// Whether the Thread of `pane` has drawn a whole frame.
fn has_drawn(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> bool {
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&pane].chat.as_ref().is_some_and(|chat| chat.read(cx).has_drawn()))
}

/// A press of `Show Terminal` on the Thread of `pane`: the pane that opens the screen, with the wait up. A Thread at work asks for the press again before it
/// goes (`confirm.rs`: the answer is read after 600 ms of the wall clock), so `at_work` presses twice, with that long between.
pub(super) fn press_show_terminal(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, at_work: bool) -> PaneId {
    let press = |cx: &mut TestAppContext| {
        with(cx, scene.1, &scene.2, |ws, window, cx| {
            ws.switch_form_with(pane, None, false, window, cx);
            ws.tabs[0].focused
        })
    };
    if at_work {
        press(cx);
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
    press(cx)
}

/// The box of the control that a frame drew by this name, as its left and top edge, its width and its height.
pub(super) fn box_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<[f32; 4]> {
    popover_kit::spots(cx, handle, name).get(name).copied()
}

pub(super) fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b.iter()).all(|(a, b)| (a - b).abs() < 1.0)
}

#[gpui_kit::test]
fn the_threads_last_picture_stands_where_the_thread_stood_and_no_card_is_over_it(cx: &mut TestAppContext) {
    let root = folder("picture-under");
    let pane = 71;
    let scene = drawn_thread(cx, pane, &root, false);
    assert!(has_drawn(cx, &scene, pane), "the Thread has drawn before the press");
    let before = box_of(cx, scene.1, "chat").expect("the Thread's frame is drawn");
    let opening = press_show_terminal(cx, &scene, pane, false);
    assert_ne!(opening, pane, "the press replaced the pane");
    // The switch kept the view, still, and the layer has the picture and no card: the head says the wait (`switch_wait_tests`). This pinned the card over the picture until design45.
    let (still, card, under, undrawn) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let old = ws.panes[&opening].switching.as_ref().and_then(|held| held.old.clone()).expect("the Thread was kept for the card to stand over");
        let layer = ws.switch_layer(opening, cx);
        let old = old.read(cx);
        (old.is_still(), layer.card.is_some(), layer.under.is_some(), !old.has_drawn())
    });
    assert!(still && !card && under, "kept still {still}, the card {card}, the picture {under}");
    assert!(!undrawn, "the view that is kept draws in its new place");
    // What a frame draws: the picture over the whole body, and the Thread in it where it stood.
    let body = box_of(cx, scene.1, &format!("pane-body-{opening}")).expect("the body of the pane that opens the screen");
    let picture = box_of(cx, scene.1, "switch-picture").expect("the picture is drawn while the screen is on its way");
    assert!(near(picture, body), "the picture covers the body: {picture:?} against {body:?}");
    let after = box_of(cx, scene.1, "chat").expect("the Thread's own frame is drawn in its picture");
    assert!(near(after, before), "the Thread stands where it stood: {after:?} against {before:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn the_picture_is_let_go_of_when_the_screen_has_come_in_over_it(cx: &mut TestAppContext) {
    let root = folder("picture-goes");
    let pane = 72;
    let scene = drawn_thread(cx, pane, &root, false);
    let opening = press_show_terminal(cx, &scene, pane, false);
    let weak = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&opening].switching.as_ref().and_then(|held| held.old.clone()).expect("the Thread was kept").downgrade());
    assert!(!popover_kit::spots(cx, scene.1, "switch-picture").is_empty(), "the picture is there while the wait is");
    // The screen has drawn: the picture begins to go out as the screen comes in; once it has gone out, the Thread is let go of.
    let gone = with(cx, scene.1, &scene.2, |ws, _, cx| {
        screen_is_up(ws, opening, PRODUCT.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        if let Some(held) = ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()) {
            held.left = Some(Instant::now().checked_sub(GOES_OUT * 2).expect("the clock is older than that"));
        }
        ws.watch_switch(opening, cx);
        ws.panes.get(&opening).and_then(|pane| pane.switching.as_ref()).is_none_or(|held| held.old.is_none())
    });
    assert!(gone, "the picture is let go of once it has gone out");
    cx.run_until_parked();
    assert!(popover_kit::spots(cx, scene.1, "switch-picture").is_empty(), "no picture is drawn");
    assert!(popover_kit::spots(cx, scene.1, "chat").is_empty(), "nothing of the Thread is drawn");
    assert!(weak.upgrade().is_none(), "the view of the Thread is released, and with it its terminal");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn a_start_that_failed_or_a_switch_that_was_undone_lets_the_picture_go(cx: &mut TestAppContext) {
    let root = folder("picture-fails");
    let (failed_pane, undone_pane) = (73, 74);
    // The agent's program is gone before its screen drew: the card is the failure's, which stands over nothing.
    let scene = drawn_thread(cx, failed_pane, &root, false);
    let opening = press_show_terminal(cx, &scene, failed_pane, false);
    let (kept, under) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let kept = ws.panes[&opening].switching.as_ref().is_some_and(|held| held.old.is_some());
        thread_ended(ws, opening, &root, cx);
        ws.watch_switch(opening, cx);
        let layer = ws.switch_layer(opening, cx);
        (kept, (ws.panes[&opening].switching.as_ref().is_some_and(|held| held.old.is_some()), layer.under.is_some(), layer.card.is_some()))
    });
    assert!(kept, "the picture was kept at the press");
    assert_eq!(under, (false, false, true), "a start that failed has its own card and no picture under it");
    drop(scene);
    // The press on the way back, while the card is up: the Thread comes again, and the one that was kept goes with the pane that held it.
    let scene = drawn_thread(cx, undone_pane, &root, false);
    let opening = press_show_terminal(cx, &scene, undone_pane, false);
    let weak = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&opening].switching.as_ref().and_then(|held| held.old.clone()).expect("kept").downgrade());
    let back = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_back(opening, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(back, opening, "the way back put another pane in its place");
    cx.run_until_parked();
    popover_kit::spots(cx, scene.1, "chat");
    assert!(weak.upgrade().is_none(), "the picture of the Thread that was left is not kept past the pane that held it");
    let kept_again = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&back].switching.as_ref().is_some_and(|held| held.old.is_some()));
    assert!(!kept_again, "the way back has no picture of its own: it opens the Thread, which draws at once");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn a_thread_that_never_drew_has_no_picture_and_the_body_is_bare_while_the_head_says_the_wait(cx: &mut TestAppContext) {
    let root = folder("picture-never");
    let pane = 75;
    let scene = scene(cx, pane, PRODUCT, &session_of(PRODUCT), &root);
    let chat = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&pane].chat.clone().expect("the Thread's view"));
    chat.update(cx, |view, _| view.forget_drawing());
    assert!(!has_drawn(cx, &scene, pane), "no frame of the Thread has been drawn");
    let opening = press_show_terminal(cx, &scene, pane, false);
    let (kept, card, under, said) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let layer = ws.switch_layer(opening, cx);
        (ws.panes[&opening].switching.as_ref().is_some_and(|held| held.old.is_some()), layer.card.is_some(), layer.under.is_some(), ws.switch_wait(opening, cx).is_some())
    });
    // This pinned the card, over nothing, until design45: now there is nothing to lay over and nothing to keep, and the wait is the head's.
    assert_eq!((kept, card, under, said), (false, false, false, true), "the body is bare, and the head says the wait as it does over a picture");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn the_picture_of_a_thread_that_was_at_work_asks_for_no_frame_where_the_thread_asked_for_one_each_second(cx: &mut TestAppContext) {
    // The Thread at work counts its seconds on the screen, so the one that is not switched asks for a frame each second: the count sees it.
    let at_work = {
        let root = folder("picture-control");
        let pane = 76;
        let scene = drawn_thread(cx, pane, &root, true);
        let chat = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&pane].chat.clone().expect("the Thread's view"));
        let asked = watch(cx, &chat);
        let rate = frames_drawn(cx, scene.1, &asked, 60, 5);
        let _ = std::fs::remove_dir_all(&root);
        rate
    };
    assert!(at_work > 0.5, "a Thread at work asks for about a frame each second, and {at_work} are asked for: the count does not see what it is to find");
    // The same Thread, left behind under the card for five seconds: it asks for none.
    let root = folder("picture-still");
    let pane = 77;
    let scene = drawn_thread(cx, pane, &root, true);
    let opening = press_show_terminal(cx, &scene, pane, true);
    let old = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&opening].switching.as_ref().and_then(|held| held.old.clone()).expect("the Thread was kept"));
    cx.run_until_parked();
    let asked = watch(cx, &old);
    // What was in flight when the Thread was kept (a motion that was under way asks once more, for its last frame) is over within the first second.
    let settling = frames_drawn(cx, scene.1, &asked, 60, 1);
    let kept = frames_drawn(cx, scene.1, &asked, 60, 5);
    eprintln!("switch picture: frames asked a second by the Thread at work {at_work}, by its picture {kept} (and {settling} in the first second after the press)");
    assert_eq!(kept, 0.0, "the picture of a Thread that was at work asks for {kept} frames a second: something in it still counts or moves");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn motion_is_off_inside_a_picture_that_is_kept_still_and_is_where_it_was_after_it() {
    let outside = widgets::moves();
    let (inside, nested) = widgets::still(|| (widgets::moves(), widgets::still(widgets::moves)));
    assert!(!inside && !nested, "nothing moves inside a still picture");
    assert_eq!(widgets::moves(), outside, "and what moved outside it moves again");
}
