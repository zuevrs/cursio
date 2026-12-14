//! What a light look makes of the inks that a dark look gets for free (the Light look pack of 2026-11-30): a colour that says a state is still a colour, the quiet glyphs of the frame read as well as a dark look's,
//! and a pane that is not in front keeps its words.
//!
//! The reason is one: a light look's inks are the dark end of their hue (words must read 4.5 to 1 on a pale ground, so the green, the red and the amber are deep ones), and everything that is made from an ink by taking
//! a share of it, taking it further out to read on the worst desktop, or laying it over the page at an alpha, loses more in a light look than the same step costs a dark one: a share of a near-black ink on a pale
//! ground is a grey that has forgotten its hue, the worst desktop that a light pane stands on is a black one (which is not where a light look's window is ever seen), and the same fade of the same ink over a white
//! page is a far greater loss of reading than over a dark one. The mends are here, each for the light looks only; a dark look takes none of them and is what it was.

use super::*;

/// What a word that says how an agent stands (`ok`, `warn`, `danger`) must still read on every surface of the Glass of a light look over the WORST desktop (a black one): a mark's 3 to 1, the least that the
/// quiet words keep there (`QUIET_WORST_LEAST`). The 4.5 to 1 that words are asked is read on a typical desktop (`TYPICAL_DESKTOP`), as the quiet words' floors are.
pub(super) const MARK_WORST_LEAST: f32 = QUIET_WORST_LEAST;

/// The same for a dot (`waiting`, `done`), which is asked 3 to 1 on a typical desktop: over the worst one it keeps 2 to 1, where it is a colour that is seen and not a grey that was moved to be read.
pub(super) const DOT_WORST_LEAST: f32 = 2.0;

/// A mark that was walked toward black to read (`readable`) comes out with less chroma than it went in with: the walk mixes it with black, and a share of black in a colour is a share of grey. Reading takes
/// lightness and nothing else (a contrast is a ratio of luminances, and CIELAB's L* is a function of luminance alone), so a colour of the lightness it came out with, and of the hue and the chroma it went in
/// with where the screen can show them, reads exactly the same and is a colour: the `+9` of the Glass of Cursio Light was a grey-green at C* 24.5 beside the C* 37 of the green it is made from, and its `-3` a
/// brown at C* 40 beside the red's 65.
pub(super) fn keep_chroma(original: Hsla, walked: Hsla) -> Hsla {
    let ((l_was, chroma, hue), (l_now, ..)) = (diff_colours::lch_of(original), diff_colours::lch_of(walked));
    if (l_was - l_now).abs() < 0.5 || chroma < 4.0 {
        return walked;
    }
    Hsla { a: walked.a, ..diff_colours::from_lch(l_now, chroma, hue) }
}

/// The least that the picture of an icon button of the frame at rest (`Theme::chrome_rest`) reads on the grounds of a light look (on the Glass: over a typical desktop). It is the floor of the quiet words
/// (`DIM_LEAST`), because a glyph at rest in a light look read 3.3 to 4.4 to 1 where a dark look's reads 4.5 to 5.6 (the list foot's plus 3.31, the history glyph 3.42, the close x 4.00, the eye 4.35).
pub(super) const REST_LEAST_LIGHT: f32 = DIM_LEAST;

/// How much of what `fade_amount` says a pane that is not in front loses in a light look, as a share: the steps that Settings offers (`FADE_STEPS`) come to six tenths of themselves, so the default 0.3 is
/// 0.18. The same alpha of the same ink over a white page is a far greater loss of reading than over a dark one: at 0.3 the quiet words of Cursio Light read 3.5 to 4.0 to 1 and its faintest words 2.9 to 3.2,
/// where Cursio Dark's read 4.5 to 4.9 and 3.6 to 3.7. At 0.18 the quiet words read 4.4 to 5.4 and the faintest 4.0 (`pane_fade_tests` holds the relation to a dark look's, not the numbers).
pub const FADE_REACH_LIGHT: f32 = 0.6;

/// How much of itself the mark of a tab that is not the picked one keeps in the tab strip of the model's menu: 0.55 on a dark look, and 0.64 on a light one, where a dark glyph at 0.55 of itself over a pale
/// tab read 2.9 to 1 (Droid's).
pub const UNLIT_OPACITY_DARK: f32 = 0.55;
pub const UNLIT_OPACITY_LIGHT: f32 = 0.64;

impl Theme {
    /// How much of the amount of the fade of a pane that is not in front (`fade_amount`) this look takes: all of it in a dark look, `FADE_REACH_LIGHT` of it in a light one (`workspace::pane_fade::amount_in`
    /// applies it to the steps and never to a number that the person wrote himself).
    pub fn fade_reach(&self) -> f32 {
        if self.appearance == Appearance::Dark { 1.0 } else { FADE_REACH_LIGHT }
    }

    /// How much of itself the mark of a tab that is not the picked one keeps (`chat_ui::model_menu::tabs_view`).
    pub fn unlit_opacity(&self) -> f32 {
        if self.appearance == Appearance::Dark { UNLIT_OPACITY_DARK } else { UNLIT_OPACITY_LIGHT }
    }

    /// The ink of an icon button of the frame at rest, as this look makes it from its quiet ink `dim`: `chrome_rest_of` in a dark look (the quiet ink at 70 per cent of its alpha, and as much more as 3 to 1 on
    /// every ground takes), and in a light look that made more of itself in small steps until it reads `REST_LEAST_LIGHT` on the grounds that a typical desktop leaves (a solid look: its grounds), and never more than
    /// the quiet ink whole, so a hover still brings something back.
    pub(super) fn rest_of(&self, dim: Hsla) -> Hsla {
        let rest = chrome_rest_of(dim, &self.chrome_grounds());
        if self.appearance == Appearance::Dark {
            return rest;
        }
        let grounds = if self.glass { self.glass_grounds_over(&[typical_desktop()]) } else { self.chrome_grounds() };
        let lifted = firm(dim, &grounds, rest.a, REST_LEAST_LIGHT);
        Hsla { a: lifted.a.min(dim.a).max(rest.a), ..lifted }
    }

    /// The faintest ink `faint`, which `inked` has made read `FAINT_LEAST` on every surface that `ink_surfaces` lists, made more of itself in the same small steps until it reads `FAINT_LEAST` on the middle of
    /// the pill of the picked tab as well, where the faintest words of a picked row stand (`picked_pill_over`). That pill is what `design::picked_look` draws, the ground taken towards the text until it is
    /// `OPEN_TAB_LEAST` from the bar, and it is deeper than the white at 92 per cent that the list holds in its place (`pill_active`), so a light look that read 4.5 on all of those read 4.3 to 4.4 there. An ink that
    /// reads there already is left as it is, and one rule serves every light look, one that is added later too. A dark look takes none of it.
    pub(super) fn faint_on_the_pill(&self, faint: Hsla) -> Hsla {
        if self.appearance == Appearance::Dark {
            return faint;
        }
        firm(faint, &[self.picked_pill_over(to_hsla(self.term.bg))], faint.a, FAINT_LEAST)
    }
}
