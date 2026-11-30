//! The tile behind the icon of a page in the list of the Settings: ONE neutral family for every page, and the one picked-row blue for the page that is open.
//!
//! A tile is the page's glyph on a small square that is the ink's own 10 per cent over the list (the recipe of an off switch's track, `Theme::switch_track`, with a smaller veil: it is lighter than the
//! list on a dark look and darker on a light one, where the tone of a well was a black square on the dark list), the same for every page (About and Diagnostics too), so that nothing in the list is louder
//! than anything else but the page that is open: its tile is the fill of a picked row (`Theme::pick`, the accent made deep so that its light glyph reads on it: the accent itself is pale on a dark look, and
//! `accent_rules` keeps the accent for what can be pressed and what is on, never for a state), with `on_pick` on it. On the light look that fill is the accent itself, the very fill that a switch that is on has.
//! Rex Beta draws the tile of a page as a picture, so there is no fill of theirs to follow by number; what is followed is its row, 28 high, with ONE plate for the page that is open and
//! ONE accent in the whole sidebar. Five hues of the palette, one for each group of pages, were drawn here before (his A1119 had shown Rex's tiles in colour); a fresh look at the window found that the
//! list then carried more colour than anything else on the page.

use super::*;
use crate::design::{Form, Shaped};

/// How big the tile is: the glyph and two points of air at each side of it.
const TILE: f32 = controls::ICON_SMALL + 8.0;

/// How much of the ink a tile at rest is: the veil that makes a square of the list's own ground, on either look.
const VEIL: f32 = 0.10;

/// How much of a tile is left for a page that a search found nothing in: the faintest page is the faintest tile.
const FAINT: f32 = 0.45;

impl SettingsView {
    /// The icon of a page in the list: its glyph on the tile. `ink` is the colour of the row's words, which the glyph of a tile at rest has too; `open` is the page that is open, whose tile is the picked fill, and
    /// `faint` a page that a search found nothing in.
    pub(super) fn page_icon(&self, page: Page, ink: Hsla, open: bool, faint: bool) -> AnyElement {
        let theme = self.theme;
        let frame = div().w(px(TILE)).h(px(TILE)).flex_none().flex().items_center().justify_center().shaped(Form::of_side(TILE));
        let (frame, glyph_ink) = if open { (frame.bg(theme.pick), theme.on_pick) } else { (frame.bg(Hsla { a: VEIL, ..theme.text }), ink) };
        frame.when(faint, |tile| tile.opacity(FAINT)).child(glyph(page.icon(), controls::ICON_SMALL, glyph_ink)).into_any_element()
    }
}
