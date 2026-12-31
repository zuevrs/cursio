//! Geometry for one transparent marks window. Desktop points start at the
//! primary display's upper left. Only the display frame counts upwards.
#![cfg(feature = "gui")]

use super::*;
use crate::screen::attended_ui::{Rect, hud::{Action, Marker}, visual::Badge};
use crate::screen::attended_visual::{
    canvas::{AnnotationScene, AnnotationShape},
    plan::{Point, SurfaceRect},
};
use crate::summon::Frame;
use gpui_kit::{Hsla, PathBuilder, canvas, point, px};

pub(super) struct OverlayPlan {
    border: Option<WindowBorder>,
    review: Option<CrosshairPlan>,
    annotations: Vec<AnnotationDraw>,
}

struct WindowBorder(Rect);

struct CrosshairPlan {
    target: Point,
    crop: Option<Rect>,
    drag: Option<Arrow>,
}

enum AnnotationDraw {
    Circle(Rect),
    Box(Rect),
    Arrow(Arrow),
    Label(Point, String),
}

#[derive(Debug, PartialEq)]
struct Arrow {
    from: Point,
    to: Point,
    wings: [Point; 2],
}

impl Arrow {
    fn new(from: Point, to: Point) -> Option<Self> {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy);
        if !length.is_finite() || length == 0.0 { return None; }
        let scale = (10.0 / length).min(0.5);
        let base = (to.0 - dx * scale, to.1 - dy * scale);
        let wings = [-0.5, 0.5].map(|side| (base.0 - side * dy * scale, base.1 + side * dx * scale));
        Some(Self { from, to, wings })
    }

    fn draw(self, ink: Hsla) -> impl IntoElement {
        canvas(|_, _, _| {}, move |bounds, (), window, _| {
            let at = |(x, y): Point| point(bounds.origin.x + px(x as f32), bounds.origin.y + px(y as f32));
            let mut path = PathBuilder::stroke(px(2.0));
            path.move_to(at(self.from));
            path.line_to(at(self.to));
            path.move_to(at(self.wings[0]));
            path.line_to(at(self.to));
            path.line_to(at(self.wings[1]));
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        }).absolute().size_full()
    }
}

fn rect(area: SurfaceRect) -> Rect {
    Rect::new(area.x, area.y, area.width, area.height)
}

/// Keep the caption on this display, even if the target straddles an edge.
/// The point itself must never be displaced to fit the caption.
fn caption_rect(display: Rect, target: Rect, width: f64) -> Rect {
    let (w, h) = (width.min(display.w), 26.0_f64.min(display.h));
    let x = if target.right() + 10.0 + w <= display.right() { target.right() + 10.0 }
        else { target.x - w - 10.0 };
    let y = if target.bottom() + 8.0 + h <= display.bottom() { target.bottom() + 8.0 }
        else { target.y - h - 8.0 };
    Rect::new(x, y, w, h).kept_inside(&display)
}

fn caption(marker: &Marker) -> String {
    match marker.kind {
        Action::Click if !marker.label.is_empty() => tr_f!("Clicking “{label}”", label = marker.label),
        Action::Click => tr!("Clicking…").to_owned(),
        Action::Type => tr!("Typing…").to_owned(),
        Action::Scroll => tr!("Scrolling…").to_owned(),
        Action::Read => tr!("Reading…").to_owned(),
        Action::Point => tr!("Pointing…").to_owned(),
    }
}

struct Feedback {
    target: Rect,
    center: Point,
    trail: Vec<Point>,
    pulse: Option<u64>,
}

impl Feedback {
    fn project(marker: &Marker, whole: &Frame, ceiling: f64, moves: bool) -> Option<Self> {
        let display = Rect::new(0.0, 0.0, whole.w, whole.h);
        let local = |r: &Rect| super::screen_strip::local(r, whole, ceiling);
        let target = local(&marker.rect.within(&marker.window)?);
        let center = (target.x + target.w / 2.0, target.y + target.h / 2.0);
        if !display.holds(center.0, center.1) { return None }
        let mut trail = Vec::new();
        if moves {
            for &(x, y) in marker.trail.iter().rev().take(6) {
                let p = local(&Rect::new(x, y, 1.0, 1.0));
                if !marker.window.holds(x, y) || !display.holds(p.x, p.y) { break }
                trail.push((p.x, p.y));
            }
        }
        Some(Self { target, center, trail, pulse: moves.then_some(marker.serial) })
    }

    fn draw(self, mut root: Div, theme: Theme, marker: &Marker, display: Rect, guide: bool) -> Div {
        let ink = if marker.kind == Action::Point { theme.waiting } else { theme.accent };
        let (x, y) = self.center;
        if !guide {
            let r = self.target;
            let highlight = Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0);
            if let Some(area) = highlight.within(&display) {
                root = root.child(placed(area).shaped(Form::Chip).border_1()
                    .border_color(ink.opacity(0.85)).bg(ink.opacity(0.06)));
            }
        }
        if let Some(serial) = self.pulse {
            let trail = self.trail;
            let ripple = div().absolute().size_full();
            root = root.child(widgets::eased(true, ripple, ("screen-action-pulse", serial), widgets::Motion::PULSE,
                move |mut layer, t| {
                    let radius = 9.0 + 15.0 * f64::from(t);
                    let ring = Rect::new(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
                    layer = layer.child(placed(ring).rounded_full().border_2().border_color(ink.opacity(0.6 * (1.0 - t))));
                    for (i, pair) in trail.windows(2).enumerate() {
                        let (a, b) = (pair[0], pair[1]);
                        let color = ink.opacity((1.0 - t) * (0.42 - i as f32 * 0.07));
                        let segment = canvas(|_, _, _| {}, move |bounds, (), window, _| {
                            let at = |(x, y): Point| point(bounds.origin.x + px(x as f32), bounds.origin.y + px(y as f32));
                            let mut path = PathBuilder::stroke(px(1.5));
                            path.move_to(at(a));
                            path.line_to(at(b));
                            if let Ok(path) = path.build() { window.paint_path(path, color); }
                        }).absolute().size_full();
                        layer = layer.child(segment).child(placed(Rect::new(b.0 - 2.0, b.1 - 2.0, 4.0, 4.0)).rounded_full().bg(color));
                    }
                    layer
                }));
        }
        let ring = placed(Rect::new(x - 8.0, y - 8.0, 16.0, 16.0)).rounded_full().border_2().border_color(ink);
        if guide { return root.child(ring) }
        let text = caption(marker);
        let width = (text.chars().count() as f64 * 7.5 + 22.0).clamp(82.0, 236.0);
        let pill = placed(caption_rect(display, self.target, width)).flex().items_center().justify_center()
            .overflow_hidden().shaped(Form::Round).bg(theme.card).edged(crate::design::edge_on(&theme, theme.card))
            .px(px(8.0)).child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text).child(text));
        root.child(named(ring, || "screen-mark-ring".into())).child(named(pill, || "screen-mark-card".into()))
    }
}

pub(super) fn feedback(root: Div, theme: Theme, marker: &Marker, whole: &Frame, ceiling: f64, guide: bool) -> Div {
    let Some(plan) = Feedback::project(marker, whole, ceiling, widgets::moves()) else { return root };
    plan.draw(root, theme, marker, Rect::new(0.0, 0.0, whole.w, whole.h), guide)
}

impl OverlayPlan {
    pub(super) fn reviewing(&self) -> bool { self.review.is_some() }

    pub(super) fn new(
        whole: &Frame, ceiling: f64, window_place: Option<Rect>, badge: Option<&Badge<'_>>, scene: &AnnotationScene,
    ) -> Self {
        let display = Rect::new(0.0, 0.0, whole.w, whole.h);
        let local = |r: Rect| super::screen_strip::local(&r, whole, ceiling);
        let visible = |r: Rect| local(r).within(&display);
        let project = |(x, y): Point| (x - whole.x, y - (ceiling - (whole.y + whole.h)));
        let border = window_place.and_then(visible).map(WindowBorder);
        // Never move an action to a different target when a display disappears.
        let review = badge.filter(|badge| window_place.is_some_and(|area| {
            area.holds(badge.crosshair.0, badge.crosshair.1)
                && badge.end.is_none_or(|(x, y)| area.holds(x, y))
        })).and_then(|badge| {
            let target = project(badge.crosshair);
            display.holds(target.0, target.1).then(|| CrosshairPlan {
                target,
                crop: visible(rect(badge.crop)),
                drag: badge.end.and_then(|end| Arrow::new(target, project(end))),
            })
        });
        let mut annotations = Vec::new();
        // The host invalidates the session on movement. Also suppress the
        // old scene in a paint queued before that invalidation reached GPUI.
        if let Some(bounds) = scene.bounds().filter(|bounds| window_place.is_some_and(|place| {
            place.x == bounds.x && place.y == bounds.y
                && (cfg!(windows) || (place.w == bounds.width && place.h == bounds.height))
        })) {
            let anchor = |p| bounds.point(p).ok().map(project);
            for shape in scene.shapes() {
                // Clip curved outlines and arrows at paint time so their geometry
                // survives an edge crossing without shifting the centre or tip.
                match shape {
                    AnnotationShape::Circle { center, radius_px } => {
                        let Some((x, y)) = anchor(*center) else { continue };
                        let r = f64::from(*radius_px);
                        let circle = Rect::new(x - r, y - r, r * 2.0, r * 2.0);
                        if circle.within(&display).is_some() {
                            annotations.push(AnnotationDraw::Circle(circle));
                        }
                    }
                    AnnotationShape::Box { rect: area } => {
                        if let Some(area) = visible(rect(*area)) {
                            annotations.push(AnnotationDraw::Box(area));
                        }
                    }
                    AnnotationShape::Arrow { from, to } => {
                        if let (Some(a), Some(b)) = (anchor(*from), anchor(*to))
                            && let Some(arrow) = Arrow::new(a, b)
                        {
                            annotations.push(AnnotationDraw::Arrow(arrow));
                        }
                    }
                    AnnotationShape::Label { at, text } => {
                        if let Some((x, y)) = anchor(*at)
                            && display.holds(x, y) && !text.trim().is_empty()
                        {
                            annotations.push(AnnotationDraw::Label((x, y), crate::graphemes::head(text, 120).to_owned()));
                        }
                    }
                }
            }
        }
        Self { border, review, annotations }
    }

    /// Append the existing guide and approval cards to this root, above the preview.
    pub(super) fn render(self, theme: Theme) -> Div {
        let mut root = div().relative().size_full().overflow_hidden();
        if let Some(WindowBorder(area)) = self.border {
            let frame = placed(area).border_1().border_color(theme.accent.opacity(0.78)).shaped(Form::Chip);
            root = root.child(widgets::eased(widgets::moves(), frame, "screen-window-frame", widgets::FADE,
                |frame, progress| frame.opacity(0.65 + 0.35 * progress)));
        }
        for mark in self.annotations {
            root = match mark {
                AnnotationDraw::Circle(area) => root.child(placed(area).rounded_full().border_2().border_color(theme.waiting)),
                AnnotationDraw::Box(area) => root.child(placed(area).border_2().border_color(theme.waiting)),
                AnnotationDraw::Arrow(arrow) => root.child(arrow.draw(theme.waiting)),
                AnnotationDraw::Label((x, y), text) => {
                    let card = div().absolute().left(px(x as f32)).top(px(y as f32)).shaped(Form::Chip)
                        .bg(theme.card).edged(crate::design::edge_on(&theme, theme.card))
                        .text_color(theme.text).text_size(px(12.0)).px(px(6.0)).py(px(3.0))
                        .child(SharedString::from(text));
                    root.child(named(card, || "screen-mark-card".to_owned()))
                }
            };
        }
        if let Some(review) = self.review {
            let ink = theme.danger;
            if let Some(crop) = review.crop {
                root = root.child(placed(crop).shaped(Form::Chip).border_1().border_color(ink.opacity(0.6)));
            }
            if let Some(arrow) = review.drag {
                root = root.child(arrow.draw(ink));
            }
            let (x, y) = review.target;
            let halo = placed(Rect::new(x - 11.0, y - 11.0, 22.0, 22.0)).rounded_full().border_1().border_color(theme.card);
            let ring = placed(Rect::new(x - 10.0, y - 10.0, 20.0, 20.0)).rounded_full().border_2().border_color(ink);
            root = root.child(halo);
            root = root.child(named(ring, || "screen-mark-ring".to_owned()));
            // Leave the actual control visible through the centre of the sight.
            for offset in [-14.0, 6.0] {
                root = root.child(placed(Rect::new(x + offset, y - 1.0, 8.0, 2.0)).bg(ink))
                    .child(placed(Rect::new(x - 1.0, y + offset, 2.0, 8.0)).bg(ink));
            }
        }
        named(root, || "screen-marks".to_owned())
    }
}

fn placed(area: Rect) -> Div {
    div().absolute().left(px(area.x as f32)).top(px(area.y as f32)).w(px(area.w as f32)).h(px(area.h as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::attended_visual::plan::NormPoint;

    #[test]
    fn captions_fit_even_on_a_tiny_display_at_every_edge() {
        for display in [Rect::new(0.0, 0.0, 960.0, 400.0), Rect::new(0.0, 0.0, 35.0, 18.0)] {
            for x in [0.0, display.w - 1.0] {
                for y in [0.0, display.h - 1.0] {
                    let card = caption_rect(display, Rect::new(x, y, 1.0, 1.0), 240.0);
                    assert_eq!(card.within(&display), Some(card));
                }
            }
        }
    }

    #[test]
    fn a_trail_does_not_jump_across_displays_or_animate_with_reduced_motion() {
        let whole = Frame { x: -200.0, y: 0.0, w: 200.0, h: 200.0 };
        let marker = Marker {
            kind: Action::Point, label: String::new(), window: Rect::new(-200.0, 0.0, 300.0, 200.0),
            rect: Rect::new(-150.0, 10.0, 20.0, 20.0), at: std::time::Instant::now(), serial: 8,
            trail: vec![(-40.0, 0.0), (12.0, 10.0), (-120.0, 40.0), (-140.0, 20.0)],
        };
        let animated = Feedback::project(&marker, &whole, 200.0, true).unwrap();
        assert_eq!(animated.trail, [(60.0, 20.0), (80.0, 40.0)]);
        let still = Feedback::project(&marker, &whole, 200.0, false).unwrap();
        assert!(still.trail.is_empty() && still.pulse.is_none());
        assert_eq!(still.center, animated.center);
    }

    #[test]
    fn window_frame_follows_the_display_and_clips_at_its_edges() {
        let whole = Frame { x: -800.0, y: 600.0, w: 800.0, h: 400.0 };
        let scene = AnnotationScene::default();
        let frame = |r| OverlayPlan::new(&whole, 600.0, Some(r), None, &scene).border.map(|b| b.0);
        assert_eq!(frame(Rect::new(-780.0, -350.0, 40.0, 30.0)), Some(Rect::new(20.0, 50.0, 40.0, 30.0)));
        assert_eq!(frame(Rect::new(-820.0, -410.0, 60.0, 30.0)), Some(Rect::new(0.0, 0.0, 40.0, 20.0)));
        assert_eq!(frame(Rect::new(10.0, 10.0, 20.0, 20.0)), None);
    }

    #[test]
    fn normalized_anchors_and_desktop_boxes_share_one_projection() {
        let whole = Frame { x: -200.0, y: 0.0, w: 200.0, h: 200.0 };
        let bounds = SurfaceRect { x: -180.0, y: 40.0, width: 100.0, height: 80.0 };
        let mut scene = AnnotationScene::default();
        scene.append_annotations(bounds, vec![
            AnnotationShape::Box { rect: bounds },
            AnnotationShape::Arrow { from: NormPoint { u: 0.0, v: 0.0 }, to: NormPoint { u: 0.5, v: 0.5 } },
        ]).unwrap();
        // Projections require a live placement matching the approved frame.
        let plan = OverlayPlan::new(&whole, 200.0, Some(rect(bounds)), None, &scene);
        let moved = Rect::new(-170.0, 40.0, 100.0, 80.0);
        for place in [None, Some(moved)] {
            assert!(OverlayPlan::new(&whole, 200.0, place, None, &scene).annotations.is_empty());
        }
        let [AnnotationDraw::Box(area), AnnotationDraw::Arrow(arrow)] = plan.annotations.as_slice() else { panic!() };
        assert_eq!(arrow.from, (area.x, area.y));
        assert_eq!(arrow.to, (70.0, 80.0));
    }

    #[test]
    fn short_reverse_drag_keeps_both_wings_behind_the_tip() {
        let arrow = Arrow::new((2.0, 7.0), (2.0, 3.0)).unwrap();
        let [a, b] = arrow.wings;
        assert!(a.1 > arrow.to.1 && a.1 < arrow.from.1);
        assert_eq!(a.1, b.1);
        assert!((a.0 - arrow.to.0) * (b.0 - arrow.to.0) < 0.0);
        assert_eq!(Arrow::new(arrow.to, arrow.to), None);
    }
}
