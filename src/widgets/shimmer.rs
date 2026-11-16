//! The word that shimmers while an agent works (`Shimmer`), drawn at the pace of the eye and not at the pace of the display (fix104 g1).
//!
//! The component library's `ShimmerText` asked for a frame at every refresh of the display for as long as the word was on the screen: 60 a
//! second on most screens and 120 on a ProMotion one, for a band of light that changes its place 22 times in the 900 ms of its sweep. A
//! Thread at work has one such word in the strip over the field, one for the line at its end, one for each tool that runs and one for
//! the thought, and all of them redrew the whole view that they sit in. This is the same word with the same look (the sweep and the rest of
//! `shimmer_phase`, the spread of `SHIMMER_SPREAD`, the weight that the caller gives it) whose frames are asked for by a timer,
//! `SHIMMER_FPS` times a second, as the breathing dot's are (`pulse`).
//!
//! What is the library's is how the band is painted: the word is laid out by `StyledText` and the glyphs are painted again, lighter,
//! under twelve nested content masks that give the band its soft edge (`gpui-component` 0.7.3, `src/shimmer.rs`, Apache-2.0). That part is
//! kept as it is, so that the word looks as it did, and only what it is told is Cursio's: where the band is is read from the one clock that
//! every motion of the window reads (`widgets::clock_elapsed`, so that every shimmer on the screen and the skeleton's bars pass at one
//! time, and a script that steps the clock by hand sees the band where the clock says), and the frames are asked for by `pace`.
//!
//! Where motion is not wanted (`moves`) the word is plain text, the one that every site drew before and still draws for itself.

use super::{Dur, SHIMMER_SPREAD, clock_elapsed, moves, shimmer_phase, step_mode};
use gpui_kit::component::{ActiveTheme as _, Colorize as _, StyledExt as _};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId,
    LineLayout, ParentElement as _, Pixels, Point, RenderOnce, SharedString, StyleRefinement, Styled, StyledText, TextAlign, Window, WrapBoundary,
    div, point, px, size,
};

/// How many times a second a frame is asked for the shimmer: the rate of the breathing dot (`Motion::PULSE_FPS`), which is about 22 places
/// of the band in the 900 ms of a sweep, a step of 42 ms that the eye takes for a glide. A display that refreshes 120 times a second is not
/// asked for 120.
pub const SHIMMER_FPS: f32 = 24.0;

/// The nested masks that make the band soft: the outer one is the whole band at a faint strength and each inner one narrower, so that the
/// strength is at its peak in the middle and falls away to nothing at the edges.
const LAYERS: usize = 12;

/// How far the lightness of the text may be from the colour that the band goes to before the band would not be seen: a band of the text's
/// own colour is nothing, so it is taken toward the other end then.
const MIN_HIGHLIGHT_LIGHTNESS_GAP: f32 = 0.1;

/// The animation that asks for the frames of what shimmers: one `Dur::SHIMMER` long, repeated, and asked for by a timer at `SHIMMER_FPS` and
/// not at each refresh of the display. What it hangs on is drawn from the clock (`shimmer_phase(clock_elapsed())`), not from the delta of
/// the animation, so that every shimmer on the screen is in step and a run that steps the clock by hand is on the clock it steps.
pub fn pace() -> Animation {
    Animation::new(Dur::SHIMMER).repeat().with_max_fps(super::Motion::paced(SHIMMER_FPS))
}

/// Where the band is along its sweep now, by the motion clock (`0.0..=1.0`; at both ends of it none of the band is over the word).
fn sweep() -> f32 {
    shimmer_phase(clock_elapsed())
}

/// A word that shimmers while it is on the screen and motion is wanted. It is the library's `ShimmerText` in what the five places of the
/// Thread need of it (the text, an id, the weight and the other style the caller gives), at the sweep, the rest and the spread of
/// `shimmer_phase` and `SHIMMER_SPREAD`, asked for at `SHIMMER_FPS`.
#[derive(IntoElement)]
pub struct Shimmer {
    text: SharedString,
    style: StyleRefinement,
    id: Option<ElementId>,
}

impl Shimmer {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), style: StyleRefinement::default(), id: None }
    }

    /// What tells this shimmer from the others of the window, where two of them say the same word.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl Styled for Shimmer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How a shimmer is drawn at a moment: as plain text, with the band where a clock that a script steps by hand says, or with the band where the
/// clock of the window says and the frames asked for by a timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// Where motion is not wanted: the word, with no band and no frame asked for.
    Plain,
    /// `CURSIO_MOTION=step`: the band is where the stepped clock says and nothing asks for a frame, as the script draws its own: a timer of the
    /// wall clock would be nobody's time there.
    Stepped,
    /// The band is where the window's clock says, and a timer asks for the frames, `SHIMMER_FPS` of the second.
    Paced,
}

/// How a shimmer is drawn in this run, now.
pub(super) fn how_now() -> How {
    if !moves() {
        How::Plain
    } else if step_mode() {
        How::Stepped
    } else {
        How::Paced
    }
}

impl Shimmer {
    /// The word as `how` says, which a test can ask for in each of the three (a run is in one only).
    pub(super) fn dressed(self, how: How, cx: &App) -> AnyElement {
        let id = self.id.unwrap_or_else(|| self.text.clone().into());
        let container = div().min_w_0().refine_style(&self.style);
        if how == How::Plain {
            return container.child(StyledText::new(self.text)).into_any_element();
        }
        let tokens = cx.theme().semantic_tokens();
        let glyphs = Glyphs {
            text: StyledText::new(self.text),
            background: tokens.colors.background,
            foreground: tokens.colors.foreground,
            dark: cx.theme().is_dark(),
            phase: sweep(),
        };
        if how == How::Stepped {
            return container.child(glyphs).into_any_element();
        }
        container
            .child(glyphs.with_animation(id, pace(), |mut glyphs, _| {
                glyphs.phase = sweep();
                glyphs
            }))
            .into_any_element()
    }
}

impl RenderOnce for Shimmer {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.dressed(how_now(), cx)
    }
}

/// The word and its band: `StyledText` lays the word out (so that wrapping, truncating, the inherited type and GPUI's cache of glyphs are
/// what they are for any text) and the band is painted over what it drew.
struct Glyphs {
    text: StyledText,
    background: Hsla,
    foreground: Hsla,
    dark: bool,
    phase: f32,
}

#[cfg(test)]
thread_local! {
    /// The place of the band at each paint of a `Shimmer` of this thread (a window test reads it: the text system of the test platform lays
    /// no glyphs out, so the band itself cannot be seen there).
    static PAINTED: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The places of the band at each paint of a `Shimmer` on this thread since the last call, oldest first.
#[cfg(test)]
pub(crate) fn painted() -> Vec<f32> {
    PAINTED.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

#[cfg(test)]
thread_local! {
    /// Where the word stood (the left and the top of its box, in points) at each paint of a `Shimmer` of this thread: a window test counts the words by where they
    /// are, because a word can be painted more than once in a frame and then stands in the same place each time.
    static PAINTED_AT: std::cell::RefCell<Vec<(f32, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Where the words stood at each paint of a `Shimmer` on this thread since the last call, oldest first.
#[cfg(test)]
pub(crate) fn painted_at() -> Vec<(f32, f32)> {
    PAINTED_AT.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

impl Glyphs {
    fn paint_highlight(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        #[cfg(test)]
        PAINTED.with(|painted| painted.borrow_mut().push(self.phase));
        #[cfg(test)]
        PAINTED_AT.with(|painted| painted.borrow_mut().push((f32::from(bounds.origin.x), f32::from(bounds.origin.y))));
        let masks = std::array::from_fn::<_, LAYERS, _>(|layer| band_bounds(bounds, self.phase, SHIMMER_SPREAD, layer).map(|bounds| ContentMask { bounds }));
        if masks.iter().all(Option::is_none) {
            return;
        }
        let color = highlight_color(window.text_style().color, self.background, self.foreground, self.dark);
        let layout = self.text.layout();
        let line_height = layout.line_height();
        let text_align = window.text_style().text_align;
        let mut line_origin = bounds.origin;
        window.paint_layer(bounds, |window| {
            for wrapped_line in layout.line_layouts() {
                let line = &wrapped_line.unwrapped_layout;
                let baseline_offset = point(px(0.), (line_height - line.ascent - line.descent) / 2. + line.ascent);
                let mut wraps = wrapped_line.wrap_boundaries.iter().peekable();
                let mut glyph_origin =
                    point(aligned_origin_x(line_origin, bounds.size.width, px(0.), text_align, line, wraps.peek().copied()), line_origin.y);
                let mut previous_glyph_position = Point::default();
                for (run_index, run) in line.runs.iter().enumerate() {
                    let glyph_size = cx.text_system().bounding_box(run.font_id, line.font_size).size;
                    for (glyph_index, glyph) in run.glyphs.iter().enumerate() {
                        glyph_origin.x += glyph.position.x - previous_glyph_position.x;
                        if wraps.peek().is_some_and(|wrap| wrap.run_ix == run_index && wrap.glyph_ix == glyph_index) {
                            wraps.next();
                            glyph_origin.x =
                                aligned_origin_x(line_origin, bounds.size.width, glyph.position.x, text_align, line, wraps.peek().copied());
                            glyph_origin.y += line_height;
                        }
                        previous_glyph_position = glyph.position;
                        // A picture in the text is not lit: it has its own colours.
                        if glyph.is_emoji {
                            continue;
                        }
                        let glyph_bounds = Bounds::new(glyph_origin, glyph_size);
                        let paint_origin = glyph_origin + baseline_offset + point(px(0.), glyph.position.y);
                        for mask in masks.iter().flatten() {
                            if !glyph_bounds.intersects(&mask.bounds) {
                                continue;
                            }
                            window.with_content_mask(Some(*mask), |window| {
                                let _ = window.paint_glyph(paint_origin, run.font_id, glyph.id, line.font_size, color);
                            });
                        }
                    }
                }
                line_origin.y += wrapped_line.size(line_height).height;
            }
        });
    }
}

impl IntoElement for Glyphs {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Glyphs {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.text.request_layout(global_id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.text.prepaint(global_id, inspector_id, bounds, layout, window, cx);
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.text.paint(global_id, inspector_id, bounds, layout, prepaint, window, cx);
        self.paint_highlight(bounds, window, cx);
    }
}

/// The colour of one of the masks' layers: the text's own colour taken a fifth of the way toward the lightest end of the scheme (toward the
/// foreground in a dark scheme and toward the background in a light one), at the strength that makes the twelve layers add up to `0.6` of
/// it in a dark scheme and `0.75` in a light one.
fn highlight_color(text: Hsla, background: Hsla, foreground: Hsla, dark: bool) -> Hsla {
    let (target, opposite) = if dark { (foreground, background) } else { (background, foreground) };
    // Text that is already as light as the target would get a band in its own colour: the band goes toward the other end then.
    let target = if (target.l - text.l).abs() < MIN_HIGHLIGHT_LIGHTNESS_GAP { opposite } else { target };
    let highlight = text.mix_oklab(target, 0.2);
    let peak_opacity: f32 = if dark { 0.6 } else { 0.75 };
    let layer_opacity = 1. - (1. - peak_opacity).powf(1. / LAYERS as f32);
    highlight.opacity(layer_opacity)
}

/// The box of one layer of the band over a word that fills `bounds`, with the band at `phase` of its sweep and each side of its middle
/// `spread` of the word's width (the outer layer is the whole band, the inner ones narrower): none for a word with no width, a layer that
/// is not one, and a phase at which none of the band is over the word (the two ends of the sweep).
fn band_bounds(bounds: Bounds<Pixels>, phase: f32, spread: f32, layer: usize) -> Option<Bounds<Pixels>> {
    let width = bounds.size.width.as_f32();
    if width <= 0. || bounds.size.height <= px(0.) || layer >= LAYERS {
        return None;
    }
    let half_width = width * spread;
    // The band starts and ends just outside the word, so that at 0 and at 1 it is all off it.
    let padding = half_width / width + 0.05;
    let center = phase.mul_add(1. + padding * 2., -padding) * width;
    let radius = half_width * (1. - layer as f32 / LAYERS as f32);
    let left = (center - radius).max(0.);
    let right = (center + radius).min(width);
    (right > left).then(|| Bounds::new(point(bounds.origin.x + px(left), bounds.origin.y), size(px(right - left), bounds.size.height)))
}

/// Where a line of the word starts along its box, by how the text is aligned (a word that wraps has a start for each of its lines).
fn aligned_origin_x(
    origin: Point<Pixels>,
    align_width: Pixels,
    previous_glyph_x: Pixels,
    align: TextAlign,
    layout: &LineLayout,
    next_wrap: Option<&WrapBoundary>,
) -> Pixels {
    let line_end = next_wrap.map(|wrap| layout.runs[wrap.run_ix].glyphs[wrap.glyph_ix].position.x).unwrap_or(layout.width);
    let line_width = line_end - previous_glyph_x;
    match align {
        TextAlign::Left => origin.x,
        TextAlign::Center => (origin.x * 2. + align_width - line_width) / 2.,
        TextAlign::Right => origin.x + align_width - line_width,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word() -> Bounds<Pixels> {
        Bounds::new(point(px(10.), px(20.)), size(px(100.), px(18.)))
    }

    #[test]
    fn the_band_moves_across_the_word_and_is_off_it_at_the_two_ends_of_the_sweep() {
        assert!(band_bounds(word(), 0., SHIMMER_SPREAD, 0).is_none(), "at the start none of it is over the word");
        assert!(band_bounds(word(), 1., SHIMMER_SPREAD, 0).is_none(), "and at the end none");
        let early = band_bounds(word(), 0.35, SHIMMER_SPREAD, 0).unwrap();
        let late = band_bounds(word(), 0.65, SHIMMER_SPREAD, 0).unwrap();
        assert!(early.origin.x < late.origin.x, "it goes from the left to the right");
        let middle = band_bounds(word(), 0.5, SHIMMER_SPREAD, 0).unwrap();
        assert_eq!(middle.size.width, px(80.), "in the middle the whole band is over the word, 0.4 each side of the middle of a word of 100");
        assert_eq!((middle.origin.y, middle.size.height), (px(20.), px(18.)), "as tall as the word is");
    }

    #[test]
    fn each_inner_layer_is_narrower_than_the_one_outside_it_and_there_are_twelve() {
        let outer = band_bounds(word(), 0.5, SHIMMER_SPREAD, 0).unwrap();
        let inner = band_bounds(word(), 0.5, SHIMMER_SPREAD, LAYERS - 1).unwrap();
        assert!(inner.origin.x > outer.origin.x && inner.size.width < outer.size.width);
        let widths: Vec<f32> = (0..LAYERS).map(|layer| band_bounds(word(), 0.5, SHIMMER_SPREAD, layer).unwrap().size.width.as_f32()).collect();
        assert!(widths.windows(2).all(|pair| pair[1] < pair[0]), "narrower at each layer: {widths:?}");
        assert!(band_bounds(word(), 0.5, SHIMMER_SPREAD, LAYERS).is_none(), "a thirteenth is none");
    }

    #[test]
    fn a_word_with_no_width_or_no_height_has_no_band_and_a_wider_spread_is_a_wider_band() {
        let flat = |width: f32, height: f32| Bounds::new(word().origin, size(px(width), px(height)));
        assert!(band_bounds(flat(0., 18.), 0.5, SHIMMER_SPREAD, 0).is_none(), "an empty word");
        assert!(band_bounds(flat(100., 0.), 0.5, SHIMMER_SPREAD, 0).is_none(), "no height");
        let narrow = band_bounds(word(), 0.5, 0.1, 0).unwrap();
        let wide = band_bounds(word(), 0.5, 0.5, 0).unwrap();
        assert!(narrow.size.width < wide.size.width);
    }

    #[test]
    fn the_band_never_leaves_the_box_of_the_word() {
        let bounds = word();
        for step in 0..=100 {
            let phase = step as f32 / 100.0;
            for layer in 0..LAYERS {
                if let Some(band) = band_bounds(bounds, phase, SHIMMER_SPREAD, layer) {
                    assert!(band.origin.x >= bounds.origin.x, "left of the word at {phase}, layer {layer}: {band:?}");
                    assert!(band.right() <= bounds.right(), "right of the word at {phase}, layer {layer}: {band:?}");
                }
            }
        }
    }

    #[test]
    fn the_highlight_is_lighter_than_the_text_in_both_schemes_and_its_layers_add_up_to_the_peak() {
        let black = Hsla::black();
        let white = Hsla::white();
        let muted = white.mix_oklab(black, 0.55);
        let light = highlight_color(black, white, black, false);
        let dark = highlight_color(muted, black, white, true);
        assert!(light.l > black.l, "on a light scheme the band is lighter than the dark text");
        assert!(dark.l > muted.l, "on a dark scheme the band is lighter than the dim text");
        assert!(light.a > dark.a, "and stronger on the light one");
        let peak = |layer: Hsla| 1. - (1. - layer.a).powi(LAYERS as i32);
        assert!((peak(light) - 0.75).abs() < 0.001, "twelve layers make 0.75 on a light scheme: {}", peak(light));
        assert!((peak(dark) - 0.6).abs() < 0.001, "and 0.6 on a dark one: {}", peak(dark));
        // Text that already has the lightness of the target is taken toward the other end and not given a band of its own colour.
        let on_dark_foreground = highlight_color(white, black, white, true);
        assert!(white.l - on_dark_foreground.l > 0.3, "text in the foreground of a dark scheme sweeps toward the background");
        let on_light_background = highlight_color(white, white, black, false);
        assert!(white.l - on_light_background.l > 0.3, "text in the background of a light scheme sweeps toward the foreground");
    }

    #[test]
    fn it_is_asked_for_by_a_timer_that_is_not_the_display_and_repeats_with_the_one_second_of_the_clock() {
        let pace = pace();
        assert_eq!(pace.duration, Dur::SHIMMER, "one cycle of the clock that the phase is read from");
        assert!(!pace.oneshot, "it repeats");
        assert_eq!(pace.max_fps, Some(SHIMMER_FPS), "a timer asks for the frames and not the display");
        const { assert!(SHIMMER_FPS <= 30.0 && SHIMMER_FPS >= 12.0, "far under a display's 60, and over the 12 positions a second that make a band glide") };
    }

    #[test]
    fn the_phase_is_read_from_the_one_clock_and_follows_it() {
        let _clock = crate::widgets::step_clock_in_test();
        let at = |ms: u64| {
            crate::widgets::advance_clock(std::time::Duration::from_millis(ms));
            sweep()
        };
        assert_eq!(sweep(), 0.0, "the clock of a test begins at nothing");
        let seen: Vec<f32> = [0, 225, 225, 225, 225, 50, 50].into_iter().map(at).collect();
        let want = [0.0, 0.25, 0.5, 0.75, 1.0, 1.0, 0.0];
        assert!(seen.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-5), "a quarter at each 225 ms, at rest to the end of the second and round again: {seen:?}");
    }
}
