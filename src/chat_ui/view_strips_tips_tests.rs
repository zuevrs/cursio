//! The two small controls of a Thread that said nothing when the pointer rested on them (audit of 2026-10-20, T3-8): the three dots of a message
//! that waits and the cross of a suggested file. Each now has a tooltip, and it stands `TIP_BESIDE` off its control, as the others do (the
//! pointer is on the middle of a control of 20 points, and a card set from it stood two points under it). The window is GPUI's test platform.
use super::*;
use crate::chat::Event;
use crate::chat_ui::window_tests::{chat_window, frames_with_card};
use crate::widgets::TIP_BESIDE;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

/// A frame is drawn twice, and the boxes of the names that start with `prefix` are read: left and top edge, width and height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_named(prefix);
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                if !name.starts_with(prefix) {
                    return None;
                }
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
            })
            .collect()
    })
    .expect("the window is open")
}

/// The pointer, put on this point of the window, and the frame drawn for it.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The box of the card of the tooltip that comes up when the pointer rests on the middle of the control of this name, as a hand rests, and
/// the box of the control. The pointer goes away again before this returns.
fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (Option<[f32; 4]>, [f32; 4]) {
    let control = boxes(cx, handle, name).get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"));
    point_to(cx, handle, (control[0] + control[2] / 2.0, control[1] + control[3] / 2.0));
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let card = boxes(cx, handle, "tooltip").get("tooltip").copied();
    point_to(cx, handle, (1.0, 1.0));
    cx.run_until_parked();
    (card, control)
}

/// How far the card stands from the control, along the side that it is on.
fn gap_between(card: [f32; 4], control: [f32; 4]) -> f32 {
    let (right, below) = (control[0] + control[2], control[1] + control[3]);
    (card[0] - right).max(control[0] - (card[0] + card[2])).max(card[1] - below).max(control[1] - (card[1] + card[3]))
}

#[gpui_kit::test]
fn the_dots_of_a_waiting_message_and_the_cross_of_a_suggested_file_say_what_they_are_beside_themselves(cx: &mut TestAppContext) {
    // The Thread works in a real project that has the file that is offered, as a Thread that offers a file does: a path that is not whole is read against the folder of the Thread and no other, and this one
    // was found in the folder that the run of the test was started in.
    let project = crate::testkit::scratch::fresh_project("tips-suggested-file");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("src/chat_ui.rs"), "pub fn it() {}\n").unwrap();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(760.0)));
        // A turn that runs while a message waits: the waiting message is a line over the field, with its dots.
        let running = [
            Event::Hello { who: "Claude".into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some("s-tips".into()) },
            Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Working { doing: Some("Inspecting".into()), secs: 3 },
            Event::User { text: "First queued".into(), queued: true, files: Vec::new() },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&running, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.set_suggested_files(vec!["src/chat_ui.rs".into()], cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    // Each is in the card of its own chip over the field (build125, one card at a time): the card of the chip is opened and then the control is rested on.
    for (chip, name) in [("chat-foot-chip-queue", "queue-more-0"), ("chat-foot-chip-files", "chat-suggest-file-0-dismiss")] {
        cx.update_window(handle, |_, window, cx| {
            let _ = frames_with_card(window, cx, &view, chip);
        })
        .expect("the window is open");
        let (card, control) = rest_on(cx, handle, name);
        let card = card.unwrap_or_else(|| panic!("{name} says nothing when it is rested on"));
        let gap = gap_between(card, control);
        assert!((gap - TIP_BESIDE).abs() <= 1.5, "{name}: the card stands {gap} points from the control, and {TIP_BESIDE} is where the others stand: {card:?} {control:?}");
    }
}
