//! An engine for the tests of `text_memo` whose answers can be told apart whatever is asked, and what is asked of it and of a memory in front of it.
//!
//! The engine (`Synthetic`) is made so that every field of its answer follows from the text, from the size, from the run that holds each letter and from the fonts the engine
//! has been given: an answer that is given for another question, or that was true before the fonts changed, differs from the true one in some glyph. Its true answer
//! (`truth`) is asked of it directly, and is what each answer of memory is compared with (`same`, bit by bit, which does not lean on `same_line`: that is under test as well).

use super::*;
use gpui_kit::{NoopTextSystem, ShapedGlyph, ShapedRun, point, px};
use std::sync::atomic::{AtomicBool, AtomicUsize};

/// The face that the questions mostly use, and another one.
pub(super) const FACE: usize = 1;
pub(super) const OTHER_FACE: usize = 2;
/// The first face that fonts added to the engine can draw a letter in (one more for each time that fonts were added).
pub(super) const FALLBACK: usize = 900;

pub(super) fn run(len: usize, font: usize) -> FontRun {
    FontRun { len, font_id: FontId(font) }
}

/// Whether a letter is one that the engine's own faces do not draw (a private use letter, as the pictures of a symbol font are), so that it is drawn by a face that was added
/// later, and until then is the face's empty box.
pub(super) fn needs_fallback(ch: char) -> bool {
    ('\u{e000}'..='\u{f8ff}').contains(&ch)
}

/// An engine whose answers follow from every part of the question and from the fonts it has been given.
pub(super) struct Synthetic {
    inner: NoopTextSystem,
    /// How often `layout_line` was asked (`truth` is not counted).
    pub(super) asked: AtomicUsize,
    /// How many times fonts were added: from the first, a letter that the faces do not draw is drawn by a fallback face, and it is another face after each addition.
    pub(super) added: AtomicUsize,
    /// Whether an addition of fonts says that it failed (after it changed what the engine has, as an engine that took some of the fonts would).
    pub(super) refuses: AtomicBool,
    /// Done once, after a line was laid out and before it is given back: where a test puts what another thread would do in the middle of a layout.
    pub(super) midway: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Done once, as fonts are added and before the engine has taken them: where a test puts what another thread would do while the fonts are on their way.
    pub(super) inside_add: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Synthetic {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: NoopTextSystem::new(),
            asked: AtomicUsize::new(0),
            added: AtomicUsize::new(0),
            refuses: AtomicBool::new(false),
            midway: Mutex::new(None),
            inside_add: Mutex::new(None),
        })
    }

    /// The true answer, as it is now, for what is asked.
    pub(super) fn truth(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let added = self.added.load(Ordering::SeqCst);
        let size = f32::from(font_size);
        // The run that holds a byte, counting past the last run as one more, drawn in face 0: a run of no length holds nothing.
        let held_by = |at: usize| {
            let mut end = 0;
            for (nth, run) in runs.iter().enumerate() {
                end += run.len;
                if at < end {
                    return (nth, run.font_id.0);
                }
            }
            (runs.len(), 0)
        };
        let mut shaped: Vec<ShapedRun> = Vec::new();
        let mut shaped_in = (usize::MAX, usize::MAX);
        let mut x = 0.0f32;
        for (at, ch) in text.char_indices() {
            let (nth, face) = held_by(at);
            let (font, id) = match (needs_fallback(ch), added) {
                (false, _) => (face, GlyphId(ch as u32)),
                (true, 0) => (face, GlyphId(0)),
                (true, _) => (FALLBACK + added, GlyphId(0x10_0000 + ch as u32)),
            };
            if shaped_in != (nth, font) {
                shaped.push(ShapedRun { font_id: FontId(font), glyphs: Vec::new() });
                shaped_in = (nth, font);
            }
            let glyph = ShapedGlyph { id, position: point(px(x), px(0.0)), index: at, is_emoji: ch as u32 >= 0x1_f000 };
            shaped.last_mut().expect("a run was started").glyphs.push(glyph);
            x += size * (0.25 + (ch as u32 % 11) as f32 * 0.031_25 + font as f32 * 0.007_812_5);
        }
        LineLayout { font_size, width: px(x), ascent: px(size * 0.937_5), descent: px(-size * 0.25), runs: shaped, len: text.len() }
    }
}

impl PlatformTextSystem for Synthetic {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> gpui_kit::Result<()> {
        let inside = self.inside_add.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(inside) = inside {
            inside();
        }
        self.inner.add_fonts(fonts)?;
        self.added.fetch_add(1, Ordering::SeqCst);
        if self.refuses.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("a font that cannot be read").into());
        }
        Ok(())
    }

    fn all_font_names(&self) -> Vec<String> {
        self.inner.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> gpui_kit::Result<FontId> {
        self.inner.font_id(descriptor)
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.inner.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Bounds<f32>> {
        self.inner.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Size<f32>> {
        self.inner.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.inner.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> gpui_kit::Result<Bounds<DevicePixels>> {
        self.inner.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(&self, params: &RenderGlyphParams, raster_bounds: Bounds<DevicePixels>) -> gpui_kit::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.inner.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let laid = self.truth(text, font_size, runs);
        let midway = self.midway.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(midway) = midway {
            midway();
        }
        laid
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }
}

/// Whether two answers are the same line: every field, and each number to the last bit (so a zero and a zero below zero are two).
pub(super) fn same(a: &LineLayout, b: &LineLayout) -> bool {
    let bits = |pixels: Pixels| f32::from(pixels).to_bits();
    bits(a.font_size) == bits(b.font_size)
        && bits(a.width) == bits(b.width)
        && bits(a.ascent) == bits(b.ascent)
        && bits(a.descent) == bits(b.descent)
        && a.len == b.len
        && a.runs.len() == b.runs.len()
        && a.runs.iter().zip(&b.runs).all(|(x, y)| {
            x.font_id == y.font_id
                && x.glyphs.len() == y.glyphs.len()
                && x.glyphs.iter().zip(&y.glyphs).all(|(p, q)| {
                    p.id == q.id && bits(p.position.x) == bits(q.position.x) && bits(p.position.y) == bits(q.position.y) && p.index == q.index && p.is_emoji == q.is_emoji
                })
        })
}

/// The size after `size` that a text size can be, and the one before it.
pub(super) fn next_up(size: f32) -> f32 {
    f32::from_bits(size.to_bits() + 1)
}

pub(super) fn next_down(size: f32) -> f32 {
    f32::from_bits(size.to_bits() - 1)
}

/// Where two answers first part and what each says there, in a few words that fit a message.
fn parting(a: &LineLayout, b: &LineLayout) -> String {
    let (a, b) = (format!("{a:?}"), format!("{b:?}"));
    let at = a.bytes().zip(b.bytes()).take_while(|(p, q)| p == q).count();
    let (from, to) = (at.saturating_sub(40), at + 60);
    format!("they part at byte {at}: memory says `{}`, the engine says `{}`", &a[from.min(a.len())..to.min(a.len())], &b[from.min(b.len())..to.min(b.len())])
}

/// The first letters of a text, for a message.
fn head(text: &str) -> &str {
    &text[..text.char_indices().nth(40).map_or(text.len(), |(at, _)| at)]
}

/// An engine and a memory in front of it, and the question that is asked of memory and of the engine itself.
pub(super) struct Bench {
    pub(super) engine: Arc<Synthetic>,
    pub(super) memory: Arc<Remembering>,
}

impl Bench {
    pub(super) fn new() -> Self {
        Self::with_keys(hash_of)
    }

    /// The same where a question comes to the number that `key_of` says (see `Remembering::key_of`).
    pub(super) fn with_keys(key_of: fn(&str, u32, &[FontRun]) -> u64) -> Self {
        let engine = Synthetic::new();
        Self { memory: Arc::new(Remembering { key_of, ..Remembering::new(engine.clone()) }), engine }
    }

    /// Asks memory, compares what it says with what the engine says to the same question, and gives what memory said.
    pub(super) fn ask(&self, text: &str, size: f32, runs: &[FontRun]) -> LineLayout {
        let said = self.memory.layout_line(text, px(size), runs);
        let truth = self.engine.truth(text, px(size), runs);
        assert!(same(&said, &truth), "{:?} at {size} in {runs:?}: {}", head(text), parting(&said, &truth));
        said
    }

    /// How many times the engine has been asked.
    pub(super) fn asked(&self) -> usize {
        self.engine.asked.load(Ordering::SeqCst)
    }
}

/// How many answers are kept, both generations together.
pub(super) fn kept(memory: &Remembering) -> usize {
    let held = memory.lock();
    held.recent.len() + held.older.len()
}

#[test]
fn the_engine_made_for_these_tests_answers_every_part_of_a_question() {
    let engine = Synthetic::new();
    let base = engine.truth("abc", px(14.0), &[run(3, FACE)]);
    let others = [
        engine.truth("abd", px(14.0), &[run(3, FACE)]),
        engine.truth("abc", px(14.5), &[run(3, FACE)]),
        engine.truth("abc", px(14.0), &[run(3, OTHER_FACE)]),
        engine.truth("abc", px(14.0), &[run(1, FACE), run(2, FACE)]),
        engine.truth("ab\u{e000}", px(14.0), &[run(5, FACE)]),
    ];
    for other in &others {
        assert!(!same(&base, other), "{base:?} and {other:?} should differ");
    }
    assert!(same(&base, &engine.truth("abc", px(14.0), &[run(3, FACE)])));
    let before = engine.truth("a\u{e000}", px(14.0), &[run(4, FACE)]);
    engine.add_fonts(Vec::new()).unwrap();
    assert!(!same(&before, &engine.truth("a\u{e000}", px(14.0), &[run(4, FACE)])), "a letter that no face drew is drawn by the fonts that were added");
    assert_eq!(engine.asked.load(Ordering::SeqCst), 0, "`truth` is not counted");
}
