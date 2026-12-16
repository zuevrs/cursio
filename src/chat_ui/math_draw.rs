//! Math in the Thread, drawn. A formula that the model read whole (`math_tex`, laid out by `math_layout`) is typeset where the text of it stood: a display
//! formula is a card with the formula centred in it, and a formula in a line stands in the line at the size of the words. What the model does not read whole never
//! comes here: it stays the source that it was, which nobody can mistake for a wrong guess at a formula.
//!
//! The letters are the Thread's own font in its italic and the signs are the ones that the platform's fonts have; no font is carried. The size of each piece is asked
//! of the text system once for a formula and a size (`made`), and the pieces are painted by hand: a run of glyphs for letters, a rectangle for a bar, a stroked path for
//! a root sign, a tall bracket or an arrow.
//!
//! What is copied is what was written. A formula in a line is one object of the text whose words are the writer's own span, dollar signs and all (the library's
//! selection takes those words), and a display formula has its source one press away (the `TeX` button), with the way to copy it.

use super::math_layout::{Item, Laid, Measure, typeset};
use super::math_tex::Face;
use super::*;
use gpui_kit::component::text::{InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use gpui_kit::px as exact;
use gpui_kit::{Bounds, Corners, Element, ElementId, Font, FontStyle, GlobalElementId, Hsla, InspectorElementId, LayoutId, PathBuilder, Pixels, Point, ShapedLine, Style, TextAlign, TextRun, fill, point};
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// How much larger than the words round it a display formula is set. The letters of a formula are the italic of the same font, which has no more room than the words
/// have, and a formula that stands alone in a card has the room to be read.
const DISPLAY_SCALE: f32 = 1.15;

/// The widest that a formula in a line may be, in ems. It cannot be broken at the end of a line, so a wider one stays the code that it was, which wraps.
pub(super) const MOST_INLINE: f32 = 14.0;

/// The letter that begins the ticks of a formula that `math::inline_typeset` has vouched for. The plugin takes those ticks and nothing else, so the words of a person
/// that merely hold two dollar signs ("$5 and $10") are never read as math here.
pub(super) const MARK: char = '\u{e0c1}';

/// The name of the plugin's nodes.
const NAME: &str = "typeset-math";

/// How many formulas are kept laid out: a Thread holds a few, and a long session that has many drops them all and makes the ones in view again.
const MOST_KEPT: usize = 400;

/// What a formula in a line is made from, parsed with the Markdown and kept in its node.
#[derive(Clone, Debug)]
struct Typed {
    /// The formula between its dollar signs or its `\(` and `\)`.
    tex: String,
}

/// The formula inside the span that the writer wrote: between `$` and `$`, `$$` and `$$`, or `\(` and `\)`.
fn inner_of(span: &str) -> Option<&str> {
    span.strip_prefix("$$")
        .and_then(|rest| rest.strip_suffix("$$"))
        .or_else(|| span.strip_prefix('$').and_then(|rest| rest.strip_suffix('$')))
        .or_else(|| span.strip_prefix("\\(").and_then(|rest| rest.strip_suffix("\\)")))
}

/// The plugin of formulas in a line: a code span that begins with `MARK` becomes a node of its own, drawn as one object in the line. The words of the node are the
/// writer's own span, so a selection that holds it copies `$x^2$` and not what was drawn.
pub(super) struct Typeset;

impl MarkdownPlugin for Typeset {
    fn name(&self) -> &str {
        NAME
    }

    fn parse(&self, node: &markdown_ast::Node, _cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let markdown_ast::Node::InlineCode(code) = node else { return None };
        let writer = code.value.strip_prefix(MARK)?;
        let tex = inner_of(writer)?;
        Some(MarkdownNode::new(NAME, Typed { tex: tex.to_string() }).text(writer.to_string()).markdown(writer.to_string()))
    }

    fn render_inline(&self, node: &MarkdownNode, context: &InlineRenderContext, window: &mut Window, _cx: &mut App) -> Option<InlineElement> {
        let typed = node.data::<Typed>()?;
        let (style, size) = (context.text_style(), context.font_size());
        let font = style.font();
        // A formula that cannot be laid out is the words that were written, as the library sets a node that no one draws.
        let laid = made(window, &font, size, &typed.tex, false)?;
        let ascent = laid.ascent * f32::from(size);
        let mut hasher = DefaultHasher::new();
        typed.tex.hash(&mut hasher);
        let formula = Formula { tex: SharedString::from(typed.tex.clone()), display: false, grown: 1.0, ink: Some(style.color), name: Some(format!("chat-math-inline-{:x}", hasher.finish())), ready: Some(Set { laid, size, font }) };
        Some(InlineElement::new(formula).with_baseline(exact(ascent)))
    }
}

/// The Markdown extensions of a Thread's words with the formulas in a line that are typeset.
pub(super) fn with_math(extensions: MarkdownExtensions) -> MarkdownExtensions {
    extensions.plugin(Typeset)
}

/// Whether the display formula `code` is typeset: it is read whole. What is not stays the card of its source.
pub(super) fn typesets(code: &str) -> bool {
    super::math_tex::understood(code)
}

// ---- the size of what is drawn -------------------------------------------------------------------------------------------------

/// What the layout asks of the text system: how wide a run of letters is in a face, and how tall the font's lower-case and capital letters are, all in ems.
struct Gauge<'a> {
    window: &'a Window,
    base: Font,
    size: Pixels,
    seen: RefCell<HashMap<(String, Face), f32>>,
}

/// The font of a face of a formula: the Thread's font, upright, in italic or in bold. A formula in a heading keeps the weight of its words, and one in a word that is
/// emphasised is not slanted for it.
fn font_of(base: &Font, face: Face) -> Font {
    let mut font = base.clone();
    font.style = FontStyle::Normal;
    match face {
        Face::Roman => {}
        Face::Italic => font.style = FontStyle::Italic,
        Face::Bold => font.weight = FontWeight::BOLD,
    }
    font
}

/// `text` shaped in `font` at `size` and `ink`: no underline and no ground of the words round it come into a formula.
fn shape(window: &Window, text: &str, font: &Font, size: Pixels, ink: Hsla) -> ShapedLine {
    let run = TextRun { len: text.len(), font: font.clone(), color: ink, background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(SharedString::from(text.to_string()), size, &[run], None)
}

impl Measure for Gauge<'_> {
    fn width(&self, text: &str, face: Face) -> f32 {
        let key = (text.to_string(), face);
        if let Some(width) = self.seen.borrow().get(&key) {
            return *width;
        }
        let line = shape(self.window, text, &font_of(&self.base, face), self.size, Hsla::default());
        let width = f32::from(line.width) / f32::from(self.size);
        self.seen.borrow_mut().insert(key, width);
        width
    }

    fn x_height(&self) -> f32 {
        let system = self.window.text_system();
        (f32::from(system.x_height(system.resolve_font(&self.base), self.size)) / f32::from(self.size)).clamp(0.3, 0.7)
    }

    fn cap_height(&self) -> f32 {
        let system = self.window.text_system();
        (f32::from(system.cap_height(system.resolve_font(&self.base), self.size)) / f32::from(self.size)).clamp(0.5, 0.95)
    }
}

/// What a laid-out formula is kept under: the formula, whether it is a display, the size in hundredths of a point and the font.
type Kept = (String, bool, u32, String);

thread_local! {
    /// The formulas that were laid out. None is a formula that was refused.
    static MADE: RefCell<HashMap<Kept, Option<Rc<Laid>>>> = RefCell::new(HashMap::new());
}

/// The formula laid out for `font` at `size`, once for a formula and a size: a frame that draws it again asks nothing of the text system.
fn made(window: &Window, base: &Font, size: Pixels, tex: &str, display: bool) -> Option<Rc<Laid>> {
    let key: Kept = (tex.to_string(), display, (f32::from(size) * 100.0).round() as u32, format!("{}/{:?}/{:?}", base.family, base.weight, base.style));
    if let Some(found) = MADE.with(|made| made.borrow().get(&key).cloned()) {
        return found;
    }
    let gauge = Gauge { window, base: base.clone(), size, seen: RefCell::new(HashMap::new()) };
    let laid = typeset(tex, display, &gauge).ok().map(Rc::new);
    MADE.with(|made| {
        let mut made = made.borrow_mut();
        if made.len() >= MOST_KEPT {
            made.clear();
        }
        made.insert(key, laid.clone());
    });
    laid
}

// ---- what is drawn -------------------------------------------------------------------------------------------------------------

/// A formula laid out and the font and size it was laid out for.
#[derive(Clone)]
struct Set {
    laid: Rc<Laid>,
    size: Pixels,
    font: Font,
}

/// Paints a laid-out formula with its left edge and its top at `origin`. A bar is on whole pixels of the display and at least one pixel thick, so that a fraction's
/// bar is as sharp as a line of the words is.
fn paint_set(set: &Set, origin: Point<Pixels>, ink: Hsla, window: &mut Window, cx: &mut App) {
    let em = f32::from(set.size);
    let scale = window.scale_factor();
    let snap = |at: f32| (at * scale).round() / scale;
    let (left, baseline) = (f32::from(origin.x), f32::from(origin.y) + set.laid.ascent * em);
    for item in &set.laid.items {
        match item {
            Item::Text { x, y, text, face, scale: part } => {
                let line = shape(window, text, &font_of(&set.font, *face), exact(em * part), ink);
                let (ascent, descent) = (line.ascent, line.descent);
                let at = point(exact(left + x * em), exact(baseline + y * em) - ascent);
                line.paint(at, ascent + descent, TextAlign::Left, None, window, cx).ok();
            }
            Item::Rule { x, y, w, h } => {
                let (from, to) = (snap(left + x * em), snap(left + (x + w) * em));
                let thick = ((h * em * scale).round()).max(1.0) / scale;
                let top = snap(baseline + y * em);
                window.paint_quad(fill(Bounds::new(point(exact(from), exact(top)), gpui_kit::size(exact((to - from).max(1.0 / scale)), exact(thick))), ink));
            }
            Item::Line { points, width } => {
                let mut path = PathBuilder::stroke(exact((width * em).max(1.0 / scale)));
                for (at, (x, y)) in points.iter().enumerate() {
                    let place = point(exact(left + x * em), exact(baseline + y * em));
                    if at == 0 {
                        path.move_to(place);
                    } else {
                        path.line_to(place);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
            Item::Dot { x, y, r } => {
                let round = exact(r * em);
                let bounds = Bounds::new(point(exact(left + (x - r) * em), exact(baseline + (y - r) * em)), gpui_kit::size(round * 2.0, round * 2.0));
                window.paint_quad(fill(bounds, ink).corner_radii(Corners::all(round)));
            }
        }
    }
}

/// A formula as one element of a fixed size: the size of the boxes of the layout, so that the row or the line that holds it knows its size at the frame in which it
/// is laid out, and no frame is drawn with a guess.
struct Formula {
    tex: SharedString,
    display: bool,
    /// How much larger than the words round it the formula is set (1 in a line).
    grown: f32,
    /// The colour of the words in the place it stands; none is the colour of the text that it is laid out in.
    ink: Option<Hsla>,
    /// The name that a script knows its box by.
    name: Option<String>,
    /// What was laid out before the element was made (a line's formula is asked for its baseline when it is made).
    ready: Option<Set>,
}

impl IntoElement for Formula {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Formula {
    type RequestLayoutState = Option<Set>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Option<Set>) {
        let set = self.ready.take().or_else(|| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size()) * self.grown;
            let font = style.font();
            made(window, &font, size, &self.tex, self.display).map(|laid| Set { laid, size, font })
        });
        let (width, height) = set.as_ref().map_or((0.0, 0.0), |set| {
            let em = f32::from(set.size);
            ((set.laid.width * em).ceil(), ((set.laid.ascent + set.laid.descent) * em).ceil())
        });
        let mut style = Style::default();
        style.size.width = exact(width).into();
        style.size.height = exact(height).into();
        style.flex_shrink = 0.0;
        (window.request_layout(style, None, cx), set)
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut Option<Set>, _: &mut Window, _: &mut App) {}

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, set: &mut Option<Set>, _: &mut (), window: &mut Window, cx: &mut App) {
        let Some(set) = set.as_ref() else { return };
        if let Some(name) = &self.name {
            crate::probe::note(name, bounds);
        }
        let ink = self.ink.unwrap_or_else(|| window.text_style().color);
        paint_set(set, bounds.origin, ink, window, cx);
    }
}

// ---- the display card ----------------------------------------------------------------------------------------------------------

/// The press that shows what was written in the place of the typeset formula, and the one that brings the formula back: one small word, `TeX`, lit while the source is
/// what is shown. `chat-math-tex-N` to a script.
fn tex_button(id: usize, source: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let view = view.clone();
    named(
        div()
            .id(("math-tex", id))
            .flex_none()
            .h(px(PILL - 6.0))
            .px(px(S2))
            .flex()
            .items_center()
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .font_weight(if source { crate::theme::medium() } else { FontWeight::NORMAL })
            .text_color(if source { theme.text } else { theme.text_faint })
            .when(source, |this| this.bg(theme.pill_active))
            .cursor_pointer()
            // The pill that is lit already takes the plain fill, as it did: an eased fill laid over its own would come to a third colour. The other one eases.
            .when(source, |this| this.hover(|style| style.bg(theme.pill_hover)))
            .when(!source, |this| crate::controls::fade_fill(this, theme.pill_hover))
            .tooltip(widgets::tip_with(tr!("TeX").to_string(), if source { tr!("The formula as it is typeset") } else { tr!("What was written") }.to_string(), theme))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.show_math_source(id, !source, cx)).ok();
            })
            .child(tr!("TeX")),
        move || format!("chat-math-tex-{id}"),
    )
    .into_any_element()
}

/// A display formula as a card in the place of the card of its source: the formula is centred in the width of the column and is taken sideways by the wheel or the
/// swipe when it is wider than the column (`code_fade::SideScroll`, as the lines of a block of code are), never cut. The `TeX` button stands in its corner and
/// shows what was written, under the same head that a block of code has, with the way to copy it. `chat-math-N` is the card, `chat-math-formula-N` the formula.
pub(super) fn card(code: &str, id: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let source = view.read_with(cx, |this, _| this.is_open(&format!("math-{id}-tex"), false)).unwrap_or(false);
    let toggle = tex_button(id, source, theme, view);
    if source {
        forget_named(&format!("chat-math-formula-{id}"));
        let inside = code_inside("math", code, id, theme, mono, view, cx);
        let copy = Clipboard::new(SharedString::from(format!("copy-math-{id}"))).with_size(Size::Small).value(SharedString::from(code.to_string())).tooltip(tr!("Copy the TeX"));
        let head = div()
            .w_full()
            .h(px(28.0))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .border_b_1()
            .border_color(theme.outline_of(inside.ground))
            .text_size(px(META))
            .text_color(dim(theme))
            .child(div().flex_1().min_w_0().truncate().child("math"))
            .child(toggle)
            .child(named(div().flex_none().child(copy), move || format!("chat-math-copy-{id}")));
        let card = div()
            .w_full()
            .flex()
            .flex_col()
            .shaped(Form::Card)
            .bg(inside.ground)
            .border_1()
            .border_color(theme.outline_of(inside.ground))
            .overflow_hidden()
            .child(head)
            .child(inside.lines)
            .children(inside.foot);
        return named(card, move || format!("chat-math-{id}")).into_any_element();
    }
    let ground = block_ground(theme);
    let formula = Formula { tex: SharedString::from(code.to_string()), display: true, grown: DISPLAY_SCALE, ink: None, name: Some(format!("chat-math-formula-{id}")), ready: None };
    // The box is as wide as the column at least, so a narrow formula is centred in it, and as wide as the formula when that is wider, which the scroller takes sideways.
    let lines = div().min_w_full().flex_none().flex().justify_center().px(px(S4)).py(px(S4)).child(formula).into_any_element();
    let card = div()
        .relative()
        .w_full()
        .shaped(Form::Card)
        .bg(ground)
        .border_1()
        .border_color(theme.outline_of(ground))
        .overflow_hidden()
        .child(code_fade::SideScroll::new(id, lines, ground).into_any_element())
        // The button has the card's own ground, so that a formula that is taken sideways under it does not run through its word.
        .child(div().absolute().top(px(S1)).right(px(S1)).shaped(Form::Chip).bg(ground).child(toggle));
    named(card, move || format!("chat-math-{id}")).into_any_element()
}

impl ChatView {
    /// The card of a display formula shows what was written (`source`) or the formula as it is typeset; the row is measured again, since the two are not as tall.
    pub(super) fn show_math_source(&mut self, id: usize, source: bool, cx: &mut Context<Self>) {
        let key = format!("math-{id}-tex");
        if self.is_open(&key, false) != source {
            self.toggle(&key, row_of_part(id), cx);
        }
    }
}
