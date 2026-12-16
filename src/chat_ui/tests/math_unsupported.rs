//! A formula with a thing in it that the subset of TeX (`math_tex`) does not have is refused whole, so that the window shows its source as it was written and never a
//! formula with a part left out, made up, or read as something other than what it says. These are the edges where a reader of formulas could go wrong: a formula cut
//! short (a reply that is still coming in), pairs that do not match, what is not understood inside what is, the options of TeX that the subset has no use for, a grid at
//! its limits, a text at its limit, and the words of a reply that hold such formulas.

use crate::chat_ui::math::{inline, inline_typeset};
use crate::chat_ui::math_draw::MARK;
use crate::chat_ui::math_layout::{Table, typeset};
use crate::chat_ui::math_tex::{MOST_CELLS, MOST_CHARS, MOST_COLUMNS, MOST_DEPTH, MOST_ROWS, Refused, Tex, parse};

fn read(source: &str) -> Tex {
    parse(source).unwrap_or_else(|why| panic!("{source:?} is read: {why}"))
}

/// Why `source` is not typeset, where it is not: the layout that sits on the reader says the same, in a line and in a display.
fn why_not(source: &str) -> Option<Refused> {
    let why = parse(source).err()?;
    for display in [false, true] {
        assert_eq!(typeset(source, display, &Table).err(), Some(why.clone()), "{source:?} is refused by the layout for the same reason");
    }
    Some(why)
}

/// The text that a formula holds, piece after piece in the order of its tree, with nothing between the pieces. Every part of the tree says where its text is, so that a part
/// that is added later cannot hide text from the tests of what is kept.
fn kept(tex: &Tex) -> String {
    fn walk(tex: &Tex, out: &mut String) {
        match tex {
            Tex::Sym { text, .. } | Tex::Op { text, .. } => out.push_str(text),
            Tex::Row(items) => items.iter().for_each(|item| walk(item, out)),
            Tex::Scripts { base, sup, sub } | Tex::Limits { op: base, sup, sub } => {
                walk(base, out);
                sup.iter().chain(sub).for_each(|part| walk(part, out));
            }
            Tex::Frac { num, den, .. } => {
                walk(num, out);
                walk(den, out);
            }
            Tex::Root { index, body } => {
                index.iter().for_each(|part| walk(part, out));
                walk(body, out);
            }
            Tex::Fenced { body, .. } | Tex::Accent { body, .. } | Tex::Styled { body, .. } | Tex::Framed(body) => walk(body, out),
            Tex::Grid { rows, .. } => rows.iter().flatten().for_each(|cell| walk(cell, out)),
            Tex::Space(_) => {}
        }
    }
    let mut out = String::new();
    walk(tex, &mut out);
    out
}

/// The cells of the one grid that a formula is, row by row, each as the text it holds.
fn cells(source: &str) -> Vec<Vec<String>> {
    let Tex::Row(items) = read(source) else { panic!("a formula is a row") };
    let [Tex::Grid { rows, .. }] = items.as_slice() else { panic!("{source:?} is one grid: {items:?}") };
    rows.iter().map(|row| row.iter().map(kept).collect()).collect()
}

/// A grid of `rows` rows and `columns` columns in which the cell of row `r` and column `c` says `r{r}c{c}`.
fn grid(rows: usize, columns: usize) -> String {
    let row = |r: usize| (0..columns).map(|c| format!("r{r}c{c}")).collect::<Vec<_>>().join(" & ");
    let body = (0..rows).map(row).collect::<Vec<_>>().join(r" \\ ");
    format!(r"\begin{{matrix}} {body} \end{{matrix}}")
}

/// Every start of `text`, cut at each place between two characters: the empty one and the whole of it too.
fn prefixes(text: &str) -> impl Iterator<Item = &str> {
    text.char_indices().map(|(at, _)| &text[..at]).chain(std::iter::once(text))
}

// ---- a formula that stops short ------------------------------------------------------------------------------------------------

#[test]
fn a_formula_cut_short_is_refused_wherever_it_ends() {
    let table = [
        // A script or a command that wants its argument and has none, or has the half of it.
        ("x^", Refused::Missing),
        ("x_", Refused::Missing),
        ("x^{", Refused::Unbalanced),
        ("x^{2", Refused::Unbalanced),
        (r"\sum_{i=1}^", Refused::Missing),
        (r"\sum_{", Refused::Unbalanced),
        (r"\frac", Refused::Missing),
        (r"\frac{a}", Refused::Missing),
        (r"\frac{a}{", Refused::Unbalanced),
        (r"\frac{a}{b", Refused::Unbalanced),
        (r"\sqrt", Refused::Missing),
        (r"\sqrt[", Refused::Unbalanced),
        (r"\sqrt[3", Refused::Unbalanced),
        (r"\sqrt[3]", Refused::Missing),
        (r"\sqrt[3]{", Refused::Unbalanced),
        (r"\hat", Refused::Missing),
        (r"\pmod", Refused::Missing),
        (r"\boxed{x", Refused::Unbalanced),
        (r"\mathbb{", Refused::Unbalanced),
        (r"\text", Refused::Missing),
        (r"\text{", Refused::Unbalanced),
        (r"\text{ab", Refused::Unbalanced),
        (r"\operatorname{arg", Refused::Unbalanced),
        ("x\\", Refused::Missing),
        // A fence or an environment that is opened and not shut, and the name of one that is cut.
        (r"\left", Refused::Missing),
        (r"\left(", Refused::Unbalanced),
        (r"\left( x", Refused::Unbalanced),
        (r"\left( x \right", Refused::Missing),
        (r"\begin", Refused::Missing),
        (r"\begin{", Refused::Unbalanced),
        (r"\begin{pmatrix", Refused::Unbalanced),
        (r"\begin{pmatrix}", Refused::Unbalanced),
        (r"\begin{pmatrix} a &", Refused::Unbalanced),
        (r"\begin{pmatrix} a \\", Refused::Unbalanced),
        (r"\begin{pmatrix} a \end", Refused::Missing),
        (r"\begin{pmatrix} a \end{", Refused::Unbalanced),
        (r"\begin{pmatrix} a \end{pmatrix", Refused::Unbalanced),
    ];
    for (source, reason) in table {
        assert_eq!(why_not(source), Some(reason), "{source:?}");
    }
}

/// The commands that want an argument straight after them, for `stops_inside`.
const WANT: &[&str] = &[
    "frac", "dfrac", "tfrac", "cfrac", "binom", "dbinom", "tbinom", "sqrt", "text", "mbox", "textrm", "textnormal", "textbf", "textit", "operatorname", "mathrm", "mathsf",
    "mathtt", "mathbf", "boldsymbol", "mathit", "mathbb", "mathcal", "boxed", "pmod", "overline", "underline", "hat", "widehat", "tilde", "widetilde", "bar", "dot", "ddot",
    "vec", "left", "right", "begin", "end",
];

/// Whether `text` stops inside something that is opened and not shut, or at a mark or a command that wants something after it. It is read off the characters and not off
/// `math_tex`, so that it does not share a mistake with what it checks.
fn stops_inside(text: &str) -> bool {
    let (mut braces, mut fences, mut grids) = (0i32, 0i32, 0i32);
    let mut wants = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        wants = false;
        match c {
            '{' => braces += 1,
            '}' => braces -= 1,
            '^' | '_' => wants = true,
            '\\' => {
                let Some(&next) = chars.peek() else { return true };
                if next.is_ascii_alphabetic() {
                    let mut name = String::new();
                    while let Some(letter) = chars.peek().copied().filter(char::is_ascii_alphabetic) {
                        name.push(letter);
                        chars.next();
                    }
                    match name.as_str() {
                        "left" => fences += 1,
                        "right" => fences -= 1,
                        "begin" => grids += 1,
                        "end" => grids -= 1,
                        _ => {}
                    }
                    wants = WANT.contains(&name.as_str());
                } else {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    wants || braces != 0 || fences != 0 || grids != 0
}

/// Formulas that a model writes, each read whole.
const ORDINARY: &[&str] = &[
    r"x^2 + y^2 = z^2",
    r"\frac{a}{b} + \dfrac12 - \tfrac{1}{3}",
    r"\sqrt[3]{x + 1} + \sqrt{y}",
    r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
    r"\int_0^\infty e^{-x^2}\,dx",
    r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}",
    r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
    r"\begin{cases} 1 & x > 0 \\ 0 & \text{otherwise} \end{cases}",
    r"\begin{aligned} a &= b + c \\ &= d \end{aligned}",
    r"\begin{aligned} a &\in [0, 1] \\ b &\in (2, 3] \end{aligned}",
    r"\begin{bmatrix} [x] & y \\ z & w \end{bmatrix}",
    r"\begin{align*} a &= b \\ c &= d \end{align*}",
    r"\left( \frac{a}{b} \right)^2 + \left[ 0, 1 \right) + \left\{ x \right\}",
    r"\text{if } x > 0 \text{ then } y",
    r"\mathbf{v} \cdot \mathbf{w} = \|v\| \|w\| \cos\theta",
    r"\overline{AB} \perp \hat{n} \quad \vec{v}",
    r"\operatorname{argmax}_x f(x) \pmod{n}",
    r"\mathbb{R}^n \subset \mathcal{F}",
    r"x \in [0, 1) \cup (2, 3]",
    r"\boxed{a = b} \binom{n}{k} \cfrac{1}{2}",
    r"\displaystyle \sum\limits_{k} a_k",
    "\u{3b1} \u{2264} \u{3b2} + \u{20ac}\u{e9}",
    "\\text{caf\u{e9} \u{2603}} = 1",
];

#[test]
fn every_start_of_an_ordinary_formula_is_refused_while_it_stops_inside_something() {
    for source in ORDINARY {
        assert!(parse(source).is_ok(), "{source:?} is read");
        assert!(typeset(source, true, &Table).is_ok(), "{source:?} is laid out");
        for start in prefixes(source) {
            let reader = parse(start);
            if stops_inside(start) {
                assert!(reader.is_err(), "{start:?} stops inside a pair or a command and is read");
            }
            // What is read is laid out and what is not is not: a start is never half of each.
            assert_eq!(reader.is_ok(), typeset(start, true, &Table).is_ok(), "{start:?}");
        }
    }
}

// ---- pairs that do not match ------------------------------------------------------------------------------------------------

#[test]
fn pairs_that_do_not_match_refuse_the_formula() {
    let table = [
        "{",
        "}",
        "{{x}",
        "{x}}",
        r"\right) x \left(",
        r"\left( \left( x \right)",
        r"\left( x \right) \right)",
        r"\begin{matrix} a \end{pmatrix}",
        r"\end{matrix} a \begin{matrix}",
        r"\begin{matrix} \begin{pmatrix} a \end{matrix} \end{pmatrix}",
        r"\left( \begin{matrix} a \right) \end{matrix}",
        r"\begin{matrix} \left( a \end{matrix} \right)",
        r"\sqrt[3{x}",
    ];
    for source in table {
        assert_eq!(why_not(source), Some(Refused::Unbalanced), "{source:?}");
    }
    assert_eq!(why_not("a & b"), Some(Refused::Unknown("&".to_string())), "a cell mark outside a grid");
}

#[test]
fn a_bracket_or_a_parenthesis_that_stands_alone_is_a_sign_and_not_half_of_a_pair() {
    // `[0, 1)` is an interval, and `\left( x \right]` is one in the large: TeX pairs only the braces, `\left` with `\right` and `\begin` with `\end`.
    for source in [
        "[0, 1)",
        "(0, 1]",
        "a ) b ( c",
        "]",
        "[",
        r"\left( x \right]",
        r"\left[ 0, 1 \right)",
        r"\left. x \right|",
        r"\left\{ x \right\}",
        r"\sqrt[3]{x}",
        r"\sqrt [ 3 ] {x}",
    ] {
        assert!(parse(source).is_ok(), "{source:?} is read as written");
    }
}

// ---- what is not understood, inside what is --------------------------------------------------------------------------------------

/// Where a thing may stand in a formula, `@` being the place: in a group, a script, an argument, a fence, a font, a style and each cell of a grid. With a letter in the place
/// each of them is a formula that is read.
const PLACES: &[&str] = &[
    "{@}",
    "x^{@}",
    "x_{@}",
    "x^@",
    "x_@",
    "x^{a_{@}}",
    r"\frac{@}{b}",
    r"\frac{a}{@}",
    r"\binom{@}{b}",
    r"\sqrt{@}",
    r"\sqrt[@]{x}",
    r"\left( @ \right)",
    r"\left[ \frac{a}{@} \right]^2",
    r"\mathrm{@}",
    r"\mathbf{@}",
    r"\mathbb{@}",
    r"\mathcal{@}",
    r"\text{a @ b}",
    r"\operatorname{@}",
    r"\boxed{@}",
    r"\hat{@}",
    r"\overline{@}",
    r"\vec{@}",
    r"\pmod{@}",
    r"\displaystyle @",
    r"\sum_{@}^{n} x",
    r"\sum_{i}^{@} x",
    r"\sum\limits_{@} x",
    r"\begin{pmatrix} @ \end{pmatrix}",
    r"\begin{pmatrix} a & @ \end{pmatrix}",
    r"\begin{pmatrix} a & b \\ @ & d \end{pmatrix}",
    r"\begin{pmatrix} \frac{@}{b} & c \end{pmatrix}",
    r"\begin{cases} a & @ \\ b & c \end{cases}",
    r"\begin{aligned} a &= @ \end{aligned}",
    r"\begin{aligned} a &= b \\ @ \end{aligned}",
];

/// Things of TeX that the subset does not have, each refused where it stands alone.
const NOT_HAD: &[&str] = &[
    r"\foo",
    r"\color{red}{x}",
    r"\textcolor{red}{x}",
    r"\hline",
    r"\tag{1}",
    r"\label{a}",
    r"\nonumber",
    r"\middle|",
    r"\big(",
    r"\over",
    r"\not",
    r"\overset{a}{b}",
    r"\underbrace{x}_{n}",
    r"\substack{a \\ b}",
    r"\phantom{x}",
    r"\hspace{1em}",
    r"\href{u}{t}",
    r"\verb|x|",
    r"\newcommand{\x}{y}",
    r"\def\x{y}",
    r"\mathfrak{g}",
    r"\begin{tabular}{c} a \end{tabular}",
    r"\operatorname*{lim}",
    r"\\[2pt]",
    r"\\*",
    "%",
    "#",
    "~",
    "`",
    "\"",
    "$",
    "@",
    "\u{7}",
];

#[test]
fn a_thing_that_is_not_understood_refuses_the_formula_from_inside_whatever_it_stands_in() {
    for thing in NOT_HAD {
        let alone = format!("x + {thing}");
        assert!(parse(&alone).is_err(), "{thing:?} is read now: take it out of the list");
        for place in PLACES {
            let source = place.replace('@', thing);
            assert!(parse(&source).is_err(), "{source:?} is read although {thing:?} is not understood");
        }
    }
    for place in PLACES {
        let source = place.replace('@', "A");
        assert!(parse(&source).is_ok(), "{source:?} is read, which is what the places are for");
    }
}

#[test]
fn a_refusal_stands_whatever_comes_after_it() {
    let thirteen = format!(r"\begin{{matrix}} {} ", ["a"; MOST_COLUMNS + 1].join(" & "));
    let refused = [
        r"\foo ".to_string(),
        r"\frac{a}{\foo} ".to_string(),
        "x^2^3 ".to_string(),
        "x_1_2 ".to_string(),
        r"\begin{tabular} ".to_string(),
        r"\mathbb{\alpha} ".to_string(),
        r"\left\foo x ".to_string(),
        r"\begin{aligned} a &= b \\[2pt] ".to_string(),
        "{".repeat(MOST_DEPTH + 1),
        thirteen,
    ];
    let after = ["", "}", "{", " x", "^2", r" \end{matrix}", r" \end{aligned}", r" \right)", " & y", r" \\ z", " ]", r" \frac{a}{b}"];
    for start in &refused {
        for end in after {
            let source = format!("{start}{end}");
            assert!(parse(&source).is_err(), "{source:?} is read although what stands before {end:?} is refused");
        }
    }
}

// ---- the options of TeX ----------------------------------------------------------------------------------------------------------

#[test]
fn an_option_that_tex_reads_and_the_subset_does_not_refuses_the_formula_and_is_not_set_as_text() {
    // `\\[2pt]` is the space after a row, `\\*` a row that a page may not break after, `[t]` the way an `aligned` stands against its line and `[l]` the side of a `\cfrac`.
    // Set as the text of a cell they would be a formula that is wrong and looks right.
    let table = [
        (r"\begin{aligned} a &= b \\[2pt] c &= d \end{aligned}", r"\\["),
        (r"\begin{aligned} a &= b \\ [2pt] c &= d \end{aligned}", r"\\["),
        (r"\begin{pmatrix} a \\*[3pt] b \end{pmatrix}", r"\\*"),
        (r"\begin{cases} a & b \\* c & d \end{cases}", r"\\*"),
        (r"\begin{matrix} a \\[1em] \end{matrix}", r"\\["),
        (r"\begin{aligned}[t] a &= b \end{aligned}", r"\begin{aligned}["),
        (r"\begin{aligned} [c] a &= b \end{aligned}", r"\begin{aligned}["),
        (r"\begin{gathered}[b] a \\ b \end{gathered}", r"\begin{gathered}["),
        (r"\cfrac[l]{a}{b}", r"\cfrac["),
        (r"1 + \cfrac[r]{1}{2}", r"\cfrac["),
    ];
    for (source, at) in table {
        assert_eq!(why_not(source), Some(Refused::Unknown(at.to_string())), "{source:?}");
    }
}

#[test]
fn a_bracket_or_a_star_that_is_not_an_option_is_what_it_looks_like() {
    // Only `\\`, `aligned`, `gathered` and `\cfrac` take an option; after anything else a bracket is a sign, as it is in TeX.
    for source in [
        r"\begin{aligned} a &= b \\ c &= d \end{aligned}",
        r"\begin{aligned} a &= [b] \\ c &\in [0, 1) \end{aligned}",
        r"\begin{gathered} a \\ b \end{gathered}",
        r"\begin{bmatrix} [x] & y \\ z & w \end{bmatrix}",
        r"\begin{matrix} a \\ \left[ b \right] \end{matrix}",
        r"\begin{matrix} a \\ \{ b \} \end{matrix}",
        r"\begin{matrix} a \\ ( b ) \end{matrix}",
        r"\begin{pmatrix} a * b \\ c \end{pmatrix}",
        r"\begin{cases} a & b \\ \text{[c]} & d \end{cases}",
        r"\begin{align*} [a] &= b \end{align*}",
        r"\cfrac{a}{b} + \cfrac{1}{1 + \cfrac{1}{2}}",
        r"\dfrac{[a]}{b}",
        r"x^{[a]} + \sum_{[a]} b",
    ] {
        assert!(parse(source).is_ok(), "{source:?} is read as written");
    }
}

// ---- a grid at its limits --------------------------------------------------------------------------------------------------------

#[test]
fn a_grid_within_its_limits_is_read_with_every_cell_where_it_was_written() {
    for (rows, columns) in [
        (1, 1),
        (2, 3),
        (1, MOST_COLUMNS),
        (MOST_ROWS, 1),
        (MOST_ROWS, MOST_CELLS / MOST_ROWS),
        (MOST_CELLS / MOST_COLUMNS, MOST_COLUMNS),
    ] {
        let read = cells(&grid(rows, columns));
        assert_eq!(read.len(), rows, "{rows} by {columns}");
        for (r, row) in read.iter().enumerate() {
            let written: Vec<String> = (0..columns).map(|c| format!("r{r}c{c}")).collect();
            assert_eq!(row, &written, "row {r} of {rows} by {columns}");
        }
    }
}

#[test]
fn a_grid_past_a_limit_is_refused_whole_and_is_not_cut() {
    // One more row, one more cell than a grid has in all, and one more column wherever it falls: in the first row or a later one, before `&`, `\\` or `\end`.
    let wide = ["a"; MOST_COLUMNS + 1].join(" & ");
    let mut table = vec![
        grid(MOST_ROWS + 1, 1),
        grid(MOST_CELLS / MOST_COLUMNS + 1, MOST_COLUMNS),
        grid(1, MOST_COLUMNS + 1),
        grid(2, MOST_COLUMNS + 1),
        grid(3, MOST_COLUMNS * 2),
        format!(r"\begin{{matrix}} {wide} \\ b \end{{matrix}}"),
        format!(r"\begin{{matrix}} b \\ {wide} \end{{matrix}}"),
        format!(r"\begin{{matrix}} b \\ {wide} \\ \end{{matrix}}"),
        format!(r"\begin{{matrix}} {wide} & b \end{{matrix}}"),
    ];
    for name in ["pmatrix", "cases", "aligned", "align*", "gathered"] {
        table.push(format!(r"\begin{{{name}}} {wide} \end{{{name}}}"));
    }
    for source in &table {
        assert_eq!(why_not(source), Some(Refused::Grid), "{source}");
    }
}

#[test]
fn only_a_last_row_with_nothing_in_it_is_dropped_from_a_grid() {
    // A `\\` before `\end` closes the last row and opens none that has anything in it.
    assert_eq!(cells(r"\begin{matrix} a & b \\ c & d \\ \end{matrix}"), vec![vec!["a", "b"], vec!["c", "d"]]);
    assert_eq!(cells(r"\begin{matrix} a \\ {} \end{matrix}"), vec![vec!["a"]]);
    assert_eq!(cells(r"\begin{matrix} a \\ \quad \end{matrix}"), vec![vec!["a"]]);
    // Only the one: a row with nothing in it between two others is a row, and so is a last row that has a letter in it.
    assert_eq!(cells(r"\begin{matrix} a \\ \\ \end{matrix}"), vec![vec!["a"], vec![""]]);
    assert_eq!(cells(r"\begin{matrix} a \\ \\ b \end{matrix}"), vec![vec!["a"], vec![""], vec!["b"]]);
    assert_eq!(cells(r"\begin{matrix} a \\ \quad c \end{matrix}"), vec![vec!["a"], vec!["c"]]);
    assert_eq!(cells(r"\begin{matrix} a \\ b \\ c \end{matrix}"), vec![vec!["a"], vec!["b"], vec!["c"]]);
    // The cells of a row that is not the last keep their place when some are empty.
    assert_eq!(cells(r"\begin{matrix} a & & c \\ & b & \end{matrix}"), vec![vec!["a", "", "c"], vec!["", "b", ""]]);
}

// ---- a text at its limit, whatever its width in bytes ---------------------------------------------------------------------------

#[test]
fn the_longest_text_is_counted_in_characters_whatever_their_width_in_bytes() {
    // A character is one, two, three or four bytes.
    for letter in ['x', '\u{e9}', '\u{20ac}', '\u{1f600}'] {
        let most: String = std::iter::repeat_n(letter, MOST_CHARS).collect();
        assert!(parse(&most).is_ok(), "{MOST_CHARS} of {letter:?} are read");
        assert_eq!(parse(&format!("{most}{letter}")), Err(Refused::TooLong), "one more of {letter:?}");
        // The wide one at the edge: the same number of characters, not the same number of bytes.
        let edge = format!("{}{letter}", "x".repeat(MOST_CHARS - 1));
        assert!(parse(&edge).is_ok(), "{letter:?} is the last of {MOST_CHARS}");
        assert_eq!(parse(&format!("{edge}x")), Err(Refused::TooLong), "{letter:?} is the last but one");
    }
}

#[test]
fn nesting_is_counted_in_groups_whatever_stands_in_them() {
    let deep = |levels: usize, inside: &str| format!("{}{inside}{}", "{".repeat(levels), "}".repeat(levels));
    for inside in ["x", "\u{e9}", "\u{1f600}", "\\text{caf\u{e9}}"] {
        assert!(parse(&deep(MOST_DEPTH, inside)).is_ok(), "{MOST_DEPTH} groups round {inside:?}");
        assert_eq!(parse(&deep(MOST_DEPTH + 1, inside)), Err(Refused::TooDeep), "one more round {inside:?}");
    }
}

#[test]
fn a_character_that_is_wide_in_bytes_is_said_whole_where_it_is_refused() {
    assert_eq!(parse("\\\u{1f600}"), Err(Refused::Unknown("\\\u{1f600}".to_string())));
    assert_eq!(parse("\\operatorname{caf\u{e9}}"), Err(Refused::Unknown("\\operatorname{caf\u{e9}}".to_string())));
    assert_eq!(parse("\\begin{\u{20ac}}"), Err(Refused::Unknown("\\begin{\u{20ac}}".to_string())));
    assert_eq!(parse("\\mathbb{\u{e9}}"), Err(Refused::Unknown("a letter that the alphabet has not".to_string())));
}

// ---- what is kept ----------------------------------------------------------------------------------------------------------------

#[test]
fn what_is_read_holds_every_letter_digit_and_sign_that_was_written() {
    let table = [
        ("x^2 + y^2 = z^2", "x2+y2=z2"),
        (r"\frac{a}{b} + \dfrac12", "ab+12"),
        (r"\sqrt[3]{x + 1}", "3x+1"),
        (r"\text{if } x > 0", "if x>0"),
        (r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", "abcd"),
        (r"\begin{cases} 1 & x > 0 \\ 0 & \text{otherwise} \end{cases}", "1x>00otherwise"),
        (r"\left( \frac{a}{b} \right)^2", "ab2"),
        (r"\binom{n}{k}", "nk"),
        (r"\boxed{a = b}", "a=b"),
        (r"a \pmod{n}", "a(modn)"),
        (r"\operatorname{argmax}_x f(x)", "argmaxxf(x)"),
        (r"a_{i}^{2}", "a2i"),
        (r"\mathbb{R}^n", "\u{211d}n"),
        (r"\mathbf{v} \cdot \mathbf{w}", "v\u{22c5}w"),
        (r"x \in [0, 1) \cup (2, 3]", "x\u{2208}[0,1)\u{222a}(2,3]"),
        ("\\text{caf\u{e9} \u{2603}} = 1", "caf\u{e9} \u{2603}=1"),
        ("\u{3b1} \u{2264} \u{3b2}", "\u{3b1}\u{2264}\u{3b2}"),
    ];
    for (source, text) in table {
        assert_eq!(kept(&read(source)), text, "{source:?}");
    }
}

// ---- the words of a reply --------------------------------------------------------------------------------------------------------

/// `text` without the marks that the words put round a formula: the dollar signs, the ticks and the mark of the plugin.
fn bare(text: &str) -> String {
    text.chars().filter(|c| !matches!(*c, '$' | '`' | MARK)).collect()
}

#[test]
fn the_words_of_a_reply_that_is_still_coming_in_keep_every_character_that_was_typed() {
    let replies = [
        r"The sum $\sum_{i=1}^{n} i = \frac{n(n+1)}{2}$ holds, but $x^$ is cut and $\foo + 1$ is not known; \(\hat{a}\) and \(\frac{a}\) too.",
        r"Rows: $\begin{aligned} a &= b \\[2pt] c &= d \end{aligned}$ and $\cfrac[l]{a}{b}$ and $\begin{pmatrix} a & b \end{pmatrix}$ end.",
        "Price is $5 and $10, but $\u{3b1} + \u{e9}\u{20ac}$ is a formula of one line and $\\text{caf\u{e9}$ is not.",
    ];
    for reply in replies {
        for start in prefixes(reply) {
            for set in [inline(start), inline_typeset(start)] {
                assert_eq!(bare(&set), bare(start), "{start:?} as {set:?}");
            }
        }
    }
}
