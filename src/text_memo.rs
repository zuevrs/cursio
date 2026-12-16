//! A memory of how the text engine laid out a line, so that a question it has answered is not put to it again.
//!
//! The field that a message is written in wraps a paragraph by asking the engine how wide pieces of it are, row after row, from the first row down, at every key, and the
//! text system that it asks through is made anew for each wrap, so nothing that the engine said at one key is there at the next. In a long paragraph nearly every question
//! at a key is one that was put at the key before. What the engine answers is fixed by three things, the text, the size and the fonts of its runs, so the answer is kept
//! under those three and given again (a copy of it, as the engine gives a new one each time) for as long as the engine has the fonts that it had: adding fonts forgets all of
//! it. Everything else that the engine does is passed through as it is.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, Hsla, LineLayout, MissingGlyphSink, Pixels, PlatformTextSystem, RenderGlyphParams, Size,
    TextRenderingMode,
};

/// The longest text, in bytes, whose answer is kept. The pieces that wrapping asks about are some hundreds of bytes at most; a whole paragraph is asked about once for each key
/// that changes it, and keeping those would only crowd the pieces out.
const LONGEST: usize = 1024;

/// How many bytes of text the answers of one generation may stand for, each answer counting `OVERHEAD` more for what is kept besides the text. When a generation is full, the
/// older one is let go and the full one takes its place, so that twice this is the most that is ever kept (a few megabytes of lines).
const BUDGET: usize = 256 * 1024;
const OVERHEAD: usize = 64;

/// How many questions memory answered, and how many of those answers were not the engine's own (counted only where answers are checked), for the meters of the offscreen build.
static HITS: AtomicU64 = AtomicU64::new(0);
static FAULTS: AtomicU64 = AtomicU64::new(0);

/// How many questions memory has answered since the start.
#[cfg(any(test, feature = "offscreen"))]
pub fn hits() -> u64 {
    HITS.load(Ordering::Relaxed)
}

/// How many answers from memory were not what the engine said when it was asked as well.
#[cfg(any(test, feature = "offscreen"))]
pub fn faults() -> u64 {
    FAULTS.load(Ordering::Relaxed)
}

/// A question and its answer. The question is kept whole, so that two questions whose hashes are alike are never taken for one.
struct Answer {
    text: Box<str>,
    size: u32,
    runs: Box<[(usize, usize)]>,
    layout: LineLayout,
}

impl Answer {
    fn is(&self, text: &str, size: u32, runs: &[FontRun]) -> bool {
        *self.text == *text
            && self.size == size
            && self.runs.len() == runs.len()
            && self.runs.iter().zip(runs).all(|(&(len, font), run)| len == run.len && font == run.font_id.0)
    }

    fn weight(&self) -> usize {
        self.text.len() + OVERHEAD
    }
}

/// What a question comes to as one number.
fn hash_of(text: &str, size: u32, runs: &[FontRun]) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    size.hash(&mut hasher);
    runs.hash(&mut hasher);
    hasher.finish()
}

/// A line again, glyph by glyph: the engine's answers are not `Clone`.
fn copy_of(layout: &LineLayout) -> LineLayout {
    LineLayout { font_size: layout.font_size, width: layout.width, ascent: layout.ascent, descent: layout.descent, runs: layout.runs.clone(), len: layout.len }
}

/// Whether two answers are the same line, glyph by glyph.
fn same_line(a: &LineLayout, b: &LineLayout) -> bool {
    a.font_size == b.font_size
        && a.width == b.width
        && a.ascent == b.ascent
        && a.descent == b.descent
        && a.len == b.len
        && a.runs.len() == b.runs.len()
        && a.runs.iter().zip(&b.runs).all(|(x, y)| {
            x.font_id == y.font_id
                && x.glyphs.len() == y.glyphs.len()
                && x.glyphs.iter().zip(&y.glyphs).all(|(p, q)| p.id == q.id && p.position == q.position && p.index == q.index && p.is_emoji == q.is_emoji)
        })
}

/// The answers that are kept, in two generations: what was asked or answered lately, and what was before that. A question that is found in the older one is moved to the
/// newer, so that what keeps being asked is never let go.
#[derive(Default)]
struct Kept {
    recent: HashMap<u64, Answer>,
    older: HashMap<u64, Answer>,
    weight: usize,
    /// How many times fonts were added. A line that the engine was laying out while fonts were added was laid out with the fonts it had before, and is not kept: it would
    /// outlive the addition that forgot everything else.
    fonts: u64,
}

impl Kept {
    fn answer(&mut self, key: u64, text: &str, size: u32, runs: &[FontRun]) -> Option<LineLayout> {
        if let Some(found) = self.recent.get(&key).filter(|found| found.is(text, size, runs)) {
            return Some(copy_of(&found.layout));
        }
        if self.older.get(&key).is_some_and(|found| found.is(text, size, runs)) {
            let found = self.older.remove(&key)?;
            let copy = copy_of(&found.layout);
            self.keep(key, found);
            return Some(copy);
        }
        None
    }

    fn keep(&mut self, key: u64, answer: Answer) {
        let weight = answer.weight();
        if self.weight + weight > BUDGET {
            self.older = std::mem::take(&mut self.recent);
            self.weight = 0;
        }
        if let Some(replaced) = self.recent.insert(key, answer) {
            self.weight = self.weight.saturating_sub(replaced.weight());
        }
        self.weight += weight;
    }
}

/// A text system that remembers what the engine under it said of a line, and says it again when it is asked the same.
pub struct Remembering {
    engine: Arc<dyn PlatformTextSystem>,
    kept: Mutex<Kept>,
    /// Whether an answer from memory is also asked of the engine and compared with it, and the engine's own is what is given. The meters of the offscreen build and the tests
    /// use it to see that what memory says is what the engine says.
    checking: bool,
    /// What a question comes to as one number (`hash_of`). The tests put in one that makes different questions come to the same, to see that a question is told from another
    /// by what it says and not by its number.
    #[cfg(test)]
    key_of: fn(&str, u32, &[FontRun]) -> u64,
}

impl Remembering {
    pub fn new(engine: Arc<dyn PlatformTextSystem>) -> Self {
        Self {
            engine,
            kept: Mutex::new(Kept::default()),
            checking: false,
            #[cfg(test)]
            key_of: hash_of,
        }
    }

    /// The same, with every answer from memory asked of the engine too (see `faults`).
    #[cfg(any(test, feature = "offscreen"))]
    pub fn checking(engine: Arc<dyn PlatformTextSystem>) -> Self {
        Self { checking: true, ..Self::new(engine) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PlatformTextSystem for Remembering {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> gpui_kit::Result<()> {
        let added = self.engine.add_fonts(fonts);
        let mut kept = self.lock();
        *kept = Kept { fonts: kept.fonts.wrapping_add(1), ..Kept::default() };
        added
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.engine.set_missing_glyph_sink(sink)
    }

    fn all_font_names(&self) -> Vec<String> {
        self.engine.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> gpui_kit::Result<FontId> {
        self.engine.font_id(descriptor)
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.engine.prewarm_fonts(font_ids)
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.engine.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Bounds<f32>> {
        self.engine.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Size<f32>> {
        self.engine.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.engine.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> gpui_kit::Result<Bounds<DevicePixels>> {
        self.engine.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(&self, params: &RenderGlyphParams, raster_bounds: Bounds<DevicePixels>) -> gpui_kit::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.engine.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        if text.len() > LONGEST {
            return self.engine.layout_line(text, font_size, runs);
        }
        let size = f32::from(font_size).to_bits();
        #[cfg(test)]
        let key = (self.key_of)(text, size, runs);
        #[cfg(not(test))]
        let key = hash_of(text, size, runs);
        // The count of font additions is read before the engine is asked, and the answer is kept only if it is still the same when the engine has answered.
        let (remembered, fonts) = {
            let mut kept = self.lock();
            (kept.answer(key, text, size, runs), kept.fonts)
        };
        if let Some(answer) = remembered {
            HITS.fetch_add(1, Ordering::Relaxed);
            if !self.checking {
                return answer;
            }
            let fresh = self.engine.layout_line(text, font_size, runs);
            if !same_line(&answer, &fresh) {
                FAULTS.fetch_add(1, Ordering::Relaxed);
            }
            return fresh;
        }
        let laid = self.engine.layout_line(text, font_size, runs);
        let answer = Answer { text: text.into(), size, runs: runs.iter().map(|run| (run.len, run.font_id.0)).collect(), layout: copy_of(&laid) };
        let mut kept = self.lock();
        if kept.fonts == fonts {
            kept.keep(key, answer);
        }
        laid
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.engine.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.engine.glyph_dilation_for_color(color)
    }
}

#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod synthetic_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod uncached_tests;
