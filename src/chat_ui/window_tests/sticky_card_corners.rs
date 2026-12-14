//! The card that sticks to the top of the Thread keeps all of its paint inside its round corners (`b624`, `fix159` t1b; his screenshot of 2026-11-01, ledger row A542:
//! «у него почему то острые углы», its corners are sharp). The card is a box rounded to a card's corner (`Form::Card`), and an `overflow_hidden` in GPUI is a RECTANGULAR
//! mask: it does not round-clip its children. A child that is a plain rectangle and reaches a corner paints OUTSIDE the arc, in the little square that a round corner leaves
//! bare, and the card looks square there. The fade that once stood at the foot of the card was such a child, which ends in the card's own colour; the card has no fade now (the rows
//! pass under it and come out at an edge), and this file is mended to that fact: it no longer asks the fade to be painted, and it reads every quad that the card paints, not only a
//! gradient, at the four points that a round corner leaves bare.
//!
//! The test platform draws no picture, so what a person sees is read from what the window painted (`Window::painted_quads`), as `sticky_ground_glass.rs` reads it: a quad
//! paints at a point when the point is inside its box, inside the mask it was clipped to, and inside the arc of each corner that it rounds. That file reads the flat fills
//! of the card's own look; this one reads what is painted inside the card's box, at the four points that a round corner leaves bare.

use super::*;

/// A big message sent while a turn runs: his words are forty lines and the answer under them is long, so the card is up over it.
fn conversation() -> Vec<Event> {
    vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        Event::Said { text: format!("Answer\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(24)), fresh: true },
    ]
}

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// Whether the quad paints at the point `(x, y)` (points): inside its box, inside its mask, and inside the arc of each corner that it rounds.
fn paints_at(quad: &gpui_kit::Quad, scale: f32, x: f32, y: f32) -> bool {
    let inside = |bounds: gpui_kit::Bounds<gpui_kit::ScaledPixels>| {
        let (left, top) = (points(bounds.origin.x, scale), points(bounds.origin.y, scale));
        let (width, height) = (points(bounds.size.width, scale), points(bounds.size.height, scale));
        (x >= left && x < left + width && y >= top && y < top + height, (left, top, width, height))
    };
    let (in_mask, _) = inside(quad.content_mask.bounds);
    let (in_box, (left, top, width, height)) = inside(quad.bounds);
    if !in_mask || !in_box {
        return false;
    }
    let radius = |at: gpui_kit::ScaledPixels| points(at, scale);
    let corners = [
        (radius(quad.corner_radii.top_left), left, top, 1.0, 1.0),
        (radius(quad.corner_radii.top_right), left + width, top, -1.0, 1.0),
        (radius(quad.corner_radii.bottom_right), left + width, top + height, -1.0, -1.0),
        (radius(quad.corner_radii.bottom_left), left, top + height, 1.0, -1.0),
    ];
    corners.iter().all(|&(r, corner_x, corner_y, way_x, way_y)| {
        let (dx, dy) = ((x - corner_x) * way_x, (y - corner_y) * way_y);
        r <= 0.0 || dx >= r || dy >= r || (dx - r).powi(2) + (dy - r).powi(2) <= r * r
    })
}

/// The quads that the card paints: what is painted inside its box (its own fill, and what stands on it), in points. The ground of the stand under it is bigger than the card and is
/// not one of them; a quad that paints nothing is not either.
fn quads_of_the_card(window: &Window, scale: f32, card: (f32, f32, f32, f32)) -> Vec<gpui_kit::Quad> {
    let (x, y, w, h) = card;
    window
        .painted_quads()
        .into_iter()
        .filter(|quad| !quad.background.is_transparent())
        .filter(|quad| {
            let (left, top) = (points(quad.bounds.origin.x, scale), points(quad.bounds.origin.y, scale));
            let (quad_w, quad_h) = (points(quad.bounds.size.width, scale), points(quad.bounds.size.height, scale));
            left >= x - 0.5 && top >= y - 0.5 && left + quad_w <= x + w + 0.5 && top + quad_h <= y + h + 0.5
        })
        .collect()
}

/// The card of the Thread in `look`, `width` points wide, with the four points that its round corners leave bare, and what is painted at each of them.
fn corners_of_the_card(cx: &mut TestAppContext, width: f32, look: &str, theme: Theme) -> Vec<String> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, conversation());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(520.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.set_theme(theme, cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let card = frames_of(window, cx).get("chat-sticky-prompt").copied().unwrap_or_else(|| panic!("{look}, {width} wide: the big message sticks over the long answer"));
        let (x, y, w, h) = card;
        let scale = window.scale_factor();
        let quads = quads_of_the_card(window, scale, card);
        let mut wrong = Vec::new();
        if quads.is_empty() {
            wrong.push(format!("{look}, {width} wide: nothing is painted in the box of the card {card:?}, so the test reads nothing"));
        }
        let corners = [("top left", x + 1.0, y + 1.0), ("top right", x + w - 2.0, y + 1.0), ("bottom left", x + 1.0, y + h - 2.0), ("bottom right", x + w - 2.0, y + h - 2.0)];
        for (which, at_x, at_y) in corners {
            for quad in quads.iter().filter(|quad| paints_at(quad, scale, at_x, at_y)) {
                let (left, top) = (points(quad.bounds.origin.x, scale), points(quad.bounds.origin.y, scale));
                let (quad_w, quad_h) = (points(quad.bounds.size.width, scale), points(quad.bounds.size.height, scale));
                let round = points(quad.corner_radii.bottom_left, scale);
                wrong.push(format!(
                    "{look}, {width:.0} wide: a quad [{left:.0} {top:.0} {quad_w:.0}x{quad_h:.0}, bottom corner {round:.1}] paints at the {which} corner of the card ({at_x:.1}, {at_y:.1}), which the round corner leaves bare"
                ));
            }
        }
        wrong
    })
    .unwrap()
}

#[gpui_kit::test]
fn nothing_the_sticky_card_paints_reaches_the_bare_squares_of_its_round_corners(cx: &mut TestAppContext) {
    let looks = [
        ("dark", Theme::new(Appearance::Dark)),
        ("light", Theme::new(Appearance::Light)),
        ("dark on the glass", Theme::new(Appearance::Dark).glassy()),
        ("light on the glass", Theme::new(Appearance::Light).glassy()),
    ];
    let mut wrong = Vec::new();
    for width in [860.0, 520.0, 350.0] {
        for (look, theme) in looks {
            wrong.extend(corners_of_the_card(cx, width, look, theme));
        }
    }
    assert!(wrong.is_empty(), "{} places where the card of the Thread is square:\n{}", wrong.len(), wrong.join("\n"));
}
