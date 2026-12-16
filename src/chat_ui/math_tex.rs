//! A formula as a person writes it: a subset of TeX read into a tree. Nothing here knows of a window or of a font; `math_layout` lays the tree out as
//! boxes and `math_draw` draws them.
//!
//! The subset is what a model writes in an answer: letters, digits and the symbols of `math_symbols`, scripts (`^` and `_`, nested), fractions, roots,
//! `\text` and the fonts (`\mathrm`, `\mathbf`, `\mathbb`, `\mathcal`), `\left` ... `\right`, `\overline`, `\hat`, `\vec` and their likes, the styles
//! (`\displaystyle` and its likes), `\limits`, `\boxed`, `\pmod`, and the grids (`pmatrix`, `bmatrix`, `cases`, `aligned` ...). A formula is typeset only
//! when all of it is understood: anything else (a name that is not in the table, a brace that is not closed, an option of TeX that is not read such as `\\[2pt]`,
//! more than `MOST_CHARS` characters, a nesting deeper than `MOST_DEPTH`) is `Refused`, and the one who asked shows the source as it always did. A guess at
//! part of a formula would be a wrong formula that looks right.

use super::math_symbols::{self as symbols, Entry, Kind, Shape};
use std::fmt;

/// The most characters of source that are read: a longer text is not a formula that a person wrote in a line.
pub(super) const MOST_CHARS: usize = 4_000;
/// How deep things may be put in things (a group in a script in a fraction ...). Reading is by recursion, so this also bounds the stack it takes.
pub(super) const MOST_DEPTH: usize = 8;
/// How big a grid may be: its rows, the cells of one row, and all of its cells.
pub(super) const MOST_ROWS: usize = 24;
pub(super) const MOST_COLUMNS: usize = 12;
pub(super) const MOST_CELLS: usize = 120;

// ---- why not -------------------------------------------------------------------------------------------------------------

/// Why a formula is not typeset. The window does not say: it shows the source whatever the reason is. The reasons are for the tests, which pin each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Refused {
    /// Nothing in it.
    Empty,
    /// More than `MOST_CHARS` characters.
    TooLong,
    /// Nested past `MOST_DEPTH`.
    TooDeep,
    /// A brace, a bracket, a `\left` or a `\begin` without its other half, or the other half alone.
    Unbalanced,
    /// A command that wants something after it and has nothing.
    Missing,
    /// Two superscripts or two subscripts on one thing, which TeX refuses too.
    Double,
    /// A grid with more rows, columns or cells than a line of words has room for.
    Grid,
    /// A command, an environment or a character that the subset does not have.
    Unknown(String),
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Empty => write!(out, "nothing to set"),
            Refused::TooLong => write!(out, "more than {MOST_CHARS} characters"),
            Refused::TooDeep => write!(out, "nested more than {MOST_DEPTH} deep"),
            Refused::Unbalanced => write!(out, "a group that is not closed"),
            Refused::Missing => write!(out, "a command with nothing after it"),
            Refused::Double => write!(out, "two scripts of one kind on one thing"),
            Refused::Grid => write!(out, "a grid that is too big"),
            Refused::Unknown(what) => write!(out, "{what} is not understood"),
        }
    }
}

// ---- the tree ------------------------------------------------------------------------------------------------------------

/// The face a piece of text is set in. Letters are italic as a mathematician writes a variable, digits and the names of functions are upright.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Face {
    Italic,
    Roman,
    Bold,
}

/// What a thing is for the spaces around it (TeXbook, chapter 18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

/// The size a part of a formula is set at: a display is the formula on a line of its own, text is what stands in a line of words, and each script is smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl Style {
    /// The size of this style as a fraction of the size of the text round it.
    pub(super) fn scale(self) -> f32 {
        match self {
            Style::Display | Style::Text => 1.0,
            Style::Script => 0.7,
            Style::ScriptScript => 0.5,
        }
    }

    pub(super) fn script(self) -> Style {
        match self {
            Style::Display | Style::Text => Style::Script,
            Style::Script | Style::ScriptScript => Style::ScriptScript,
        }
    }

    /// The style of the top and the bottom of a fraction.
    pub(super) fn part(self) -> Style {
        match self {
            Style::Display => Style::Text,
            Style::Text => Style::Script,
            Style::Script | Style::ScriptScript => Style::ScriptScript,
        }
    }

    pub(super) fn small(self) -> bool {
        matches!(self, Style::Script | Style::ScriptScript)
    }
}

/// A mark over or under a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Accent {
    Over,
    Under,
    Hat,
    Tilde,
    Bar,
    Dot,
    DoubleDot,
    Vec,
}

/// How the cells of a grid sit in their columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pattern {
    /// Every column is centred: the matrices.
    Centred,
    /// Every column starts at its left edge: `cases`.
    Left,
    /// The columns go in pairs, the first of a pair against its right edge and the second against its left, so that the signs of a chain of steps stand
    /// one under the other: `aligned`.
    Pairs,
}

/// A formula as it is read.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tex {
    /// A piece of text in a face: a letter, a run of digits, a symbol, the words of `\text`.
    Sym { text: String, face: Face, class: Class },
    /// A large operator or the name of a function. `big` ones are drawn larger in a display; `limits` ones keep their scripts above and below there.
    Op { text: String, big: bool, limits: bool },
    /// Things one after the other. A group in braces is one too.
    Row(Vec<Tex>),
    Scripts { base: Box<Tex>, sup: Option<Box<Tex>>, sub: Option<Box<Tex>> },
    /// A fraction; `bar` is false for the binomial. `size` is the style that `\dfrac` and `\tfrac` ask for.
    Frac { num: Box<Tex>, den: Box<Tex>, bar: bool, size: Option<Style> },
    Root { index: Option<Box<Tex>>, body: Box<Tex> },
    /// What `\left` and `\right` hold, with a delimiter on each side or none.
    Fenced { open: Option<Shape>, close: Option<Shape>, body: Box<Tex> },
    Accent { kind: Accent, body: Box<Tex> },
    Grid { rows: Vec<Vec<Tex>>, pattern: Pattern, open: Option<Shape>, close: Option<Shape> },
    /// A space, in ems.
    Space(f32),
    /// What `\displaystyle`, `\textstyle`, `\scriptstyle` and `\scriptscriptstyle` ask for: the rest of the row is set in that style.
    Styled { style: Style, body: Box<Tex> },
    /// A large operator whose scripts `\limits` put above and below it, whatever the style is.
    Limits { op: Box<Tex>, sup: Option<Box<Tex>>, sub: Option<Box<Tex>> },
    /// `\boxed`: the thing in a frame.
    Framed(Box<Tex>),
}

impl Tex {
    /// What the thing is for the spaces round it.
    pub(super) fn class(&self) -> Class {
        match self {
            Tex::Sym { class, .. } => *class,
            Tex::Op { .. } => Class::Op,
            Tex::Scripts { base, .. } => base.class(),
            Tex::Limits { .. } => Class::Op,
            Tex::Frac { .. } | Tex::Fenced { .. } => Class::Inner,
            Tex::Grid { open, close, .. } if open.is_some() || close.is_some() => Class::Inner,
            Tex::Row(_) | Tex::Root { .. } | Tex::Accent { .. } | Tex::Grid { .. } | Tex::Space(_) | Tex::Styled { .. } | Tex::Framed(_) => Class::Ord,
        }
    }

    fn is_blank(&self) -> bool {
        match self {
            Tex::Row(items) => items.iter().all(Tex::is_blank),
            Tex::Styled { body, .. } => body.is_blank(),
            Tex::Space(_) => true,
            _ => false,
        }
    }
}

fn sym(text: impl Into<String>, face: Face, class: Class) -> Tex {
    Tex::Sym { text: text.into(), face, class }
}

/// The style that a command of TeX asks for, where it is one of the four.
fn style_of(name: &str) -> Option<Style> {
    match name {
        "displaystyle" => Some(Style::Display),
        "textstyle" => Some(Style::Text),
        "scriptstyle" => Some(Style::Script),
        "scriptscriptstyle" => Some(Style::ScriptScript),
        _ => None,
    }
}

// ---- reading -------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Char(char),
    Cmd(String),
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    Space,
}

/// The source as tokens. Spaces are kept (a run of them is one), because `\text` needs them; everything else reads past them.
fn tokens(source: &str) -> Result<Vec<Tok>, Refused> {
    let mut out = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if !matches!(out.last(), Some(Tok::Space)) {
                    out.push(Tok::Space);
                }
            }
            '\\' => {
                let Some(&next) = chars.peek() else { return Err(Refused::Missing) };
                if next.is_ascii_alphabetic() {
                    let mut name = String::new();
                    while let Some(&letter) = chars.peek().filter(|letter| letter.is_ascii_alphabetic()) {
                        name.push(letter);
                        chars.next();
                    }
                    out.push(Tok::Cmd(name));
                } else {
                    chars.next();
                    out.push(Tok::Cmd(next.to_string()));
                }
            }
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '^' => out.push(Tok::Sup),
            '_' => out.push(Tok::Sub),
            '&' => out.push(Tok::Amp),
            // A comment, a dollar, a tie, a macro parameter: TeX gives each a meaning that this subset does not.
            '%' | '$' | '#' | '~' | '`' | '"' | '@' => return Err(Refused::Unknown(c.to_string())),
            c if c.is_control() => return Err(Refused::Unknown("a control character".to_string())),
            c => out.push(Tok::Char(c)),
        }
    }
    Ok(out)
}

/// What ends a row of things that is being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// The end of the text.
    End,
    /// A `}`.
    Brace,
    /// A `]`, which ends the index of a root.
    Bracket,
    /// A `\right`.
    Right,
    /// The end of a cell of a grid: `&`, `\\` or `\end`.
    Cell,
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
    depth: usize,
    /// The face that `\mathrm`, `\mathbf` and their likes ask for, while the group after them is read.
    font: Option<Face>,
}

/// Reads a formula. `Err` says why it is not typeset.
pub(super) fn parse(source: &str) -> Result<Tex, Refused> {
    // Four bytes is the most a character takes, so a text longer than that cannot be short enough: no need to count its characters.
    if source.len() > MOST_CHARS * 4 || source.chars().count() > MOST_CHARS {
        return Err(Refused::TooLong);
    }
    let mut parser = Parser { toks: tokens(source)?, at: 0, depth: 0, font: None };
    let row = parser.row(Stop::End)?;
    if row.is_blank() {
        return Err(Refused::Empty);
    }
    Ok(row)
}

/// Whether the whole of `source` is understood.
pub(super) fn understood(source: &str) -> bool {
    parse(source).is_ok()
}

impl Parser {
    fn skip_space(&mut self) {
        while matches!(self.toks.get(self.at), Some(Tok::Space)) {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<&Tok> {
        self.skip_space();
        self.toks.get(self.at)
    }

    fn next(&mut self) -> Option<Tok> {
        self.skip_space();
        let tok = self.toks.get(self.at).cloned();
        if tok.is_some() {
            self.at += 1;
        }
        tok
    }

    fn enter(&mut self) -> Result<(), Refused> {
        self.depth += 1;
        if self.depth > MOST_DEPTH {
            return Err(Refused::TooDeep);
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn close(&mut self) -> Result<(), Refused> {
        match self.next() {
            Some(Tok::Close) => Ok(()),
            _ => Err(Refused::Unbalanced),
        }
    }

    /// An option that TeX reads after `command` and this subset has no use for: `\\[2pt]`, `\\*`, `\begin{aligned}[t]`, `\cfrac[l]{a}{b}`. `marks` are what opens one.
    /// Taken for the text of the next cell or argument it would put a `[2pt]` into the formula, so the formula is refused at it instead.
    fn refuse_option(&mut self, command: &str, marks: &[char]) -> Result<(), Refused> {
        match self.peek() {
            Some(Tok::Char(mark)) if marks.contains(mark) => Err(Refused::Unknown(format!("{command}{mark}"))),
            _ => Ok(()),
        }
    }

    /// Things one after the other, up to what `stop` says ends them (which is left to the caller).
    fn row(&mut self, stop: Stop) -> Result<Tex, Refused> {
        let mut items = Vec::new();
        loop {
            let Some(tok) = self.peek().cloned() else {
                return if stop == Stop::End { Ok(Tex::Row(items)) } else { Err(Refused::Unbalanced) };
            };
            match (&tok, stop) {
                (Tok::Close, Stop::Brace) => break,
                (Tok::Close, _) => return Err(Refused::Unbalanced),
                (Tok::Char(']'), Stop::Bracket) => break,
                (Tok::Cmd(name), Stop::Right) if name == "right" => break,
                (Tok::Cmd(name), _) if name == "right" => return Err(Refused::Unbalanced),
                (Tok::Amp, Stop::Cell) => break,
                (Tok::Cmd(name), Stop::Cell) if name == "\\" || name == "end" => break,
                (Tok::Amp, _) => return Err(Refused::Unknown("&".to_string())),
                (Tok::Cmd(name), _) if name == "end" => return Err(Refused::Unbalanced),
                // A style holds to the end of the group it is in, so the rest of the row is read as the thing it is set on (and counts as one more level).
                (Tok::Cmd(name), _) if style_of(name).is_some() => {
                    let style = style_of(name).unwrap_or(Style::Text);
                    self.at += 1;
                    self.enter()?;
                    let rest = self.row(stop)?;
                    self.leave();
                    items.push(Tex::Styled { style, body: Box::new(rest) });
                    return Ok(Tex::Row(items));
                }
                _ => items.push(self.item()?),
            }
        }
        Ok(Tex::Row(items))
    }

    /// One thing and the scripts it carries.
    fn item(&mut self) -> Result<Tex, Refused> {
        let base = match self.peek() {
            // A script with nothing before it (`{}^{14}C`, `'`) is on an empty base.
            Some(Tok::Sup | Tok::Sub | Tok::Char('\'')) => Tex::Row(Vec::new()),
            _ => self.atom(false)?,
        };
        self.scripts(base)
    }

    fn scripts(&mut self, base: Tex) -> Result<Tex, Refused> {
        let (mut sup, mut sub): (Option<Tex>, Option<Tex>) = (None, None);
        let mut primes = 0usize;
        let mut limits: Option<bool> = None;
        loop {
            match self.peek().cloned() {
                // `\sum\limits_{i}^{n}`: where the scripts of an operator stand is said by the writer, and only an operator has them.
                Some(Tok::Cmd(name)) if name == "limits" || name == "nolimits" => {
                    self.at += 1;
                    if limits.is_some() || !matches!(base, Tex::Op { .. }) {
                        return Err(Refused::Unknown(format!("\\{name}")));
                    }
                    limits = Some(name == "limits");
                }
                Some(Tok::Sup) => {
                    self.at += 1;
                    if sup.is_some() {
                        return Err(Refused::Double);
                    }
                    sup = Some(self.arg()?);
                }
                Some(Tok::Sub) => {
                    self.at += 1;
                    if sub.is_some() {
                        return Err(Refused::Double);
                    }
                    sub = Some(self.arg()?);
                }
                Some(Tok::Char('\'')) => {
                    self.at += 1;
                    // `f'^2` is a prime and a 2 on the same superscript, but `f^2'` is two superscripts, which TeX refuses.
                    if sup.is_some() {
                        return Err(Refused::Double);
                    }
                    primes += 1;
                }
                _ => break,
            }
        }
        if primes > 0 {
            let marks = match primes {
                1 => "\u{2032}".to_string(),
                2 => "\u{2033}".to_string(),
                3 => "\u{2034}".to_string(),
                many => "\u{2032}".repeat(many),
            };
            let marks = sym(marks, Face::Roman, Class::Ord);
            sup = Some(match sup {
                None => marks,
                Some(raised) => Tex::Row(vec![marks, raised]),
            });
        }
        if sup.is_none() && sub.is_none() {
            return Ok(base);
        }
        let (sup, sub) = (sup.map(Box::new), sub.map(Box::new));
        Ok(match (limits, base) {
            (Some(true), op) => Tex::Limits { op: Box::new(op), sup, sub },
            (Some(false), Tex::Op { text, big, .. }) => Tex::Scripts { base: Box::new(Tex::Op { text, big, limits: false }), sup, sub },
            (_, base) => Tex::Scripts { base: Box::new(base), sup, sub },
        })
    }

    /// What a command takes after it: a group, or a single thing.
    fn arg(&mut self) -> Result<Tex, Refused> {
        self.enter()?;
        let out = match self.peek() {
            Some(Tok::Open) => {
                self.at += 1;
                let inner = self.row(Stop::Brace)?;
                self.close()?;
                inner
            }
            None | Some(Tok::Close | Tok::Sup | Tok::Sub | Tok::Amp) => return Err(Refused::Missing),
            Some(_) => self.atom(true)?,
        };
        self.leave();
        Ok(out)
    }

    /// One thing. A digit, where it is `single`, is only itself (`\frac12` is a half), and otherwise takes the digits that follow it.
    fn atom(&mut self, single: bool) -> Result<Tex, Refused> {
        match self.next() {
            Some(Tok::Char(c)) => self.char_atom(c, single),
            Some(Tok::Open) => {
                self.enter()?;
                let inner = self.row(Stop::Brace)?;
                self.close()?;
                self.leave();
                Ok(inner)
            }
            Some(Tok::Cmd(name)) => self.command(&name),
            Some(Tok::Close) => Err(Refused::Unbalanced),
            Some(Tok::Amp) => Err(Refused::Unknown("&".to_string())),
            Some(Tok::Sup | Tok::Sub | Tok::Space) | None => Err(Refused::Missing),
        }
    }

    fn char_atom(&mut self, c: char, single: bool) -> Result<Tex, Refused> {
        let font = self.font;
        Ok(match c {
            '0'..='9' => {
                let mut text = c.to_string();
                if !single {
                    loop {
                        match self.toks.get(self.at) {
                            Some(Tok::Char(digit)) if digit.is_ascii_digit() => text.push(*digit),
                            Some(Tok::Char('.')) if matches!(self.toks.get(self.at + 1), Some(Tok::Char(digit)) if digit.is_ascii_digit()) => text.push('.'),
                            _ => break,
                        }
                        self.at += 1;
                    }
                }
                sym(text, font.unwrap_or(Face::Roman), Class::Ord)
            }
            'a'..='z' | 'A'..='Z' => sym(c, font.unwrap_or(Face::Italic), Class::Ord),
            '+' => sym("+", Face::Roman, Class::Bin),
            '-' => sym("\u{2212}", Face::Roman, Class::Bin),
            '*' => sym("\u{2217}", Face::Roman, Class::Bin),
            '=' | '<' | '>' | ':' => sym(c, Face::Roman, Class::Rel),
            '(' | '[' => sym(c, Face::Roman, Class::Open),
            ')' | ']' => sym(c, Face::Roman, Class::Close),
            ',' | ';' => sym(c, Face::Roman, Class::Punct),
            '!' | '?' | '.' | '/' | '|' => sym(c, Face::Roman, Class::Ord),
            '\'' => sym("\u{2032}", Face::Roman, Class::Ord),
            c if c.is_ascii() => return Err(Refused::Unknown(c.to_string())),
            // A character that was typed as it is takes the spaces of the name that draws as it: `\u{2264}` is `\le`.
            c => match symbols::by_text(c) {
                Some(entry) => from_entry(entry, font),
                None if ('\u{3b1}'..='\u{3c9}').contains(&c) => sym(c, font.unwrap_or(Face::Italic), Class::Ord),
                None => sym(c, font.unwrap_or(Face::Roman), Class::Ord),
            },
        })
    }

    /// The text of a group as it stands, spaces and all: for `\text` and for the name of an environment.
    fn raw_group(&mut self) -> Result<String, Refused> {
        self.skip_space();
        if !matches!(self.toks.get(self.at), Some(Tok::Open)) {
            return Err(Refused::Missing);
        }
        self.at += 1;
        let mut text = String::new();
        loop {
            match self.toks.get(self.at) {
                None => return Err(Refused::Unbalanced),
                Some(Tok::Close) => {
                    self.at += 1;
                    return Ok(text);
                }
                Some(Tok::Char(c)) => text.push(*c),
                Some(Tok::Space) => text.push(' '),
                Some(_) => return Err(Refused::Unknown("a command in words".to_string())),
            }
            self.at += 1;
        }
    }

    fn with_font(&mut self, face: Face) -> Result<Tex, Refused> {
        let saved = self.font;
        self.font = Some(face);
        let inner = self.arg();
        self.font = saved;
        inner
    }

    /// `\mathbb` and `\mathcal`: every letter of the group is the one character of Unicode that has the look, or the formula is not understood.
    fn alphabet(&mut self, map: fn(char) -> Option<char>) -> Result<Tex, Refused> {
        let inner = self.with_font(Face::Roman)?;
        remap(inner, map)
    }

    fn command(&mut self, name: &str) -> Result<Tex, Refused> {
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                if name == "cfrac" {
                    self.refuse_option(&format!("\\{name}"), &['['])?;
                }
                let size = match name {
                    "dfrac" | "cfrac" => Some(Style::Display),
                    "tfrac" => Some(Style::Text),
                    _ => None,
                };
                let (num, den) = (self.arg()?, self.arg()?);
                Ok(Tex::Frac { num: Box::new(num), den: Box::new(den), bar: true, size })
            }
            "binom" | "dbinom" | "tbinom" => {
                let size = match name {
                    "dbinom" => Some(Style::Display),
                    "tbinom" => Some(Style::Text),
                    _ => None,
                };
                let (num, den) = (self.arg()?, self.arg()?);
                let pair = Tex::Frac { num: Box::new(num), den: Box::new(den), bar: false, size };
                Ok(Tex::Fenced { open: Some(Shape::Paren), close: Some(Shape::Paren), body: Box::new(pair) })
            }
            "sqrt" => {
                let index = if matches!(self.peek(), Some(Tok::Char('['))) {
                    self.at += 1;
                    self.enter()?;
                    let index = self.row(Stop::Bracket)?;
                    if !matches!(self.next(), Some(Tok::Char(']'))) {
                        return Err(Refused::Unbalanced);
                    }
                    self.leave();
                    Some(Box::new(index))
                } else {
                    None
                };
                let body = self.arg()?;
                Ok(Tex::Root { index, body: Box::new(body) })
            }
            "text" | "mbox" | "textrm" | "textnormal" => Ok(sym(self.raw_group()?, Face::Roman, Class::Ord)),
            "operatorname" => {
                let word = self.raw_group()?;
                if word.is_empty() || !word.chars().all(|c| c.is_ascii_alphabetic()) {
                    return Err(Refused::Unknown(format!("\\operatorname{{{word}}}")));
                }
                Ok(Tex::Op { text: word, big: false, limits: false })
            }
            // `a \bmod b`: a word that is spaced as an operator.
            "bmod" => Ok(sym("mod", Face::Roman, Class::Bin)),
            "textbf" => Ok(sym(self.raw_group()?, Face::Bold, Class::Ord)),
            "textit" => Ok(sym(self.raw_group()?, Face::Italic, Class::Ord)),
            // The two families that the Thread has no face for are set upright, which is the nearest that it has.
            "mathrm" | "mathsf" | "mathtt" => self.with_font(Face::Roman),
            "boxed" => Ok(Tex::Framed(Box::new(self.arg()?))),
            "pmod" => {
                let modulus = self.arg()?;
                Ok(Tex::Row(vec![
                    Tex::Space(1.0),
                    sym("(", Face::Roman, Class::Open),
                    sym("mod", Face::Roman, Class::Ord),
                    Tex::Space(6.0 / 18.0),
                    modulus,
                    sym(")", Face::Roman, Class::Close),
                ]))
            }
            "mathbf" | "boldsymbol" => self.with_font(Face::Bold),
            "mathit" => self.with_font(Face::Italic),
            "mathbb" => self.alphabet(symbols::double_struck),
            "mathcal" => self.alphabet(symbols::script),
            "left" => self.fenced(),
            "overline" => self.marked(Accent::Over),
            "underline" => self.marked(Accent::Under),
            "hat" | "widehat" => self.marked(Accent::Hat),
            "tilde" | "widetilde" => self.marked(Accent::Tilde),
            "bar" => self.marked(Accent::Bar),
            "dot" => self.marked(Accent::Dot),
            "ddot" => self.marked(Accent::DoubleDot),
            "vec" => self.marked(Accent::Vec),
            "begin" => self.environment(),
            "," => Ok(Tex::Space(3.0 / 18.0)),
            ":" | ">" => Ok(Tex::Space(4.0 / 18.0)),
            ";" => Ok(Tex::Space(5.0 / 18.0)),
            "!" => Ok(Tex::Space(-3.0 / 18.0)),
            " " => Ok(Tex::Space(1.0 / 3.0)),
            "quad" => Ok(Tex::Space(1.0)),
            "qquad" => Ok(Tex::Space(2.0)),
            "{" => Ok(sym("{", Face::Roman, Class::Open)),
            "}" => Ok(sym("}", Face::Roman, Class::Close)),
            "|" => Ok(sym("\u{2016}", Face::Roman, Class::Ord)),
            "%" | "$" | "&" | "#" | "_" => Ok(sym(name, Face::Roman, Class::Ord)),
            other => match symbols::lookup(other) {
                Some(entry) => Ok(from_entry(entry, self.font)),
                None => Err(Refused::Unknown(format!("\\{other}"))),
            },
        }
    }

    fn marked(&mut self, kind: Accent) -> Result<Tex, Refused> {
        let body = self.arg()?;
        Ok(Tex::Accent { kind, body: Box::new(body) })
    }

    /// `\left`, the delimiter, what it holds, `\right` and its delimiter.
    fn fenced(&mut self) -> Result<Tex, Refused> {
        self.enter()?;
        let open = self.delim(true)?;
        let body = self.row(Stop::Right)?;
        match self.next() {
            Some(Tok::Cmd(name)) if name == "right" => {}
            _ => return Err(Refused::Unbalanced),
        }
        let close = self.delim(false)?;
        self.leave();
        Ok(Tex::Fenced { open, close, body: Box::new(body) })
    }

    fn delim(&mut self, open: bool) -> Result<Option<Shape>, Refused> {
        let name = match self.next() {
            Some(Tok::Char(c)) => c.to_string(),
            Some(Tok::Cmd(name)) if name == "|" => "\\|".to_string(),
            Some(Tok::Cmd(name)) => name,
            _ => return Err(Refused::Missing),
        };
        symbols::delimiter(&name, open).ok_or(Refused::Unknown(name))
    }

    /// `\begin{name}` up to `\end{name}`: the rows are split by `\\` and the cells by `&`.
    fn environment(&mut self) -> Result<Tex, Refused> {
        let name = self.raw_group()?;
        let called = format!("\\begin{{{name}}}");
        let (pattern, open, close) = match name.as_str() {
            "matrix" | "gathered" | "gather" | "gather*" | "equation" | "equation*" => (Pattern::Centred, None, None),
            "pmatrix" => (Pattern::Centred, Some(Shape::Paren), Some(Shape::Paren)),
            "bmatrix" => (Pattern::Centred, Some(Shape::Bracket), Some(Shape::Bracket)),
            "Bmatrix" => (Pattern::Centred, Some(Shape::Brace), Some(Shape::Brace)),
            "vmatrix" => (Pattern::Centred, Some(Shape::Bar), Some(Shape::Bar)),
            "Vmatrix" => (Pattern::Centred, Some(Shape::DoubleBar), Some(Shape::DoubleBar)),
            "cases" => (Pattern::Left, Some(Shape::Brace), None),
            "aligned" | "align" | "align*" | "split" => (Pattern::Pairs, None, None),
            _ => return Err(Refused::Unknown(called)),
        };
        // These two take an option for how they stand against their line (`[t]`, `[b]`, `[c]`); the others have none, and a bracket after them is a sign.
        if matches!(name.as_str(), "aligned" | "gathered") {
            self.refuse_option(&called, &['['])?;
        }
        self.enter()?;
        let mut rows: Vec<Vec<Tex>> = vec![Vec::new()];
        loop {
            let cell = self.row(Stop::Cell)?;
            if let Some(row) = rows.last_mut() {
                row.push(cell);
                // The cell that goes over is the one that is refused, whatever follows it: `&`, `\\` or `\end`.
                if row.len() > MOST_COLUMNS {
                    return Err(Refused::Grid);
                }
            }
            match self.next() {
                Some(Tok::Amp) => {}
                Some(Tok::Cmd(command)) if command == "\\" => {
                    self.refuse_option("\\\\", &['[', '*'])?;
                    rows.push(Vec::new());
                }
                Some(Tok::Cmd(command)) if command == "end" => {
                    if self.raw_group()? != name {
                        return Err(Refused::Unbalanced);
                    }
                    break;
                }
                _ => return Err(Refused::Unbalanced),
            }
            if rows.len() > MOST_ROWS {
                return Err(Refused::Grid);
            }
        }
        self.leave();
        // A `\\` right before `\end` leaves a last row with nothing in it.
        if rows.len() > 1 && rows.last().is_some_and(|row| row.iter().all(Tex::is_blank)) {
            rows.pop();
        }
        if rows.iter().map(Vec::len).sum::<usize>() > MOST_CELLS {
            return Err(Refused::Grid);
        }
        Ok(Tex::Grid { rows, pattern, open, close })
    }
}

/// The entry of the table as a thing of the tree.
fn from_entry(entry: &Entry, font: Option<Face>) -> Tex {
    let text = entry.text.to_string();
    match entry.kind {
        Kind::Ord => sym(text, Face::Roman, Class::Ord),
        Kind::Greek => sym(text, font.unwrap_or(Face::Italic), Class::Ord),
        Kind::Bin => sym(text, Face::Roman, Class::Bin),
        Kind::Rel => sym(text, Face::Roman, Class::Rel),
        Kind::Open => sym(text, Face::Roman, Class::Open),
        Kind::Close => sym(text, Face::Roman, Class::Close),
        Kind::Inner => sym(text, Face::Roman, Class::Inner),
        Kind::Big => Tex::Op { text, big: true, limits: true },
        Kind::BigSide => Tex::Op { text, big: true, limits: false },
        Kind::Named => Tex::Op { text, big: false, limits: false },
        Kind::NamedLimits => Tex::Op { text, big: false, limits: true },
    }
}

/// Every letter of a group in an alphabet of its own, or `Refused` where there is a thing in it that has no such letter.
fn remap(tex: Tex, map: fn(char) -> Option<char>) -> Result<Tex, Refused> {
    match tex {
        Tex::Row(items) => Ok(Tex::Row(items.into_iter().map(|item| remap(item, map)).collect::<Result<Vec<_>, _>>()?)),
        Tex::Sym { text, face, class: Class::Ord } => match text.chars().map(map).collect::<Option<String>>() {
            Some(text) => Ok(Tex::Sym { text, face, class: Class::Ord }),
            None => Err(Refused::Unknown("a letter that the alphabet has not".to_string())),
        },
        _ => Err(Refused::Unknown("a thing that is not a letter in an alphabet".to_string())),
    }
}
