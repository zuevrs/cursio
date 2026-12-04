//! The model's menu, the strip of the effort in it and the card of the field stay where they are while the handle walks from the first stop to the top one and back, with the
//! show of the top stop playing (the owner's A933i: «когда ползунок до конца двигаешь эффорта - вся форма сдвигается»). The window is in front and wants motion, a frame is drawn at
//! each refresh of a display of 120 Hz, and the boxes are read in EVERY frame of the walk and not only when it has settled, so a shift that comes and goes between two settled
//! readings is seen too. No agent runs: the agent's answer to a choice is told by hand, as an engine tells it a moment after.

use super::effort_card_frames::{STEP, bring_to_front, key};
use super::*;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::Stops;
use crate::widgets;
use std::time::Duration;

/// What is read in a frame, each as `(x, y, width, height)`: the menu, the strip and the card of the field, which must stand still, then the chip of the model, the title of the
/// strip and the name of the level, which say what moved them where something did not.
type Seen = [Option<[f32; 4]>; 6];

const READ: [&str; 6] = ["chat-model-menu", "chat-effort-card", "chat-field", "chat-model-picker", "chat-effort-title", "chat-effort-name"];
/// How many of `READ` must stand still.
const STILL: usize = 3;

fn read() -> Seen {
    READ.map(|name| crate::probe::drawn_of(name).map(|(x, y, width, height, ..)| [x, y, width, height]))
}

/// Time goes by one refresh at a time for `by`, the next frame is given to the window and it is drawn, as `effort_card_frames::pass` does it, and what is read after each frame is
/// kept with the time since the walk began.
fn walk(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration, seen: &mut Vec<(u64, Seen)>, since: &mut Duration) {
    let mut gone = Duration::ZERO;
    while gone < by {
        cx.executor().advance_clock(STEP);
        widgets::advance_clock(STEP);
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
            window.render_frame(cx)
        })
        .unwrap();
        gone += STEP;
        *since += STEP;
        seen.push((since.as_millis() as u64, read()));
    }
}

/// The agent says that it is at `value` of its setting `id`, as an engine does a moment after it has taken a choice.
fn say(cx: &mut TestAppContext, terminal: &Entity<Terminal>, items: &[chat::Setting], id: &str, value: &str) {
    let mut items = items.to_vec();
    items.iter_mut().find(|setting| setting.id == id).unwrap_or_else(|| panic!("no setting {id}")).current = value.into();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx)));
}

/// How far a reading is from the reference in each of x, y, width and height, and the biggest of the four.
fn off_by(was: Option<[f32; 4]>, is: Option<[f32; 4]>) -> Option<([f32; 4], f32)> {
    match (was, is) {
        (Some(was), Some(is)) => {
            let delta = [is[0] - was[0], is[1] - was[1], is[2] - was[2], is[3] - was[3]];
            Some((delta, delta.iter().fold(0.0_f32, |most, d| most.max(d.abs()))))
        }
        (None, None) => None,
        _ => Some(([f32::NAN; 4], f32::INFINITY)),
    }
}

/// For each of the boxes that must stand still, the frame of `seen` where it is furthest from the reference (more than `tolerance` points), as a line that says by how much in
/// x, y, width and height, with what the chip, the title and the name of the level were in that frame. A fault that moves a box up or down or changes its size is put first: that
/// is what a person sees as the form moving, and a box that only slides sideways is the chip's width.
fn strays(label: &str, reference: Seen, seen: &[(u64, Seen)], tolerance: f32, faults: &mut Vec<(bool, String)>) {
    for (at, name) in READ.iter().enumerate().take(STILL) {
        let worst = seen.iter().filter_map(|(ms, now)| off_by(reference[at], now[at]).map(|(delta, size)| (*ms, delta, size, *now))).filter(|(.., size, _)| *size > tolerance);
        let Some((ms, delta, _, now)) = worst.fold(None, |best: Option<(u64, [f32; 4], f32, Seen)>, this| match best {
            Some(best) if best.2 >= this.2 => Some(best),
            _ => Some(this),
        }) else {
            continue;
        };
        let vertical = delta[1].abs() > tolerance || delta[3].abs() > tolerance || delta.iter().any(|d| d.is_nan());
        faults.push((
            vertical,
            format!("{label}: {name} is off by x {:+.1} y {:+.1} w {:+.1} h {:+.1} at {ms} ms; the chip is {:?}, the title {:?}, the name {:?}", delta[0], delta[1], delta[2], delta[3], now[3], now[4], now[5]),
        ));
    }
}

#[gpui_kit::test]
fn the_menu_the_strip_and_the_field_stand_still_in_every_frame_while_the_handle_walks_to_the_top_stop_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    let mut faults: Vec<(bool, String)> = Vec::new();
    for (who, told) in [("omp", fixtures::omp_reasoning()), ("Claude", fixtures::claude_code()), ("OpenCode", fixtures::opencode())] {
        let items = fixtures::learned(&told);
        let control = crate::chat_options::footer(who, &items).model.unwrap_or_else(|| panic!("{who}: no model control"));
        let stops = Stops::of(&control).unwrap_or_else(|| panic!("{who}: its levels have no strip"));
        for width in [300.0, 700.0, 1200.0] {
            let label = format!("{who} at {width}");
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
            let opening = cx
                .update_window(handle, |_, window, cx| {
                    window.resize(gpui_kit::size(px(width), px(760.0)));
                    window.bounds_changed(cx);
                    terminal.update(cx, |terminal, cx| {
                        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
                        terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
                    });
                    view.update(cx, |_, cx| cx.notify());
                    window.render_frame(cx);
                    window.click(("setting", chip_of(&items, "model")), cx);
                    window.render_frame(cx);
                    read()
                })
                .unwrap();
            // The block has the keys, as it has for a person who walks to it from the rows.
            key(cx, handle, "up");
            let (mut seen, mut since) = (Vec::new(), Duration::ZERO);
            walk(cx, handle, Duration::from_millis(700), &mut seen, &mut since);
            let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
            assert!(boxes.contains_key("chat-effort-card"), "{label}: the strip is open: {:?}", names_with(&boxes, "chat-"));
            let reference = read();
            assert!(reference.iter().take(STILL).all(Option::is_some), "{label}: the menu, the strip and the field are drawn: {reference:?}");
            // The menu is where it is in its first frame: it does not come in from another place. The first frame may stand half a point off the place where the menu settles (seen
            // with omp and OpenCode at 300 and 700 points), which nobody sees as a shift, so a point is what it may differ by; the walk below is read to a quarter.
            strays(&format!("{label}, opening"), opening, &[(0, reference)], 1.0, &mut faults);
            // To the first stop and up to the top one a stop at a time, and back down: each move is asked of the agent, who says it took it.
            let mut order: Vec<usize> = vec![0];
            order.extend(1..stops.len());
            order.extend((0..stops.len() - 1).rev());
            for (step, stop) in order.into_iter().enumerate() {
                key(cx, handle, if step == 0 { "home" } else if step < stops.len() { "right" } else { "left" });
                say(cx, &terminal, &items, &stops.id, &stops.stops[stop].value);
                let (mut frames, mut in_walk) = (Vec::new(), Duration::ZERO);
                walk(cx, handle, Duration::from_millis(700), &mut frames, &mut in_walk);
                strays(&format!("{label}, at stop {stop} (step {step})"), reference, &frames, 0.25, &mut faults);
            }
        }
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    faults.sort_by_key(|(vertical, _)| !*vertical);
    let shown: Vec<&String> = faults.iter().take(40).map(|(_, line)| line).collect();
    assert!(faults.is_empty(), "something moves while the handle walks ({} of them, the first {} that move up or down or change size first): {shown:#?}", faults.len(), shown.len());
}
