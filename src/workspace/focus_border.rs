//! The line round the pane that has the keyboard, as the person chose it: its colour, its strength and whether it fades or glides from one pane to the
//! next (item t3 of `build107_rex_p1a_panes_focus_and_fade`).
//!
//! Today's line is the pane's own border of `Theme::pane_focus`, one point, drawn in a tab that has more than one pane, and it moves at once. The three
//! settings at their defaults keep exactly that and the pane's element is not touched. Any other choice is drawn as a sibling of the panes, over them, as the
//! rings of `pane_ring` are: a stronger line takes no room from what the pane holds (the pane keeps its one point of border,
//! in the colour of any pane that has not the keyboard), and a line that glides or fades may be on its way between two panes, which no border of one pane
//! can be. Where motion is not wanted (`widgets::moves`) the line is at the new pane at once, whatever was chosen.

use super::*;
use crate::config::{FocusBorderAnimation, FocusBorderColor, FocusBorderStrength};
use crate::layout::Rect;
use std::time::{Duration, Instant};

/// How long the line takes from a pane to the next, whether it glides or fades (a choice of the person's; at the default the line is at the new pane at once): one
/// short move, about 120 ms, as a line that follows the keyboard is not waited for (A669, `build201_tabs_calm` t3; it was 180 ms).
pub(super) const RUN: Duration = Duration::from_millis(120);

/// What was chosen, read from the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Look {
    pub(super) colour: FocusBorderColor,
    pub(super) strength: FocusBorderStrength,
    pub(super) animation: FocusBorderAnimation,
}

impl Look {
    pub(super) fn of(config: &Config) -> Look {
        Look { colour: config.focus_border_color, strength: config.focus_border_strength, animation: config.focus_border_animation }
    }

    /// The line that has always been drawn: the pane's own, one point, in `pane_focus`, with no animation. Nothing here is drawn for it.
    pub(super) fn is_today(self) -> bool {
        self == Look::default()
    }
}

/// A line that is on its way from one pane to another: which pane it comes to and from, where it was (the pane's box, or where the line was drawn
/// when this one began, if it was on its way already), which run it is (it names the animation, so each handoff begins from its beginning) and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cue {
    pub(super) to: PaneId,
    pub(super) from: PaneId,
    pub(super) from_rect: Rect,
    run: u64,
    at: Instant,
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
            let on_its_way = self.cue.filter(|cue| now.saturating_duration_since(cue.at) < RUN);
            self.cue = None;
            if let Some((was_tab, was)) = before
                && was_tab == tab
                && panes.iter().any(|(pane, _)| *pane == focused)
            {
                let rect_of = |drawn: &[(PaneId, Rect)], id: PaneId| drawn.iter().find(|(pane, _)| *pane == id).map(|(_, rect)| *rect);
                // Where the line is now: at the old pane's box, or part of the way to it when it was still on its way there.
                let from_rect = match on_its_way {
                    Some(cue) if cue.to == was => rect_of(&self.drawn, was)
                        .map(|there| zoom::eased_rect(cue.from_rect, there, now.saturating_duration_since(cue.at).as_secs_f32() / RUN.as_secs_f32())),
                    _ => rect_of(&self.drawn, was),
                };
                if let Some(from_rect) = from_rect {
                    self.runs += 1;
                    self.cue = Some(Cue { to: focused, from: was, from_rect, run: self.runs, at: now });
                }
            }
        }
        self.drawn = panes.to_vec();
        self.cue.filter(|cue| now.saturating_duration_since(cue.at) < RUN)
    }
}

/// One line, `width` points thick, inside `rect` (a pane's box, as the pane's own border is), with the corners the card has there (`radii`, `one_surface.rs`: a card that goes on to
/// the window's edge is square at it).
fn line(rect: Rect, width: f32, colour: Hsla, radii: [f32; 4]) -> gpui_kit::Div {
    one_surface::with_radii(div().absolute().left(px(rect.x)).top(px(rect.y)).w(px(rect.w)).h(px(rect.h)), radii)
        .border(px(width))
        .border_color(colour)
}

/// The elements that draw the line over the panes: the line at the pane that has the keyboard, and, while a fade is on its way, the one that goes out at
/// the pane that had it. `panes` are where the panes are drawn now, `cue` is what `Memory::look` said.
pub(super) fn elements(look: Look, focused: PaneId, panes: &[(PaneId, Rect)], cue: Option<Cue>, theme: &Theme, surface: &one_surface::Surface) -> Vec<gpui_kit::AnyElement> {
    let colour = theme.focus_line(look.colour);
    let width = look.strength.width();
    let rect_of = |id: PaneId| panes.iter().find(|(pane, _)| *pane == id).map(|(_, rect)| *rect);
    let corners = |rect: Rect| surface.corners_between(rect, rect, 1.0, CARD_RADIUS);
    let Some(rect) = rect_of(focused) else {
        return Vec::new();
    };
    let named = |line: gpui_kit::Div| probe::named(line, || "pane-focus-line".into());
    // Where motion is not wanted the line is at the new pane at once, and nothing of the old one is drawn.
    let moves = widgets::moves();
    let cue = cue.filter(|_| moves);
    let mut drawn = Vec::with_capacity(2);
    match (look.animation, cue) {
        (FocusBorderAnimation::Glide, Some(cue)) => {
            drawn.push(
                widgets::eased(moves, named(line(rect, width, colour, corners(rect))), ("pane-focus-glide", cue.run), RUN, move |line: gpui_kit::Div, done| {
                    let at = zoom::eased_rect(cue.from_rect, rect, done);
                    line.left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h))
                })
                .into_any_element(),
            );
        }
        (FocusBorderAnimation::Fade, Some(cue)) => {
            drawn.push(
                widgets::eased(moves, named(line(rect, width, colour, corners(rect))), ("pane-focus-in", cue.run), RUN, move |line: gpui_kit::Div, done| {
                    line.opacity(widgets::settle(done))
                })
                .into_any_element(),
            );
            // The pane that had the keyboard keeps its line while it goes out, where the pane is now, or where it was when it is gone.
            let old = rect_of(cue.from).unwrap_or(cue.from_rect);
            drawn.push(
                widgets::eased(
                    moves,
                    probe::named(line(old, width, colour, corners(old)), || "pane-focus-line-out".into()),
                    ("pane-focus-out", cue.run),
                    RUN,
                    move |line: gpui_kit::Div, done| line.opacity(1.0 - widgets::settle(done)),
                )
                .into_any_element(),
            );
        }
        _ => drawn.push(named(line(rect, width, colour, corners(rect))).into_any_element()),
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
        if look.is_today() || panes.len() < 2 {
            return Vec::new();
        }
        elements(look, focused, panes, cue, &self.theme, &self.surface.get())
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

    #[test]
    fn the_look_at_the_defaults_is_the_line_that_was_always_there() {
        let config = Config::default();
        assert!(Look::of(&config).is_today());
        for changed in [
            Config { focus_border_color: FocusBorderColor::Accent, ..Config::default() },
            Config { focus_border_strength: FocusBorderStrength::Normal, ..Config::default() },
            Config { focus_border_animation: FocusBorderAnimation::Fade, ..Config::default() },
        ] {
            assert!(!Look::of(&changed).is_today());
        }
    }

    #[test]
    fn each_colour_of_the_line_is_the_themes_own_or_a_hue_of_its_palette() {
        use crate::theme::{Appearance, Theme, to_hsla};
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            assert_eq!(theme.focus_line(FocusBorderColor::Default), theme.pane_focus, "the default is the line that was always there");
            assert_eq!(theme.focus_line(FocusBorderColor::Accent), theme.accent);
            assert_eq!(theme.focus_line(FocusBorderColor::Text), theme.text);
            for colour in FocusBorderColor::ALL {
                if let Some(slot) = colour.palette_slot() {
                    assert_eq!(theme.focus_line(colour), to_hsla(theme.term.ansi[slot]), "{colour:?} is the scheme's own {slot}");
                }
            }
            // The six hues are six colours, and the three plain ones (the faint line, the text, the accent) are not each other and not a hue of the text's own;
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
                assert_ne!(*hue, colour(FocusBorderColor::Default), "a hue is not the faint line");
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
        assert_eq!(memory.look(7, 2, &panes, start + ms(100) + RUN), None, "and over");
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
        let second = memory.look(7, 3, &panes, start + ms(10) + RUN / 2).expect("2 to 3 while 1 to 2 is half done");
        assert!(second.from_rect.x > panes[0].1.x + 1.0 && second.from_rect.x < panes[1].1.x - 1.0, "between the two panes it was going from and to: {:?}", second.from_rect);
        assert_eq!((second.from, second.to), (2, 3));
    }
}
