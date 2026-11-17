//! The field's fill while the agent works, as the window paints it (his A964e, the board's b2306): the fill steps back from the field's ground to `field::working::fill` when the agent starts,
//! and comes back when it is done, each way eased in the time of the ring (`widgets::Dur::FAST`) on the clock that every motion reads. The fill is a layer under the card, as big as the card: this
//! reads the quads that were painted where the field's box is, at the usual width and at 300 points, at rest, at the first frame of each change (where the ease has not begun), half way and at the
//! end. The strip that stands on the field while the agent works has the same fill, so that the two are one block (`foot_chips::line`).

use super::composer_axis::drawn_in;
use super::*;

type Box4 = (f32, f32, f32, f32);

/// What the window painted where this box is, as the solid fills of its quads (the ring's quad has none).
fn fills_at(window: &Window, at: Box4) -> Vec<gpui_kit::Rgba> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    window
        .painted_quads()
        .into_iter()
        .filter(|quad| {
            let bounds = quad.bounds;
            near(points(bounds.origin.x), at.0) && near(points(bounds.origin.y), at.1) && near(points(bounds.size.width), at.2) && near(points(bounds.size.height), at.3)
        })
        .filter_map(|quad| quad.background.as_solid().map(|fill| fill.to_rgb()))
        .collect()
}

fn alike(a: gpui_kit::Rgba, b: gpui_kit::Rgba) -> bool {
    (a.r - b.r).abs() <= 0.01 && (a.g - b.g).abs() <= 0.01 && (a.b - b.b).abs() <= 0.01
}

/// Whether `fill` lies between `from` and `to` (and is neither of them), on the channel that they differ most in.
fn between(fill: gpui_kit::Rgba, from: gpui_kit::Rgba, to: gpui_kit::Rgba) -> bool {
    let channel = |colour: gpui_kit::Rgba| [colour.r, colour.g, colour.b];
    let (from_c, to_c, fill_c) = (channel(from), channel(to), channel(fill));
    let most = (0..3).max_by(|&a, &b| (from_c[a] - to_c[a]).abs().total_cmp(&(from_c[b] - to_c[b]).abs())).unwrap();
    let (low, high) = (from_c[most].min(to_c[most]), from_c[most].max(to_c[most]));
    fill_c[most] > low + 0.0005 && fill_c[most] < high - 0.0005
}

/// An agent that answered once and has nothing at work.
fn at_rest() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-working-fill".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What the field is painted with in a frame at `width` that has been drawn until it settles (`drawn_in` lets every ease end): every fill painted where the box named `chat-field` is.
fn settled(window: &mut Window, cx: &mut App, width: f32) -> Vec<gpui_kit::Rgba> {
    let seen = drawn_in(window, cx, width);
    fills_at(window, seen["chat-field"])
}

#[gpui_kit::test]
fn the_fill_of_the_field_steps_back_while_the_agent_works_and_comes_back_each_way_with_an_ease(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_rest());
    let theme = cx.update_window(handle, |_, _, cx| view.read(cx).theme).unwrap();
    let (rest, back) = (field_ground(theme).to_rgb(), field::working::fill(theme).to_rgb());
    assert!(!alike(rest, back), "the step is a step: {rest:?} and {back:?}");
    let mut faults = Vec::new();
    let mut check = |when: &str, painted: Vec<gpui_kit::Rgba>, wants: &dyn Fn(gpui_kit::Rgba) -> bool, what: &str| {
        if !painted.iter().any(|fill| wants(*fill)) {
            faults.push(format!("{when}: no quad of the field's box is {what}; the quads are {painted:?}"));
        }
    };
    let settled_at = |cx: &mut TestAppContext, width: f32| cx.update_window(handle, |_, window, cx| settled(window, cx, width)).unwrap();
    // At rest: the field's ground. The window ends at the usual width, where the frames of the change are read.
    for width in [300.0f32, 900.0] {
        check(&format!("{width} points, at rest"), settled_at(cx, width), &|fill| alike(fill, rest), "the field's ground");
    }
    let field_box = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)["chat-field"]).unwrap();
    // One frame as it is drawn, with no time passing and nothing settled: what a person sees in the frame that something changed in.
    let frame = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            fills_at(window, field_box)
        })
        .unwrap()
    };
    // The agent starts a turn. The frame of the change has the fill it had (the ease has not begun), a moment later it is between the two, and at the end it is the stepped one.
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    let eases = crate::widgets::moves();
    check("the frame the agent starts in", frame(cx), &|fill| alike(fill, if eases { rest } else { back }), if eases { "still the field's ground" } else { "the stepped fill at once" });
    if eases {
        crate::widgets::advance_clock(crate::widgets::Dur::FAST / 10);
        check("a moment after the agent started", frame(cx), &|fill| between(fill, rest, back), "between the ground and the stepped fill");
    }
    for width in [900.0f32, 300.0] {
        check(&format!("{width} points, while the agent works"), settled_at(cx, width), &|fill| alike(fill, back), "the stepped fill");
    }
    // The agent is done: the other way.
    let field_box = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)["chat-field"]).unwrap();
    let frame = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            fills_at(window, field_box)
        })
        .unwrap()
    };
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Said { text: "ready".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    check("the frame the agent ends in", frame(cx), &|fill| alike(fill, if eases { back } else { rest }), if eases { "still the stepped fill" } else { "the ground at once" });
    if eases {
        crate::widgets::advance_clock(crate::widgets::Dur::FAST / 10);
        check("a moment after the agent ended", frame(cx), &|fill| between(fill, back, rest), "between the stepped fill and the ground");
    }
    for width in [900.0f32, 300.0] {
        check(&format!("{width} points, the agent done"), settled_at(cx, width), &|fill| alike(fill, rest), "the field's ground");
    }
    assert!(faults.is_empty(), "the field's fill does not step back and return as it should:\n{}", faults.join("\n"));
}
