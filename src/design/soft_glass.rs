//! The glass of a thing that only waits at the edge of the screen: the tab the rail rests as (`rail_ui::sliver`).
//!
//! What floats (a pill, a card, a menu) is filled with `Theme::overlay`. On a light look that is paper white, and a thin tab of it against the edge
//! of somebody else's dark window is the brightest thing there, 15 to 17 : 1 over it, where a dark look's tab is a hair off the dark windows it
//! stands on (about 1 : 1). The soft glass takes the floating fill part of the way to the text, so the tab is a grey that is the look's own, and
//! lets what is behind show through where the window can. A hairline of the text's colour tells the tab from a white page, and a mark that stands
//! on the tab keeps a halo of the floating fill itself, so that it reads there as it does on the pill.
//!
//! Only a tab that carries nothing but one dot is made like this. What carries words or tiles (the pill, the card, the peek) keeps the solid floating
//! fill, which is what their marks and words are read on.
//!
//! A dark look keeps its floating fill as it is, and no line and no halo: it is quiet on the windows it is likely to rest on already.

use super::{EDGE_POP, EDGE_STEP_FIRM, Tone, fill};
use crate::theme::{Appearance, Theme, mix, over, typical_desktop};
use gpui_kit::Hsla;

/// How much of the text's colour the floating fill takes to make the soft glass of a light look: 40 per cent. White paper becomes a light
/// grey that is a long way from white, and a look with a tinted paper becomes a grey with the same tint.
pub const SOFT_INK: f32 = 0.40;

/// How much of the tab is its own colour, the rest being the window behind it: 50 per cent. At 62 (`glass_style::SIDE_LIGHT`, what a light sidebar keeps over its blur)
/// the tab of a light look read 3.3 to 3.6 : 1 over a dark window, the loudest of the places it rests on, where a dark look's reads 1.04. At 50 it reads 2.6 to 2.8 there,
/// 1.5 over a white page (the hairline holds it) and the desktop of the person shows in it.
pub const SOFT_KEPT: f32 = 0.50;

/// What a resting tab is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftGlass {
    /// The tab's own fill: the floating fill as it is on a dark look; on a light look not white, and see-through where the window can be (alpha under 1).
    pub fill: Hsla,
    /// The hairline round the tab, the text's colour at the share of a floating edge (`EDGE_POP`, `EDGE_STEP_FIRM` where the system asks for Increase contrast).
    /// It is laid with an alpha, unlike the solid line of a card (law 3): a pale solid line round a tab that lets a dark window through would be a bright rim on it.
    pub line: Option<Hsla>,
    /// What a mark on the tab stands in: the floating fill, solid, where the tab itself is no longer that fill, so that the mark reads on it as on a pill.
    pub halo: Option<Hsla>,
}

/// The soft glass of `theme` in this window: see-through unless the window is a Windows one (its rail has nothing behind it, `glass::for_the_rail`), or the system asks for
/// Reduce transparency or for Increase contrast.
pub fn soft_glass(theme: &Theme) -> SoftGlass {
    let can_see = !crate::caption::windows_window() && !crate::access::reduce_transparency();
    soft_glass_in(theme, can_see, crate::access::increase_contrast())
}

/// `soft_glass` with what the window and the system said told by the caller (`see_through`, `firm`), so that a test reads each without touching either. Where the tab is not
/// see-through it is one solid grey: the one it would be seen as over a typical desktop (`typical_desktop`), which reads about 4 : 1 over a white page and over a dark window alike,
/// where over the look's own paper it would read 9 : 1 over a dark one.
pub fn soft_glass_in(theme: &Theme, see_through: bool, firm: bool) -> SoftGlass {
    let floating = fill(theme, Tone::Floating);
    if theme.appearance != Appearance::Light {
        return SoftGlass { fill: floating, line: None, halo: None };
    }
    let paper = Hsla { a: 1.0, ..floating };
    let ink = Hsla { a: 1.0, ..theme.text };
    let grey = Hsla { a: SOFT_KEPT, ..mix(paper, ink, SOFT_INK) };
    SoftGlass {
        fill: if see_through && !firm { grey } else { over(grey, typical_desktop()) },
        line: Some(Hsla { a: if firm { EDGE_STEP_FIRM } else { EDGE_POP }, ..ink }),
        halo: Some(paper),
    }
}
