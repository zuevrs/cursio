//! The field on the screen: the layer that paints it, and the inks it is painted in.
//!
//! The layer is ONE `canvas`, the first child of the pane's root, so it is under everything and takes no room in the layout: it cannot push a row or
//! hold one back, and the greeting, the tiles and the field of the Thread are painted over it. It gives the window one glyph for each cell that the engine
//! says stands (`Window::paint_glyph`, a sprite of the atlas: the 62 letters and digits are shaped once for each of the six sizes the field has and kept,
//! with the statics of the cells, in `Cache`), so a frame costs the engine's arithmetic and about two and a half thousand sprites at 1,024 x 700, and a frame of a field that rests
//! is not made at all. A cell whose letter is being changed by a wave is two sprites for the second or so that the old letter goes out and the new one
//! comes in.
//!
//! THE INKS. The neutral layer is the text's own colour at 3 to 5 per cent of alpha in a dark look and 4 to 6 in a light one (the rim of the room; its middle
//! wears `GAIN_MIDDLE` of that, and its breath takes it up by `BREATH` more at the top), and never more than the greeting's words can bear: for each scheme
//! the strongest alpha is the one under which the dim and the faint words of the Thread still read what the look lint asks of them on the pane with the ink
//! under them at the TOP of the breath (`Inks::of`; `FAINT_LEAST`). The light takes the ink of the corner creature's room: the agent's own colour where
//! `agent_icons` is `colour`, and, where it is `plain` (the default), the text's colour at a higher alpha, a brighter neutral with no hue.

use super::engine::{self, BREATH, CELL_H, CELL_W, CHARS, Cell, Field, SIZES, Static};
use super::rhythm::{self, Heard, Shown};
use crate::chat_ui::{ChatView, pane};
use crate::config::AgentIcons;
use crate::probe;
use crate::scale;
use crate::theme::{Appearance, FAINT_LEAST, Theme, contrast, mix, over};
use gpui_kit::{AnyElement, Bounds, Context, FontId, GlyphId, Hsla, IntoElement, Pixels, SharedString, Styled, TextRun, WeakEntity, Window, canvas, font, point, px, rgb};
use std::cell::RefCell;
use std::rc::Rc;

/// The name that a scripted run knows the field's box by (`probe`): it is there while the field is on the screen, and gone in the very frame that it is not.
pub const MARK: &str = "chat-glyph-field";

/// The narrowest pane that has the field, in points: under it a pane is a strip with no room for a texture, and the greeting has all of it.
pub const MIN_WIDTH: f32 = 300.0;

/// The alpha of the neutral layer, from the faintest cell to the strongest, in a dark look and in a light one, at the rim of the room with no breath on it
/// (the advance of a monospace face at the sizes of `engine::SIZES` is a little under a cell, `engine::CELL_W`, so the letters stand apart as the video's do).
const NEUTRAL_DARK: (f32, f32) = (0.03, 0.05);
const NEUTRAL_LIGHT: (f32, f32) = (0.04, 0.06);

/// The least alpha that is worth a sprite: a letter that is going out or coming in, or a cell at the soft edge of the noise, has less than this for a few
/// frames and is not drawn (a quarter of a per cent of alpha changes no pixel of the screen by a level).
const MIN_ALPHA: f32 = 0.0025;

/// The alpha of a cell that is lit as much as it can be, where the light is the text's own colour (`plain`) and where it is an agent's (`colour`). They were 0.30
/// and 0.60 in the first build, which with its swell made the lit letters bright and bold; the owner (2026-11-12 23:06) said the reference is warm and dim, and
/// in the reference's frames the brightest per cent of the lit pixels is 12.6 to 14.8 levels of luma over the rest (the build drew 28.9). Plain is about half
/// of colour for the same brightness, since the text's colour is brighter than an agent's.
const LIT_PLAIN: f32 = 0.18;
const LIT_COLOUR: f32 = 0.45;

/// How much of its light a cell needs for its ink to be the light's whole colour: the hue comes up before the brightness does, so that a soft light is a warm
/// one and not a grey one (the alpha goes on rising along the whole curve of the light). In the reference the lit letters are the colour of the agent at a low
/// brightness, from the first of the band; the same numbers drawn with the hue and the brightness on one curve gave a grey that warmed only at the core.
const TINT_FULL: f32 = 0.5;

/// The inks of the field for a theme and a look of the agents' marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    /// The ink of the neutral layer: the text's colour, whole (the alpha is the cell's).
    pub neutral: Hsla,
    /// The ink of the light at its most.
    pub lit: Hsla,
    /// The alpha of the neutral layer from its faintest cell to its strongest at the rim of the room with no breath on it, as far as the theme's words
    /// bear it at the top of the breath (`BREATH` more).
    pub neutral_alpha: (f32, f32),
    /// The alpha at the most light.
    pub lit_alpha: f32,
}

/// Whether the words of the Thread keep what they read on the pane when a glyph of the text's colour at `alpha` is under them: the dim and the faint
/// ones, each at `FAINT_LEAST` or at what it read on the bare pane, whichever is less (a word that is under it already is never made to read less).
fn words_hold(theme: &Theme, alpha: f32) -> bool {
    let ground = pane(*theme);
    let under = over(Hsla { a: alpha, ..Hsla { a: 1.0, ..theme.text } }, ground);
    [theme.text_dim, theme.text_faint].into_iter().all(|word| {
        let word = Hsla { a: 1.0, ..word };
        contrast(word, under) + 0.005 >= contrast(word, ground).min(FAINT_LEAST)
    })
}

impl Inks {
    /// The inks for `theme`, with the light in the agent's colour `agent` (the number `mark::auto_rgb` gives) where the look of the marks is colour, and in
    /// the text's own where it is none.
    pub fn of(theme: &Theme, agent: Option<u32>) -> Inks {
        let dark = theme.appearance == Appearance::Dark;
        let (low, high) = if dark { NEUTRAL_DARK } else { NEUTRAL_LIGHT };
        // The strongest alpha that the words bear at the top of the breath, found by taking the wanted one down a twentieth at a time; the faintest keeps
        // its share of it. (The room's middle, where the words stand, wears `GAIN_MIDDLE` of the ink, but a narrow pane's words stand at its rim too.)
        let held = (0..=20).map(|step| high * (1.0 - step as f32 * 0.05)).find(|alpha| words_hold(theme, *alpha * (1.0 + BREATH))).unwrap_or(0.0);
        let neutral = Hsla { a: 1.0, ..theme.text };
        let (lit, lit_alpha) = match agent {
            Some(number) => (Hsla::from(rgb(number)), LIT_COLOUR),
            None => (neutral, LIT_PLAIN),
        };
        Inks { neutral, lit, neutral_alpha: (low * held / high, held), lit_alpha }
    }
}

/// The ink of a cell of `weight` (0 to 1) whose neutral alpha is `gain` of its range (the room's depth and breath), that is lit `light` (0 to 1), as much of it
/// as `share` shows (the soft edge a cell stands by, a letter's going out and its successor's coming in, the arrival and the departure of the field). The
/// light comes in along a smooth curve, so a ring is a swell of ink that eases in at its front and out behind it and has no step in it; its hue comes in along
/// another that is whole at `TINT_FULL` of the light, ahead of its brightness.
pub fn ink(inks: &Inks, weight: f32, gain: f32, light: f32, share: f32) -> Hsla {
    let alpha = (inks.neutral_alpha.0 + (inks.neutral_alpha.1 - inks.neutral_alpha.0) * weight) * gain;
    if light <= 0.0 {
        return Hsla { a: alpha * share, ..inks.neutral };
    }
    let lit = engine::smooth(light);
    let colour = mix(inks.neutral, inks.lit, engine::smooth(light / TINT_FULL));
    Hsla { a: (alpha + (inks.lit_alpha - alpha) * lit) * share, ..colour }
}

/// The agent's colour for the light, where the look of the marks is colour: the number of the pane's agent, or none.
pub fn light_of(who: &str, look: AgentIcons) -> Option<u32> {
    (look == AgentIcons::Colour).then(|| crate::mark::auto_rgb(who))
}

/// One letter of the table: the font that made it, its glyph, and how far from the left of its cell it is drawn so as to stand in the middle of it.
#[derive(Clone, Copy)]
struct Entry {
    font: FontId,
    glyph: GlyphId,
    shift: Pixels,
}

/// The 62 letters and digits as the window's text system shapes them at one size: shaped once, since a frame only needs where each one is drawn.
struct Table {
    size: Pixels,
    /// How far under the top of a cell the baseline stands, for a cell `height` high.
    ascent: Pixels,
    descent: Pixels,
    entries: Vec<Option<Entry>>,
}

impl Table {
    fn shaped(family: &SharedString, size: Pixels, cell_w: Pixels, window: &Window) -> Table {
        let text_system = window.text_system();
        let mut ascent = px(0.0);
        let mut descent = px(0.0);
        let entries = CHARS
            .iter()
            .map(|&letter| {
                let text = (letter as char).to_string();
                let run = TextRun { len: text.len(), font: font(family.clone()), color: Hsla::default(), background_color: None, underline: None, strikethrough: None };
                let line = text_system.shape_line(SharedString::from(text), size, &[run], None);
                ascent = ascent.max(line.ascent);
                descent = descent.max(line.descent);
                let run = line.runs.first()?;
                let glyph = run.glyphs.first()?;
                Some(Entry { font: run.font_id, glyph: glyph.id, shift: (cell_w - line.width) / 2.0 })
            })
            .collect();
        Table { size, ascent, descent, entries }
    }

    /// Where the baseline of a letter stands in a cell `height` high: the line's own ascent and descent centred in it.
    fn baseline(&self, height: Pixels) -> Pixels {
        (height - self.ascent - self.descent) / 2.0 + self.ascent
    }
}

/// The tables of the field's letters, one for each of its sizes (`engine::SIZES`): a size is shaped the first time a cell asks for it and kept until the face or
/// the scale of the window is not the one it was shaped at.
#[derive(Default)]
struct Tables {
    family: Option<SharedString>,
    k: f32,
    sizes: [Option<Table>; SIZES.len()],
}

impl Tables {
    /// Lets go of every table that was shaped for another face or another scale.
    fn keep(&mut self, family: &SharedString, k: f32) {
        if self.family.as_ref() != Some(family) || self.k != k {
            *self = Tables { family: Some(family.clone()), k, sizes: Default::default() };
        }
    }

    /// The table of size number `class` (the last one, for a number past the end), shaped if it has not been.
    fn size(&mut self, class: u8, cell_w: Pixels, window: &Window) -> &Table {
        let class = usize::from(class).min(SIZES.len() - 1);
        let Tables { family, k, sizes } = self;
        sizes[class].get_or_insert_with(|| Table::shaped(&family.clone().unwrap_or_default(), px(SIZES[class] * *k), cell_w, window))
    }
}

/// What the cells of a pane are, whatever the time: asked of the engine once for each cell and kept until the seed or the grid changes.
#[derive(Default)]
struct Statics {
    seed: u64,
    cols: u32,
    rows: u32,
    cells: Vec<Static>,
}

impl Statics {
    fn of(&mut self, seed: u64, cols: u32, rows: u32) -> &[Static] {
        if self.cells.is_empty() || (self.seed, self.cols, self.rows) != (seed, cols, rows) {
            self.cells.clear();
            self.cells.extend((0..rows).flat_map(|row| (0..cols).map(move |col| engine::static_of(seed, col, row))));
            (self.seed, self.cols, self.rows) = (seed, cols, rows);
        }
        &self.cells
    }
}

/// What the layer keeps from one frame to the next, so that a frame costs only what changed: the shaped letters and the cells' statics.
#[derive(Default)]
pub struct Cache {
    statics: Statics,
    tables: Tables,
}

/// What the layer painted in its last frame, for the window tests: where, at which moment, and how much of it there was (the text system of a test lays out
/// no glyphs, so the layer counts the cells it would have drawn and the tests read the count).
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Painted {
    pub pane: crate::layout::Rect,
    pub moment: super::engine::Moment,
    pub fade: f32,
    /// How many cells stand, and how many of them are lit.
    pub glyphs: usize,
    pub lit: usize,
    pub peak_light: f32,
    pub inks: Inks,
    /// The pane's seed and what the clicks had sent out in the frame, which with `moment` is the whole picture: a test can ask the engine how lit a point was.
    pub seed: u64,
    pub wake: super::engine::Wake,
}

#[cfg(test)]
thread_local! {
    /// The last frame of the layer on this thread (a window is one thread), or none where it painted nothing.
    pub static LAST: RefCell<Option<Painted>> = const { RefCell::new(None) };
    /// How many frames of the layer this thread has painted since it started.
    pub static FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Paints the field of `shown` in the pane `bounds` and says how many cells stood and how many were lit.
#[allow(clippy::too_many_arguments)]
fn paint(shown: Shown, inks: &Inks, seed: u64, family: &SharedString, cache: &mut Cache, bounds: Bounds<Pixels>, window: &mut Window) -> (usize, usize, f32) {
    let k = scale::factor();
    let (width, height) = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
    let (cols, rows) = engine::grid(width, height);
    let cell_w = px(CELL_W * k);
    let cell_h = px(CELL_H * k);
    let Cache { statics, tables } = cache;
    tables.keep(family, k);
    let statics = statics.of(seed, cols, rows);
    let field = Field::new(seed, shown.moment, (width, height)).with_wake(&shown.wake);
    let (mut stood, mut lit, mut peak) = (0usize, 0usize, 0.0f32);
    // A field that has not begun to arrive (its first frame) or has gone has no ink: it is counted, for the tests, and no sprite is made of it.
    let visible = shown.fade > 0.0;
    for row in 0..rows {
        let top = bounds.origin.y + cell_h * row as f32;
        let first = (row * cols) as usize;
        field.row(row, &statics[first..first + cols as usize], |col, cell: Cell| {
            let Some(letter) = cell.glyph else { return };
            stood += 1;
            if cell.light > 0.0 {
                lit += 1;
                peak = peak.max(cell.light);
            }
            if !visible {
                return;
            }
            let table = tables.size(cell.size, cell_w, window);
            let (size, baseline) = (table.size, top + table.baseline(cell_h));
            let left = bounds.origin.x + cell_w * col as f32;
            let share = shown.fade * cell.presence;
            // A letter that is still coming in and the one it is taking the place of are drawn together, each as much as its share of the change.
            let mut put = |letter: u8, share: f32| {
                let colour = ink(inks, cell.weight, cell.gain, cell.light, share);
                if let Some(entry) = table.entries[usize::from(letter)].filter(|_| colour.a >= MIN_ALPHA) {
                    let _ = window.paint_glyph(point(left + entry.shift, baseline), entry.font, entry.glyph, size, colour);
                }
            };
            put(letter, share * cell.fresh);
            if let Some(before) = cell.before {
                put(before, share * (1.0 - cell.fresh));
            }
        });
    }
    (stood, lit, peak)
}

/// The layer: a canvas over the whole pane that paints the field if the pane is wide enough for it and puts up the listeners of the pointer, the clicks and
/// the wheel (`rhythm::listen`) for the frame.
fn layer(shown: Shown, inks: Inks, seed: u64, family: SharedString, cache: Rc<RefCell<Cache>>, heard: Rc<Heard>, view: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            rhythm::listen(window, bounds, &heard, &view);
            let wide = scale::design(f32::from(bounds.size.width)) >= MIN_WIDTH;
            heard.set_drawn(wide);
            if !wide {
                probe::forget_exact(MARK);
                #[cfg(test)]
                LAST.with(|last| *last.borrow_mut() = None);
                return;
            }
            let (stood, lit, peak) = paint(shown, &inks, seed, &family, &mut cache.borrow_mut(), bounds, window);
            probe::note(MARK, bounds);
            #[cfg(test)]
            {
                let pane = crate::layout::Rect::new(0.0, 0.0, scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
                LAST.with(|last| *last.borrow_mut() = Some(Painted { pane, moment: shown.moment, fade: shown.fade, glyphs: stood, lit, peak_light: peak, inks, seed, wake: shown.wake }));
                FRAMES.with(|frames| frames.set(frames.get() + 1));
            }
            #[cfg(not(test))]
            let _ = (stood, lit, peak);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// What the Thread's frame gives the room's background: the moment to draw is worked out (and the one task that asks for the next frame is set,
/// `rhythm::Glyphs::frame`) and the layer is made. `on` is whether this frame is a room that has the field: a plain empty Thread whose agent is up. Where
/// it is not, the layer is not made at all (but for the 400 ms in which a field that was on dissolves), so no mark is put in the tree.
pub fn room(view: &mut ChatView, on: bool, who: &str, window: &mut Window, cx: &mut Context<ChatView>) -> Option<AnyElement> {
    let setting = super::background() == crate::config::ThreadBackground::Glyphs;
    let moves = crate::widgets::moves();
    // A run that may not move draws nothing, and so does the setting `off`: the field is simply gone, with no dissolving.
    let shown = if on && setting && moves {
        // In front by the window's own word, or by a script's (`active yes`): an offscreen window is never in front.
        let keyed = crate::notify::window_active(window) && crate::chat_ui::mascot::rhythm::keyboard_is_here(view, window, cx);
        view.glyphs.frame(true, true, keyed, cx)
    } else {
        // Every Thread asks this in every frame, so a Thread that has no field spends nothing on it: no focus is looked at and no pane id read.
        view.glyphs.frame(false, setting && moves, false, cx)
    };
    let Some(shown) = shown else {
        probe::forget_exact(MARK);
        #[cfg(test)]
        LAST.with(|last| *last.borrow_mut() = None);
        return None;
    };
    let seed = u64::from(view.terminal.read(cx).pane_id());
    let inks = Inks::of(&view.theme, light_of(who, crate::widgets::agent_icons()));
    Some(layer(shown, inks, seed, view.mono.clone(), view.glyphs.cache(), view.glyphs.heard(), cx.entity().downgrade()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, schemes};

    fn themes() -> Vec<(String, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect()
    }

    #[test]
    fn the_neutral_ink_never_takes_the_dim_and_faint_words_under_what_they_read() {
        // Every scheme, in its own look: the words that the Thread keeps in the room read at least `FAINT_LEAST` (or what they read on the bare pane, when
        // that is less) over the strongest glyph of the neutral layer, and the layer has an ink at all.
        let all = themes();
        assert!(all.len() >= 16, "{} schemes", all.len());
        for (name, theme) in &all {
            let inks = Inks::of(theme, None);
            let ground = pane(*theme);
            let (low, high) = inks.neutral_alpha;
            assert!(high > 0.0 && low > 0.0 && low <= high, "{name}: the neutral layer has no ink: {low}..{high}");
            // (design37: at the top of the room's breath, `1 + BREATH` of the alpha at the rim: the words are asked of the strongest ink the field draws.)
            let strongest = over(Hsla { a: high * (1.0 + BREATH), ..inks.neutral }, ground);
            for (what, word) in [("dim", theme.text_dim), ("faint", theme.text_faint)] {
                let word = Hsla { a: 1.0, ..word };
                let on_ink = contrast(word, strongest);
                let least = contrast(word, ground).min(FAINT_LEAST);
                assert!(on_ink + 0.01 >= least, "{name}: the {what} words read {on_ink:.2} over the strongest glyph, least {least:.2}");
            }
        }
    }

    #[test]
    fn the_neutral_ink_is_the_quiet_range_the_study_names_where_the_words_allow_it() {
        // Dark looks 3 to 5 per cent and light looks 4 to 6, where a scheme's words leave room for it, and never louder.
        let (mut dark_strongest, mut light_strongest) = (0.0f32, 0.0f32);
        for (name, theme) in &themes() {
            let (low, high) = Inks::of(theme, None).neutral_alpha;
            let (wanted_low, wanted_high) = if theme.appearance == Appearance::Dark { NEUTRAL_DARK } else { NEUTRAL_LIGHT };
            assert!(high <= wanted_high + 1e-6 && low <= wanted_low + 1e-6, "{name}: {low}..{high} is louder than {wanted_low}..{wanted_high}");
            if theme.appearance == Appearance::Dark { dark_strongest = dark_strongest.max(high) } else { light_strongest = light_strongest.max(high) }
        }
        assert!((dark_strongest - NEUTRAL_DARK.1).abs() < 1e-6, "no dark scheme has the full {}: {dark_strongest}", NEUTRAL_DARK.1);
        assert!((light_strongest - NEUTRAL_LIGHT.1).abs() < 1e-6, "no light scheme has the full {}: {light_strongest}", NEUTRAL_LIGHT.1);
    }

    #[test]
    fn the_light_is_the_agents_colour_in_the_colour_look_and_the_texts_in_the_plain_one() {
        let theme = Theme::new(Appearance::Dark);
        let plain = Inks::of(&theme, None);
        assert_eq!(plain.lit, plain.neutral, "plain: a brighter neutral, no hue");
        assert!(plain.lit_alpha > plain.neutral_alpha.1);
        let colour = Inks::of(&theme, Some(0xD97757));
        assert_eq!(colour.lit, Hsla::from(rgb(0xD97757)));
        assert_ne!(colour.lit, colour.neutral);
        assert_eq!(light_of("claude", AgentIcons::Plain), None);
        assert_eq!(light_of("claude", AgentIcons::Colour), Some(crate::mark::auto_rgb("claude")));
    }

    #[test]
    fn an_ink_goes_from_the_neutral_one_to_the_lit_one_and_fades_whole() {
        let inks = Inks::of(&Theme::new(Appearance::Dark), Some(0xFF8800));
        // design37: `ink` takes the cell's gain (the room's depth and breath) and a share (its soft edge, its letter's coming in, the fade of the field), and
        // the light comes in along a smooth curve, not a straight line.
        let rest = ink(&inks, 0.0, 1.0, 0.0, 1.0);
        assert_eq!((rest.h, rest.s, rest.l), (inks.neutral.h, inks.neutral.s, inks.neutral.l));
        assert!((rest.a - inks.neutral_alpha.0).abs() < 1e-6);
        assert!((ink(&inks, 1.0, 1.0, 0.0, 1.0).a - inks.neutral_alpha.1).abs() < 1e-6);
        let lit = ink(&inks, 0.5, 1.0, 1.0, 1.0);
        assert!((lit.a - inks.lit_alpha).abs() < 1e-5, "fully lit is the lit ink's alpha: {}", lit.a);
        assert_eq!(Hsla { a: 1.0, ..lit }, Hsla { a: 1.0, ..mix(inks.neutral, inks.lit, 1.0) });
        let mut last = ink(&inks, 0.5, 1.0, 0.0, 1.0).a;
        for step in 1..=10 {
            let alpha = ink(&inks, 0.5, 1.0, step as f32 / 10.0, 1.0).a;
            assert!(alpha >= last - 1e-6, "more light is never fainter");
            last = alpha;
        }
        assert_eq!(ink(&inks, 0.7, 1.0, 0.6, 0.0).a, 0.0, "a field that is gone has no ink");
        assert!((ink(&inks, 0.7, 1.0, 0.6, 0.5).a * 2.0 - ink(&inks, 0.7, 1.0, 0.6, 1.0).a).abs() < 1e-6, "the share is a share of the alpha");
        assert!((ink(&inks, 0.5, 0.5, 0.0, 1.0).a * 2.0 - ink(&inks, 0.5, 1.0, 0.0, 1.0).a).abs() < 1e-6, "the gain is a share of the neutral alpha");
        // The light eases in and out: a quarter of it gives under a quarter of the way to the lit ink, and three quarters give over three quarters.
        let (from, to) = (ink(&inks, 0.5, 1.0, 0.0, 1.0).a, inks.lit_alpha);
        assert!(ink(&inks, 0.5, 1.0, 0.25, 1.0).a - from < 0.25 * (to - from), "the front of a ring eases in");
        assert!(ink(&inks, 0.5, 1.0, 0.75, 1.0).a - from > 0.75 * (to - from), "and the crest eases out");
    }

    #[test]
    fn the_hue_of_the_light_comes_up_before_its_brightness() {
        // In the reference the lit letters are the agent's colour at a low brightness from the first of the band, and not a grey that warms at the core: at a
        // third of the light the ink has more than half of the colour and under a third of the alpha, and from `TINT_FULL` of the light it is the colour whole.
        let inks = Inks::of(&Theme::new(Appearance::Dark), Some(0xD97757));
        let (neutral, lit) = (inks.neutral.to_rgb(), inks.lit.to_rgb());
        let (from, to) = (ink(&inks, 0.5, 1.0, 0.0, 1.0).a, inks.lit_alpha);
        let share_of = |light: f32| {
            let seen = ink(&inks, 0.5, 1.0, light, 1.0);
            ((neutral.b - seen.to_rgb().b) / (neutral.b - lit.b), (seen.a - from) / (to - from))
        };
        let (hue, brightness) = share_of(0.3);
        assert!(hue > 0.5 && brightness < 0.3, "at 0.3 of the light the hue is {hue} of the colour and the alpha {brightness} of the way");
        let (hue, brightness) = share_of(TINT_FULL);
        assert!((hue - 1.0).abs() < 1e-5 && brightness <= 0.5 + 1e-5, "from {TINT_FULL} of the light the colour is whole ({hue}), the alpha at {brightness}");
        assert_eq!(share_of(0.0).0, 0.0, "and no light has no hue");
    }

    #[test]
    fn the_light_is_never_louder_than_the_words_it_passes_under() {
        // The lit ink at its strongest, over the pane: the text still stands out from it by a wide margin, in every scheme.
        for (name, theme) in &themes() {
            for agent in [None, Some(0xD97757u32)] {
                let inks = Inks::of(theme, agent);
                let lit = over(Hsla { a: inks.lit_alpha, ..inks.lit }, pane(*theme));
                assert!(contrast(Hsla { a: 1.0, ..theme.text }, lit) >= 3.0, "{name}: the text over the lit ink reads {:.2}", contrast(Hsla { a: 1.0, ..theme.text }, lit));
            }
        }
    }
}
