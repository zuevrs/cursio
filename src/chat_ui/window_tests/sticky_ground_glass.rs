//! The card that sticks to the top of the Thread, over a pane that is see-through (`fix39_sticky_ground_glass`, found by the owner on 2026-10-23 in a
//! picture of the glass in the light look, and `fix50_sticky_ground_light`, the same fault in plain Light). The card stood on a block of the pane's
//! colour that was SOLID (`chat-sticky-ground`, filled with the terminal's background), while the pane round it is not solid: on the glass it
//! lets the desktop through, and in a plain look the card of the pane is only 0.74 (light) or 0.78 (dark) of itself over the window, so the pane is
//! not the terminal's own colour (`Theme::pane_is_see_through` is the one name for the fact). The block showed as a square at the four corners of
//! the rounded card, in the eight points of air over it and in the four between the card and the drawer of to-dos.
//!
//! The test platform draws no picture, so what a person sees is read from what the window painted (`Window::painted_quads`), laid one over
//! another the way the screen does it. Where the pane is see-through, a point of the air over the card, of the four between the card and the
//! drawer, and of a corner that a rounded box leaves bare must be bare: nothing of the Thread's own on it, so that the pane's own colour is what
//! shows. A row of the list that would be drawn there is cut where the stand ends instead (`cursor::shown_rows`). Where the card of the pane is
//! SOLID nothing changes: the stand is one solid quad of the pane's colour, as it always was, and that is pinned too. Only fills are read: the
//! fade inside the card (a gradient of its own) is the card's look and is not what this is about.

use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};
use crate::probe;

/// The window: shorter than the answers, so that the list is read in the middle of one.
pub(super) const WINDOW: (f32, f32) = (860.0, 520.0);
/// How far a turn of the wheel takes the reader. It divides no height a row has, so that the top of a box of code is in every place of the air in turn.
pub(super) const STEP: f32 = 29.0;
pub(super) const STEPS: usize = 46;

/// Three turns, each with an answer of paragraphs and fenced code (a block of code is a solid box of its own tone: what would show under the
/// card if the stand did not hide it), and the drawer of to-dos when `todos`.
pub(super) fn conversation(todos: bool) -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..3 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing, and show the code"), queued: false, files: Vec::new() });
        let mut text = format!("Answer {turn}\n\n");
        for part in 0..8 {
            text.push_str(&format!("A paragraph of the answer, part {part}, which goes on a little.\n\n```rust\nfn part_{part}() {{\n    let x = {part};\n}}\n```\n\n"));
        }
        said.push(Event::Said { text, fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    if todos {
        let todo = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
        let tasks = vec![todo("Split the lexer", TodoStatus::InProgress), todo("Add the tests", TodoStatus::Pending)];
        said.push(Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks }] });
    }
    said
}

/// The looks, each with what its stand must be, said here by hand and not asked of the theme: the light and the dark on the glass and not (the
/// card of a plain look is 0.74 and 0.78 of itself, so the pane is see-through in all four: the stand has no fill and the rows are cut at its
/// foot), two schemes that are worked out from a palette and not written by hand (nothing is special to Cursio's own two), and the same light
/// and dark with a card that is made SOLID, the one pane that a solid ground is the pane itself: its stand keeps its fill and its rows.
pub(super) fn looks() -> Vec<(&'static str, Theme, bool)> {
    let solid_card = |theme: Theme| Theme { card: gpui_kit::Hsla { a: 1.0, ..theme.card }, ..theme };
    let scheme = |id: &str| Theme::from_scheme(crate::theme::schemes::find(id).expect("a scheme of the catalogue"));
    vec![
        ("light on the glass", Theme::new(Appearance::Light).glassy(), true),
        ("dark on the glass", Theme::new(Appearance::Dark).glassy(), true),
        ("light", Theme::new(Appearance::Light), true),
        ("dark", Theme::new(Appearance::Dark), true),
        ("solarized light", scheme("solarized-light"), true),
        ("tokyo night", scheme("tokyo-night"), true),
        ("light with a solid card", solid_card(Theme::new(Appearance::Light)), false),
        ("dark with a solid card", solid_card(Theme::new(Appearance::Dark)), false),
    ]
}

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// What the last frame painted, as the screen shows it, over nothing: the colour at a point (red, green, blue, each times the alpha, and the
/// alpha) from the solid quads laid one over another in the order they were painted. A quad counts where the mask it was clipped to holds the
/// point and its own box does, as far as its rounded corners leave it.
struct Frame {
    scale: f32,
    /// The window's size in points: the quad that is as big is the window's own ground (the kit's `Root` paints the theme's background over all of
    /// it, solid in a test and see-through in the app on the glass), which is not the Thread's and is left out.
    window: (f32, f32),
    quads: Vec<gpui_kit::Quad>,
}

impl Frame {
    fn of(window: &Window) -> Frame {
        let mut quads = window.painted_quads();
        quads.sort_by_key(|quad| quad.order);
        let size = window.viewport_size();
        Frame { scale: window.scale_factor(), window: (f32::from(size.width), f32::from(size.height)), quads }
    }

    /// Whether the quad is the window's own ground: it covers all of the window.
    fn is_the_windows(&self, quad: &gpui_kit::Quad) -> bool {
        let (left, top, width, height) = self.within(quad.bounds);
        left <= 0.5 && top <= 0.5 && width >= self.window.0 - 0.5 && height >= self.window.1 - 0.5
    }

    /// The box `(left, top, width, height)` in points.
    fn within(&self, bounds: gpui_kit::Bounds<gpui_kit::ScaledPixels>) -> (f32, f32, f32, f32) {
        let scale = self.scale;
        (points(bounds.origin.x, scale), points(bounds.origin.y, scale), points(bounds.size.width, scale), points(bounds.size.height, scale))
    }

    /// Whether the quad is drawn at the point: inside its box, and inside the quarter of a circle in each corner that is rounded.
    fn covers(&self, quad: &gpui_kit::Quad, x: f32, y: f32) -> bool {
        let (left, top, width, height) = self.within(quad.bounds);
        if x < left || x >= left + width || y < top || y >= top + height {
            return false;
        }
        let radius = |at: gpui_kit::ScaledPixels| points(at, self.scale);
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

    fn colour_at(&self, x: f32, y: f32) -> [f32; 4] {
        let mut under = [0.0f32; 4];
        for quad in &self.quads {
            let (left, top, width, height) = self.within(quad.content_mask.bounds);
            if x < left || x >= left + width || y < top || y >= top + height || self.is_the_windows(quad) || !self.covers(quad, x, y) {
                continue;
            }
            if let Some(fill) = quad.background.as_solid() {
                let gpui_kit::Rgba { r, g, b, a } = fill.to_rgb();
                for (below, now) in under.iter_mut().zip([r * a, g * a, b * a, a]) {
                    *below = now + *below * (1.0 - a);
                }
            }
        }
        under
    }

    /// Who draws at a point, for a message: the solid quads that cover it, the box of each and its alpha.
    fn who_covers(&self, x: f32, y: f32) -> String {
        let mut who = Vec::new();
        for quad in &self.quads {
            let (left, top, width, height) = self.within(quad.content_mask.bounds);
            if x < left || x >= left + width || y < top || y >= top + height || self.is_the_windows(quad) || !self.covers(quad, x, y) {
                continue;
            }
            if let Some(fill) = quad.background.as_solid() {
                let (l, t, w, h) = self.within(quad.bounds);
                who.push(format!("[{l:.0} {t:.0} {w:.0}x{h:.0} alpha {:.2} masked from {:.0}]", fill.a, top));
            }
        }
        who.join(" ")
    }

    /// How many solid boxes reach up over `foot` (the foot of the stand) and are cut AT it: where they are drawn is not above it, and it is as
    /// much of them as is hidden by the stand and no more (a foot measured too low would hide a line of the answer that is to be read).
    fn cut_at(&self, foot: f32) -> usize {
        self.quads
            .iter()
            .filter(|quad| quad.background.as_solid().is_some_and(|fill| fill.a > 0.99) && !self.is_the_windows(quad))
            .filter(|quad| {
                let (_, top, _, height) = self.within(quad.bounds);
                let (_, shown, _, _) = self.within(quad.content_mask.bounds);
                top < foot - 1.0 && top + height > foot + 1.0 && (shown - foot).abs() < 0.5
            })
            .count()
    }
}

/// What the colour of a point is when it is the pane's own ground, solid.
fn solid(colour: gpui_kit::Hsla) -> [f32; 4] {
    let gpui_kit::Rgba { r, g, b, a } = colour.to_rgb();
    [r * a, g * a, b * a, a]
}

fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.004)
}

/// A turn of the wheel over the list: `up` points towards the start of the Thread.
pub(super) fn wheel(window: &mut Window, cx: &mut App, up: f32) {
    let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(430.0), px(260.0)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(event, cx);
}

/// Frames until the list has settled (what sticks is made of what the frame before drew), then the boxes of the last one.
pub(super) fn frames(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The points that must be bare on the glass round what sticks: in the air over the first of the stand's boxes, between the card and the
/// drawer, and just inside the corners of each box that a rounded box leaves bare, with what each is.
fn round_the_stand(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<(String, f32, f32)> {
    let stand = boxes["chat-sticky-ground"];
    let (card, drawer) = (boxes.get("chat-sticky-prompt").copied(), boxes.get("chat-todos-drawer").copied());
    let first = card.or(drawer).expect("a stand has a card or a drawer");
    let across = [0.02, 0.25, 0.5, 0.75, 0.98];
    let mut at = Vec::new();
    // Mended to the new fact: the next message pushes the card up as it comes (`stand::pin_of`), and while it does the card is as high as the stand or higher, there is no air over it, and
    // what is over the list there is the card itself; so the points of the air are asked only where there is some, and no point is asked that is not over the list.
    let air_over_it = first.1 - stand.1 > 1.0;
    for fraction in across {
        let x = stand.0 + stand.2 * fraction;
        for (what, y) in [("the top of the air", stand.1 + 0.5), ("the middle of the air", (stand.1 + first.1) / 2.0), ("the foot of the air", first.1 - 0.5)] {
            if air_over_it {
                at.push((format!("{what} at {:.0}% across", fraction * 100.0), x, y));
            }
        }
    }
    if let (Some(card), Some(drawer)) = (card, drawer) {
        for fraction in across {
            at.push((format!("the gap under the card at {:.0}% across", fraction * 100.0), card.0 + card.2 * fraction, (card.1 + card.3 + drawer.1) / 2.0));
        }
    }
    for (name, boxed) in [("the card", card), ("the drawer", drawer)] {
        let Some((x, y, w, h)) = boxed else { continue };
        let corners = [("top left", x + 1.0, y + 1.0), ("top right", x + w - 2.0, y + 1.0), ("bottom left", x + 1.0, y + h - 2.0), ("bottom right", x + w - 2.0, y + h - 2.0)];
        for (which, at_x, at_y) in corners {
            at.push((format!("the {which} corner of {name}"), at_x, at_y));
        }
    }
    at.retain(|(_, _, y)| *y >= stand.1);
    at
}

/// One look, with the list read from its end up to its start, a turn of the wheel at a time: `Err` says the first thing that was not as it
/// must be, so that a run tells every look that is wrong and not only the first.
fn read_look(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, todos: bool, look: &str, theme: Theme, see_through: bool) -> Result<(), String> {
    // What the window asks the theme and what this look is said to be by hand must be the same fact, or the rest says nothing about the window.
    if theme.pane_is_see_through() != see_through {
        return Err(format!("{look}: `Theme::pane_is_see_through` says {}, and the look is said by hand to be {see_through}", theme.pane_is_see_through()));
    }
    view.update(cx, |view, cx| view.set_theme(theme, cx));
    view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
    let (mut stood, mut with_drawer, mut with_both, mut cut) = (0, 0, 0, 0);
    for step in 0..STEPS {
        if step > 0 {
            wheel(window, cx, STEP);
        }
        let boxes = frames(window, cx);
        if !boxes.contains_key("chat-sticky-ground") {
            continue;
        }
        stood += 1;
        with_drawer += usize::from(boxes.contains_key("chat-todos-drawer"));
        with_both += usize::from(boxes.contains_key("chat-todos-drawer") && boxes.contains_key("chat-sticky-prompt"));
        let frame = Frame::of(window);
        let stand = boxes["chat-sticky-ground"];
        cut += frame.cut_at(stand.1 + stand.3);
        for (what, x, y) in round_the_stand(&boxes) {
            let seen = frame.colour_at(x, y);
            if see_through && seen[3] >= 0.01 {
                return Err(format!(
                    "{look}, step {step}: {what} ({x:.1}, {y:.1}) is covered by something of the Thread's own, alpha {:.2} {seen:?}: where the pane is see-through its own colour is what shows there; drawn there: {}",
                    seen[3],
                    frame.who_covers(x, y)
                ));
            }
            if !see_through && !same(seen, solid(pane(theme))) {
                return Err(format!(
                    "{look}, step {step}: {what} ({x:.1}, {y:.1}) is not the pane's own solid ground, as it always was: {seen:?}; drawn there: {}",
                    frame.who_covers(x, y)
                ));
            }
        }
    }
    eprintln!("{look}: a stand at {stood} of {STEPS} places, the drawer with it at {with_drawer}, both card and drawer at {with_both}, {cut} boxes cut at the foot");
    if stood < 25 {
        return Err(format!("{look}: a stand was there at {stood} of {STEPS} places: the test looked at too few"));
    }
    if todos && with_both < 15 {
        return Err(format!("{look}: the card and the drawer were both there at {with_both} places ({with_drawer} with a drawer): too few for the gap between them"));
    }
    // What keeps the rows from showing where the stand is: they are cut at its foot. If none were, the points above were bare only because no row
    // came by, and the test would say nothing. A stand with a solid ground hides them itself, so they are laid out and painted whole, as they always were.
    if see_through && cut < 5 {
        return Err(format!("{look}: only {cut} boxes of the list were cut at the foot of the stand: the rows never passed under it"));
    }
    if !see_through && cut != 0 {
        return Err(format!("{look}: a stand with a solid ground cuts no row at its foot, {cut} were"));
    }
    Ok(())
}

/// The list read from its end up to its start in each of the looks.
fn read_up(cx: &mut TestAppContext, todos: bool) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, conversation(todos));
    let broken = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(WINDOW.0), px(WINDOW.1)));
            window.bounds_changed(cx);
            looks().into_iter().filter_map(|(look, theme, see_through)| read_look(window, cx, &view, todos, look, theme, see_through).err()).collect::<Vec<_>>()
        })
        .unwrap();
    assert!(broken.is_empty(), "{} of {} looks are not as they must be:\n{}", broken.len(), looks().len(), broken.join("\n"));
}

#[gpui_kit::test]
fn where_the_pane_is_see_through_nothing_of_the_thread_is_solid_in_the_air_over_the_sticky_card_or_at_its_corners(cx: &mut TestAppContext) {
    read_up(cx, false);
}

#[gpui_kit::test]
fn where_the_pane_is_see_through_nothing_of_the_thread_is_solid_between_the_sticky_card_and_the_drawer_of_to_dos(cx: &mut TestAppContext) {
    read_up(cx, true);
}
