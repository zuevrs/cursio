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
use crate::vendors::effort_look::EffortLook;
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
/// How far along the track (0 to 1) the handle must be for `paint` to draw a fill under it: at the first stop it draws none, and the agent's mark
/// stands on the bare well (`Colours::mark_at`).
pub const FILLED_FROM: f32 = 0.001;
/// How much of the look's light lies over the well at the middle of a handle that is below the top stop: the two lights that `paint` casts there
/// (0.66 and 0.44 of a gain of 0.18), one over the other. The mark at the first stop must read on the well WITH this over it.
const REST_LIGHT: f32 = 0.19;
/// The ink of a dot on a fill that white does not read on: nearly black, the same on every ground.
const DEEP_INK: Hsla = Hsla { h: 0.0, s: 0.0, l: 0.06, a: 1.0 };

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
    /// The light round the handle at the top stop.
    pub glow: Hsla,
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
    let strength = if dark { 0.90 } else { 0.80 };
    let fill_from = theme::mix(well, base, strength);
    let fill_to = theme::mix(fill_from, glow, 0.15 + 0.55 * lift);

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
    let (mark_on_fill, plate) = if reads(first, fill_to) {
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
    let mark_on_ground = theme::readable(if dark { base } else { theme::mix(base, black, 0.35) }, show_ground, SEEN + SEEN_SLACK + 0.5);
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
        glow,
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
        let mut rows: Vec<(String, EffortLook)> = vendors::all().iter().map(|&vendor| (format!("{vendor:?}"), vendor.spec().effort_look)).collect();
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
                assert!(on_fill >= SEEN, "{who} on {scheme}: the agent's mark reads {on_fill:.2} : 1 on what it stands on below the top");
                let on_ground = theme::contrast(palette.mark_on_ground, palette.show_ground);
                assert!(on_ground >= SEEN, "{who} on {scheme}: the agent's mark reads {on_ground:.2} : 1 on the ground of the show");
            }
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
                        let ground = theme::over(Hsla { a: FILL_LEFT + (1.0 - FILL_LEFT) * along, ..theme::mix(palette.fill_from, palette.fill_to, along) }, palette.well);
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
