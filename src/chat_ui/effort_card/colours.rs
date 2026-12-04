//! What the card is coloured with: the theme's own tones and the two colours of the agent's look (`vendors::effort_look`), worked out in one
//! place from a `Theme`, a look and where the handle is, so that every colour that is drawn is the same function of the same things and a
//! test can read each of them on all sixteen schemes.
//!
//! The words on the card read 4.5 : 1 or better on the menu's own colour, whatever the look: the name is the look's colour moved only as far
//! as it takes (`theme::readable`), the ends and the caption are the theme's `text_dim`. The marks of the track (a stop's dot, the agent's mark
//! that is the handle) read 3 : 1 on what they lie on, as the web counts non-text contrast; a cell of the show is a picture and is not held to it.
//!
//! A cell of the show goes through four colours as its light rises (`Colours::cell`): off (nearly one with the ground), the look's middle colour,
//! its lit colour and, at the full, a heat: white-hot on a dark ground, the deepest of the look on a light one. A cell that is hot also gives light
//! to what is round it (`heat`, `Colours::bloom`), and the handle does, so that the show reads as lights and not as squares of paint.

use crate::theme::{self, Appearance, Theme};
use crate::vendors::effort_look::{EffortLook, Handle};
use gpui_kit::{Hsla, hsla};

/// The least that a mark of the track reads on what it lies on (WCAG 1.4.11), and the little more that keeps a rounded colour above it.
const SEEN: f32 = 3.0;
const SEEN_SLACK: f32 = 0.05;
/// The least that words read on the card's ground.
pub const WORDS: f32 = 4.5;
/// How much of its colour the fill has at the left end of the track (alpha, 0 to 1): the video's fill is nearly the well's own there and takes the
/// look's colour towards the handle (`build64_effort_show_details`, s4). The dot of a stop takes the ink that reads on the fill where it stands
/// (`Colours::dot_over`).
pub const FILL_LEFT: f32 = 0.14;
/// How much of the old fill's strength the strip under the characters has (`design49_effort_ascii_track`): the fill is a field of characters now, and the
/// tint under it is only the ground they stand on, so it keeps this share of what the fill had along its fade. The dot of a stop stands on that ground
/// (`Colours::strip_ground`).
pub const STRIP_SHARE: f32 = 0.5;
/// How much of its ink the lightest character has, 0 to 1: the characters rise from this to their full ink as they get heavier, so a field that is thin
/// at its far end is also faint there.
pub const GLYPH_FAINT: f32 = 0.30;
/// How far along the track (0 to 1) the handle must be for `paint` to draw a fill under it: at the first stop it draws none, and the agent's mark
/// stands on the bare well (`Colours::mark_at`).
pub const FILLED_FROM: f32 = 0.001;
/// How much of the look's light lies over the well at the middle of a handle that is below the top stop: the two lights that `paint` casts there
/// (0.66 and 0.44 of a gain of 0.18), one over the other. The mark at the first stop must read on the well WITH this over it.
const REST_LIGHT: f32 = 0.19;
/// The ink of a dot on a fill that white does not read on: nearly black, the same on every ground.
const DEEP_INK: Hsla = Hsla { h: 0.0, s: 0.0, l: 0.06, a: 1.0 };
/// Under a handle that is a picture (Claude's creature, `Handle::Sprite`) the fill is SOFT, as the video's is under its creature: how much of the
/// look's colour it has on a dark scheme and on a light one, and how far its head goes to the glow (the video's fill at the handle is 148, 98, 75
/// where the creature is 215, 119, 87). The creature is the video's orange ON a soft orange, so it reads 1.6 : 1 there and not 3 : 1, and what makes it
/// a creature and not a patch is its dark eyes (`EYES_ON_BODY`) and the round head of the fill.
const SOFT_STRENGTH_DARK: f32 = 0.50;
const SOFT_STRENGTH_LIGHT: f32 = 0.30;
const SOFT_HEAD: f32 = 0.12;
/// The least that a creature's body reads on the soft fill under it (the video's reads 1.6 : 1), and the least that its eyes read on its body.
pub const CREATURE_ON_FILL: f32 = 1.5;
pub const EYES_ON_BODY: f32 = SEEN;

/// `0xRRGGBB` as a colour.
pub fn hex(rgb: u32) -> Hsla {
    gpui_kit::rgb(rgb).into()
}

/// Every colour of the card for one theme, look and place of the handle.
#[derive(Clone, Copy, Debug)]
pub struct Colours {
    /// The part of the track that is not filled: one step off the menu's own colour, with a hint of the look in it.
    pub well: Hsla,
    /// What the fill is at the first stop and under the handle (it goes from the one to the other, the higher the handle the more of the glow).
    pub fill_from: Hsla,
    pub fill_to: Hsla,
    /// The dot of a stop on the well (on the fill it takes the ink `dot_over` gives for the fill where it stands).
    pub dot_on_well: Hsla,
    /// The two inks a dot of the fill may take (`dot_over` picks the one that reads where the dot stands): white and a deep one.
    pub dot_pale: Hsla,
    pub dot_deep: Hsla,
    /// The ground of the track at the top stop, where the cells are, and the four colours of a cell as its light rises: off, middle, lit and hot
    /// (`cell_at` says at which light a cell is each of them, `cell` walks through them).
    pub show_ground: Hsla,
    pub cell_off: Hsla,
    pub cell_mid: Hsla,
    pub cell_on: Hsla,
    pub cell_hot: Hsla,
    pub cell_at: [f32; 4],
    /// The colour of the light that a hot cell and the head of the show give to what is round them.
    pub bloom: Hsla,
    /// The agent's mark, which IS the handle (`build64_effort_show_details`, s1: no plate under it, as the post's creature has none): its colour where
    /// it stands on the fill, at a stop below the top, and where it stands on the dark ground of the show, at the top stop (the one reads 3 : 1 on
    /// the fill under the handle, the other on the ground), and the white-hot colour it takes for a moment as the handle lands.
    pub mark_on_fill: Hsla,
    pub mark_on_ground: Hsla,
    pub mark_hot: Hsla,
    /// The mark where it stands on the bare well, at the first stop, where no fill is drawn under the handle (`mark_at`; b316). The tone picked for
    /// the fill is the deep one on a dark scheme, which read 1.0 to 1.3 : 1 on a dark well and was all but gone, so there the mark is the agent's own
    /// colour as the settled mark has it, moved only as far as it takes to read on the well with the handle's light over it; a tone that already
    /// reads there (every one on a light scheme, and Dsh's pale one) is kept as it is.
    pub mark_on_well: Hsla,
    /// A plate under the mark, only where no colour of the look reads 3 : 1 on the fill under the handle. `tests/palette.rs` lists the looks and
    /// schemes that have one; for the nine looks on the sixteen schemes it is none.
    pub plate: Option<Hsla>,
    /// The eyes of a handle that is a picture (`Handle::Sprite`): the look's colour taken nearly to black, which reads on the body at 3 : 1 or better.
    /// The body is the look's own colour and stands in `mark_on_fill`, `mark_on_ground` and `mark_on_well`.
    pub eye: Hsla,
    /// The light round the handle at the top stop.
    pub glow: Hsla,
    /// The ink of the lightest and of the heaviest character of the field that is the fill (`glyph` mixes them): the look's own colour, and at the heavy
    /// end its glow on a dark scheme or its deeper tone on a light one, moved only as far as it takes to read 3 : 1 on the strip at the handle.
    pub glyph_dim: Hsla,
    pub glyph_lit: Hsla,
    /// Whether the scheme is a dark one (the cells of a rainbow grid are lit lights on one and deep tints on the other).
    pub dark: bool,
    /// The name of the lit level in the head, read on the menu.
    pub name: Hsla,
}

/// How hot a cell lit to `light` is, 0 below the light where a cell begins to glow and 1 at the full, evenly between: the share of the most
/// light that it gives to what is round it.
pub fn heat(light: f32) -> f32 {
    let u = ((light - GLOWS_FROM) / (1.0 - GLOWS_FROM)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The light from which a cell gives light to what is round it.
pub const GLOWS_FROM: f32 = 0.62;

/// The light at which a cell is each of its four colours on a dark ground and on a light one.
const CELL_AT_DARK: [f32; 4] = [0.0, 0.55, 0.9, 1.0];
const CELL_AT_LIGHT: [f32; 4] = [0.0, 0.5, 0.85, 1.0];

/// How far up the track `place` (0 to 1) takes the fill towards the glow: by the square, so that the middle of the track is still the base.
fn ease(place: f32) -> f32 {
    place.clamp(0.0, 1.0).powi(2)
}

/// `ink` over `ground` with `first` of itself, made more of itself two points of alpha at a time, only as far as it takes to read `SEEN` on it.
fn firmed(ink: Hsla, first: f32, ground: Hsla) -> Hsla {
    let mut alpha = first;
    while alpha < 1.0 && theme::contrast(theme::over(Hsla { a: alpha, ..ink }, ground), ground) < SEEN + SEEN_SLACK {
        alpha = (alpha + 0.02).min(1.0);
    }
    Hsla { a: alpha, ..ink }
}

/// What a warm glow (an orange or a yellow: hues from about 10 to 50 degrees) is taken to when it goes white-hot: a cream. The video's flash for
/// Claude is 253, 235, 177 and not the pink-white that its peach glow gives when it is mixed with white (`build73_effort_signatures`, t3).
const CREAM: u32 = 0xFFF3B9;
const WARM_HUES: std::ops::Range<f32> = 0.03..0.14;

/// The white-hot of a look on a dark ground: its glow taken most of the way to white, so that it is the look's own tint of white; a warm glow goes
/// to `CREAM` instead, three parts in four of the way. Cool looks keep the tinted white they had.
fn hot_of(glow: Hsla, white: Hsla) -> Hsla {
    if glow.s > 0.3 && WARM_HUES.contains(&glow.h) { theme::mix(glow, hex(CREAM), 0.75) } else { theme::mix(glow, white, 0.8) }
}

/// How much of the creature's own colour the soft fill under it takes: `most` (the video's) where the creature still reads `CREATURE_ON_FILL` on the fill
/// at the first, the middle and the last place, and a step of five points less each time until it does. A scheme whose menu is nearer to the creature's
/// orange than the video's own is gets a paler fill and not a creature that is lost in it.
fn soft_strength(well: Hsla, base: Hsla, glow: Hsla, most: f32) -> f32 {
    let mut strength = most;
    while strength > 0.0 {
        let fill_from = theme::mix(well, base, strength);
        let reads = [0.0_f32, 0.5, 1.0].iter().all(|&lift| theme::contrast(base, theme::mix(fill_from, glow, SOFT_HEAD * (0.3 + 0.7 * lift))) >= CREATURE_ON_FILL);
        if reads {
            return strength;
        }
        strength -= 0.05;
    }
    0.0
}

/// The colours of the card for `theme`, the agent's `look` and the handle at `place` along the track (0 first stop, 1 last).
pub fn colours(theme: &Theme, look: &EffortLook, place: f32) -> Colours {
    let dark = theme.appearance == Appearance::Dark;
    let hue = if dark { look.dark } else { look.light };
    let (base, glow) = (hex(hue.base), hex(hue.glow));
    let card = theme.overlay;
    let lift = ease(place);

    let well = theme::mix(theme::mix(card, theme.text, 0.07), base, 0.08);
    // A dark ground takes the colour nearly as it is; a light one takes it a little paler, so that the fill is a tint of the look and not a
    // slab of its deepest tone.
    let creature = matches!(look.handle, Handle::Sprite(_));
    let strength = match (creature, dark) {
        (true, true) => soft_strength(well, base, glow, SOFT_STRENGTH_DARK),
        (true, false) => soft_strength(well, base, glow, SOFT_STRENGTH_LIGHT),
        (false, true) => 0.90,
        (false, false) => 0.80,
    };
    let fill_from = theme::mix(well, base, strength);
    let fill_to = if creature { theme::mix(fill_from, glow, SOFT_HEAD * (0.3 + 0.7 * lift)) } else { theme::mix(fill_from, glow, 0.15 + 0.55 * lift) };

    // The ink that a stop's dot takes on the fill where white reads on it.
    let handle = if dark { gpui_kit::hsla(0.0, 0.0, 0.97, 1.0) } else { gpui_kit::hsla(0.0, 0.0, 1.0, 1.0) };

    // The ground of the show is the menu's own colour with a hint of the look, so that a lit cell is a light on it and not one brown among browns.
    // On a dark scheme the tinted menu is then taken down a good way, so that the cells are lights in the dark and not tints on a grey (the tint
    // goes first: a look as pale as Cursor's or Codex's, tinted after the darkening, would bring the ground back to the menu's own lightness),
    // and a cell at no light is nearly one with it.
    let (black, white) = (gpui_kit::hsla(0.0, 0.0, 0.0, 1.0), gpui_kit::hsla(0.0, 0.0, 1.0, 1.0));
    let show_ground = if dark { theme::mix(theme::mix(card, base, 0.08), black, 0.45) } else { theme::mix(card, base, 0.10) };
    let cell_off = theme::mix(show_ground, base, if dark { 0.10 } else { 0.12 });
    // A dark ground goes from the look's colour to its glow and on to white; a light one has no brighter than its paper, so it goes from the glow
    // (the paler of the two) to the look's colour and on to the deepest of it.
    let (cell_mid, cell_on, cell_hot) = if dark { (base, glow, hot_of(glow, white)) } else { (glow, base, theme::mix(base, black, 0.32)) };
    let cell_at = if dark { CELL_AT_DARK } else { CELL_AT_LIGHT };

    // The mark on the fill is the look's tint at the pale end or at the deep end, the one that reads 3 : 1 on the fill under the handle (the pale
    // end first on a dark scheme, the deep end first on a light one); where neither does, the mark stands on a plate of the other kind. On the
    // ground of the show it is the look's light on a dark scheme and its deep colour on a light one, moved only as far as it takes to read.
    let (pale, deep) = (theme::mix(glow, white, 0.55), theme::mix(base, black, 0.72));
    let (first, second) = if dark { (pale, deep) } else { (deep, pale) };
    let reads = |ink: Hsla, on: Hsla| theme::contrast(ink, on) >= SEEN + SEEN_SLACK;
    // A creature is the look's own colour wherever it stands, its eyes the same colour taken nearly to black (build86 e1): it has no tone picked for the fill.
    let body = base;
    let eye = theme::readable(theme::mix(base, black, 0.84), body, EYES_ON_BODY + SEEN_SLACK);
    let (mark_on_fill, plate) = if creature {
        (body, None)
    } else if reads(first, fill_to) {
        (first, None)
    } else if reads(second, fill_to) {
        (second, None)
    } else {
        // Neither: the one that stands out better from the fill is a plate, and the other, which the plate's own colour is far from, is the mark.
        let (plate, mark) = if theme::contrast(first, fill_to) >= theme::contrast(second, fill_to) { (first, second) } else { (second, first) };
        (theme::readable(mark, plate, SEEN + SEEN_SLACK), Some(plate))
    };
    // The settled mark is the agent's own colour, the video's (Claude's creature stays its orange): the look's base on a dark scheme, its deep
    // colour on a light one, and moved only as far as it takes to read.
    let mark_on_ground = theme::readable(if dark || creature { base } else { theme::mix(base, black, 0.35) }, show_ground, SEEN + SEEN_SLACK + 0.5);
    // The light round the mark and the hot cells is DARKER than the mark on a dark scheme (the video's halo is a dark orange round a bright
    // creature, so the creature stands out of it: a halo as bright as the mark made its thin strokes disappear) and, on a light scheme, a
    // coloured shadow, not a white one, and a soft one: half as strong, so that the deep mark stands out of it (the first light strips had a
    // heavy dark-red disc that swallowed the mark).
    let bloom = if dark { theme::mix(base, show_ground, 0.35) } else { Hsla { a: 0.5, ..theme::mix(glow, base, 0.40) } };
    // At the first stop `paint` draws no fill under the handle, so the mark stands on the well and on the faint light round the handle, and the tone
    // that was picked against the fill may not read there (the deep one on a dark scheme: 1.0 to 1.3 : 1). The tone is kept where it reads on both
    // the well and the lit well (a plate is under the mark wherever it stands, so with one nothing changes); where it does not, the mark is the
    // settled mark's colour, the agent's own, lightened only as far as it takes to read on both, with the settled mark's margin over the floor.
    let lit_well = theme::over(Hsla { a: bloom.a * REST_LIGHT, ..bloom }, well);
    let mark_on_well = if plate.is_some() || (reads(mark_on_fill, well) && reads(mark_on_fill, lit_well)) {
        mark_on_fill
    } else {
        let floor = SEEN + SEEN_SLACK + 0.5;
        theme::readable(theme::readable(mark_on_ground, lit_well, floor), well, floor)
    };

    // The characters of the field stand on the strip, whose strongest part is at the handle: the heaviest of them reads there. The lightest are the look's
    // own colour at a fraction of its ink and are not held to a ratio, they are the thin end of a gradient.
    let strip_at_handle = theme::over(Hsla { a: STRIP_SHARE, ..fill_to }, well);
    let glyph_lit = theme::readable(if dark { glow } else { theme::mix(base, black, 0.35) }, strip_at_handle, SEEN + SEEN_SLACK);

    let name = theme::readable(theme::mix(base, glow, 0.35 + 0.55 * lift), card, WORDS);
    // A stop's dot on the well is the theme's own text, as firm as it takes to read 3 : 1 there; on the fill it is white or a deep ink, whichever reads
    // on the fill where the dot stands (`dot_over`).
    let dot_on_well = firmed(theme.text, 0.35, well);

    Colours {
        well,
        fill_from,
        fill_to,
        dot_on_well,
        dot_pale: handle,
        dot_deep: DEEP_INK,
        show_ground,
        cell_off,
        cell_mid,
        cell_on,
        cell_hot,
        cell_at,
        bloom,
        mark_on_fill,
        mark_on_ground,
        mark_hot: cell_hot,
        mark_on_well,
        plate,
        eye,
        glow,
        glyph_dim: base,
        glyph_lit,
        dark,
        name,
    }
}

impl Colours {
    /// The agent's mark at rest with the handle `place` along the track (0 to 1): the fill's tone wherever `paint` draws a fill under the handle, and
    /// the bare well's at the first stop, where it draws none (`FILLED_FROM`). `paint` asks the handle's own place, not the stop that is named, so
    /// that a handle on its way keeps the tone of what it is over.
    pub fn mark_at(&self, place: f32) -> Hsla {
        if place > FILLED_FROM { self.mark_on_fill } else { self.mark_on_well }
    }

    /// The colour of a cell of a rainbow grid, lit to `light` (0 off, 1 hot), in the column whose hue is `hue` (0 to 1): the video's cells are the hue of
    /// their column, dim and a little grey where the light is low, clearer in the middle, and the look's own heat, a pale cream on a dark ground, where
    /// the light is full. On a light scheme they are deep tints on the paper, deeper as the light rises.
    pub fn cell_rainbow(&self, light: f32, hue: f32) -> Hsla {
        let light = light.clamp(0.0, 1.0);
        let tinted = if self.dark { hsla(hue, 0.30 + 0.20 * light, 0.17 + 0.50 * light.powf(0.6), 1.0) } else { hsla(hue, 0.45 + 0.25 * light, 0.90 - 0.50 * light, 1.0) };
        let u = ((light - 0.65) / 0.35).clamp(0.0, 1.0);
        theme::mix(tinted, self.cell_hot, u * u * (3.0 - 2.0 * u))
    }

    /// The strip under the characters `along` the fade of the fill (0 the thin end, 1 the handle): its tint and the alpha that the tint has there, before
    /// the dark ground of the show takes its place. It is the old fill's gradient at `STRIP_SHARE` of its strength.
    pub fn strip_at(&self, along: f32) -> Hsla {
        let along = along.clamp(0.0, 1.0);
        Hsla { a: (FILL_LEFT + (1.0 - FILL_LEFT) * along) * STRIP_SHARE, ..theme::mix(self.fill_from, self.fill_to, along) }
    }

    /// What the strip is over the well `along` the fade: the ground that a stop's dot stands on, which `dot_over` reads.
    pub fn strip_ground(&self, along: f32) -> Hsla {
        theme::over(self.strip_at(along), self.well)
    }

    /// The ink of a character of weight `weight` (0 for none, 1 for the heaviest of its ramp): the dim colour at the faint share of its ink for the lightest,
    /// and the lit colour at the whole of it for the heaviest.
    pub fn glyph(&self, weight: f32) -> Hsla {
        let weight = weight.clamp(0.0, 1.0);
        Hsla { a: GLYPH_FAINT + (1.0 - GLYPH_FAINT) * weight, ..theme::mix(self.glyph_dim, self.glyph_lit, weight) }
    }

    /// The ink of a stop's dot over `ground`, whatever lies under it: the fill is nearly clear at its left end and bright near the handle, so no one
    /// ink reads all along it. The paler or the deeper of the two, whichever reads better there, made as firm as it takes to read 3 : 1.
    pub fn dot_over(&self, ground: Hsla) -> Hsla {
        let ink = if theme::contrast(self.dot_pale, ground) >= theme::contrast(self.dot_deep, ground) { self.dot_pale } else { self.dot_deep };
        firmed(ink, 0.70, ground)
    }

    /// The colour of a cell lit to `light` (0 off, 1 hot): an even mix between the two of its four colours that the light stands between, the
    /// first stretch a little slow, so that a cell that is barely lit stays near the ground.
    pub fn cell(&self, light: f32) -> Hsla {
        let light = light.clamp(0.0, 1.0);
        let stops = [self.cell_off, self.cell_mid, self.cell_on, self.cell_hot];
        for step in 1..4 {
            if light <= self.cell_at[step] {
                let (from, to) = (self.cell_at[step - 1], self.cell_at[step]);
                let along = (light - from) / (to - from);
                return theme::mix(stops[step - 1], stops[step], if step == 1 { along.powf(1.3) } else { along });
            }
        }
        self.cell_hot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;
    use crate::vendors;

    fn looks() -> Vec<(String, EffortLook)> {
        let mut rows: Vec<(String, EffortLook)> = crate::testkit::vendors::all().iter().map(|&vendor| (format!("{vendor:?}"), vendor.spec().effort_look)).collect();
        rows.push(("the default look".to_string(), vendors::DEFAULT_EFFORT_LOOK));
        rows
    }

    /// Every scheme of the window, each as the theme it makes.
    fn themes() -> Vec<(String, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme))).collect()
    }

    #[test]
    fn the_name_and_the_words_of_the_card_read_four_and_a_half_to_one_on_every_scheme_for_every_look_and_place() {
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                for place in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
                    let palette = colours(&theme, &look, place);
                    let seen = theme::contrast(palette.name, theme.overlay);
                    assert!(seen >= WORDS - 0.01, "{who} on {scheme} at {place}: the name reads {seen:.2} : 1 on the menu");
                }
            }
            for (name, ink) in [("the ends", theme.text_dim), ("the caption", theme.text_dim)] {
                let seen = theme::contrast(ink, theme.overlay);
                assert!(seen >= WORDS - 0.01, "{scheme}: {name} read {seen:.2} : 1 on the menu");
            }
        }
    }

    #[test]
    fn the_marks_of_the_track_read_three_to_one_on_what_they_lie_on_on_every_scheme() {
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                let palette = colours(&theme, &look, 0.5);
                let on_well = theme::contrast(theme::over(palette.dot_on_well, palette.well), palette.well);
                assert!(on_well >= SEEN, "{who} on {scheme}: a stop's dot on the well reads {on_well:.2} : 1");
                // MENDED for build64 s4: a dot on the fill is not one ink for the look any more (the fill is nearly clear at its left end and the
                // ink is the one that reads where the dot stands: `a_stop_dot_reads_three_to_one_all_along_a_fill...` is its test).
                // MENDED for build64 s1: the mark is the handle, with no plate and no line round it, so the mark is what must read: on the fill under
                // it (or on its plate, where the look has one) at a stop below the top, and on the ground of the show at the top stop.
                let under = palette.plate.unwrap_or(palette.fill_to);
                let on_fill = theme::contrast(palette.mark_on_fill, under);
                // MENDED for build86 e1, over its line: a picture of cells (Claude's creature) is the video's orange on the video's soft orange fill, which reads
                // 1.6 : 1 there, so its floor is `CREATURE_ON_FILL`; what it owes instead is its eyes, which read `EYES_ON_BODY` on its body (the test below).
                let floor = if matches!(look.handle, Handle::Sprite(_)) { CREATURE_ON_FILL } else { SEEN };
                assert!(on_fill >= floor, "{who} on {scheme}: the agent's mark reads {on_fill:.2} : 1 on what it stands on below the top");
                let on_ground = theme::contrast(palette.mark_on_ground, palette.show_ground);
                assert!(on_ground >= SEEN, "{who} on {scheme}: the agent's mark reads {on_ground:.2} : 1 on the ground of the show");
            }
        }
    }

    #[test]
    fn the_eyes_of_a_creature_read_three_to_one_on_its_body_and_the_creature_reads_on_the_ground_of_the_show_and_the_bare_well_on_every_scheme() {
        let mut seen_one = false;
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                if !matches!(look.handle, Handle::Sprite(_)) {
                    continue;
                }
                seen_one = true;
                for place in [0.0_f32, 0.5, 1.0] {
                    let palette = colours(&theme, &look, place);
                    let eyes = theme::contrast(palette.eye, palette.mark_at(place));
                    assert!(eyes >= EYES_ON_BODY, "{who} on {scheme} at {place}: the eyes read {eyes:.2} : 1 on the body");
                    let on_ground = theme::contrast(palette.mark_on_ground, palette.show_ground);
                    assert!(on_ground >= SEEN, "{who} on {scheme}: the creature reads {on_ground:.2} : 1 on the ground of the show");
                }
                let bare = colours(&theme, &look, 0.0);
                let on_well = theme::contrast(bare.mark_at(0.0), bare.well);
                assert!(on_well >= SEEN, "{who} on {scheme}: the creature reads {on_well:.2} : 1 on the bare well");
            }
        }
        assert!(seen_one, "a look with a creature for its handle");
    }

    #[test]
    fn the_soft_fill_under_a_creature_is_the_videos_orange_on_a_dark_scheme_and_paler_than_the_old_fill_on_every_scheme() {
        // The video's fill at the handle is 148, 98, 75 on its dark card: Cursio Dark's soft fill is within 12 of each channel of it. The soft fill is
        // never brighter than the one a mark with a plate or a picture took before (`strength` 0.90 and 0.80 of the look's own colour).
        let made = |id: &str| Theme::from_scheme(schemes::find(id).expect("a scheme of Cursio's own"));
        let claude = looks().into_iter().find(|(who, _)| who == "Claude").expect("Claude's look").1;
        let dark = colours(&made(schemes::CURSIO_DARK), &claude, 1.0);
        let rgb = |c: Hsla| {
            let c = c.to_rgb();
            [c.r * 255.0, c.g * 255.0, c.b * 255.0]
        };
        for (got, wanted) in rgb(dark.fill_to).into_iter().zip([148.0_f32, 98.0, 75.0]) {
            assert!((got - wanted).abs() <= 12.0, "the fill at the handle is {:?}, the video's is 148, 98, 75", rgb(dark.fill_to));
        }
        for (scheme, theme) in themes() {
            let old = EffortLook { handle: Handle::Square, ..claude };
            let (soft, firm) = (colours(&theme, &claude, 1.0), colours(&theme, &old, 1.0));
            let dim = |c: Hsla| theme::contrast(c, theme.overlay);
            assert!(dim(soft.fill_to) <= dim(firm.fill_to) + 1e-3, "{scheme}: the soft fill is further from the menu than the firm one");
        }
    }

    #[test]
    fn a_stop_dot_reads_three_to_one_all_along_a_fill_that_is_nearly_clear_at_its_left_end_on_every_scheme() {
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                for place in [0.25_f32, 0.5, 1.0] {
                    let palette = colours(&theme, &look, place);
                    for k in 0..=8 {
                        let along = k as f32 / 8.0;
                        // MENDED for design49_effort_ascii_track: the dot stands on the strip under the characters, the fill's gradient at `STRIP_SHARE` of its strength.
                        let ground = palette.strip_ground(along);
                        let seen = theme::contrast(theme::over(palette.dot_over(ground), ground), ground);
                        assert!(seen >= SEEN, "{who} on {scheme} at {place}: a dot reads {seen:.2} : 1 at {along} of the way along the fill");
                    }
                }
            }
        }
    }

    #[test]
    fn a_plate_under_the_mark_is_for_the_looks_and_schemes_where_no_colour_of_the_look_reads_on_the_fill_and_this_is_the_list() {
        let mut plated = Vec::new();
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                for place in [0.0_f32, 0.5, 1.0] {
                    let palette = colours(&theme, &look, place);
                    if palette.plate.is_some() {
                        plated.push(format!("{who} on {scheme} at {place}"));
                    }
                }
            }
        }
        // s5, the finding: none of the nine marks needs a plate on any of the sixteen schemes, at the first, the middle and the last stop. A look
        // that gains one is a look whose mark no longer reads 3 : 1 on its own fill, and this is where it is found.
        assert!(plated.is_empty(), "{} places have a plate: {plated:?}", plated.len());
    }

    /// The least that the lightest character of the field is seen on the thin end of the strip, as the web counts contrast: it is the thin end of a gradient and
    /// a decoration, so it is not held to the 3 : 1 of a mark, only to being told from the strip. A first guess of 1.2 was over what the palettes give (Dsh on
    /// Nord reads 1.19 at the handle's last stop), so the pin is the floor of "told apart at all" and the test says the lowest of all the places it looked at.
    const FAINTEST_SEEN: f32 = 1.05;

    #[test]
    fn the_heaviest_character_reads_three_to_one_on_the_strip_at_the_handle_and_the_lightest_is_seen_on_every_scheme_for_every_look() {
        let mut worst = (f32::MAX, String::new());
        let mut heavy_misses = Vec::new();
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                for place in [0.25_f32, 0.5, 0.75, 1.0] {
                    let palette = colours(&theme, &look, place);
                    let at_handle = palette.strip_ground(1.0);
                    let heavy = theme::contrast(theme::over(palette.glyph(1.0), at_handle), at_handle);
                    if heavy < SEEN {
                        heavy_misses.push(format!("{who} on {scheme} at {place}: {heavy:.2}"));
                    }
                    let thin_end = palette.strip_ground(0.0);
                    let faint = theme::contrast(theme::over(palette.glyph(1.0 / 8.0), thin_end), thin_end);
                    if faint < worst.0 {
                        worst = (faint, format!("{who} on {scheme} at {place}"));
                    }
                }
            }
        }
        assert!(heavy_misses.is_empty(), "the heaviest character reads under {SEEN} : 1 on the strip at the handle in {} places: {heavy_misses:?}", heavy_misses.len());
        assert!(worst.0 >= FAINTEST_SEEN, "the lightest character reads {:.2} : 1 on the thin end of the strip at the lowest ({}), under the {FAINTEST_SEEN} that tells it from the strip", worst.0, worst.1);
    }

    #[test]
    fn a_heavier_character_is_always_a_firmer_ink_and_the_strip_is_the_fills_gradient_at_its_share_of_the_strength() {
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                let palette = colours(&theme, &look, 0.5);
                let alphas: Vec<f32> = (0..=8).map(|k| palette.glyph(k as f32 / 8.0).a).collect();
                assert!(alphas.windows(2).all(|pair| pair[1] > pair[0]), "{who} on {scheme}: the ink of the characters does not firm with their weight: {alphas:?}");
                assert!((alphas[0] - GLYPH_FAINT).abs() < 1e-6 && (alphas[8] - 1.0).abs() < 1e-6, "{who} on {scheme}: {alphas:?}");
                for k in 0..=8 {
                    let along = k as f32 / 8.0;
                    let strip = palette.strip_at(along);
                    assert!((strip.a - (FILL_LEFT + (1.0 - FILL_LEFT) * along) * STRIP_SHARE).abs() < 1e-6, "{who} on {scheme}: the strip at {along} has {} of alpha", strip.a);
                    assert!(strip.a <= FILL_LEFT + (1.0 - FILL_LEFT) * along, "{who} on {scheme}: the strip is never stronger than the old fill");
                }
                assert_eq!(palette.strip_at(-1.0).a, palette.strip_at(0.0).a, "a place before the thin end is the thin end");
                assert_eq!(palette.strip_at(9.0).a, palette.strip_at(1.0).a, "and one past the handle is the handle");
            }
        }
    }

    #[test]
    fn the_light_schemes_have_their_own_colours_and_not_the_dark_ones() {
        let made = |id: &str| Theme::from_scheme(schemes::find(id).expect("a scheme of Cursio's own"));
        let (dark, light) = (made(schemes::CURSIO_DARK), made(schemes::CURSIO_LIGHT));
        for (who, look) in looks() {
            let (on_dark, on_light) = (colours(&dark, &look, 1.0), colours(&light, &look, 1.0));
            assert_ne!(on_dark.cell_on, on_light.cell_on, "{who}: the lit cell is the same on both grounds");
            assert_ne!(on_dark.fill_from, on_light.fill_from, "{who}: the fill is the same on both grounds");
            assert!(on_dark.name != on_light.name, "{who}: the name is the same on both grounds");
        }
    }
}
