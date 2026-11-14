//! A formula laid out as boxes. `math_tex` reads the source into a tree; here each part of the tree becomes a box with a width, a height above its baseline
//! and a depth below it, and the boxes are put together by the rules of TeX (the TeXbook's appendix G): the spaces that a relation and an operator have
//! round them, where a script stands, how far a fraction's top and bottom are from its bar, how a root clears what it holds, how a delimiter grows.
//!
//! What comes out is `Laid`: a width, an ascent, a descent and a flat list of things to draw (a piece of text, a rule, a stroke, a dot) at places in ems
//! from the formula's left edge and its baseline. It knows no window. How wide a piece of text is, is asked of a `Measure`: the app's is the fonts the
//! machine has, and a test's is a table, so that the arithmetic is the same and a test pins it exactly.
//!
//! The numbers are those of TeX's maths fonts (cmsy10 and cmex10) in ems of the size that a style sets, so that a fraction, a script or a root has the
//! proportions a reader of mathematics knows.

use super::math_symbols::Shape;
use super::math_tex::{Accent, Class, Face, Pattern, Refused, Style, Tex, parse};

/// How wide a piece of text is and how tall the letters are, in fractions of the size the text is set at.
pub(super) trait Measure {
    /// The advance of `text` in `face`.
    fn width(&self, text: &str, face: Face) -> f32;
    /// The height of a small letter without a stem, such as `x`.
    fn x_height(&self) -> f32;
    /// The height of a capital and of a digit.
    fn cap_height(&self) -> f32;
}

/// A thing to draw, at a place in ems: `x` from the formula's left edge, `y` from its baseline and down.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Item {
    /// Text whose baseline is at `y`, in a face, at `scale` times the size of the formula.
    Text { x: f32, y: f32, text: String, face: Face, scale: f32 },
    /// A bar: a fraction's, a root's, an overline. `y` is its top edge.
    Rule { x: f32, y: f32, w: f32, h: f32 },
    /// A stroke through points: a delimiter that has grown, a root's sign, a hat.
    Line { points: Vec<(f32, f32)>, width: f32 },
    /// A filled dot: the point over a letter.
    Dot { x: f32, y: f32, r: f32 },
}

impl Item {
    fn moved(self, dx: f32, dy: f32) -> Item {
        match self {
            Item::Text { x, y, text, face, scale } => Item::Text { x: x + dx, y: y + dy, text, face, scale },
            Item::Rule { x, y, w, h } => Item::Rule { x: x + dx, y: y + dy, w, h },
            Item::Line { points, width } => Item::Line { points: points.into_iter().map(|(x, y)| (x + dx, y + dy)).collect(), width },
            Item::Dot { x, y, r } => Item::Dot { x: x + dx, y: y + dy, r },
        }
    }
}

/// A formula that is laid out: how wide it is, how far it goes above its baseline and below it, and what is drawn in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Laid {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub items: Vec<Item>,
}

/// Reads `source` and lays it out, as a display (a line of its own) or as text (in a line of words). `Err` says why it is not understood.
pub(super) fn typeset(source: &str, display: bool, measure: &dyn Measure) -> Result<Laid, Refused> {
    Ok(layout(&parse(source)?, display, measure))
}

/// A tree laid out.
pub(super) fn layout(tex: &Tex, display: bool, measure: &dyn Measure) -> Laid {
    let style = if display { Style::Display } else { Style::Text };
    let boxed = Lay { m: measure }.lay(tex, style);
    Laid { width: boxed.w.max(0.0), ascent: boxed.h, descent: boxed.d, items: boxed.items }
}

// ---- the numbers of TeX's maths fonts ------------------------------------------------------------------------------------

/// The height of the axis, where the bar of a fraction and the middle of a sign stand.
const AXIS: f32 = 0.25;
/// The thickness of a rule.
const RULE: f32 = 0.04;
/// How far the top of a fraction is raised in a display, in text with a bar and in text without one; and the bottom lowered in a display and in text.
const NUM1: f32 = 0.677;
const NUM2: f32 = 0.394;
const NUM3: f32 = 0.444;
const DENOM1: f32 = 0.686;
const DENOM2: f32 = 0.345;
/// How far a superscript is raised in a display and in text; how far a subscript is lowered alone and under a superscript; and how far under the top
/// and over the foot of a big thing the scripts are held.
const SUP1: f32 = 0.413;
const SUP2: f32 = 0.363;
const SUB1: f32 = 0.15;
const SUB2: f32 = 0.247;
const SUP_DROP: f32 = 0.386;
const SUB_DROP: f32 = 0.05;
/// The room of the limits of a large operator: above and below it at least, and what the limits are to reach.
const BIG1: f32 = 0.111;
const BIG2: f32 = 0.166;
const BIG3: f32 = 0.2;
const BIG4: f32 = 0.6;
const BIG5: f32 = 0.1;
/// The room after a script.
const SCRIPT_SPACE: f32 = 0.05;
/// How far a descender goes below the line.
const DESCENT: f32 = 0.22;
/// How much taller than the text a large operator is drawn in a display.
const BIG_SCALE: f32 = 1.4;
/// A delimiter of this height or less is the character of the font; a taller one is drawn.
const NORMAL_DELIMITER: f32 = 1.25;
/// The gap that a row of a grid keeps (TeX's baseline skip of 1.2 em, of which 0.7 is above the baseline and 0.3 below).
const ROW_SKIP: f32 = 1.2;

/// The space between two things, in ems, by the class of the left one and of the right one (TeXbook, p. 170): 0 none, 1 thin, 2 medium, 3 thick, and
/// `P` added where the space is only there outside a script.
const P: u8 = 4;
const SPACES: [[u8; 8]; 8] = [
    //          Ord    Op     Bin    Rel    Open   Close  Punct  Inner
    /* Ord   */ [0, 1, 2 | P, 3 | P, 0, 0, 0, 1 | P],
    /* Op    */ [1, 1, 0, 3 | P, 0, 0, 0, 1 | P],
    /* Bin   */ [2 | P, 2 | P, 0, 0, 2 | P, 0, 0, 2 | P],
    /* Rel   */ [3 | P, 3 | P, 0, 0, 3 | P, 0, 0, 3 | P],
    /* Open  */ [0, 0, 0, 0, 0, 0, 0, 0],
    /* Close */ [0, 1, 2 | P, 3 | P, 0, 0, 0, 1 | P],
    /* Punct */ [1 | P, 1 | P, 0, 1 | P, 1 | P, 1 | P, 1 | P, 1 | P],
    /* Inner */ [1 | P, 1, 2 | P, 3 | P, 1 | P, 0, 1 | P, 1 | P],
];

/// The space between two neighbours, in ems of the size of the text round them.
fn gap(left: Class, right: Class, style: Style) -> f32 {
    let code = SPACES[left as usize][right as usize];
    if code & P != 0 && style.small() {
        return 0.0;
    }
    match code & !P {
        1 => 3.0 / 18.0,
        2 => 4.0 / 18.0,
        3 => 5.0 / 18.0,
        _ => 0.0,
    }
}

/// What a row of things is for the spaces: a sign that has nothing to work on (at the start of the row, after another operator or a relation or an
/// opening, or at the end) is an ordinary symbol, so that `-x` and `(+1)` are not spaced like a sum (TeXbook, rules 5 and 6 of appendix G).
fn classes(items: &[Tex]) -> Vec<Option<Class>> {
    let mut classes: Vec<Option<Class>> = items.iter().map(|item| (!matches!(item, Tex::Space(_))).then(|| item.class())).collect();
    let mut before: Option<usize> = None;
    for at in 0..classes.len() {
        let Some(class) = classes[at] else { continue };
        if let Some(prev) = before {
            if matches!(class, Class::Rel | Class::Close | Class::Punct) && classes[prev] == Some(Class::Bin) {
                classes[prev] = Some(Class::Ord);
            }
        }
        if class == Class::Bin {
            let alone = !matches!(before.and_then(|prev| classes[prev]), Some(Class::Ord | Class::Close | Class::Inner));
            if alone {
                classes[at] = Some(Class::Ord);
            }
        }
        before = Some(at);
    }
    if let Some(last) = before {
        if classes[last] == Some(Class::Bin) {
            classes[last] = Some(Class::Ord);
        }
    }
    classes
}

// ---- boxes ---------------------------------------------------------------------------------------------------------------

/// A part of a formula laid out: its width, its height above the baseline and its depth below it, and what is drawn in it.
#[derive(Default)]
struct Boxed {
    w: f32,
    h: f32,
    d: f32,
    items: Vec<Item>,
}

impl Boxed {
    /// `other` at `dx` from the left edge of this box and `dy` below its baseline, which grows to hold it.
    fn place(&mut self, other: Boxed, dx: f32, dy: f32) {
        self.w = self.w.max(dx + other.w);
        self.h = self.h.max(other.h - dy);
        self.d = self.d.max(other.d + dy);
        self.items.extend(other.items.into_iter().map(|item| item.moved(dx, dy)));
    }

    /// `other` after this box, on its baseline.
    fn push(&mut self, other: Boxed) {
        let at = self.w;
        self.place(other, at, 0.0);
    }
}

struct Lay<'a> {
    m: &'a dyn Measure,
}

impl Lay<'_> {
    fn lay(&self, tex: &Tex, style: Style) -> Boxed {
        match tex {
            Tex::Sym { text, face, class } => self.text(text, *face, *class, style),
            Tex::Op { text, big, .. } => self.op(text, *big, style),
            Tex::Row(items) => self.row(items, style),
            Tex::Scripts { base, sup, sub } => self.scripts(base, sup.as_deref(), sub.as_deref(), style),
            Tex::Frac { num, den, bar, size } => self.frac(num, den, *bar, *size, style),
            Tex::Root { index, body } => self.root(index.as_deref(), body, style),
            Tex::Fenced { open, close, body } => {
                let inner = self.lay(body, style);
                self.fence(inner, *open, *close, style)
            }
            Tex::Accent { kind, body } => self.accent(*kind, body, style),
            Tex::Grid { rows, pattern, open, close } => self.grid(rows, *pattern, *open, *close, style),
            Tex::Space(em) => Boxed { w: (em * style.scale()).max(0.0), ..Boxed::default() },
            Tex::Styled { style: asked, body } => self.lay(body, *asked),
            Tex::Limits { op, sup, sub } => match &**op {
                Tex::Op { text, big, .. } => self.limits(self.op(text, *big, style), sup.as_deref(), sub.as_deref(), style),
                other => self.lay(other, style),
            },
            Tex::Framed(body) => self.framed(self.lay(body, style), style),
        }
    }

    /// `\boxed`: a frame of rules round the thing, a fifth of an em from it.
    fn framed(&self, inner: Boxed, style: Style) -> Boxed {
        let scale = style.scale();
        let (gap, line) = (0.2 * scale, RULE * scale);
        let (w, above, below) = (inner.w + 2.0 * (gap + line), inner.h + gap + line, inner.d + gap + line);
        let mut out = Boxed { w, h: above, d: below, items: Vec::new() };
        out.items.push(Item::Rule { x: 0.0, y: -above, w, h: line });
        out.items.push(Item::Rule { x: 0.0, y: below - line, w, h: line });
        out.items.push(Item::Rule { x: 0.0, y: -above, w: line, h: above + below });
        out.items.push(Item::Rule { x: w - line, y: -above, w: line, h: above + below });
        out.place(inner, gap + line, 0.0);
        out
    }

    /// Things one after the other with the spaces that their classes ask for.
    fn row(&self, items: &[Tex], style: Style) -> Boxed {
        let scale = style.scale();
        let mut out = Boxed::default();
        let mut before: Option<Class> = None;
        for (item, class) in items.iter().zip(classes(items)) {
            if let Tex::Space(em) = item {
                out.w = (out.w + em * scale).max(0.0);
                continue;
            }
            let class = class.unwrap_or(Class::Ord);
            if let Some(left) = before {
                out.w += gap(left, class, style) * scale;
            }
            out.push(self.lay(item, style));
            before = Some(class);
        }
        out
    }

    /// How far the ink of a piece of text goes above its baseline and below it, in ems at size 1, from what its letters are.
    fn ink(&self, text: &str, class: Class) -> (f32, f32) {
        let (x, cap) = (self.m.x_height(), self.m.cap_height());
        let (mut up, mut down) = (0.0f32, 0.0f32);
        for c in text.chars() {
            let (above, below) = match c {
                'a' | 'c' | 'e' | 'm' | 'n' | 'o' | 'r' | 's' | 'u' | 'v' | 'w' | 'x' | 'z' => (x, 0.0),
                'g' | 'p' | 'q' | 'y' => (x, DESCENT),
                'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 't' | 'i' => (cap + 0.02, 0.0),
                'j' => (cap, DESCENT),
                'A'..='Z' | '0'..='9' => (cap, 0.0),
                ' ' => (0.0, 0.0),
                ',' | ';' => (0.1, 0.16),
                '.' => (0.1, 0.0),
                '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\u{2016}' | '\u{27e8}' | '\u{27e9}' | '\u{230a}'..='\u{230b}' | '\u{2308}'..='\u{2309}' => (cap + 0.06, 0.24),
                '\u{3b1}'..='\u{3c9}' | '\u{3d1}' | '\u{3d5}' | '\u{3d6}' | '\u{3f1}' | '\u{3f5}' => {
                    let tall = matches!(c, '\u{3b2}' | '\u{3b4}' | '\u{3b6}' | '\u{3b8}' | '\u{3bb}' | '\u{3be}' | '\u{3c6}' | '\u{3c8}' | '\u{3d1}' | '\u{3d5}');
                    let deep = matches!(c, '\u{3b2}' | '\u{3b3}' | '\u{3b6}' | '\u{3b7}' | '\u{3bc}' | '\u{3be}' | '\u{3c1}' | '\u{3c2}' | '\u{3c6}' | '\u{3c7}' | '\u{3c8}' | '\u{3d5}' | '\u{3f1}');
                    (if tall { cap } else { x }, if deep { DESCENT } else { 0.0 })
                }
                _ if matches!(class, Class::Bin | Class::Rel) => (AXIS + 0.26, 0.0),
                _ => (cap, 0.03),
            };
            up = up.max(above);
            down = down.max(below);
        }
        (up, down)
    }

    fn text(&self, text: &str, face: Face, class: Class, style: Style) -> Boxed {
        let scale = style.scale();
        let (up, down) = self.ink(text, class);
        Boxed { w: self.m.width(text, face) * scale, h: up * scale, d: down * scale, items: vec![Item::Text { x: 0.0, y: 0.0, text: text.to_string(), face, scale }] }
    }

    /// A function name, or a large operator, which in a display is drawn larger and centred on the axis.
    fn op(&self, text: &str, big: bool, style: Style) -> Boxed {
        if !big {
            return self.text(text, Face::Roman, Class::Op, style);
        }
        let scale = style.scale() * if style == Style::Display { BIG_SCALE } else { 1.0 };
        let (up, down) = big_ink(text);
        // The sign is shifted down so that the middle of its ink is on the axis, as TeX centres a large operator.
        let shift = (up - down) / 2.0 * scale - AXIS * style.scale();
        Boxed {
            w: self.m.width(text, Face::Roman) * scale,
            h: up * scale - shift,
            d: down * scale + shift,
            items: vec![Item::Text { x: 0.0, y: shift, text: text.to_string(), face: Face::Roman, scale }],
        }
    }

    fn scripts(&self, base: &Tex, sup: Option<&Tex>, sub: Option<&Tex>, style: Style) -> Boxed {
        if let (Style::Display, Tex::Op { text, big, limits: true }) = (style, base) {
            return self.limits(self.op(text, *big, style), sup, sub, style);
        }
        let boxed = self.lay(base, style);
        let side = if matches!(base, Tex::Op { big: true, limits: false, .. }) { 0.12 } else { 0.0 };
        self.side_scripts(boxed, matches!(base, Tex::Sym { .. }), side, sup, sub, style)
    }

    /// The limits of a large operator in a display: the top over it and the bottom under it, each centred on it (rule 13a).
    fn limits(&self, op: Boxed, sup: Option<&Tex>, sub: Option<&Tex>, style: Style) -> Boxed {
        let scale = style.scale();
        let small = style.script();
        let (up, down) = (sup.map(|tex| self.lay(tex, small)), sub.map(|tex| self.lay(tex, small)));
        let width = [Some(op.w), up.as_ref().map(|boxed| boxed.w), down.as_ref().map(|boxed| boxed.w)].into_iter().flatten().fold(0.0, f32::max);
        let (op_up, op_down, op_across) = (op.h, op.d, (width - op.w) / 2.0);
        let mut out = Boxed::default();
        out.place(op, op_across, 0.0);
        if let Some(up) = up {
            let kern = (BIG1 * scale).max(BIG3 * scale - up.d);
            let baseline = op_up + kern + up.d;
            let across = (width - up.w) / 2.0;
            out.place(up, across, -baseline);
            out.h += BIG5 * scale;
        }
        if let Some(down) = down {
            let kern = (BIG2 * scale).max(BIG4 * scale - down.h);
            let baseline = op_down + kern + down.h;
            let across = (width - down.w) / 2.0;
            out.place(down, across, baseline);
            out.d += BIG5 * scale;
        }
        out.w = width;
        out
    }

    /// A superscript and a subscript at the right of `base` (rule 18). A base that is one character is not looked at for its own height, a box is.
    /// `lean` is how far further right the top stands, for a sign that leans (the integral).
    fn side_scripts(&self, base: Boxed, is_char: bool, lean: f32, sup: Option<&Tex>, sub: Option<&Tex>, style: Style) -> Boxed {
        let scale = style.scale();
        let small = style.script();
        let small_scale = small.scale();
        let x = self.m.x_height() * scale;
        let theta = RULE * scale;
        let (sup, sub) = (sup.map(|tex| self.lay(tex, small)), sub.map(|tex| self.lay(tex, small)));
        let (mut up, mut down) = if is_char { (0.0, 0.0) } else { (base.h - SUP_DROP * small_scale, base.d + SUB_DROP * small_scale) };
        if let Some(top) = &sup {
            let least = if style == Style::Display { SUP1 } else { SUP2 } * scale;
            up = up.max(least).max(top.d + x / 4.0);
        }
        match (&sup, &sub) {
            (None, Some(bottom)) => down = down.max(SUB1 * scale).max(bottom.h - 0.8 * x),
            (Some(top), Some(bottom)) => {
                down = down.max(SUB2 * scale);
                let room = (up - top.d) - (bottom.h - down);
                if room < 4.0 * theta {
                    down += 4.0 * theta - room;
                    let more = 0.8 * x - (up - top.d);
                    if more > 0.0 {
                        up += more;
                        down -= more;
                    }
                }
            }
            _ => {}
        }
        let at = base.w;
        let mut out = base;
        if let Some(top) = sup {
            out.place(top, at + lean * scale, -up);
        }
        if let Some(bottom) = sub {
            out.place(bottom, at, down);
        }
        out.w += SCRIPT_SPACE * scale;
        out
    }

    fn frac(&self, num: &Tex, den: &Tex, bar: bool, size: Option<Style>, style: Style) -> Boxed {
        let style = match size {
            Some(forced) if !style.small() => forced,
            _ => style,
        };
        let scale = style.scale();
        let display = style == Style::Display;
        let (top, bottom) = (self.lay(num, style.part()), self.lay(den, style.part()));
        let (theta, axis) = (RULE * scale, AXIS * scale);
        let (mut up, mut down) = if display { (NUM1 * scale, DENOM1 * scale) } else if bar { (NUM2 * scale, DENOM2 * scale) } else { (NUM3 * scale, DENOM2 * scale) };
        if bar {
            // The top and the bottom stand clear of the bar by three rule widths in a display and by one in text.
            let clear = if display { 3.0 * theta } else { theta };
            let above = (up - top.d) - (axis + theta / 2.0);
            if above < clear {
                up += clear - above;
            }
            let below = (axis - theta / 2.0) - (bottom.h - down);
            if below < clear {
                down += clear - below;
            }
        } else {
            let clear = if display { 7.0 * theta } else { 3.0 * theta };
            let room = (up - top.d) - (bottom.h - down);
            if room < clear {
                let half = (clear - room) / 2.0;
                up += half;
                down += half;
            }
        }
        // The null delimiters of a fraction: a little room on each side.
        let pad = 0.05 * scale;
        let width = top.w.max(bottom.w);
        let mut out = Boxed::default();
        let (top_at, bottom_at) = (pad + (width - top.w) / 2.0, pad + (width - bottom.w) / 2.0);
        out.place(top, top_at, -up);
        out.place(bottom, bottom_at, down);
        if bar {
            out.items.push(Item::Rule { x: pad, y: -(axis + theta / 2.0), w: width, h: theta });
        }
        out.w = width + 2.0 * pad;
        out
    }

    fn root(&self, index: Option<&Tex>, body: &Tex, style: Style) -> Boxed {
        let scale = style.scale();
        let inside = self.lay(body, style);
        let theta = RULE * scale;
        let room = if style == Style::Display { self.m.x_height() * scale } else { theta };
        // The bar stands clear of what it covers by a rule width and a quarter of `room` (rule 11).
        let clearance = theta + room / 4.0;
        let top = inside.h + clearance + theta;
        let bottom = inside.d;
        let height = top + bottom;
        let sign = (0.5 * scale + 0.06 * height).min(0.85 * scale);
        let index = index.map(|tex| self.lay(tex, Style::ScriptScript));
        let start = index.as_ref().map_or(0.0, |boxed| (boxed.w - 0.3 * sign).max(0.0));
        let mut out = Boxed::default();
        // The sign: a short tail, a heavy stroke down to the foot and a long thin one up to the bar.
        let foot = bottom + 0.03 * scale;
        let span = foot + top;
        let at = |across: f32, down: f32| (start + across * sign, -top + down * span);
        out.items.push(Item::Line { points: vec![at(0.0, 0.58), at(0.14, 0.52)], width: 0.04 * scale });
        out.items.push(Item::Line { points: vec![at(0.14, 0.52), at(0.38, 1.0)], width: 0.085 * scale });
        out.items.push(Item::Line { points: vec![at(0.38, 1.0), (start + sign, -top + theta / 2.0)], width: 0.04 * scale });
        let body_at = start + sign + 0.03 * scale;
        out.items.push(Item::Rule { x: start + sign, y: -top, w: inside.w + 0.03 * scale + 0.06 * scale, h: theta });
        out.w = body_at + inside.w + 0.06 * scale;
        out.h = top;
        // The heavy stroke goes a little below what is covered, and the box holds it.
        out.d = foot;
        out.place(inside, body_at, 0.0);
        if let Some(index) = index {
            let raise = (0.55 * height - bottom).max(index.d);
            out.place(index, 0.0, -raise);
        }
        out
    }

    /// `inner` between delimiters that are as tall as it asks (rule 19: nine tenths of twice what it reaches from the axis, or five tenths of an em short of all of it).
    fn fence(&self, inner: Boxed, open: Option<Shape>, close: Option<Shape>, style: Style) -> Boxed {
        let scale = style.scale();
        let reach = (inner.h - AXIS * scale).max(inner.d + AXIS * scale);
        let want = (2.0 * reach * 0.901).max(2.0 * reach - 0.5 * scale);
        let mut out = Boxed::default();
        if let Some(shape) = open {
            out.push(self.delimiter(shape, true, want, style));
        }
        out.push(inner);
        if let Some(shape) = close {
            out.push(self.delimiter(shape, false, want, style));
        }
        out
    }

    fn delimiter(&self, shape: Shape, open: bool, want: f32, style: Style) -> Boxed {
        let scale = style.scale();
        if want <= NORMAL_DELIMITER * scale {
            return self.text(shape.glyph(open), Face::Roman, if open { Class::Open } else { Class::Close }, style);
        }
        let axis = AXIS * scale;
        let (top, bottom) = (-axis - want / 2.0, -axis + want / 2.0);
        let width = scale
            * match shape {
                Shape::Paren => 0.4,
                Shape::Bracket => 0.36,
                Shape::Brace => 0.46,
                Shape::Bar => 0.24,
                Shape::DoubleBar => 0.36,
                Shape::Angle => 0.42,
                Shape::Floor | Shape::Ceil => 0.36,
            };
        Boxed { w: width, h: -top, d: bottom, items: shape_lines(shape, open, width, top, bottom, 0.08 * scale) }
    }

    fn accent(&self, kind: Accent, body: &Tex, style: Style) -> Boxed {
        let scale = style.scale();
        let inside = self.lay(body, style);
        let theta = RULE * scale;
        let (w, top) = (inside.w, inside.h.max(self.m.x_height() * scale));
        // A mark may be wider than a narrow letter under it (a hat on an i), and the box takes it in so that nothing is drawn outside the box.
        let reach = match kind {
            Accent::Bar => (w * 0.4).max(0.2 * scale),
            _ => (w * 0.5).clamp(0.2 * scale, 0.6 * scale),
        };
        let wanted = match kind {
            Accent::Hat | Accent::Tilde | Accent::Vec | Accent::Bar => 2.0 * reach,
            Accent::DoubleDot => 0.27 * scale,
            _ => 0.0,
        };
        let width = w.max(wanted);
        let (middle, shift) = (width / 2.0, (width - w) / 2.0);
        let mut out = Boxed::default();
        let mut above = 0.0f32;
        match kind {
            Accent::Over => {
                out.items.push(Item::Rule { x: shift, y: -(inside.h + 4.0 * theta), w, h: theta });
                above = inside.h + 5.0 * theta;
            }
            Accent::Under => {
                out.items.push(Item::Rule { x: shift, y: inside.d + 3.0 * theta, w, h: theta });
                out.d = inside.d + 4.0 * theta;
            }
            Accent::Hat => {
                let rise = 0.13 * scale;
                let base = -(top + 0.06 * scale);
                out.items.push(Item::Line { points: vec![(middle - reach, base), (middle, base - rise), (middle + reach, base)], width: 0.05 * scale });
                above = -base + rise;
            }
            Accent::Tilde => {
                let base = -(top + 0.12 * scale);
                let points = (0..=12)
                    .map(|step| {
                        let along = step as f32 / 12.0;
                        (middle - reach + 2.0 * reach * along, base - 0.05 * scale * (along * std::f32::consts::TAU).sin())
                    })
                    .collect();
                out.items.push(Item::Line { points, width: 0.045 * scale });
                above = -base + 0.08 * scale;
            }
            Accent::Bar => {
                let base = -(top + 0.1 * scale);
                out.items.push(Item::Rule { x: middle - reach, y: base, w: 2.0 * reach, h: theta });
                above = -base + theta;
            }
            Accent::Dot | Accent::DoubleDot => {
                let base = -(top + 0.12 * scale);
                let radius = 0.045 * scale;
                if kind == Accent::Dot {
                    out.items.push(Item::Dot { x: middle, y: base, r: radius });
                } else {
                    out.items.push(Item::Dot { x: middle - 0.09 * scale, y: base, r: radius });
                    out.items.push(Item::Dot { x: middle + 0.09 * scale, y: base, r: radius });
                }
                above = -base + radius;
            }
            Accent::Vec => {
                let base = -(top + 0.1 * scale);
                let head = 0.09 * scale;
                out.items.push(Item::Line { points: vec![(middle - reach, base), (middle + reach, base)], width: 0.04 * scale });
                out.items.push(Item::Line { points: vec![(middle + reach - head, base - 0.07 * scale), (middle + reach, base), (middle + reach - head, base + 0.07 * scale)], width: 0.04 * scale });
                above = -base + 0.07 * scale;
            }
        }
        out.w = width;
        out.h = above;
        out.d = out.d.max(inside.d);
        out.place(inside, shift, 0.0);
        out
    }

    fn grid(&self, rows: &[Vec<Tex>], pattern: Pattern, open: Option<Shape>, close: Option<Shape>, style: Style) -> Boxed {
        let scale = style.scale();
        // The cells of a matrix are set as text and those of a chain of steps as displays (amsmath does the same), and not larger than the text round them.
        let cell_style = match (pattern, style.small()) {
            (_, true) => style,
            (Pattern::Pairs, false) => Style::Display,
            (_, false) => Style::Text,
        };
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let laid: Vec<Vec<Boxed>> = rows
            .iter()
            .map(|row| {
                (0..columns)
                    .map(|column| match row.get(column) {
                        // The second cell of a pair starts with an empty group, so that a sign at its start is spaced from what is before it.
                        Some(cell) if pattern == Pattern::Pairs && column % 2 == 1 => self.lay(&Tex::Row(vec![Tex::Row(Vec::new()), cell.clone()]), cell_style),
                        Some(cell) => self.lay(cell, cell_style),
                        None => Boxed::default(),
                    })
                    .collect()
            })
            .collect();
        let (strut_up, strut_down) = (0.7 * ROW_SKIP * scale, 0.3 * ROW_SKIP * scale);
        let row_up: Vec<f32> = laid.iter().map(|row| row.iter().map(|cell| cell.h).fold(strut_up, f32::max)).collect();
        let row_down: Vec<f32> = laid.iter().map(|row| row.iter().map(|cell| cell.d).fold(strut_down, f32::max)).collect();
        let column_width: Vec<f32> = (0..columns).map(|column| laid.iter().map(|row| row[column].w).fold(0.0, f32::max)).collect();
        // Between two columns: a quad, and nothing between the two halves of a pair.
        let between = |column: usize| if pattern == Pattern::Pairs && column % 2 == 0 { 0.0 } else { scale };
        let total: f32 = row_up.iter().zip(&row_down).map(|(up, down)| up + down).sum();
        let top = total / 2.0 + AXIS * scale;
        let mut out = Boxed::default();
        let mut y = -top;
        for (index, row) in laid.into_iter().enumerate() {
            let baseline = y + row_up[index];
            let mut x = 0.0;
            for (column, cell) in row.into_iter().enumerate() {
                let slack = column_width[column] - cell.w;
                let across = match (pattern, column % 2) {
                    (Pattern::Left, _) | (Pattern::Pairs, 1) => 0.0,
                    (Pattern::Pairs, _) => slack,
                    (Pattern::Centred, _) => slack / 2.0,
                };
                out.place(cell, x + across, baseline);
                x += column_width[column] + if column + 1 < columns { between(column) } else { 0.0 };
            }
            y += row_up[index] + row_down[index];
        }
        out.w = out.w.max(x_end(&column_width, &between));
        out.h = out.h.max(top);
        out.d = out.d.max(total - top);
        self.fence(out, open, close, style)
    }
}

/// The width of a grid: its columns and what lies between them.
fn x_end(widths: &[f32], between: &dyn Fn(usize) -> f32) -> f32 {
    widths.iter().enumerate().map(|(column, width)| width + if column + 1 < widths.len() { between(column) } else { 0.0 }).sum()
}

/// How far the ink of a large operator goes above its baseline and below it at size 1: the sums and products are about as tall as they are wide, the
/// integrals are taller and lean.
fn big_ink(text: &str) -> (f32, f32) {
    match text.chars().next() {
        Some('\u{222b}'..='\u{222e}') => (0.85, 0.3),
        _ => (0.78, 0.2),
    }
}

/// The strokes of a delimiter drawn at a height: a polyline for each, in a box `width` wide that has its top at `top` and its foot at `bottom` (y downwards from
/// the baseline).
fn shape_lines(shape: Shape, open: bool, width: f32, top: f32, bottom: f32, stroke: f32) -> Vec<Item> {
    let (height, middle) = (bottom - top, (top + bottom) / 2.0);
    // The points are laid out for a left delimiter, as fractions of the width across, and a right one is its mirror.
    let across = |part: f32| if open { part * width } else { (1.0 - part) * width };
    let line = |points: Vec<(f32, f32)>| Item::Line { points, width: stroke };
    // A curve from `from` to `to` that is bent towards `bend`, as a polyline.
    let curve = |from: (f32, f32), bend: (f32, f32), to: (f32, f32)| -> Vec<(f32, f32)> {
        (0..=14)
            .map(|step| {
                let t = step as f32 / 14.0;
                let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * (1.0 - t) * t, t * t);
                (a * from.0 + b * bend.0 + c * to.0, a * from.1 + b * bend.1 + c * to.1)
            })
            .collect()
    };
    match shape {
        Shape::Paren => {
            let (edge, tip) = (0.76, 0.12);
            vec![line(curve((across(edge), top), (across(2.0 * tip - edge), middle), (across(edge), bottom)))]
        }
        Shape::Bracket => vec![line(vec![(across(0.74), top), (across(0.26), top), (across(0.26), bottom), (across(0.74), bottom)])],
        Shape::Brace => {
            let (edge, stem, tip) = (across(0.84), across(0.5), across(0.14));
            let mut points = curve((edge, top), (stem, top), (stem, top + 0.16 * height));
            points.push((stem, middle - 0.1 * height));
            points.extend(curve((stem, middle - 0.1 * height), (stem, middle), (tip, middle)));
            points.extend(curve((tip, middle), (stem, middle), (stem, middle + 0.1 * height)));
            points.push((stem, bottom - 0.16 * height));
            points.extend(curve((stem, bottom - 0.16 * height), (stem, bottom), (edge, bottom)));
            vec![line(points)]
        }
        Shape::Bar => vec![line(vec![(width / 2.0, top), (width / 2.0, bottom)])],
        Shape::DoubleBar => vec![line(vec![(0.34 * width, top), (0.34 * width, bottom)]), line(vec![(0.66 * width, top), (0.66 * width, bottom)])],
        Shape::Angle => vec![line(vec![(across(0.78), top), (across(0.2), middle), (across(0.78), bottom)])],
        Shape::Floor => vec![line(vec![(across(0.3), top), (across(0.3), bottom), (across(0.78), bottom)])],
        Shape::Ceil => vec![line(vec![(across(0.3), bottom), (across(0.3), top), (across(0.78), top)])],
    }
}

// ---- a table of widths, for the tests and for the guess at a width before there is a window -------------------------------

/// Widths from a table, the same everywhere: a letter is about half an em, a digit half, a symbol a little more. Where there is no window to ask (a test,
/// and the guess whether an inline formula is short enough to stand in a line) this is the `Measure`.
pub(super) struct Table;

impl Measure for Table {
    fn width(&self, text: &str, face: Face) -> f32 {
        let bold = if face == Face::Bold { 1.07 } else { 1.0 };
        text.chars()
            .map(|c| match c {
                'i' | 'j' | 'l' | 'I' | '.' | ',' | ';' | ':' | '!' | '|' | '\'' => 0.28,
                'm' | 'w' | 'M' | 'W' => 0.8,
                ' ' => 0.28,
                'A'..='Z' => 0.66,
                'a'..='z' => 0.5,
                '0'..='9' => 0.5,
                '+' | '=' | '<' | '>' | '\u{2212}' | '\u{d7}' | '\u{b1}' => 0.6,
                c if c.is_ascii() => 0.4,
                _ => 0.65,
            })
            .sum::<f32>()
            * bold
    }

    fn x_height(&self) -> f32 {
        0.46
    }

    fn cap_height(&self) -> f32 {
        0.7
    }
}

/// About how wide `source` is when it is set as text, in ems, or `None` where it is not understood: the guess that decides whether an inline formula is short
/// enough to stand in a line of words (`MOST_INLINE`) before there is a window to measure in.
pub(super) fn inline_width(source: &str) -> Option<f32> {
    typeset(source, false, &Table).ok().map(|laid| laid.width)
}
