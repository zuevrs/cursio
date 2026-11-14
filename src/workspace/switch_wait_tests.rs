//! The wait of a switch to the agent's own screen, said in the head of the pane and nowhere else (design45, the owner's A795: nothing covers anything).
//!
//! Windows of GPUI's test platform with the stand-in panes of `switch_picture_tests` (the Thread is told a few rows and drawn once; the agent's screen is the program that the test says is
//! in front, and nothing is run). What is read is what a frame drew, by the names that the scripts know (`probe`) and, for what has no name, the quads that the window painted
//! (`Window::painted_quads`: the test platform draws no picture). The motion clock is pinned (`widgets::step_clock_in_test`) and moved by hand, so that the line and the mark are where a
//! test says the clock is, and how fast the machine is changes nothing.

use super::popover_kit;
use super::switch_cover::{COMES_IN, GOES_OUT, Live, OFFERS_BACK_AFTER};
use super::switch_picture_tests::{box_of, drawn_thread, near, press_show_terminal};
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, let_card_in, screen_is_up, session_of, with};
use super::switch_wait::{self, HINT, SWEEP};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

const PRODUCT: Product = Product::Claude;

/// What the window painted last, as `(x, y, width, height, alpha of its solid fill)` in points, for each quad that has a solid fill.
fn solid_quads(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<([f32; 4], f32)> {
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        let points = |size: gpui::ScaledPixels| f64::from(size) as f32 / scale;
        window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                Some(([points(quad.bounds.origin.x), points(quad.bounds.origin.y), points(quad.bounds.size.width), points(quad.bounds.size.height)], fill.a))
            })
            .collect()
    })
    .expect("the window is open")
}

/// The alphas, in thousandths and the lowest first, of the solid fills that lie over nine tenths or more of the box `body` in what was painted last: what is laid over the body of a pane
/// as a wash. The fill of the pane's own card is one of them and stands in every frame, so a veil over the Thread is one more.
fn washes(cx: &mut TestAppContext, handle: AnyWindowHandle, body: [f32; 4]) -> Vec<u32> {
    let area = body[2] * body[3];
    let mut found: Vec<u32> = solid_quads(cx, handle)
        .into_iter()
        .filter_map(|(quad, alpha)| {
            let across = (quad[0] + quad[2]).min(body[0] + body[2]) - quad[0].max(body[0]);
            let down = (quad[1] + quad[3]).min(body[1] + body[3]) - quad[1].max(body[1]);
            if across > 0.0 && down > 0.0 && across * down >= 0.9 * area { Some((alpha * 1000.0).round() as u32) } else { None }
        })
        .collect();
    found.sort_unstable();
    found
}

/// The strongest solid fill that lies inside the box `inside` in what was painted last: the mark's own disc, which has the strength that its breath gives it.
fn strongest_in(cx: &mut TestAppContext, handle: AnyWindowHandle, inside: [f32; 4]) -> f32 {
    solid_quads(cx, handle)
        .into_iter()
        .filter(|(quad, _)| {
            quad[0] >= inside[0] - 1.0 && quad[1] >= inside[1] - 1.0 && quad[0] + quad[2] <= inside[0] + inside[2] + 1.0 && quad[1] + quad[3] <= inside[1] + inside[3] + 1.0
        })
        .map(|(_, alpha)| alpha)
        .fold(0.0, f32::max)
}

/// The Thread of `pane`, drawn, and `Show Terminal` pressed on it: the scene, and the pane that opens the screen.
fn pressed(cx: &mut TestAppContext, pane: PaneId, root: &Path) -> (Scene, PaneId) {
    let scene = drawn_thread(cx, pane, root, false);
    let opening = press_show_terminal(cx, &scene, pane, false);
    assert_ne!(opening, pane, "the press replaced the pane");
    (scene, opening)
}

/// Moves the motion clock to `ms` after the press: `then` is where it was.
fn clock_to(then: &mut u64, ms: u64) {
    widgets::advance_clock(Duration::from_millis(ms - *then));
    *then = ms;
}

/// A turn of the wheel, `by` points (positive takes the reader up in the Thread), over the middle of the box `over`, and the frames that follow it as a window draws them.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, over: [f32; 4], by: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(over[0] + over[2] / 2.0), gpui_kit::px(over[1] + over[3] / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(by))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn nothing_covers_the_thread_while_the_screen_is_on_its_way_and_the_head_says_the_wait_instead(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-uncovered");
    let pane = 81;
    let scene = drawn_thread(cx, pane, &root, false);
    let at_rest = box_of(cx, scene.1, &format!("pane-body-{pane}")).expect("the body of the Thread's pane");
    let rest = washes(cx, scene.1, at_rest);
    assert!(!rest.is_empty(), "the pane's own card is a fill under its body: the count sees what it is to find");
    let opening = press_show_terminal(cx, &scene, pane, false);
    // The layers: the screen is laid out and not drawn, the Thread's picture stands, and there is no card over it.
    let layer = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let layer = ws.switch_layer(opening, cx);
        (layer.live, layer.card.is_some(), layer.under.is_some())
    });
    assert_eq!(layer, (Live::Hidden, false, true), "the Thread is kept and nothing is laid over it");
    // What a frame draws: the picture over the whole body, where the Thread stood, and in the frame no fill but the ones that the frame had with the Thread in front (the old veil was one more).
    let body = box_of(cx, scene.1, &format!("pane-body-{opening}")).expect("the body of the pane that opens the screen");
    let spots = popover_kit::spots(cx, scene.1, "switch-");
    assert!(near(spots["switch-picture"], body), "the picture covers the body: {:?} against {body:?}", spots["switch-picture"]);
    assert_eq!(washes(cx, scene.1, body), rest, "nothing is laid over the Thread: the body has the fills it had at rest");
    // The wait is in the head: the words in the place of the folder, and the line along its foot.
    let head = box_of(cx, scene.1, &format!("pane-head-{opening}")).expect("the head of the pane");
    let (words, line) = (spots["switch-cover-card"], spots["switch-cover-sweep"]);
    assert!(words[1] >= head[1] - 0.5 && words[1] + words[3] <= head[1] + head[3] + 0.5 && words[0] >= head[0], "the words stand in the head: {words:?} in {head:?}");
    assert!(line[3] <= 2.5 && (line[1] + line[3] - (head[1] + head[3])).abs() < 1.0, "the line is the foot of the head, two points high: {line:?} in {head:?}");
    for card in ["switch-cover-spin", "switch-cover-back", "switch-cover-failed"] {
        assert!(!spots.contains_key(card), "{card} is of the old card, which is gone: {spots:?}");
    }
    let said = with(cx, scene.1, &scene.2, |ws, _, cx| ws.switch_wait(opening, cx)).expect("the head says the wait");
    assert_eq!((said.words.as_str(), said.hint), ("Opening Claude Code in Terminal", None), "the words the card said, without their dots; the way out is said after three seconds");
    // What a script reads of it, as it read the card: the line of `describe`.
    let report = with(cx, scene.1, &scene.2, |ws, _, cx| ws.switching_report(opening, cx)).expect("the pane is switched");
    assert!(report.ends_with(r#"card "Opening Claude Code in Terminal...""#), "{report}");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn the_line_and_the_mark_stand_where_the_clock_says_and_come_round_each_sweep(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-clock");
    let (scene, opening) = pressed(cx, 82, &root);
    let head = box_of(cx, scene.1, &format!("pane-head-{opening}")).expect("the head of the pane");
    let mark = box_of(cx, scene.1, &format!("pane-head-tile-{opening}")).expect("the agent's mark in the head");
    let mut then = 0;
    let mut strong = Vec::new();
    for ms in [0, 300, 600, 900, 1200, 1800] {
        clock_to(&mut then, ms);
        let line = box_of(cx, scene.1, "switch-cover-sweep").expect("the line is drawn");
        let (left, width) = switch_wait::segment(Duration::from_millis(ms));
        let wanted = [head[0] + head[2] * left, line[1], head[2] * width, line[3]];
        assert!(near(line, wanted), "at {ms} ms the lit part is at {wanted:?}: {line:?}");
        strong.push((ms, strongest_in(cx, scene.1, mark)));
    }
    // The mark breathes with it: whole at the press, half as strong half a sweep later (`BREATH_LOW`), whole again after a sweep, and the same one sweep later.
    let at = |ms: u64| strong.iter().find(|(at, _)| *at == ms).map(|(_, strength)| *strength).expect("measured");
    assert!(at(0) > 0.0, "the mark has a fill to measure: {strong:?}");
    assert!((at(600) / at(0) - 0.5).abs() < 0.02, "half a sweep in, the mark has half its strength: {strong:?}");
    assert!((at(1200) / at(0) - 1.0).abs() < 0.02 && (at(1800) / at(600) - 1.0).abs() < 0.02, "and it comes round each sweep: {strong:?}");
    assert!(at(300) < at(0) && at(300) > at(600) && at(900) > at(600), "on a smooth wave: {strong:?}");
    assert_eq!(SWEEP, Duration::from_millis(1200));
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn the_way_out_is_said_after_the_words_from_the_third_second_and_only_where_there_is_one(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-hint");
    let (scene, opening) = pressed(cx, 83, &root);
    let hint = |cx: &mut TestAppContext| with(cx, scene.1, &scene.2, |ws, _, cx| ws.switch_wait(opening, cx)).expect("the head says the wait").hint;
    assert_eq!(hint(cx), None);
    assert!(!popover_kit::drawn(cx, scene.1, "switch-cover-").contains(&"switch-cover-hint".to_string()), "nothing of it is drawn yet");
    // A second short of the third, so that the wall's clock running on a little between the two lines does not make it the third.
    with(cx, scene.1, &scene.2, |ws, _, _| let_card_in(ws, opening, OFFERS_BACK_AFTER - Duration::from_secs(1)));
    assert_eq!(hint(cx), None, "not yet");
    with(cx, scene.1, &scene.2, |ws, _, _| let_card_in(ws, opening, OFFERS_BACK_AFTER + Duration::from_millis(100)));
    assert_eq!(hint(cx), Some(HINT), "three seconds on, the head says how to go back");
    let spots = popover_kit::spots(cx, scene.1, "switch-cover-");
    let (words, said) = (spots["switch-cover-card"], spots["switch-cover-hint"]);
    assert!(said[0] >= words[0] + words[2] - 0.5, "it stands after the words: {said:?} after {words:?}");
    // A switch that cannot be turned back (the form it came from cannot be opened again) has none to say, and Escape is not used up by it.
    with(cx, scene.1, &scene.2, |ws, _, _| ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").back = None);
    assert_eq!(hint(cx), None, "no way back, none said");
    let used = with(cx, scene.1, &scene.2, |ws, window, cx| ws.escape_switch(window, cx));
    assert!(!used, "Escape is the program's where there is nothing to go back to");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn escape_and_the_head_s_switch_go_back_to_the_thread_while_the_wait_is_shown(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-cancel");
    let session = session_of(PRODUCT);
    // Escape, a moment after the wait has come in.
    let (scene, opening) = pressed(cx, 84, &root);
    // The press that began the switch is not undone by its own echo: inside `COMES_IN` Escape is not an answer and is not used up.
    let early = with(cx, scene.1, &scene.2, |ws, window, cx| {
        // The press is "now" as the window counts it (the wall's clock, which a loaded machine lets run on between two lines of a test).
        ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").since = Instant::now();
        ws.escape_switch(window, cx)
    });
    assert!(!early, "inside the first {COMES_IN:?} Escape answers nothing");
    with(cx, scene.1, &scene.2, |ws, _, _| let_card_in(ws, opening, Duration::from_millis(400)));
    cx.simulate_keystrokes(scene.1, "escape");
    let back = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
    assert_ne!(back, opening, "Escape put the Thread in the place of the pane that was opening the screen");
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert!(!ws.panes.contains_key(&opening), "the screen that was opening is let go of");
        assert!(goes_back_to(&command_of(ws, back, cx), &session), "the Thread, at its session: {}", command_of(ws, back, cx));
    });
    drop(scene);
    // The head's own switch, the button that says `Show Thread`, does the same.
    let (scene, opening) = pressed(cx, 85, &root);
    with(cx, scene.1, &scene.2, |ws, _, _| let_card_in(ws, opening, Duration::from_millis(400)));
    popover_kit::click(cx, scene.1, "pane-chat-", &format!("pane-chat-{opening}"));
    let back = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
    assert_ne!(back, opening, "a press on the switch of the head went back");
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert!(!ws.panes.contains_key(&opening) && goes_back_to(&command_of(ws, back, cx), &session));
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn what_is_typed_while_the_screen_is_on_its_way_goes_to_it_once_and_escape_is_its_own_where_there_is_no_way_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-keys");
    let (scene, opening) = pressed(cx, 89, &root);
    let sent = |cx: &mut TestAppContext| cx.update(|cx| scene.2.read(cx).panes[&opening].terminal.read(cx).written_bytes());
    // The keyboard is in the pane that opens the screen, and what is typed in the wait goes there, once for each key: the wait takes nothing of it and doubles nothing.
    cx.simulate_keystrokes(scene.1, "h i");
    assert_eq!(sent(cx), [b"h".to_vec(), b"i".to_vec()], "each key typed while the screen is on its way went to the pane that opens it, once");
    with(cx, scene.1, &scene.2, |ws, _, _| let_card_in(ws, opening, Duration::from_millis(400)));
    with(cx, scene.1, &scene.2, |ws, _, _| ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").back = None);
    cx.simulate_keystrokes(scene.1, "escape");
    assert_eq!(sent(cx), [b"h".to_vec(), b"i".to_vec(), b"\x1b".to_vec()], "where there is no way back Escape is the program's, and it reaches it once");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn when_the_screen_has_drawn_the_head_is_its_own_again_and_the_screen_comes_in_over_the_picture_in_a_fifth_of_a_second(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-over");
    let (scene, opening) = pressed(cx, 86, &root);
    assert!(popover_kit::drawn(cx, scene.1, "switch-").contains(&"switch-cover-sweep".to_string()), "the line is there while the wait is");
    let weak = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&opening].switching.as_ref().and_then(|held| held.old.clone()).expect("the Thread was kept").downgrade());
    // The screen has drawn: the pane begins to change over. The wait is no longer said, the screen comes in, and the picture is still there, going out.
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        screen_is_up(ws, opening, PRODUCT.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
    });
    let (said, layer) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let layer = ws.switch_layer(opening, cx);
        (ws.switch_wait(opening, cx), (layer.live, layer.card.is_some(), layer.under.is_some()))
    });
    assert!(said.is_none(), "the head does not say the wait once the screen has drawn");
    assert_eq!(layer, (Live::Arriving, false, true), "the screen comes in and the picture goes out: no card in between");
    let spots = popover_kit::spots(cx, scene.1, "switch-");
    assert!(spots.contains_key("switch-picture"), "the Thread is still drawn while the screen comes in over it");
    assert!(!spots.contains_key("switch-cover-card") && !spots.contains_key("switch-cover-sweep"), "the head is its own again: {spots:?}");
    // The picture is whole at the first frame of the change-over and gone with `GOES_OUT`; the clock moves it by hand.
    let opacity = || crate::probe::drawn_of("switch-picture").map(|seen| seen.4).expect("the picture is drawn");
    assert!((opacity() - 1.0).abs() < 0.01, "whole at the start: {}", opacity());
    widgets::advance_clock(GOES_OUT / 2);
    popover_kit::spots(cx, scene.1, "switch-");
    assert!(opacity() > 0.0 && opacity() < 1.0, "half way it is going out: {}", opacity());
    widgets::advance_clock(GOES_OUT);
    let gone = with(cx, scene.1, &scene.2, |ws, _, cx| {
        if let Some(held) = ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()) {
            held.left = Some(Instant::now().checked_sub(GOES_OUT * 2).expect("the clock is older than that"));
        }
        ws.watch_switch(opening, cx);
        ws.panes.get(&opening).and_then(|pane| pane.switching.as_ref()).is_none_or(|held| held.old.is_none())
    });
    assert!(gone, "the Thread is let go of once the change-over is done");
    cx.run_until_parked();
    assert!(popover_kit::spots(cx, scene.1, "switch-picture").is_empty() && weak.upgrade().is_none(), "nothing of the Thread is drawn or kept");
    let _ = std::fs::remove_dir_all(&root);
}

/// Puts what the system says of motion back where a test finds it when it ends, well or not.
struct MotionBack;

impl Drop for MotionBack {
    fn drop(&mut self) {
        widgets::forget_the_ask_for_less_in_test();
    }
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`). The flag is the process's: a test that turns it holds the window
/// lock (the scene's guard), and asks again for as long as another test turns it back.
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            widgets::follow_the_system(cx);
        });
        if widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_line_is_one_steady_bar_the_mark_stays_whole_and_the_screen_replaces_the_thread_at_once(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-still");
    let (scene, opening) = pressed(cx, 87, &root);
    let _back = MotionBack;
    assert!(motion(cx, false), "motion is off");
    let head = box_of(cx, scene.1, &format!("pane-head-{opening}")).expect("the head of the pane");
    let mark = box_of(cx, scene.1, &format!("pane-head-tile-{opening}")).expect("the agent's mark in the head");
    let said = with(cx, scene.1, &scene.2, |ws, _, cx| ws.switch_wait(opening, cx)).expect("the wait is said");
    assert_eq!(said.mark(), None, "the mark does not breathe");
    let before = strongest_in(cx, scene.1, mark);
    // The line is one bar under the whole head, and it stays where it is as the clock goes on.
    let (mut then, mut lines) = (0, Vec::new());
    for ms in [0, 300, 600] {
        clock_to(&mut then, ms);
        lines.push(box_of(cx, scene.1, "switch-cover-sweep").expect("the line is drawn"));
    }
    assert!(lines.iter().all(|line| near(*line, lines[0])), "it does not move: {lines:?}");
    assert!((lines[0][0] - head[0]).abs() < 1.0 && (lines[0][2] - head[2]).abs() < 1.0, "one bar the width of the head: {:?} in {head:?}", lines[0]);
    assert!((strongest_in(cx, scene.1, mark) - before).abs() < 0.001, "the mark is as strong as it was");
    // The screen has drawn: the pane is the screen at once, with nothing to cross over.
    let layer = with(cx, scene.1, &scene.2, |ws, _, cx| {
        screen_is_up(ws, opening, PRODUCT.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        let layer = ws.switch_layer(opening, cx);
        (layer.live, layer.card.is_some(), layer.under.is_some())
    });
    assert_eq!(layer, (Live::Whole, false, false), "no change-over where nothing moves");
    assert!(popover_kit::spots(cx, scene.1, "switch-").is_empty(), "nothing of the wait is drawn");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn the_wheel_scrolls_the_thread_that_stays_while_the_screen_is_on_its_way(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let root = folder("wait-wheel");
    let pane = 88;
    let scene = drawn_thread(cx, pane, &root, false);
    // A Thread that is taller than the pane, so that there is somewhere to scroll to.
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            let mut told = Vec::new();
            for n in 0..40 {
                told.push(chat::Event::User { text: format!("question number {n}"), queued: false, files: Vec::new() });
                told.push(chat::Event::Said { text: format!("answer number {n}: it shows which agent is waiting for you, in the order the rail has them."), fresh: true });
            }
            terminal.hears(&told, cx);
        });
    });
    for _ in 0..4 {
        cx.run_until_parked();
        popover_kit::spots(cx, scene.1, "chat");
    }
    let opening = press_show_terminal(cx, &scene, pane, false);
    let old = with(cx, scene.1, &scene.2, |ws, _, _| ws.panes[&opening].switching.as_ref().and_then(|held| held.old.clone()).expect("the Thread was kept"));
    let body = box_of(cx, scene.1, &format!("pane-body-{opening}")).expect("the body of the pane");
    assert!(!cx.update(|cx| old.read(cx).scrolled_away(cx)), "the Thread that is kept is at its end");
    wheel(cx, scene.1, body, 400.0);
    assert!(cx.update(|cx| old.read(cx).scrolled_away(cx)), "the wheel took the reader up in the Thread that is kept: nothing is laid over it, and the guard lets the wheel through");
    let _ = std::fs::remove_dir_all(&root);
}
