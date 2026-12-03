//! The `higher` step of the setting `text_contrast` (b2025; T3 Code mixes its text colour towards the target of the look): the words of a
//! finished theme taken further from what is behind them than the look has them.
//!
//! It is a pass over a theme that is made already, a Classic look, the Glass or the look on Mica, and never a part of making one, so that `normal` is every look exactly as
//! it was (`with_text_contrast` hands the theme back as it is) and a look is made the one way whatever the setting says. The main words go half of the way to white (a dark
//! look) or to black (a light one) and then on, in small steps and no further than it takes, until they read `HIGHER_TEXT_LEAST` on every surface they are drawn on; the quiet
//! words and the faintest are worked out again from the new main words, as `Theme::inked` works them out, at the higher floors that sit under them in the same order.
//! The colours of a look (its accent, its marks of a state, its ring, the colours of a Project) and the text of a pane stay what they were.

use super::*;
use crate::config::TextContrast;

/// How far the main words go towards the end of their family before anything is asked of them: half of the way.
const HIGHER_MIX: f32 = 0.5;

/// The least that the main words read at `higher`, on every surface they are drawn on, as the web counts contrast. Where `normal` asks 4.6 (`DIM_LEAST`) of the words that are the
/// text's own colour and the quiet words are made of, this is the enhanced level of WCAG (7 : 1) and then some, so that the three steps still stand apart above it.
pub const HIGHER_TEXT_LEAST: f32 = 12.0;

/// The least that the quiet words read at `higher` (`normal`: 4.6, a press included; on the Glass 4.6 over a typical desktop and a mark's 3 over the worst one, since the owner's A1024: `higher` is not moved by
/// that, it reads this on every surface over the worst desktop as it always did, so the strict reading is the one that keeps a white desktop).
pub const HIGHER_DIM_LEAST: f32 = 9.0;

/// The least that the faintest words read at `higher` (`normal`: 4.5). It is the enhanced level of WCAG, which is asked of words of any size; the faintest are held to
/// `FAINT_PRESSED_LEAST` while a surface is being pressed, as they always were.
pub const HIGHER_FAINT_LEAST: f32 = 7.0;

/// How many times the main words are moved and read again at `higher`, at the most: the fills that they are read on hold a tenth of them, so a round moves the surfaces a tenth as far as it moved the
/// words, and a look settles in three or four.
const HIGHER_ROUNDS: usize = 12;

/// Whether two inks are the same one: the three channels are no more than 0.0001 apart in all (what a move of no steps comes to after the trip through the channels that `mix` makes).
fn same_ink(one: Hsla, other: Hsla) -> bool {
    let (one, other) = (one.to_rgb(), other.to_rgb());
    (one.r - other.r).abs() + (one.g - other.g).abs() + (one.b - other.b).abs() < 1e-4
}

impl Theme {
    /// This theme with the words of the window at the contrast the setting asks: `normal` is the theme itself, `higher` is `higher`.
    pub fn with_text_contrast(self, contrast: TextContrast) -> Theme {
        match contrast {
            TextContrast::Normal => self,
            TextContrast::Higher => self.higher(),
        }
    }

    /// Every surface the words of the window are drawn on, as `(held, pressed)` (`ink_surfaces` says them for a solid look and for Mica): on the Glass each is what it comes to over
    /// the worst desktop there could be behind the window, white behind a dark look and black behind a light one, as `glassy_held` reads them, and the presses are in the first.
    pub(super) fn words_stand_on(&self) -> (Vec<Hsla>, Vec<Hsla>) {
        if self.glass {
            let dark = self.appearance == Appearance::Dark;
            return (self.glass_surfaces(self.held_desktop(if dark { white() } else { black() })), Vec::new());
        }
        self.ink_surfaces()
    }

    /// The main words half way to the end of their family and then as far as they must go for `HIGHER_TEXT_LEAST`, and the quiet and the faintest words worked out from them
    /// again (see the head of this file). The fills that are pointed at and picked are mixed with the text, so the text is read against them twice: once to move it, once to
    /// read the surfaces that its move changed.
    fn higher(mut self) -> Theme {
        let was = self;
        let dark = self.appearance == Appearance::Dark;
        let (held, pressed) = self.words_stand_on();
        let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
        let mut text = Hsla { a: 1.0, ..mix(self.text, pole_of(&every), HIGHER_MIX) };
        // Each move of the text moves the surfaces that it is read on (the fills hold a share of it), so it is read again until a round moves it no more: two rounds, as it was, ended a hair under
        // the floor on a pure black ground (11.83 to 1, b4905). A text that cannot settle is on its way to the end of the family, and the rounds run out a few steps before it.
        for _ in 0..HIGHER_ROUNDS {
            self.text = text;
            let (held, pressed) = self.words_stand_on();
            let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
            let moved = readable_on(text, &every, HIGHER_TEXT_LEAST);
            let settled = same_ink(moved, text);
            text = moved;
            if settled {
                break;
            }
        }
        self.text = text;
        let (held, pressed) = self.words_stand_on();
        let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
        let faint = firm(text, &held, 0.44, HIGHER_FAINT_LEAST);
        let faint = firm(faint, &pressed, faint.a, FAINT_PRESSED_LEAST);
        let dim = firm(text, &every, if dark { 0.62 } else { 0.60 }, HIGHER_DIM_LEAST);
        self.text_dim = apart(dim, faint, &every);
        self.text_faint = faint;
        self.chrome_rest = self.rest_of(self.text_dim);
        self.strict_words = true;
        // A look of the middle (a pink ground, a grey one under the Glass) has surfaces that no end of the scale is far from, and the end that `pole_of` picks by how light they are on
        // the average can be the nearer one: such a look is left as it was, for `higher` is never nearer to a surface than `normal` was.
        let (held, _) = was.words_stand_on();
        let reads = |ink: Hsla| held.iter().map(|surface| contrast(over(ink, *surface), *surface)).fold(f32::MAX, f32::min);
        let nearer = [(was.text, self.text), (was.text_dim, self.text_dim), (was.text_faint, self.text_faint)].into_iter().any(|(before, after)| reads(after) < reads(before) - 1e-3);
        if nearer { was } else { self }
    }
}
