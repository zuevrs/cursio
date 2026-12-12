//! The line round the pane that has the keyboard, as the person chose it: its colour, its strength and whether it fades or glides from one pane to the
//! next (item t3 of `build107_rex_p1a_panes_focus_and_fade`).
//!
//! The line that was there before anything about it could be chosen is the pane's own border of `Theme::pane_focus`, one point, drawn in a tab that has more than one pane, and it moves at once. The choice
//! `thin`, in the theme's colour, with no movement and all of its colour, keeps exactly that and the pane's element is not touched (on a sheet of panes, `sheet_look`, a pane has no border of its own, so the line is drawn over the panes at every choice, `thin` too, in the corners that the pane has there). Any other choice, and the two points that a window has when the file says nothing,
//! is drawn as a sibling of the panes, over them, as the
//! rings of `pane_ring` are: a stronger line takes no room from what the pane holds (the pane keeps its one point of border,
//! in the colour of any pane that has not the keyboard), and a line that glides or fades may be on its way between two panes, which no border of one pane
//! can be. Where motion is not wanted (`widgets::moves`) the line is at the new pane at once, whatever was chosen.
//!
//! The sheen (b3448, Rex Beta's rim light): with `focus_border_sheen` on the line is not one colour but a ring painted from the line's colour at its top left corner to the same
//! colour taken 30 per cent of the way to white at its bottom right (a gradient at 135 degrees), the line's own transparency kept at both ends. The plain line is a skin that fills
//! the ring of the card's own corners with one colour, and a skin has one colour only, so the ring of the sheen is the same outline and ring filled with the gradient (`paint_rim`); it is a
//! sibling like the plain line and goes the same ways (glide, fade, the window in the back), and the setting is off until the file says on, so the plain line that every window had is there
//! to compare it with.
//!
//! The glide is a spring (`design::springs::SOFT`: quick at first, no swing, 90 per cent of the way in 120 ms and 99 in 200), so a line that is sent on to a third
//! pane while it is on its way goes on from where it is drawn, at the speed it has. The fade is the table's Fade spring, which only changes a strength.

use super::*;
use crate::design::continuous::{Area, Radii, plan};
use crate::config::{FocusBorderAnimation, FocusBorderColor, FocusBorderStrength, LINE_OPACITY_DEFAULT, line_opacity_of};
use crate::design::skin::Skin;
use gpui_kit::{Bounds, FillOptions, PathBuilder, PathStyle, Pixels, Point, canvas, linear_color_stop, linear_gradient, point};
use crate::design::springs::{self, Glide};
use crate::layout::Rect;
use std::time::{Duration, Instant};

/// How long the line takes to fade from a pane to the next (a choice of the person's; at the default the line is at the new pane at once): the run of the
/// Fade spring, about 170 ms, of which the line is 90 per cent there at 80 ms and 99 per cent at 120, as a line that follows the keyboard is not waited for
/// (A669, `build201_tabs_calm` t3: the fade was 180 ms and then 120 ms on a curve).
fn fade_time() -> Duration {
    springs::FADE.ease_run()
}

/// What was chosen, read from the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub(super) colour: FocusBorderColor,
    pub(super) strength: FocusBorderStrength,
    pub(super) animation: FocusBorderAnimation,
    /// The rim light (`focus_border_sheen`): the line goes from its colour to a lighter one across the pane.
    pub(super) sheen: bool,
    /// Whether the line is drawn at all (`focus_border`).
    pub(super) on: bool,
    /// How much of its own colour it is drawn with, 0.1 to 1.0 (`focus_border_opacity`, read through `line_opacity_of`).
    pub(super) opacity: f32,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            colour: FocusBorderColor::default(),
            strength: FocusBorderStrength::default(),
            animation: FocusBorderAnimation::default(),
            sheen: false,
            on: true,
            opacity: LINE_OPACITY_DEFAULT,
        }
    }
}

impl Look {
    pub(super) fn of(config: &Config) -> Look {
        Look {
            colour: config.focus_border_color,
            strength: config.focus_border_strength,
            animation: config.focus_border_animation,
            sheen: config.focus_border_sheen,
            on: config.focus_border,
            opacity: line_opacity_of(config.focus_border_opacity),
        }
    }

    /// The one point line that was drawn before anything about it could be chosen: the pane's own border, in `pane_focus`, with no animation. Nothing here is drawn for it, and it is no longer
    /// what a window has when the file says nothing (the line is two points then, drawn over the pane): it is what a person chooses with `thin` and the theme's own colour.
    pub(super) fn is_today(self) -> bool {
        self.on
            && !self.sheen
            && self.opacity == LINE_OPACITY_DEFAULT
            && self.colour == FocusBorderColor::Default
            && self.strength == FocusBorderStrength::Thin
            && self.animation == FocusBorderAnimation::None
    }
}

/// A line that is on its way from one pane to another: which pane it comes to and from, where it was (the pane's box, or where the line was drawn
/// when this one began, if it was on its way already), the move of the glide (from there to the new pane's box, with the speed the line had if it was
/// on its way), which run it is (it names the animation, so each handoff begins from its beginning) and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cue {
    pub(super) to: PaneId,
    pub(super) from: PaneId,
    pub(super) from_rect: Rect,
    glide: Glide<4>,
    run: u64,
    at: Instant,
}

impl Cue {
    /// How long the line is on its way: as long as the glide, or the fade when that is longer (the cue does not know which of the two was chosen).
    pub(super) fn lasts(&self) -> Duration {
        self.glide.run().max(fade_time())
    }

    fn is_on(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < self.lasts()
    }
}

/// What the window remembers between frames to tell that the keyboard moved: the pane that had it last, in which tab, where each pane was drawn on the
/// frame before (a pane that was closed is where the line starts from), and the line that is on its way.
#[derive(Default)]
pub(super) struct Memory {
    seen: Option<(u64, PaneId)>,
    drawn: Vec<(PaneId, Rect)>,
    runs: u64,
    cue: Option<Cue>,
}

impl Memory {
    /// Looks at the tab in front once a frame: `focused` is the pane with the keyboard and `panes` are where the tab's panes are drawn now. The line that is
    /// on its way, if there is one: one begins only when the keyboard goes from a pane of a tab to another pane of the SAME tab, and the new one is drawn.
    pub(super) fn look(&mut self, tab: u64, focused: PaneId, panes: &[(PaneId, Rect)], now: Instant) -> Option<Cue> {
        let before = self.seen.replace((tab, focused));
        if before != Some((tab, focused)) {
            let on_its_way = self.cue.filter(|cue| cue.is_on(now));
            self.cue = None;
            if let Some((was_tab, was)) = before
                && was_tab == tab
                && let Some((_, to_rect)) = panes.iter().find(|(pane, _)| *pane == focused)
            {
                let rect_of = |drawn: &[(PaneId, Rect)], id: PaneId| drawn.iter().find(|(pane, _)| *pane == id).map(|(_, rect)| *rect);
                // Where the line is now and how it goes on: at the old pane's box and at rest, or, when it was still on its way there, where it is drawn and at the
                // speed it has (`Glide::retarget`), toward the new pane.
                let to = zoom::quad(*to_rect);
                let carried = on_its_way.filter(|cue| cue.to == was).map(|cue| {
                    let mut glide = cue.glide;
                    glide.retarget(to, now);
                    (zoom::rect_of(cue.glide.at(now)), glide)
                });
                let begun = carried
                    .or_else(|| rect_of(&self.drawn, was).map(|there| (there, Glide::between(springs::pane(), zoom::quad(there), to, now))));
                if let Some((from_rect, glide)) = begun {
                    self.runs += 1;
                    self.cue = Some(Cue { to: focused, from: was, from_rect, glide, run: self.runs, at: now });
                }
            }
        }
        self.drawn = panes.to_vec();
        self.cue.filter(|cue| cue.is_on(now))
    }
}

/// How much of the way to white the far end of the rim goes: Rex Beta's thirty per cent.
const RIM_WHITE: f32 = 0.3;
/// The direction of the rim, in degrees clockwise from the top: from the top left corner to the bottom right one.
const RIM_ANGLE: f32 = 135.0;

/// The colour that the rim of a line brightens to (b3448): `colour` taken `RIM_WHITE` of the way to white, with the transparency that `colour` has. The mix of the theme moves the
/// alpha too, and a line that is drawn faintly (the one of a window in the back, or the theme's own faint one) must be as faint at its bright end as at the other.
pub(super) fn rim_of(colour: Hsla) -> Hsla {
    crate::theme::mix(colour, Hsla { a: colour.a, ..gpui_kit::white() }, RIM_WHITE)
}

/// One line, `width` points thick, inside `rect` (a pane's box, as the pane's own border is), with the corners the card has (`CARD_RADIUS`, all four: `one_surface.rs`; on a sheet only
/// the ones that are the sheet's, `radii`) and the bend that the card's corners have (`design::skin`). The box keeps the line's place and its thickness as a border with no colour, which is what the probe name measures from, and the line
/// is a skin laid over that border. With a `rim` the skin is a ring that goes from `colour` to the rim's colour (`paint_rim`) in place of a ring of one colour.
fn line(rect: Rect, width: f32, colour: Hsla, rim: Option<Hsla>, radii: Radii) -> gpui_kit::Div {
    let line = sheet_look::rounded_by(div().absolute().left(px(rect.x)).top(px(rect.y)).w(px(rect.w)).h(px(rect.h)), radii).border(px(width));
    match rim {
        None => line.child(Skin::with_radii(sheet_look::scaled(radii)).over_the_border(px(width)).ring(colour, px(width)).element()),
        Some(rim) => {
            // The canvas is no parent for a probe's mark, so the box that holds it carries the name. It lies over the border as well as the room inside it, as the skin does.
            let ring = div()
                .absolute()
                .top(px(-width))
                .right(px(-width))
                .bottom(px(-width))
                .left(px(-width))
                .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint_rim(bounds, width, colour, rim, radii, window)).absolute().size_full());
            line.child(probe::named(ring, || "pane-focus-sheen".into()))
        }
    }
}

/// Paints the ring of a line in `bounds`, the pane's box: the outline of the card's corners (`radii`) and the ring just inside it (`continuous::plan`, what the plain line's skin fills), filled
/// with a gradient from `from` at the top left to `to` at the bottom right.
fn paint_rim(bounds: Bounds<Pixels>, width: f32, from: Hsla, to: Hsla, radii: Radii, window: &mut Window) {
    let area = Area::new(f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height));
    let drawn = plan(area, sheet_look::scaled(radii), width, window.scale_factor());
    if drawn.outer.is_empty() {
        return;
    }
    let points = |line: &[(f32, f32)]| -> Vec<Point<Pixels>> { line.iter().map(|&(x, y)| point(px(x), px(y))).collect() };
    // The closed lines are filled by the rule of odd and even, so the second is a hole in the first.
    let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions::even_odd()));
    path.add_polygon(&points(&drawn.outer), true);
    if let Some(inner) = &drawn.inner {
        path.add_polygon(&points(inner), true);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, linear_gradient(RIM_ANGLE, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0)));
    }
}

/// The colour the line is drawn in: the person's colour with the opacity that was chosen, and then the part of it that a window that is not in front keeps (`strength`).
fn line_colour(look: Look, theme: &Theme, strength: f32) -> Hsla {
    theme.focus_line(look.colour).opacity(strength * look.opacity)
}

/// The elements that draw the line over the panes: the line at the pane that has the keyboard, and, while a fade is on its way, the one that goes out at
/// the pane that had it. `panes` are where the panes are drawn now, `cue` is what `Memory::look` said, `radii` says what corners a pane has.
pub(super) fn elements(
    look: Look,
    focused: PaneId,
    panes: &[(PaneId, Rect)],
    cue: Option<Cue>,
    theme: &Theme,
    strength: f32,
    radii: &dyn Fn(PaneId) -> Radii,
) -> Vec<gpui_kit::AnyElement> {
    // `strength` is how much of the line's own colour is drawn: all of it, or the part that a window that is not in front keeps (`pane_fade::AWAY_LINE`).
    let base = theme.focus_line(look.colour);
    let colour = line_colour(look, theme, strength);
    // The far end of the rim has the transparency of the line's own colour, the opacity of the line (`focus_border_opacity`) included.
    let rim = look.sheen.then(|| rim_of(base).opacity(strength * look.opacity));
    let width = look.strength.width();
    let rect_of = |id: PaneId| panes.iter().find(|(pane, _)| *pane == id).map(|(_, rect)| *rect);
    let Some(rect) = rect_of(focused) else {
        return Vec::new();
    };
    let named = |line: gpui_kit::Div| probe::named(line, || "pane-focus-line".into());
    // Where motion is not wanted the line is at the new pane at once, and nothing of the old one is drawn.
    let moves = springs::chrome_moves();
    let cue = cue.filter(|_| moves);
    let mut drawn = Vec::with_capacity(2);
    match (look.animation, cue) {
        // A glide goes to where the pane was when it began; a pane that is drawn somewhere else now (the window was resized on the way) has the line at once.
        (FocusBorderAnimation::Glide, Some(cue)) if cue.glide.target() == zoom::quad(rect) => {
            let time = cue.glide.run().max(Duration::from_millis(1));
            drawn.push(
                widgets::eased(moves, named(line(rect, width, colour, rim, radii(focused))), ("pane-focus-glide", cue.run), time, move |line: gpui_kit::Div, done| {
                    let at = zoom::rect_of(cue.glide.after(time.mul_f32(done.clamp(0.0, 1.0))));
                    line.left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h))
                })
                .into_any_element(),
            );
        }
        (FocusBorderAnimation::Fade, Some(cue)) => {
            let time = fade_time();
            drawn.push(
                widgets::eased(moves, named(line(rect, width, colour, rim, radii(focused))), ("pane-focus-in", cue.run), time, move |line: gpui_kit::Div, done| {
                    line.opacity(springs::FADE.ease(done).min(1.0))
                })
                .into_any_element(),
            );
            // The pane that had the keyboard keeps its line while it goes out, where the pane is now, or where it was when it is gone.
            let old = rect_of(cue.from).unwrap_or(cue.from_rect);
            drawn.push(
                widgets::eased(
                    moves,
                    probe::named(line(old, width, colour, rim, radii(cue.from)), || "pane-focus-line-out".into()),
                    ("pane-focus-out", cue.run),
                    time,
                    move |line: gpui_kit::Div, done| line.opacity((1.0 - springs::FADE.ease(done)).max(0.0)),
                )
                .into_any_element(),
            );
        }
        _ => drawn.push(named(line(rect, width, colour, rim, radii(focused))).into_any_element()),
    }
    drawn
}

impl Workspace {
    /// The elements of the line round the pane that has the keyboard, when it is not what it always was (`Look::is_today`: then the pane's own border is the
    /// line, as before), for the tab in front. None for a tab of one pane, where there is nothing to tell apart; the pane's own border is drawn for several
    /// panes only, and so is this. The memory looks at every frame, so that the first choice of a line is not a glide from nowhere.
    pub(super) fn render_focus_line(&mut self, panes: &[(PaneId, Rect)], focused: PaneId) -> Vec<gpui_kit::AnyElement> {
        let look = Look::of(&self.config);
        let tab = self.tabs[self.active].id;
        let cue = self.focus_edge.look(tab, focused, panes, widgets::now());
        // Not while the Board is in front: it covers the panes, and a line round one of them would stand alone in the row above it.
        if !look.on || (look.is_today() && !crate::design::sheet::on()) || panes.len() < 2 || self.overview.is_some() {
            return Vec::new();
        }
        elements(look, focused, panes, cue, &self.theme, self.fades.line_strength(), &|id| self.card_radii(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn two() -> [(PaneId, Rect); 2] {
        [(1, Rect::new(0.0, 0.0, 400.0, 300.0)), (2, Rect::new(408.0, 0.0, 400.0, 300.0))]
    }

    // DELETED the pin of the look at the defaults (`the_look_at_the_defaults_is_the_line_that_was_always_there`): it fixed the look, the defaults are no longer the one point line of before, and no new
    // pin says what they are. What stays is the logic of `is_today`: only the one point line in the theme's colour with no movement leaves the drawing to the pane's own border.
    #[test]
    fn the_one_point_line_that_was_there_before_is_the_only_look_that_leaves_the_drawing_to_the_panes_own_border() {
        let defaults = Look::of(&Config::default());
        assert_eq!(defaults, Look::default(), "a window that is told nothing and one that is not read from a file are one look");
        assert!(Look { strength: FocusBorderStrength::Thin, ..defaults }.is_today(), "thin, in the theme's colour, with no movement, is the one point line of before");
        for changed in [
            Config { focus_border_color: FocusBorderColor::Accent, focus_border_strength: FocusBorderStrength::Thin, ..Config::default() },
            Config { focus_border_strength: FocusBorderStrength::Strong, ..Config::default() },
            Config { focus_border_strength: FocusBorderStrength::Thin, focus_border_animation: FocusBorderAnimation::Fade, ..Config::default() },
        ] {
            assert!(!Look::of(&changed).is_today());
        }
    }

    #[test]
    fn a_line_that_is_off_or_drawn_with_less_of_its_colour_is_not_the_line_that_was_always_there() {
        // The one point thickness is chosen in each, so that it is the switch or the opacity alone that makes the line another.
        let thin = Config { focus_border_strength: FocusBorderStrength::Thin, ..Config::default() };
        assert!(Look::of(&thin).is_today());
        for changed in [Config { focus_border: false, ..thin.clone() }, Config { focus_border_opacity: 0.5, ..thin.clone() }] {
            assert!(!Look::of(&changed).is_today(), "{changed:?}: the pane's own border is the line only when nothing about it was chosen");
        }
        let held = |said: f32| Look::of(&Config { focus_border_opacity: said, ..Config::default() }).opacity;
        assert_eq!((held(5.0), held(0.0), held(-3.0), held(f32::NAN), held(f32::INFINITY)), (1.0, 0.1, 0.1, 1.0, 1.0), "held to the range, and a number that is none is all of the colour");
    }

    #[test]
    fn the_line_is_drawn_with_the_opacity_that_was_chosen_of_its_colour_and_of_the_part_that_a_window_in_the_back_keeps() {
        use crate::theme::{Appearance, Theme};
        let theme = Theme::new(Appearance::Dark);
        let (full, half) = (Look::default(), Look { opacity: 0.5, ..Look::default() });
        let own = theme.focus_line(full.colour);
        assert_eq!(line_colour(full, &theme, 1.0), own, "all of it at full opacity and in a window in front");
        assert!((line_colour(half, &theme, 1.0).a - own.a * 0.5).abs() < 1e-6, "half of it at half opacity");
        assert!((line_colour(half, &theme, 0.5).a - own.a * 0.25).abs() < 1e-6, "and the two cuts are one on the other");
        assert_eq!((line_colour(half, &theme, 1.0).h, line_colour(half, &theme, 1.0).s, line_colour(half, &theme, 1.0).l), (own.h, own.s, own.l), "the colour is the same, only less of it");
    }

    #[test]
    fn each_colour_of_the_line_is_the_themes_own_or_a_hue_of_its_palette() {
        use crate::theme::{Appearance, Theme, to_hsla};
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            assert_eq!(theme.focus_line(FocusBorderColor::Default), theme.pane_focus, "the default is the theme's own line");
            assert_eq!(theme.focus_line(FocusBorderColor::Accent), theme.accent);
            assert_eq!(theme.focus_line(FocusBorderColor::Text), theme.text);
            for colour in FocusBorderColor::ALL {
                if let Some(slot) = colour.palette_slot() {
                    assert_eq!(theme.focus_line(colour), to_hsla(theme.term.ansi[slot]), "{colour:?} is the scheme's own {slot}");
                }
            }
            // The six hues are six colours, and the three plain ones (the theme's own line, the text, the accent) are not each other and not a hue of the text's own;
            // a scheme may well make its accent the same blue as its palette's (the accent is the scheme's choice, the blue is the palette's).
            let colour = |choice: FocusBorderColor| format!("{:?}", theme.focus_line(choice));
            let hues: Vec<String> = FocusBorderColor::ALL.iter().copied().filter(|choice| choice.palette_slot().is_some()).map(colour).collect();
            let mut distinct = hues.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), hues.len(), "six hues, six colours: {hues:?}");
            assert_ne!(colour(FocusBorderColor::Default), colour(FocusBorderColor::Accent));
            assert_ne!(colour(FocusBorderColor::Default), colour(FocusBorderColor::Text));
            assert_ne!(colour(FocusBorderColor::Accent), colour(FocusBorderColor::Text));
            for hue in &hues {
                assert_ne!(*hue, colour(FocusBorderColor::Default), "a hue is not the theme's own line");
                assert_ne!(*hue, colour(FocusBorderColor::Text), "a hue is not the text");
            }
        }
    }

    #[test]
    fn a_line_begins_when_the_keyboard_goes_to_another_pane_of_the_same_tab_and_is_over_in_its_time() {
        let (mut memory, start, panes) = (Memory::default(), Instant::now(), two());
        assert_eq!(memory.look(7, 1, &panes, start), None, "the first look only sees where the keyboard is");
        assert_eq!(memory.look(7, 1, &panes, start + ms(50)), None, "nothing moved");
        let cue = memory.look(7, 2, &panes, start + ms(100)).expect("the keyboard went to the pane on the right");
        assert_eq!((cue.from, cue.to, cue.from_rect), (1, 2, panes[0].1));
        assert_eq!(memory.look(7, 2, &panes, start + ms(150)), Some(cue), "it is on its way");
        assert_eq!(memory.look(7, 2, &panes, start + ms(100) + cue.lasts()), None, "and over");
        let back = memory.look(7, 1, &panes, start + ms(2000)).expect("and back again");
        assert_ne!(back.run, cue.run, "each handoff is an animation of its own");
    }

    #[test]
    fn another_tab_and_a_pane_that_is_not_drawn_have_no_line_on_its_way() {
        let (mut memory, start, panes) = (Memory::default(), Instant::now(), two());
        memory.look(7, 1, &panes, start);
        assert_eq!(memory.look(8, 2, &panes, start + ms(10)), None, "another tab in front: a tab changing, not the keyboard moving");
        assert_eq!(memory.look(8, 9, &panes, start + ms(20)), None, "a pane that is not drawn is not come to");
    }

    #[test]
    fn a_pane_that_was_closed_is_where_the_line_comes_from() {
        let (mut memory, start, panes) = (Memory::default(), Instant::now(), two());
        memory.look(7, 2, &panes, start);
        let cue = memory.look(7, 1, &panes[..1], start + ms(10)).expect("the keyboard went to the pane that is left");
        assert_eq!((cue.from, cue.from_rect), (2, panes[1].1), "from where pane 2 was drawn on the frame before it was gone");
    }

    #[test]
    fn a_line_that_is_sent_on_midway_goes_on_from_where_it_is() {
        let (mut memory, start) = (Memory::default(), Instant::now());
        let panes = [(1, Rect::new(0.0, 0.0, 300.0, 300.0)), (2, Rect::new(310.0, 0.0, 300.0, 300.0)), (3, Rect::new(620.0, 0.0, 300.0, 300.0))];
        memory.look(7, 1, &panes, start);
        let first = memory.look(7, 2, &panes, start + ms(10)).expect("1 to 2");
        assert_eq!(first.from_rect, panes[0].1);
        let turned = start + ms(10) + first.lasts() / 4;
        let second = memory.look(7, 3, &panes, turned).expect("2 to 3 while 1 to 2 is on its way");
        assert!(second.from_rect.x > panes[0].1.x + 1.0 && second.from_rect.x < panes[1].1.x - 1.0, "between the two panes it was going from and to: {:?}", second.from_rect);
        // The line is turned where it is drawn and keeps the speed it had: it neither goes back to pane 2 nor begins from rest.
        let (here, was_going) = (first.glide.at(turned), first.glide.state(turned).map(|state| state.velocity));
        assert!(zoom::quad(second.from_rect).iter().zip(here).all(|(a, b)| (a - b).abs() < 1e-3), "from where it was drawn");
        assert!(second.glide.state(turned).map(|state| state.velocity).iter().zip(was_going).all(|(a, b)| (a - b).abs() < 1e-3), "at the speed it had");
        assert!(was_going[0] > 100.0, "and it was going fast: {was_going:?}");
        assert_eq!((second.from, second.to), (2, 3));
    }
}
