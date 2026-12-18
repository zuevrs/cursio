//! The round controls of the field's row as they are drawn (his A964e: the `+` was a disc of 0.61 of the field's height and Send and Stop one of 0.55; ours were the whole click
//! box, 28 points, 0.67 of the one row of 44; since his A1028 the two are one size, for he read two sizes as uneven; since the composer's new numbers the controls are 24 and the disc is the whole
//! of its box, 0.60 of the one row of 40, since 0.61 of 40 would not fit). The click boxes are 24 by 24 where the row puts them, and the disc that is seen is drawn in the middle of each, which it fills: this reads
//! the boxes that the window names (`chat-attach`, `chat-voice` where the microphone stands in Send's place, `chat-send`, `chat-stop`) and the discs that it names (`chat-attach-circle`,
//! `chat-voice-circle`, `chat-send-circle`, `chat-stop-circle`) and the quads that were painted where the discs are, at the usual width and at 300 points, at rest (nothing written, dictation
//! on: the round button in Send's place is the microphone, the owner's A959), with a message written (Send, and the bare microphone beside it, which has no disc) and while the agent works.
//! The test window has one pixel to the point, so a size that is not whole is drawn whole, and what is read is held to within that pixel; the exact numbers are pinned in `field.rs`.
//!
//! What stays as it was and is said here: the `+`'s disc stands 12 from the card's left edge (0.30 of the height), where the reference's own row has 8, because the box of the `+` is on
//! the axis of the words of every row of the Thread (the owner's A933e). Send's disc stands where the `+`'s does at the other edge, 12 from the right one (his
//! A1037g: it was 8.6, 0.195 of the height, and the one row read as uneven; `one_row_axes.rs` pins the two sides as each other's mirror).

use super::composer_axis::drawn_in;
use super::menus_and_slash::point_at;
use super::*;

type Box4 = (f32, f32, f32, f32);

/// What a pixel of the test window is, in points: the sizes and places that are read are within it of the numbers.
const PIXEL: f32 = 0.6;

/// The quads that the window painted exactly where this box is, each as its radius (the largest of its four corners, in points) and its fill where it is one colour.
fn quads_at(window: &Window, at: Box4) -> Vec<(f32, Option<gpui_kit::Rgba>)> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    window
        .painted_quads()
        .into_iter()
        .filter_map(|quad| {
            let bounds = quad.bounds;
            let there = near(points(bounds.origin.x), at.0) && near(points(bounds.origin.y), at.1) && near(points(bounds.size.width), at.2) && near(points(bounds.size.height), at.3);
            there.then(|| {
                let radii = quad.corner_radii;
                let radius = [radii.top_left, radii.top_right, radii.bottom_left, radii.bottom_right].into_iter().map(points).fold(0.0, f32::max);
                (radius, quad.background.as_solid().map(|fill| fill.to_rgb()))
            })
        })
        .collect()
}

/// The first quad that the window painted exactly where this box is.
fn quad_at(window: &Window, at: Box4) -> Option<(f32, Option<gpui_kit::Rgba>)> {
    quads_at(window, at).into_iter().next()
}

fn alike(a: gpui_kit::Rgba, b: gpui_kit::Rgba) -> bool {
    (a.r - b.r).abs() <= 0.01 && (a.g - b.g).abs() <= 0.01 && (a.b - b.b).abs() <= 0.01 && (a.a - b.a).abs() <= 0.01
}

/// One round control as it is looked at: its click box, its disc, how big the disc is to be and what it is to be painted with (none: it is a bare sign, and nothing that shows is painted where the disc is).
struct Round<'a> {
    control: &'a str,
    disc: &'a str,
    across: f32,
    fill: Option<gpui_kit::Hsla>,
}

/// What is wrong with one round control in this frame: its click box is 24 by 24, its disc is `across` points and in the middle of the box, and a quad of `fill` that is round
/// all the way was painted where the disc is.
fn read(window: &Window, seen: &std::collections::BTreeMap<String, Box4>, round: Round, when: &str, faults: &mut Vec<String>) {
    let Round { control, disc, across, fill } = round;
    let (Some(&boxed), Some(&circle)) = (seen.get(control), seen.get(disc)) else {
        faults.push(format!("{when}: `{control}` or `{disc}` is not drawn: {:?}", seen.keys().filter(|name| name.starts_with("chat-s") || name.starts_with("chat-att") || name.starts_with("chat-v")).collect::<Vec<_>>()));
        return;
    };
    // Mended to the new fact (the controls of the card's row are 24; the click box was 28 by 28 with a disc of 26.84 in it).
    if (boxed.2 - 24.0).abs() > 0.01 || (boxed.3 - 24.0).abs() > 0.01 {
        faults.push(format!("{when}: the click box of `{control}` is {} by {}, and not 24 by 24", boxed.2, boxed.3));
    }
    if (circle.2 - across).abs() > PIXEL || (circle.3 - across).abs() > PIXEL {
        faults.push(format!("{when}: the disc `{disc}` is {} by {} and not {across}: {circle:?}", circle.2, circle.3));
    }
    let (dx, dy) = ((boxed.0 + boxed.2 / 2.0) - (circle.0 + circle.2 / 2.0), (boxed.1 + boxed.3 / 2.0) - (circle.1 + circle.3 / 2.0));
    if dx.abs() > PIXEL || dy.abs() > PIXEL {
        faults.push(format!("{when}: the disc `{disc}` is not in the middle of its box: {circle:?} in {boxed:?}"));
    }
    let Some(fill) = fill else {
        // MENDED to the new fact: the `+` is a bare sign at rest, so no quad that shows is painted where its disc is (it was the quiet fill of the ladder).
        if let Some((_, Some(painted))) = quad_at(window, circle).filter(|(_, painted)| painted.is_some_and(|painted| painted.a > 0.0)) {
            faults.push(format!("{when}: the disc `{disc}` is to be bare and {painted:?} is painted where it is"));
        }
        return;
    };
    match quad_at(window, circle) {
        None => faults.push(format!("{when}: nothing is painted where the disc `{disc}` is: {circle:?}")),
        Some((radius, painted)) => {
            if radius < circle.2 / 2.0 - 0.5 {
                faults.push(format!("{when}: the disc `{disc}` is round to {radius} and not all the way ({})", circle.2 / 2.0));
            }
            match painted {
                Some(painted) if alike(painted, fill.to_rgb()) => {}
                other => faults.push(format!("{when}: the disc `{disc}` is painted {other:?} and not {:?}", fill.to_rgb())),
            }
        }
    }
}

/// An agent that answered once and has nothing at work.
fn at_rest() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-circles".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window at `width`, the `+` and the round button in Send's place (Send, the microphone that stands there while nothing is written, or Stop) read in it, and the shares of the height
/// that the discs have and the places they have from the card's edges. What the window drew is given back, for what must NOT be drawn in the state.
#[allow(clippy::too_many_arguments)]
fn look_at(window: &mut Window, cx: &mut App, theme: Theme, width: f32, state: &str, send: &str, lit: bool, faults: &mut Vec<String>) -> std::collections::BTreeMap<String, Box4> {
    let seen = drawn_in(window, cx, width);
    let field = seen["chat-field"];
    let when = format!("{width} points, {state}");
    assert_eq!(field.3, field::ONE_ROW, "{when}: the field is the one row");
    let as_stop = send == "chat-stop";
    read(window, &seen, Round { control: "chat-attach", disc: "chat-attach-circle", across: field::PLUS_CIRCLE, fill: None }, &when, faults);
    read(window, &seen, Round { control: send, disc: &format!("{send}-circle"), across: field::SEND_CIRCLE, fill: Some(send_colours(theme, lit, as_stop).fill) }, &when, faults);
    // The shares of the one row's height, mended to the new fact (his A1028, and the composer's new numbers): both discs are the box's 24, 0.60 of the row of 40 (they were 0.61 of 44), and the places of the discs from the card's edges.
    let (plus_disc, send_disc) = (seen["chat-attach-circle"], seen[&format!("{send}-circle")]);
    assert!((plus_disc.2 / field.3 - 0.60).abs() < 0.015, "{when}: the `+`'s disc is {} of the height", plus_disc.2 / field.3);
    assert!((send_disc.2 / field.3 - 0.60).abs() < 0.015, "{when}: Send's disc is {} of the height", send_disc.2 / field.3);
    // Mended to the new fact (his A1037g): the one row's last disc stands where the `+`'s does at the other edge, 12 points (0.30 of the height); it was 8.6 (0.195), then 12.6.
    let from_the_right = field.0 + field.2 - (send_disc.0 + send_disc.2);
    let mirror = field::SEND_INSET + field::SIDE_CONTROLS + (field::CONTROLS - field::SEND_CIRCLE) / 2.0;
    assert!((from_the_right - mirror).abs() < PIXEL, "{when}: the disc of {send} is {from_the_right} from the right edge, and not {mirror}: {} of the height", from_the_right / field.3);
    let from_the_left = plus_disc.0 - field.0;
    assert!((11.5..13.5).contains(&from_the_left), "{when}: the `+`'s disc is {from_the_left} from the left edge, its box on the axis of the words at 12 (A933e)");
    seen
}

/// What of the round button in Send's place is not drawn in a state: the names of the other two looks of it, boxes and discs (a name that was forgotten is not in what the window drew).
fn not_drawn(seen: &std::collections::BTreeMap<String, Box4>, names: &[&str], when: &str) {
    for name in names {
        assert!(!seen.contains_key(*name), "{when}: `{name}` is drawn where it is not this state's: {:?}", seen.keys().filter(|name| name.starts_with("chat-s") || name.starts_with("chat-v")).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_round_controls_are_discs_of_one_size_that_fill_their_boxes_of_24_at_the_usual_width_and_at_300_points(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_rest());
    let theme = cx.update_window(handle, |_, _, cx| view.read(cx).theme).unwrap();
    let mut faults = Vec::new();
    // At rest, with nothing written and dictation on (the settings' own default): the round button in Send's place is the microphone, the fill of a lit Send, and it has the same disc that
    // Send has; the arrow and its disc are not drawn, and nor is a bare microphone beside it (it is the one `chat-voice`).
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 300.0] {
            let seen = look_at(window, cx, theme, width, "at rest, the microphone in Send's place", "chat-voice", true, &mut faults);
            not_drawn(&seen, &["chat-send", "chat-send-circle", "chat-stop", "chat-stop-circle"], &format!("{width} points, at rest"));
        }
    })
    .unwrap();
    // A message written, as a person types it: Send is lit by it, in the place where the microphone was, with its disc; the bare microphone stands beside it and has no disc.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("hello", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 300.0] {
            let seen = look_at(window, cx, theme, width, "with a message written", "chat-send", true, &mut faults);
            not_drawn(&seen, &["chat-voice-circle", "chat-stop", "chat-stop-circle"], &format!("{width} points, with a message written"));
            assert!(seen.contains_key("chat-voice"), "{width} points: the bare microphone stands beside Send: {:?}", seen.keys().filter(|name| name.starts_with("chat-v")).collect::<Vec<_>>());
        }
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.empty = true;
        })
    })
    .unwrap();
    cx.run_until_parked();
    // The agent works and nothing is written: Stop is the light disc, of the size of Send's, in the box where Send was.
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 300.0] {
            let seen = look_at(window, cx, theme, width, "at work", "chat-stop", false, &mut faults);
            not_drawn(&seen, &["chat-send", "chat-send-circle", "chat-voice", "chat-voice-circle"], &format!("{width} points, at work"));
            assert!(crate::probe::drawn_of("chat-send").is_none(), "{width} points: Send is not drawn where Stop is");
        }
    })
    .unwrap();
    assert!(faults.is_empty(), "the round controls of the row are not what they are said to be:\n{}", faults.join("\n"));
}

/// Says in `faults` that the quad painted where `at` is has not the fill that `what` is to have.
fn want(faults: &mut Vec<String>, window: &Window, at: Box4, fill: gpui_kit::Hsla, what: &str) {
    match quad_at(window, at).and_then(|(_, painted)| painted) {
        Some(painted) if alike(painted, fill.to_rgb()) => {}
        other => faults.push(format!("{what}: painted {other:?}, and it is to be {:?}", fill.to_rgb())),
    }
}

/// Says in `faults` that something that shows is painted where `at` is, which is to be bare.
fn bare(faults: &mut Vec<String>, window: &Window, at: Box4, what: &str) {
    if let Some((_, Some(painted))) = quad_at(window, at).filter(|(_, painted)| painted.is_some_and(|painted| painted.a > 0.0)) {
        faults.push(format!("{what}: painted {painted:?}, and it is to be bare"));
    }
}

/// Holds the left button down on the middle of the box that is named `name`, and draws a frame.
fn press_on(window: &mut Window, cx: &mut App, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.render_frame(cx);
}

/// Lets the left button go far from every control, so that what was pressed is not clicked.
fn let_go_far_away(window: &mut Window, cx: &mut App) {
    let position = gpui_kit::point(px(1.0), px(1.0));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn the_discs_take_the_fills_of_the_pointer_from_the_boxes_that_are_clicked(cx: &mut TestAppContext) {
    // The disc that is seen is not the thing that is pressed: the `+` is the library's button that opens a list, and the microphone in Send's place is the round button of the one stop of
    // the Tab key, each in its box of 24. The disc takes the fill for a pointer that is on the box (pointed at) from the group that the box is, and the microphone's disc takes the press
    // from it too. The `+` has no held press to read: the library's popover opens the list on the press itself, and that button says `prevent_default`, which keeps a group behind it from
    // being pressed. The microphone's press is held and let go far away, so that nothing is clicked: a click on it asks whoever listens for dictation.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_rest());
    let theme = cx.update_window(handle, |_, _, cx| view.read(cx).theme).unwrap();
    let mut faults: Vec<String> = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        let seen = drawn_in(window, cx, 900.0);
        let (plus, mic) = (seen["chat-attach-circle"], seen["chat-voice-circle"]);
        let (plus_fills, mic_fills) = (attach_fills(&theme), send_colours(theme, true, false));
        // MENDED to the new fact: the `+` is a bare sign at rest and takes its fill only from the pointer (or the keyboard), where it had the quiet fill of the ladder at rest.
        bare(&mut faults, window, plus, "the `+` at rest");
        want(&mut faults, window, mic, mic_fills.fill, "the microphone at rest");

        // Pointed at, over the middle of the box that the window names for each.
        point_at(window, cx, "chat-attach");
        want(&mut faults, window, plus, plus_fills.hover, "the `+` pointed at");
        want(&mut faults, window, mic, mic_fills.fill, "the microphone while the pointer is on the `+`");
        point_at(window, cx, "chat-voice");
        want(&mut faults, window, mic, mic_fills.hover, "the microphone pointed at");
        bare(&mut faults, window, plus, "the `+` once the pointer has left it");

        // Pressed: the microphone's disc takes it from its box.
        press_on(window, cx, "chat-voice");
        want(&mut faults, window, mic, mic_fills.press, "the microphone pressed");
        let_go_far_away(window, cx);
        want(&mut faults, window, mic, mic_fills.fill, "the microphone once the press is let go");
    })
    .unwrap();
    assert!(faults.is_empty(), "the discs do not take the pointer's fills as they are said to:\n{}", faults.join("\n"));
}
