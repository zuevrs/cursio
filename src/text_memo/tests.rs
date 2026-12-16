use super::*;
use gpui_kit::{NoopTextSystem, px};
use std::sync::atomic::{AtomicBool, AtomicUsize};

/// An engine for the tests: what the one without fonts says of a line, with a count of how often it was asked and, when it is told to drift, an answer that is a pixel wider
/// at every asking after the first.
struct Counted {
    inner: NoopTextSystem,
    asked: AtomicUsize,
    drifting: AtomicBool,
}

impl PlatformTextSystem for Counted {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> gpui_kit::Result<()> {
        self.inner.add_fonts(fonts)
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
        let before = self.asked.fetch_add(1, Ordering::SeqCst);
        let mut layout = self.inner.layout_line(text, font_size, runs);
        if self.drifting.load(Ordering::SeqCst) && before > 0 {
            layout.width += px(1.0);
        }
        layout
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }
}

fn engine() -> Arc<Counted> {
    Arc::new(Counted { inner: NoopTextSystem::new(), asked: AtomicUsize::new(0), drifting: AtomicBool::new(false) })
}

fn asked(engine: &Counted) -> usize {
    engine.asked.load(Ordering::SeqCst)
}

fn run(len: usize, font: usize) -> FontRun {
    FontRun { len, font_id: FontId(font) }
}

fn ask(memory: &Remembering, text: &str, size: f32, runs: &[FontRun]) -> LineLayout {
    memory.layout_line(text, px(size), runs)
}

/// How many answers are kept, both generations together.
fn kept(memory: &Remembering) -> usize {
    let kept = memory.lock();
    kept.recent.len() + kept.older.len()
}

#[test]
fn a_question_that_was_answered_is_not_put_again() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let first = ask(&memory, "wrapping a long paragraph", 14.0, &[run(25, 1)]);
    let second = ask(&memory, "wrapping a long paragraph", 14.0, &[run(25, 1)]);
    assert_eq!(asked(&engine), 1);
    assert!(same_line(&first, &second));
}

#[test]
fn another_text_size_or_font_is_another_question() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let questions: [(&str, f32, Vec<FontRun>); 5] = [
        ("same words", 14.0, vec![run(10, 1)]),
        ("same words", 15.0, vec![run(10, 1)]),
        ("same words", 14.0, vec![run(10, 2)]),
        ("same words", 14.0, vec![run(4, 1), run(6, 1)]),
        ("other words", 14.0, vec![run(11, 1)]),
    ];
    for (words, size, runs) in &questions {
        ask(&memory, words, *size, runs);
    }
    assert_eq!(asked(&engine), 5);
    for (words, size, runs) in &questions {
        ask(&memory, words, *size, runs);
    }
    assert_eq!(asked(&engine), 5, "each of the five is answered from memory the second time");
}

#[test]
fn what_is_given_is_a_copy_that_nobody_can_spoil() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let runs = [run(9, 1)];
    let expected = engine.inner.layout_line("a copy of", px(14.0), &runs);
    let mut from_the_engine = ask(&memory, "a copy of", 14.0, &runs);
    from_the_engine.runs.clear();
    from_the_engine.width = px(0.0);
    let mut from_memory = ask(&memory, "a copy of", 14.0, &runs);
    assert!(same_line(&from_memory, &expected));
    from_memory.runs.clear();
    from_memory.len = 0;
    let again = ask(&memory, "a copy of", 14.0, &runs);
    assert!(same_line(&again, &expected));
    assert_eq!(asked(&engine), 1);
}

#[test]
fn adding_fonts_forgets_what_was_kept() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    ask(&memory, "before the fonts", 14.0, &[run(16, 1)]);
    memory.add_fonts(Vec::new()).unwrap();
    assert_eq!(kept(&memory), 0);
    ask(&memory, "before the fonts", 14.0, &[run(16, 1)]);
    assert_eq!(asked(&engine), 2);
}

#[test]
fn a_whole_paragraph_is_not_kept_and_a_piece_of_the_longest_size_is() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let paragraph = "a".repeat(LONGEST + 1);
    ask(&memory, &paragraph, 14.0, &[run(paragraph.len(), 1)]);
    ask(&memory, &paragraph, 14.0, &[run(paragraph.len(), 1)]);
    assert_eq!(asked(&engine), 2);
    assert_eq!(kept(&memory), 0);
    let piece = "a".repeat(LONGEST);
    ask(&memory, &piece, 14.0, &[run(piece.len(), 1)]);
    ask(&memory, &piece, 14.0, &[run(piece.len(), 1)]);
    assert_eq!(asked(&engine), 3);
    assert_eq!(kept(&memory), 1);
}

#[test]
fn what_is_kept_has_a_limit_and_the_latest_stays() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let texts: Vec<String> = (0..1200).map(|n| format!("{n:04}{}", "x".repeat(900))).collect();
    for text in &texts {
        ask(&memory, text, 14.0, &[run(text.len(), 1)]);
    }
    assert_eq!(asked(&engine), 1200);
    let weight = texts[0].len() + OVERHEAD;
    assert!(kept(&memory) * weight <= 2 * BUDGET, "{} answers are kept", kept(&memory));
    let last = &texts[1199];
    ask(&memory, last, 14.0, &[run(last.len(), 1)]);
    assert_eq!(asked(&engine), 1200, "the latest is answered from memory");
    let first = &texts[0];
    ask(&memory, first, 14.0, &[run(first.len(), 1)]);
    assert_eq!(asked(&engine), 1201, "the first has been let go");
}

#[test]
fn a_question_that_keeps_being_asked_is_not_let_go() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let favourite = "the question that is put at every key";
    let runs = [run(favourite.len(), 1)];
    ask(&memory, favourite, 14.0, &runs);
    for n in 0..1200 {
        let filler = format!("{n:04}{}", "y".repeat(900));
        ask(&memory, &filler, 14.0, &[run(filler.len(), 1)]);
        if n % 100 == 0 {
            ask(&memory, favourite, 14.0, &runs);
        }
    }
    assert_eq!(asked(&engine), 1201, "the favourite was put to the engine once and the 1200 others once each");
}

#[test]
fn checking_gives_the_engines_own_answer_and_counts_what_differs() {
    let steady = engine();
    let memory = Remembering::checking(steady.clone());
    let before = faults();
    ask(&memory, "a steady engine", 14.0, &[run(15, 1)]);
    ask(&memory, "a steady engine", 14.0, &[run(15, 1)]);
    assert_eq!(asked(&steady), 2, "an answer from memory is asked of the engine too");
    assert_eq!(faults(), before);

    let drifting = engine();
    drifting.drifting.store(true, Ordering::SeqCst);
    let memory = Remembering::checking(drifting.clone());
    let first = ask(&memory, "a drifting engine", 14.0, &[run(17, 1)]);
    let second = ask(&memory, "a drifting engine", 14.0, &[run(17, 1)]);
    assert_eq!(faults(), before + 1);
    assert!(second.width == first.width + px(1.0), "what is given is the engine's answer, not memory's");
}

#[test]
fn the_rest_of_the_engine_is_passed_through_as_it_is() {
    let engine = engine();
    let memory = Remembering::new(engine.clone());
    let font = gpui_kit::font("Any");
    assert_eq!(memory.font_id(&font).unwrap(), engine.font_id(&font).unwrap());
    assert_eq!(memory.glyph_for_char(FontId(1), 'm'), engine.glyph_for_char(FontId(1), 'm'));
    assert_eq!(memory.advance(FontId(1), GlyphId(2)).unwrap(), engine.advance(FontId(1), GlyphId(2)).unwrap());
    assert_eq!(memory.font_metrics(FontId(1)).units_per_em, engine.font_metrics(FontId(1)).units_per_em);
    assert_eq!(asked(&engine), 0);
}

#[test]
fn two_questions_are_one_only_when_all_three_parts_are_the_same() {
    let answer = Answer { text: "ab".into(), size: 14.0f32.to_bits(), runs: vec![(2, 1)].into(), layout: LineLayout::default() };
    let size = 14.0f32.to_bits();
    assert!(answer.is("ab", size, &[run(2, 1)]));
    assert!(!answer.is("ac", size, &[run(2, 1)]));
    assert!(!answer.is("ab", 15.0f32.to_bits(), &[run(2, 1)]));
    assert!(!answer.is("ab", size, &[run(2, 2)]));
    assert!(!answer.is("ab", size, &[run(1, 1), run(1, 1)]));
    assert!(!answer.is("ab", size, &[]));
}
