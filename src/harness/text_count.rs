//! A count of the lines that the system's text engine was asked to lay out on the window's own thread, for the meters that say what a key costs (`bench keys`).
//!
//! The offscreen build's window gets its text system through `Counting`, which does what the one under it does and counts the calls that the window's thread makes of
//! `layout_line` (the calls that no cache of laid-out lines answered, whether the memory in front of the engine, `text_memo`, or the engine itself answered them), how long
//! they took, and how many bytes of text they were given. A window that a person uses is not counted. `CURSIO_TEXT_COUNT=0` takes the count away (the run then costs what a
//! run without it costs).

use std::borrow::Cow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use gpui_kit::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, Hsla, LineLayout, MissingGlyphSink, Pixels, PlatformTextSystem, RenderGlyphParams, Size,
    TextRenderingMode,
};

static LINES: AtomicU64 = AtomicU64::new(0);
static NANOS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

/// What was laid out on the window's thread since the start of the run: how many lines, for how many nanoseconds, with how many bytes of text in them, and (from the memory in front
/// of the engine) how many questions it answered, and how many of its answers were not what the engine said (`CURSIO_TEXT_MEMO=check`).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Laid {
    pub lines: u64,
    pub nanos: u64,
    pub bytes: u64,
    pub hits: u64,
    pub faults: u64,
}

impl Laid {
    /// What was laid out between an earlier look and this one.
    pub(super) fn since(self, before: Laid) -> Laid {
        Laid {
            lines: self.lines - before.lines,
            nanos: self.nanos - before.nanos,
            bytes: self.bytes - before.bytes,
            hits: self.hits - before.hits,
            faults: self.faults - before.faults,
        }
    }

    pub(super) fn ms(self) -> f64 {
        self.nanos as f64 / 1_000_000.0
    }
}

/// The totals so far.
pub(super) fn so_far() -> Laid {
    Laid {
        lines: LINES.load(Ordering::Relaxed),
        nanos: NANOS.load(Ordering::Relaxed),
        bytes: BYTES.load(Ordering::Relaxed),
        hits: crate::text_memo::hits(),
        faults: crate::text_memo::faults(),
    }
}

fn switched(name: &str, on: &str) -> bool {
    std::env::var(name).is_ok_and(|word| word == on)
}

/// Whether the lines are counted: they are unless `CURSIO_TEXT_COUNT=0`.
fn counting() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !switched("CURSIO_TEXT_COUNT", "0"))
}

/// The text system of the platform, with a count of what the window's thread lays out.
pub(super) struct Counting(pub(super) Arc<dyn PlatformTextSystem>);

impl Counting {
    /// The engine's answer, timed and counted.
    fn asked(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        if !counting() {
            return self.0.layout_line(text, font_size, runs);
        }
        let began = Instant::now();
        let laid = self.0.layout_line(text, font_size, runs);
        NANOS.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
        LINES.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(text.len() as u64, Ordering::Relaxed);
        laid
    }
}

impl PlatformTextSystem for Counting {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> gpui_kit::Result<()> {
        self.0.add_fonts(fonts)
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.0.set_missing_glyph_sink(sink)
    }

    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> gpui_kit::Result<FontId> {
        self.0.font_id(descriptor)
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.0.prewarm_fonts(font_ids)
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.0.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Bounds<f32>> {
        self.0.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Size<f32>> {
        self.0.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> gpui_kit::Result<Bounds<DevicePixels>> {
        self.0.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(&self, params: &RenderGlyphParams, raster_bounds: Bounds<DevicePixels>) -> gpui_kit::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        if std::thread::current().name() != Some("main") {
            return self.0.layout_line(text, font_size, runs);
        }
        self.asked(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.0.glyph_dilation_for_color(color)
    }
}
