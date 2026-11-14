//! The names of TeX that a formula in the Thread may use, in one table: each is the text it is drawn as and the kind of thing it is, which says
//! how it is spaced and where its scripts go. A name that is not here is not understood, and a formula that has it is shown as its source
//! (`math_layout`), so a name is added only together with what it looks like, never as a guess.

use std::collections::HashMap;
use std::sync::OnceLock;

/// What a symbol is in a formula: its class for the spaces around it (`Ord`, `Bin`, `Rel` ...), and for the few that are drawn differently, how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// An ordinary symbol, upright: `\infty`, `\partial`, a capital Greek letter.
    Ord,
    /// A lower-case Greek letter: an ordinary symbol set in the italic, as a letter is.
    Greek,
    /// An operator between two things: `\times`, `\cup`, `\pm`.
    Bin,
    /// A relation: `\le`, `\in`, `\to`.
    Rel,
    /// What opens a group: `\langle`.
    Open,
    /// What closes a group: `\rangle`.
    Close,
    /// A row of dots, which has a thin space on each side.
    Inner,
    /// A large operator that is drawn bigger in a display and has its limits above and below there: `\sum`, `\prod`, `\bigcup`.
    Big,
    /// A large operator that is drawn bigger in a display and keeps its scripts at its side: `\int`.
    BigSide,
    /// A function name, set upright, with its scripts at its side: `\sin`.
    Named,
    /// A function name that has its limits under it in a display: `\lim`, `\max`.
    NamedLimits,
}

/// One name: what follows the backslash, the text it is drawn as and its kind.
pub(super) struct Entry {
    pub name: &'static str,
    pub text: &'static str,
    pub kind: Kind,
}

const fn e(name: &'static str, text: &'static str, kind: Kind) -> Entry {
    Entry { name, text, kind }
}

/// Every name of the subset. A test keeps the names apart.
pub(super) const TABLE: &[Entry] = &[
    // Lower-case Greek, italic.
    e("alpha", "\u{3b1}", Kind::Greek),
    e("beta", "\u{3b2}", Kind::Greek),
    e("gamma", "\u{3b3}", Kind::Greek),
    e("delta", "\u{3b4}", Kind::Greek),
    e("epsilon", "\u{3f5}", Kind::Greek),
    e("varepsilon", "\u{3b5}", Kind::Greek),
    e("zeta", "\u{3b6}", Kind::Greek),
    e("eta", "\u{3b7}", Kind::Greek),
    e("theta", "\u{3b8}", Kind::Greek),
    e("vartheta", "\u{3d1}", Kind::Greek),
    e("iota", "\u{3b9}", Kind::Greek),
    e("kappa", "\u{3ba}", Kind::Greek),
    e("lambda", "\u{3bb}", Kind::Greek),
    e("mu", "\u{3bc}", Kind::Greek),
    e("nu", "\u{3bd}", Kind::Greek),
    e("xi", "\u{3be}", Kind::Greek),
    e("pi", "\u{3c0}", Kind::Greek),
    e("varpi", "\u{3d6}", Kind::Greek),
    e("rho", "\u{3c1}", Kind::Greek),
    e("varrho", "\u{3f1}", Kind::Greek),
    e("sigma", "\u{3c3}", Kind::Greek),
    e("varsigma", "\u{3c2}", Kind::Greek),
    e("tau", "\u{3c4}", Kind::Greek),
    e("upsilon", "\u{3c5}", Kind::Greek),
    e("phi", "\u{3d5}", Kind::Greek),
    e("varphi", "\u{3c6}", Kind::Greek),
    e("chi", "\u{3c7}", Kind::Greek),
    e("psi", "\u{3c8}", Kind::Greek),
    e("omega", "\u{3c9}", Kind::Greek),
    // Capital Greek, upright.
    e("Gamma", "\u{393}", Kind::Ord),
    e("Delta", "\u{394}", Kind::Ord),
    e("Theta", "\u{398}", Kind::Ord),
    e("Lambda", "\u{39b}", Kind::Ord),
    e("Xi", "\u{39e}", Kind::Ord),
    e("Pi", "\u{3a0}", Kind::Ord),
    e("Sigma", "\u{3a3}", Kind::Ord),
    e("Upsilon", "\u{3a5}", Kind::Ord),
    e("Phi", "\u{3a6}", Kind::Ord),
    e("Psi", "\u{3a8}", Kind::Ord),
    e("Omega", "\u{3a9}", Kind::Ord),
    // Large operators.
    e("sum", "\u{2211}", Kind::Big),
    e("prod", "\u{220f}", Kind::Big),
    e("coprod", "\u{2210}", Kind::Big),
    e("bigcup", "\u{22c3}", Kind::Big),
    e("bigcap", "\u{22c2}", Kind::Big),
    e("bigvee", "\u{22c1}", Kind::Big),
    e("bigwedge", "\u{22c0}", Kind::Big),
    e("bigoplus", "\u{2a01}", Kind::Big),
    e("bigotimes", "\u{2a02}", Kind::Big),
    e("int", "\u{222b}", Kind::BigSide),
    e("iint", "\u{222c}", Kind::BigSide),
    e("iiint", "\u{222d}", Kind::BigSide),
    e("oint", "\u{222e}", Kind::BigSide),
    // Function names, which are words and so are upright.
    e("sin", "sin", Kind::Named),
    e("cos", "cos", Kind::Named),
    e("tan", "tan", Kind::Named),
    e("cot", "cot", Kind::Named),
    e("sec", "sec", Kind::Named),
    e("csc", "csc", Kind::Named),
    e("arcsin", "arcsin", Kind::Named),
    e("arccos", "arccos", Kind::Named),
    e("arctan", "arctan", Kind::Named),
    e("sinh", "sinh", Kind::Named),
    e("cosh", "cosh", Kind::Named),
    e("tanh", "tanh", Kind::Named),
    e("coth", "coth", Kind::Named),
    e("log", "log", Kind::Named),
    e("ln", "ln", Kind::Named),
    e("lg", "lg", Kind::Named),
    e("exp", "exp", Kind::Named),
    e("deg", "deg", Kind::Named),
    e("dim", "dim", Kind::Named),
    e("ker", "ker", Kind::Named),
    e("arg", "arg", Kind::Named),
    e("hom", "hom", Kind::Named),
    e("lim", "lim", Kind::NamedLimits),
    e("limsup", "lim sup", Kind::NamedLimits),
    e("liminf", "lim inf", Kind::NamedLimits),
    e("max", "max", Kind::NamedLimits),
    e("min", "min", Kind::NamedLimits),
    e("sup", "sup", Kind::NamedLimits),
    e("inf", "inf", Kind::NamedLimits),
    e("det", "det", Kind::NamedLimits),
    e("gcd", "gcd", Kind::NamedLimits),
    e("Pr", "Pr", Kind::NamedLimits),
    // Relations.
    e("le", "\u{2264}", Kind::Rel),
    e("leq", "\u{2264}", Kind::Rel),
    e("ge", "\u{2265}", Kind::Rel),
    e("geq", "\u{2265}", Kind::Rel),
    e("ne", "\u{2260}", Kind::Rel),
    e("neq", "\u{2260}", Kind::Rel),
    e("approx", "\u{2248}", Kind::Rel),
    e("equiv", "\u{2261}", Kind::Rel),
    e("sim", "\u{223c}", Kind::Rel),
    e("simeq", "\u{2243}", Kind::Rel),
    e("cong", "\u{2245}", Kind::Rel),
    e("propto", "\u{221d}", Kind::Rel),
    e("in", "\u{2208}", Kind::Rel),
    e("notin", "\u{2209}", Kind::Rel),
    e("ni", "\u{220b}", Kind::Rel),
    e("subset", "\u{2282}", Kind::Rel),
    e("supset", "\u{2283}", Kind::Rel),
    e("subseteq", "\u{2286}", Kind::Rel),
    e("supseteq", "\u{2287}", Kind::Rel),
    e("ll", "\u{226a}", Kind::Rel),
    e("gg", "\u{226b}", Kind::Rel),
    e("to", "\u{2192}", Kind::Rel),
    e("rightarrow", "\u{2192}", Kind::Rel),
    e("leftarrow", "\u{2190}", Kind::Rel),
    e("leftrightarrow", "\u{2194}", Kind::Rel),
    e("Rightarrow", "\u{21d2}", Kind::Rel),
    e("Leftarrow", "\u{21d0}", Kind::Rel),
    e("Leftrightarrow", "\u{21d4}", Kind::Rel),
    e("longrightarrow", "\u{27f6}", Kind::Rel),
    e("longleftarrow", "\u{27f5}", Kind::Rel),
    e("mapsto", "\u{21a6}", Kind::Rel),
    e("implies", "\u{27f9}", Kind::Rel),
    e("iff", "\u{27fa}", Kind::Rel),
    e("uparrow", "\u{2191}", Kind::Rel),
    e("downarrow", "\u{2193}", Kind::Rel),
    e("mid", "\u{2223}", Kind::Rel),
    e("parallel", "\u{2225}", Kind::Rel),
    e("perp", "\u{22a5}", Kind::Rel),
    e("vdash", "\u{22a2}", Kind::Rel),
    e("models", "\u{22a8}", Kind::Rel),
    // Operators between two things.
    e("pm", "\u{b1}", Kind::Bin),
    e("therefore", "\u{2234}", Kind::Rel),
    e("because", "\u{2235}", Kind::Rel),
    e("mp", "\u{2213}", Kind::Bin),
    e("times", "\u{d7}", Kind::Bin),
    e("div", "\u{f7}", Kind::Bin),
    e("cdot", "\u{22c5}", Kind::Bin),
    e("ast", "\u{2217}", Kind::Bin),
    e("star", "\u{22c6}", Kind::Bin),
    e("circ", "\u{2218}", Kind::Bin),
    e("bullet", "\u{2219}", Kind::Bin),
    e("cup", "\u{222a}", Kind::Bin),
    e("cap", "\u{2229}", Kind::Bin),
    e("vee", "\u{2228}", Kind::Bin),
    e("lor", "\u{2228}", Kind::Bin),
    e("wedge", "\u{2227}", Kind::Bin),
    e("land", "\u{2227}", Kind::Bin),
    e("oplus", "\u{2295}", Kind::Bin),
    e("ominus", "\u{2296}", Kind::Bin),
    e("otimes", "\u{2297}", Kind::Bin),
    e("odot", "\u{2299}", Kind::Bin),
    e("setminus", "\u{2216}", Kind::Bin),
    // Ordinary symbols.
    e("infty", "\u{221e}", Kind::Ord),
    e("partial", "\u{2202}", Kind::Ord),
    e("nabla", "\u{2207}", Kind::Ord),
    e("forall", "\u{2200}", Kind::Ord),
    e("exists", "\u{2203}", Kind::Ord),
    e("nexists", "\u{2204}", Kind::Ord),
    e("emptyset", "\u{2205}", Kind::Ord),
    e("varnothing", "\u{2205}", Kind::Ord),
    e("neg", "\u{ac}", Kind::Ord),
    e("lnot", "\u{ac}", Kind::Ord),
    e("aleph", "\u{2135}", Kind::Ord),
    e("hbar", "\u{210f}", Kind::Ord),
    e("ell", "\u{2113}", Kind::Ord),
    e("Re", "\u{211c}", Kind::Ord),
    e("Im", "\u{2111}", Kind::Ord),
    e("wp", "\u{2118}", Kind::Ord),
    e("angle", "\u{2220}", Kind::Ord),
    e("top", "\u{22a4}", Kind::Ord),
    e("bot", "\u{22a5}", Kind::Ord),
    e("prime", "\u{2032}", Kind::Ord),
    e("triangle", "\u{25b3}", Kind::Ord),
    e("dagger", "\u{2020}", Kind::Ord),
    e("vdots", "\u{22ee}", Kind::Ord),
    e("ddots", "\u{22f1}", Kind::Ord),
    e("ldots", "\u{2026}", Kind::Inner),
    e("dots", "\u{2026}", Kind::Inner),
    e("cdots", "\u{22ef}", Kind::Inner),
    // What opens and closes a group.
    e("langle", "\u{27e8}", Kind::Open),
    e("rangle", "\u{27e9}", Kind::Close),
    e("lfloor", "\u{230a}", Kind::Open),
    e("rfloor", "\u{230b}", Kind::Close),
    e("lceil", "\u{2308}", Kind::Open),
    e("rceil", "\u{2309}", Kind::Close),
    e("lvert", "|", Kind::Open),
    e("rvert", "|", Kind::Close),
    e("lVert", "\u{2016}", Kind::Open),
    e("rVert", "\u{2016}", Kind::Close),
];

/// The entry for a name, if the subset has it.
pub(super) fn lookup(name: &str) -> Option<&'static Entry> {
    static BY_NAME: OnceLock<HashMap<&'static str, &'static Entry>> = OnceLock::new();
    BY_NAME.get_or_init(|| TABLE.iter().map(|entry| (entry.name, entry)).collect()).get(name).copied()
}

/// The entry that draws as `text`, for a character that was typed as it is (`\u{2264}` for `\le`) and so takes the spaces of its kind. The first of the
/// names that share a text wins.
pub(super) fn by_text(text: char) -> Option<&'static Entry> {
    static BY_TEXT: OnceLock<HashMap<char, &'static Entry>> = OnceLock::new();
    BY_TEXT
        .get_or_init(|| {
            let mut map = HashMap::new();
            for entry in TABLE {
                let mut chars = entry.text.chars();
                if let (Some(only), None) = (chars.next(), chars.next()) {
                    map.entry(only).or_insert(entry);
                }
            }
            map
        })
        .get(&text)
        .copied()
}

/// A delimiter that grows to the height of what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Paren,
    Bracket,
    Brace,
    Bar,
    DoubleBar,
    Angle,
    Floor,
    Ceil,
}

impl Shape {
    /// The character that stands for it where it is not stretched, on the left (`open`) or on the right.
    pub(super) fn glyph(self, open: bool) -> &'static str {
        match (self, open) {
            (Shape::Paren, true) => "(",
            (Shape::Paren, false) => ")",
            (Shape::Bracket, true) => "[",
            (Shape::Bracket, false) => "]",
            (Shape::Brace, true) => "{",
            (Shape::Brace, false) => "}",
            (Shape::Bar, _) => "|",
            (Shape::DoubleBar, _) => "\u{2016}",
            (Shape::Angle, true) => "\u{27e8}",
            (Shape::Angle, false) => "\u{27e9}",
            (Shape::Floor, true) => "\u{230a}",
            (Shape::Floor, false) => "\u{230b}",
            (Shape::Ceil, true) => "\u{2308}",
            (Shape::Ceil, false) => "\u{2309}",
        }
    }
}

/// A delimiter after `\left` or `\right`, from the character or the name of the command that follows it (`\|` is `"\\|"`). `Some(None)` is the dot, which
/// is no delimiter on that side; `None` is one that the subset does not have, or one that faces the wrong way (`\left)` is not what a person means).
pub(super) fn delimiter(name: &str, open: bool) -> Option<Option<Shape>> {
    // The shape, and which side it faces: `Some(true)` is a left one, `Some(false)` a right one, `None` serves both.
    let (shape, faces) = match name {
        "." => return Some(None),
        "(" => (Shape::Paren, Some(true)),
        ")" => (Shape::Paren, Some(false)),
        "[" => (Shape::Bracket, Some(true)),
        "]" => (Shape::Bracket, Some(false)),
        "{" => (Shape::Brace, Some(true)),
        "}" => (Shape::Brace, Some(false)),
        "|" | "vert" => (Shape::Bar, None),
        "lvert" => (Shape::Bar, Some(true)),
        "rvert" => (Shape::Bar, Some(false)),
        "\\|" | "Vert" => (Shape::DoubleBar, None),
        "lVert" => (Shape::DoubleBar, Some(true)),
        "rVert" => (Shape::DoubleBar, Some(false)),
        "langle" => (Shape::Angle, Some(true)),
        "rangle" => (Shape::Angle, Some(false)),
        "lfloor" => (Shape::Floor, Some(true)),
        "rfloor" => (Shape::Floor, Some(false)),
        "lceil" => (Shape::Ceil, Some(true)),
        "rceil" => (Shape::Ceil, Some(false)),
        _ => return None,
    };
    match faces {
        Some(side) if side != open => None,
        _ => Some(Some(shape)),
    }
}

/// A letter of the double-struck alphabet (`\mathbb`), or a digit: the one character of Unicode that has it.
pub(super) fn double_struck(letter: char) -> Option<char> {
    let exception = match letter {
        'C' => Some('\u{2102}'),
        'H' => Some('\u{210d}'),
        'N' => Some('\u{2115}'),
        'P' => Some('\u{2119}'),
        'Q' => Some('\u{211a}'),
        'R' => Some('\u{211d}'),
        'Z' => Some('\u{2124}'),
        _ => None,
    };
    exception.or_else(|| match letter {
        'A'..='Z' => char::from_u32(0x1d538 + (letter as u32 - 'A' as u32)),
        'a'..='z' => char::from_u32(0x1d552 + (letter as u32 - 'a' as u32)),
        '0'..='9' => char::from_u32(0x1d7d8 + (letter as u32 - '0' as u32)),
        _ => None,
    })
}

/// A capital letter of the script alphabet (`\mathcal`).
pub(super) fn script(letter: char) -> Option<char> {
    let exception = match letter {
        'B' => Some('\u{212c}'),
        'E' => Some('\u{2130}'),
        'F' => Some('\u{2131}'),
        'H' => Some('\u{210b}'),
        'I' => Some('\u{2110}'),
        'L' => Some('\u{2112}'),
        'M' => Some('\u{2133}'),
        'R' => Some('\u{211b}'),
        _ => None,
    };
    exception.or_else(|| match letter {
        'A'..='Z' => char::from_u32(0x1d49c + (letter as u32 - 'A' as u32)),
        _ => None,
    })
}
