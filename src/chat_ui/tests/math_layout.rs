//! The model of a typeset formula (`math_tex`, `math_layout`, `math_symbols`): what is read, what is refused whole, and where things stand when they are laid out. The
//! boxes are checked with a table of widths (`Table`), so the numbers here are the rules of the layout and not what a font happens to do.

use crate::chat_ui::math_layout::{Item, Laid, Table, inline_width, typeset};
use crate::chat_ui::math_symbols::{self, Kind, TABLE};
use crate::chat_ui::math_tex::{Class, Face, MOST_CHARS, MOST_DEPTH, Refused, Tex, parse};

fn laid(source: &str, display: bool) -> Laid {
    typeset(source, display, &Table).unwrap_or_else(|why| panic!("{source:?} is understood: {why}"))
}

/// The text items of a formula, in the order they were laid out: the text, where it stands, its size and its face.
fn texts(laid: &Laid) -> Vec<(String, f32, f32, f32, Face)> {
    laid.items
        .iter()
        .filter_map(|item| match item {
            Item::Text { x, y, text, face, scale } => Some((text.clone(), *x, *y, *scale, *face)),
            _ => None,
        })
        .collect()
}

fn at(laid: &Laid, text: &str) -> (f32, f32, f32, Face) {
    let found = texts(laid).into_iter().find(|(what, ..)| what == text).unwrap_or_else(|| panic!("{text:?} is drawn: {:?}", texts(laid)));
    (found.1, found.2, found.3, found.4)
}

fn rules(laid: &Laid) -> Vec<(f32, f32, f32, f32)> {
    laid.items.iter().filter_map(|item| if let Item::Rule { x, y, w, h } = item { Some((*x, *y, *w, *h)) } else { None }).collect()
}

fn lines(laid: &Laid) -> Vec<Vec<(f32, f32)>> {
    laid.items.iter().filter_map(|item| if let Item::Line { points, .. } = item { Some(points.clone()) } else { None }).collect()
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-3, "{a} is not {b}");
}

const THIN: f32 = 3.0 / 18.0;
const MEDIUM: f32 = 4.0 / 18.0;
const THICK: f32 = 5.0 / 18.0;

// ---- the names -------------------------------------------------------------------------------------------------------------

#[test]
fn the_table_has_each_name_once_and_something_to_draw_for_it() {
    let mut seen = std::collections::HashSet::new();
    for entry in TABLE {
        assert!(seen.insert(entry.name), "{} is in the table twice", entry.name);
        assert!(!entry.text.is_empty(), "{} has nothing to draw", entry.name);
        assert!(entry.name.chars().all(|c| c.is_ascii_alphabetic()), "{} is a name of letters", entry.name);
        match entry.kind {
            Kind::Named | Kind::NamedLimits => assert!(entry.text.is_ascii(), "{} is a word", entry.name),
            _ => assert!(entry.text.chars().next().is_some_and(|c| !c.is_ascii_alphanumeric()), "{} draws as a symbol", entry.name),
        }
        assert!(math_symbols::lookup(entry.name).is_some_and(|found| found.text == entry.text));
    }
    assert!(TABLE.len() >= 120, "the table has {} names; the subset promises about 120", TABLE.len());
    // The names the subset names in its description are there.
    for name in [
        "sum", "prod", "int", "lim", "infty", "partial", "nabla", "le", "ge", "ne", "approx", "equiv", "times", "cdot", "pm", "to", "Rightarrow", "in", "subset", "forall", "exists", "ldots",
    ] {
        assert!(math_symbols::lookup(name).is_some(), "\\{name} is in the table");
    }
}

#[test]
fn a_lower_case_greek_letter_is_italic_and_a_capital_one_is_upright() {
    let alpha = laid(r"\alpha", false);
    assert_eq!(at(&alpha, "\u{3b1}").3, Face::Italic);
    let gamma = laid(r"\Gamma", false);
    assert_eq!(at(&gamma, "\u{393}").3, Face::Roman);
    // A letter typed as it is reads the same.
    let typed = laid("\u{3b1} \u{2264} \u{3b2}", false);
    assert_eq!(at(&typed, "\u{3b1}").3, Face::Italic);
    assert_eq!(at(&typed, "\u{2264}").3, Face::Roman);
}

#[test]
fn the_double_struck_and_script_alphabets_are_the_one_character_of_unicode_that_has_the_look() {
    assert_eq!(math_symbols::double_struck('R'), Some('\u{211d}'));
    assert_eq!(math_symbols::double_struck('A'), Some('\u{1d538}'));
    assert_eq!(math_symbols::double_struck('1'), Some('\u{1d7d9}'));
    assert_eq!(math_symbols::script('L'), Some('\u{2112}'));
    assert_eq!(math_symbols::script('A'), Some('\u{1d49c}'));
    assert_eq!(math_symbols::script('a'), None, "a small letter has no script in the subset");
    let blackboard = laid(r"x \in \mathbb{R}", false);
    at(&blackboard, "\u{211d}");
    at(&laid(r"\mathcal{L}", false), "\u{2112}");
}

// ---- what is read ----------------------------------------------------------------------------------------------------------

/// What a model writes, and what the subset reads whole.
const UNDERSTOOD: &[&str] = &[
    r"x^2 + y^2 = z^2",
    r"\frac{a}{b}",
    r"\frac12",
    r"\dfrac{1}{2} + \tfrac{1}{3}",
    r"\sqrt{x}",
    r"\sqrt[3]{x + 1}",
    r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
    r"\prod_{k=1}^{n} k",
    r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}",
    r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
    r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}",
    r"a_{i}^{2} + b_{i_j}",
    r"\binom{n}{k} = \frac{n!}{k!(n-k)!}",
    r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
    r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}",
    r"\begin{vmatrix} a & b \\ c & d \end{vmatrix} = ad - bc",
    r"\begin{cases} 1 & x > 0 \\ 0 & \text{otherwise} \end{cases}",
    r"\begin{aligned} a &= b + c \\ &= d \end{aligned}",
    r"\left( \frac{a}{b} \right)^2",
    r"\left\{ x \in \mathbb{R} \right\}",
    r"\text{if } x > 0 \text{ then } y",
    r"\mathbf{v} \cdot \mathbf{w} = \|v\| \|w\| \cos\theta",
    r"\overline{AB} \perp \hat{n}, \vec{v}, \dot{x}, \ddot{x}, \tilde{x}, \bar{x}, \underline{y}",
    r"\forall \epsilon > 0\ \exists \delta > 0",
    r"\alpha, \beta, \Gamma, \Omega",
    r"\mathcal{L}(\theta) = -\sum_i \log p_\theta(y_i \mid x_i)",
    r"\operatorname{argmax}_x f(x)",
    r"3.14 \approx \pi",
    r"\mathrm{d}x",
    r"\nabla \cdot \mathbf{E} = \frac{\rho}{\varepsilon_0}",
    r"A \subseteq B \Rightarrow A \cap B = A",
    r"x \le y \ne z \ge w \equiv v",
    r"1 \ldots n",
];

#[test]
fn what_a_model_writes_is_read_whole() {
    for source in UNDERSTOOD {
        if let Err(why) = parse(source) {
            panic!("{source:?} is understood: {why}");
        }
        assert!(typeset(source, false, &Table).is_ok());
        assert!(typeset(source, true, &Table).is_ok());
    }
}

/// What is refused, whole, and why. A formula with a part that is not understood is shown as its source and never as part of a formula.
#[test]
fn what_is_not_understood_is_refused_whole() {
    let long = "x+".repeat(MOST_CHARS / 2) + "y";
    let deep = format!("{}x{}", "{".repeat(MOST_DEPTH + 1), "}".repeat(MOST_DEPTH + 1));
    let deep_scripts = format!("x{}", "^{x".repeat(MOST_DEPTH + 1) + &"}".repeat(MOST_DEPTH + 1));
    let table: Vec<(String, Refused)> = vec![
        (String::new(), Refused::Empty),
        ("   \n ".to_string(), Refused::Empty),
        ("{}".to_string(), Refused::Empty),
        (r"\foo".to_string(), Refused::Unknown("\\foo".to_string())),
        (r"x + \unknowncommand{y}".to_string(), Refused::Unknown("\\unknowncommand".to_string())),
        (r"\begin{tabular} a \end{tabular}".to_string(), Refused::Unknown("\\begin{tabular}".to_string())),
        // `\displaystyle` was refused here before the styles were read; a command that sets a colour is still not in the subset.
        (r"\color{red} x".to_string(), Refused::Unknown("\\color".to_string())),
        (r"x \\ y".to_string(), Refused::Unknown("\\\\".to_string())),
        (r"a & b".to_string(), Refused::Unknown("&".to_string())),
        (r"50% of x".to_string(), Refused::Unknown("%".to_string())),
        (r"a $ b".to_string(), Refused::Unknown("$".to_string())),
        (r"a~b".to_string(), Refused::Unknown("~".to_string())),
        (r"a # b".to_string(), Refused::Unknown("#".to_string())),
        ("a `b` c".to_string(), Refused::Unknown("`".to_string())),
        (r"{x".to_string(), Refused::Unbalanced),
        (r"x}".to_string(), Refused::Unbalanced),
        (r"\frac{a}{b".to_string(), Refused::Unbalanced),
        (r"\left( x".to_string(), Refused::Unbalanced),
        (r"x \right)".to_string(), Refused::Unbalanced),
        (r"\begin{pmatrix} 1 & 2".to_string(), Refused::Unbalanced),
        (r"\begin{pmatrix} 1 \end{bmatrix}".to_string(), Refused::Unbalanced),
        (r"\end{pmatrix}".to_string(), Refused::Unbalanced),
        (r"\sqrt[3{x}".to_string(), Refused::Unbalanced),
        (r"\frac{a}".to_string(), Refused::Missing),
        (r"x^".to_string(), Refused::Missing),
        (r"\sqrt".to_string(), Refused::Missing),
        (r"x\".to_string(), Refused::Missing),
        (r"x^2^3".to_string(), Refused::Double),
        (r"x_1_2".to_string(), Refused::Double),
        (r"x^2'".to_string(), Refused::Double),
        (r"\left( a \middle| b \right)".to_string(), Refused::Unknown("\\middle".to_string())),
        (r"\left) x \right(".to_string(), Refused::Unknown(")".to_string())),
        (r"\left\foo x \right)".to_string(), Refused::Unknown("foo".to_string())),
        (r"\mathbb{\alpha}".to_string(), Refused::Unknown("a letter that the alphabet has not".to_string())),
        (r"\mathbb{\frac{a}{b}}".to_string(), Refused::Unknown("a thing that is not a letter in an alphabet".to_string())),
        (r"\mathcal{a}".to_string(), Refused::Unknown("a letter that the alphabet has not".to_string())),
        (r"\text{a \& b}".to_string(), Refused::Unknown("a command in words".to_string())),
        (r"\text{a ^ b}".to_string(), Refused::Unknown("a command in words".to_string())),
        (r"\operatorname{a b}".to_string(), Refused::Unknown("\\operatorname{a b}".to_string())),
        ("x\u{0}y".to_string(), Refused::Unknown("a control character".to_string())),
        (long, Refused::TooLong),
        (deep, Refused::TooDeep),
        (deep_scripts, Refused::TooDeep),
        (format!("\\begin{{matrix}} {} \\end{{matrix}}", "a \\\\ ".repeat(30)), Refused::Grid),
        (format!("\\begin{{matrix}} {} \\end{{matrix}}", "a & ".repeat(14) + "a"), Refused::Grid),
    ];
    for (source, why) in table {
        let shown: String = source.chars().take(60).collect();
        assert_eq!(parse(&source).err(), Some(why.clone()), "{shown:?} is refused as {why:?}");
        assert!(typeset(&source, true, &Table).is_err(), "{shown:?} has no layout");
        assert!(typeset(&source, false, &Table).is_err(), "{shown:?} has no layout in a line either");
        assert!(!why.to_string().is_empty());
        assert!(inline_width(&source).is_none());
    }
}

#[test]
fn the_most_that_is_read_is_read_and_a_character_more_is_not() {
    let fits = "x+".repeat(MOST_CHARS / 2 - 1) + "yy";
    assert_eq!(fits.chars().count(), MOST_CHARS);
    assert!(parse(&fits).is_ok(), "{MOST_CHARS} characters are read");
    assert_eq!(parse(&(fits + "z")).err(), Some(Refused::TooLong), "{} are not", MOST_CHARS + 1);
    // Long in bytes and short in characters: the count is of characters.
    assert!(parse(&"\u{3b1}".repeat(MOST_CHARS)).is_ok());
    assert_eq!(parse(&"\u{3b1}".repeat(MOST_CHARS + 1)).err(), Some(Refused::TooLong));
    // The depth: eight deep is read, nine is not.
    let nest = |deep: usize| format!("{}x{}", "{".repeat(deep), "}".repeat(deep));
    assert!(parse(&nest(MOST_DEPTH)).is_ok());
    assert_eq!(parse(&nest(MOST_DEPTH + 1)).err(), Some(Refused::TooDeep));
    // Scripts in scripts: the eighth is the last.
    let scripts = |deep: usize| format!("x{}{}", "^{x".repeat(deep), "}".repeat(deep));
    assert!(parse(&scripts(MOST_DEPTH)).is_ok());
    assert_eq!(parse(&scripts(MOST_DEPTH + 1)).err(), Some(Refused::TooDeep));
}

#[test]
fn a_digit_run_is_one_thing_and_a_bare_digit_after_a_command_is_one_digit() {
    assert_eq!(texts(&laid("3.14", false)).len(), 1);
    assert_eq!(texts(&laid("12", false))[0].0, "12");
    // A comma between digits is a mark between three things, as it is in TeX.
    assert_eq!(texts(&laid("1,000", false)).iter().map(|text| text.0.clone()).collect::<Vec<_>>(), vec!["1", ",", "000"]);
    // `\frac12` is a half, and `\frac{12}{3}` is not.
    let half = laid(r"\frac12", false);
    assert_eq!(texts(&half).iter().map(|text| text.0.clone()).collect::<Vec<_>>(), vec!["1", "2"]);
    assert!(matches!(parse(r"\frac12").ok(), Some(Tex::Row(items)) if matches!(items.as_slice(), [Tex::Frac { .. }])));
}

#[test]
fn primes_are_a_superscript_that_a_power_may_join() {
    let (_, y, scale, _) = at(&laid("f'", false), "\u{2032}");
    assert!(y < 0.0 && scale < 1.0, "a prime is a small mark above the line");
    at(&laid("f''", false), "\u{2033}");
    at(&laid("f'''", false), "\u{2034}");
    assert!(parse("f'^2").is_ok(), "f'^2 is a prime and a 2 on one superscript");
    assert_eq!(parse("f^2'").err(), Some(Refused::Double));
}

#[test]
fn the_font_commands_set_the_face_of_what_they_hold() {
    let bold = laid(r"\mathbf{x} + y", false);
    assert_eq!(at(&bold, "x").3, Face::Bold);
    assert_eq!(at(&bold, "y").3, Face::Italic);
    let upright = laid(r"\mathrm{d}x", false);
    assert_eq!(at(&upright, "d").3, Face::Roman);
    assert_eq!(at(&upright, "x").3, Face::Italic);
    let words = laid(r"\text{if } x", false);
    assert_eq!(at(&words, "if ").3, Face::Roman);
    // A digit and the name of a function are upright without being asked.
    assert_eq!(at(&laid("2", false), "2").3, Face::Roman);
    assert_eq!(at(&laid(r"\sin x", false), "sin").3, Face::Roman);
}

// ---- the spaces ------------------------------------------------------------------------------------------------------------

#[test]
fn a_binary_operator_has_a_medium_space_on_each_side_and_a_relation_a_thick_one() {
    let sum = laid("a+b", false);
    let (a, plus, b) = (at(&sum, "a").0, at(&sum, "+").0, at(&sum, "b").0);
    close(a, 0.0);
    close(plus, 0.5 + MEDIUM);
    close(b, 0.5 + MEDIUM + 0.6 + MEDIUM);
    let equal = laid("a=b", false);
    close(at(&equal, "=").0, 0.5 + THICK);
    close(at(&equal, "b").0, 0.5 + THICK + 0.6 + THICK);
    // A punctuation mark has a thin space after it and none before it.
    let comma = laid("a,b", false);
    close(at(&comma, ",").0, 0.5);
    close(at(&comma, "b").0, 0.5 + 0.28 + THIN);
}

#[test]
fn a_sign_with_nothing_to_work_on_is_not_spaced_as_an_operator() {
    // At the start of a row, after a relation and after an opening, a minus is the sign of a number.
    let first = laid("-x", false);
    close(at(&first, "x").0, 0.6);
    let after_relation = laid("a=-b", false);
    let (equals, minus, b) = (at(&after_relation, "="), at(&after_relation, "\u{2212}"), at(&after_relation, "b"));
    close(equals.0, 0.5 + THICK);
    close(minus.0 - equals.0, 0.6 + THICK);
    close(b.0 - minus.0, 0.6);
    let after_opening = laid("(-1)", false);
    close(at(&after_opening, "1").0, at(&after_opening, "\u{2212}").0 + 0.6);
    // An operator before a relation, a closing or the end has nothing after it to work on either.
    let at_the_end = laid("a+", false);
    close(at(&at_the_end, "+").0, 0.5);
    let before_relation = laid("a+=b", false);
    close(at(&before_relation, "+").0, 0.5);
}

#[test]
fn what_is_in_a_script_has_no_spaces_round_its_operators() {
    let script = laid("x^{a+b}", false);
    let (a, plus, b) = (at(&script, "a"), at(&script, "+"), at(&script, "b"));
    close(plus.0 - a.0, 0.5 * 0.7);
    close(b.0 - plus.0, 0.6 * 0.7);
    // A function name keeps its thin space in a script: it is not one of the spaces that go.
    let name = laid(r"x^{\sin y}", false);
    close(at(&name, "y").0 - at(&name, "sin").0, 1.28 * 0.7 + THIN * 0.7);
}

#[test]
fn a_typed_symbol_is_spaced_as_the_name_that_draws_as_it() {
    let typed = laid("a \u{2264} b", false);
    close(at(&typed, "\u{2264}").0, 0.5 + THICK);
    let named = laid(r"a \le b", false);
    close(at(&named, "\u{2264}").0, 0.5 + THICK);
}

// ---- scripts ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_superscript_is_raised_and_a_subscript_lowered_by_the_rules_of_tex() {
    let power = laid("x^2", false);
    let (x, y, scale, _) = at(&power, "2");
    close(x, 0.5);
    close(y, -0.363);
    close(scale, 0.7);
    // In a display the power is raised further.
    close(at(&laid("x^2", true), "2").1, -0.413);
    let index = laid("x_2", false);
    close(at(&index, "2").1, 0.15);
    // Both: the subscript goes down far enough to leave room, the superscript is not lowered.
    let both = laid("x_i^2", false);
    let (sup, sub) = (at(&both, "2"), at(&both, "i"));
    assert!(sup.1 < -0.3 && sub.1 > 0.2, "the two stand apart: {sup:?} {sub:?}");
    close(sup.0, sub.0);
    // The formula is as wide as the base and the widest script, and a little over.
    close(both.width, 0.5 + 0.5 * 0.7 + 0.05);
}

#[test]
fn a_script_of_a_script_is_smaller_again() {
    let nested = laid("x^{y^z}", false);
    close(at(&nested, "y").2, 0.7);
    close(at(&nested, "z").2, 0.5);
    assert!(at(&nested, "z").1 < at(&nested, "y").1, "the second power is above the first");
}

#[test]
fn a_script_on_a_box_stands_by_the_box_and_not_by_a_letter() {
    // The base of the power is a group that has a height: the power is raised past its top by less than the height.
    let power = laid(r"{(\frac{a}{b})}^2", false);
    let two = at(&power, "2");
    assert!(two.1 < -0.363, "the power of a tall base is higher than the power of a letter: {two:?}");
}

#[test]
fn the_ascent_and_the_descent_hold_everything_that_is_drawn() {
    for source in UNDERSTOOD {
        for display in [false, true] {
            let laid = laid(source, display);
            assert!(laid.width.is_finite() && laid.ascent.is_finite() && laid.descent.is_finite(), "{source}: finite");
            assert!(laid.width > 0.0 && laid.ascent >= 0.0 && laid.descent >= 0.0, "{source}: a box");
            for item in &laid.items {
                match item {
                    Item::Text { x, y, scale, .. } => {
                        assert!(*x >= -1e-3 && *x <= laid.width + 1e-3, "{source}: text at {x} of {}", laid.width);
                        assert!(*y >= -laid.ascent - 1e-3 && *y <= laid.descent + 1e-3, "{source}: baseline {y} in {}..{}", -laid.ascent, laid.descent);
                        assert!(*scale > 0.0 && *scale <= 1.5);
                    }
                    Item::Rule { x, y, w, h } => {
                        assert!(*x >= -1e-3 && x + w <= laid.width + 1e-3, "{source}: a rule at {x}..{} of {}", x + w, laid.width);
                        assert!(*y >= -laid.ascent - 1e-3 && y + h <= laid.descent + 1e-3, "{source}: a rule at {y} of {}..{}", -laid.ascent, laid.descent);
                    }
                    Item::Line { points, width } => {
                        assert!(*width > 0.0 && points.len() >= 2);
                        for (x, y) in points {
                            assert!(*x >= -1e-3 && *x <= laid.width + 1e-3, "{source}: a stroke at {x} of {}", laid.width);
                            assert!(*y >= -laid.ascent - 1e-3 && *y <= laid.descent + 1e-3, "{source}: a stroke at {y} of {}..{}", -laid.ascent, laid.descent);
                        }
                    }
                    Item::Dot { x, y, r } => {
                        assert!(*x >= -1e-3 && *x <= laid.width + 1e-3 && *r > 0.0);
                        assert!(*y - r >= -laid.ascent - 1e-3);
                    }
                }
            }
        }
    }
}

// ---- fractions, roots, limits, fences, grids, accents ----------------------------------------------------------------------

#[test]
fn a_fraction_has_its_top_over_its_bar_over_its_bottom_and_the_bar_is_as_wide_as_the_wider() {
    let text = laid(r"\frac{a}{b}", false);
    let (top, bottom) = (at(&text, "a"), at(&text, "b"));
    close(top.1, -0.394);
    close(bottom.1, 0.345);
    close(top.2, 0.7);
    let bar = rules(&text);
    assert_eq!(bar.len(), 1);
    let (x, y, w, h) = bar[0];
    close(y, -(0.25 + 0.02));
    close(h, 0.04);
    close(w, 0.35);
    close(x, 0.05);
    close(text.width, 0.35 + 0.1);
    // In a display the top and the bottom are as large as the text and further from the bar.
    let display = laid(r"\frac{a}{b}", true);
    close(at(&display, "a").1, -0.677);
    close(at(&display, "b").1, 0.686);
    close(at(&display, "a").2, 1.0);
    // The wider part decides the bar, and the other is centred under or over it.
    let uneven = laid(r"\frac{abc}{d}", false);
    close(rules(&uneven)[0].2, 1.5 * 0.7);
    close(at(&uneven, "d").0, 0.05 + (1.5 * 0.7 - 0.5 * 0.7) / 2.0);
}

#[test]
fn a_binomial_has_no_bar_and_stands_in_parentheses() {
    let binom = laid(r"\binom{n}{k}", false);
    assert!(rules(&binom).is_empty(), "a binomial has no bar");
    let (n, k) = (at(&binom, "n"), at(&binom, "k"));
    assert!(n.1 < 0.0 && k.1 > 0.0);
    assert!(texts(&binom).iter().any(|text| text.0 == "(") || !lines(&binom).is_empty(), "the parentheses are drawn");
}

#[test]
fn a_root_clears_what_it_covers_and_its_bar_goes_over_all_of_it() {
    let root = laid(r"\sqrt{x+1}", false);
    let (x, _, _, _) = at(&root, "x");
    let bar = rules(&root);
    assert_eq!(bar.len(), 1);
    let (bar_x, bar_y, bar_w, bar_h) = bar[0];
    let (last, ..) = at(&root, "1");
    assert!(bar_x <= x + 1e-3, "the bar begins before the body does");
    assert!(bar_x + bar_w >= last + 0.5 - 1e-3, "and ends after it");
    assert!(bar_y + bar_h <= -0.46 - 1e-3, "and stands clear above it: {bar_y}");
    assert_eq!(lines(&root).len(), 3, "the sign is a tail, a heavy stroke and a long one");
    // The sign reaches the bar.
    let last_stroke = lines(&root).pop().unwrap_or_default();
    close(last_stroke.last().map_or(0.0, |point| point.0), bar_x);
    assert!(root.ascent >= -bar_y - 1e-3);
}

#[test]
fn the_index_of_a_root_stands_up_on_the_left_of_the_sign_and_is_small() {
    let root = laid(r"\sqrt[3]{x}", false);
    let (index_x, index_y, index_scale, _) = at(&root, "3");
    let (body_x, ..) = at(&root, "x");
    assert!(index_x < body_x && index_y < 0.0);
    close(index_scale, 0.5);
}

#[test]
fn the_limits_of_a_sum_stand_over_and_under_it_in_a_display_and_at_its_side_in_a_line() {
    let display = laid(r"\sum_{i=1}^{n}", true);
    let (sum, top, bottom) = (at(&display, "\u{2211}"), at(&display, "n"), at(&display, "i"));
    assert!(top.1 < sum.1 && bottom.1 > sum.1, "the top is over the sign and the bottom under it");
    close(sum.2, 1.4);
    let centre = |x: f32, width: f32| x + width / 2.0;
    close(centre(top.0, 0.5 * 0.7), display.width / 2.0);
    close(centre(sum.0, 0.65 * 1.4), display.width / 2.0);
    // In a line the sign is as large as the letters and the limits are at its right.
    let line = laid(r"\sum_{i=1}^{n}", false);
    let (sum, top, bottom) = (at(&line, "\u{2211}"), at(&line, "n"), at(&line, "i"));
    close(sum.2, 1.0);
    assert!(top.0 >= sum.0 + 0.65 - 1e-3 && bottom.0 >= sum.0 + 0.65 - 1e-3, "the scripts are at the right of the sign");
    assert!(top.1 < bottom.1);
    // An integral keeps its scripts at its side in a display too.
    let integral = laid(r"\int_0^1", true);
    let (sign, top, bottom) = (at(&integral, "\u{222b}"), at(&integral, "1"), at(&integral, "0"));
    assert!(top.0 >= sign.0 + 0.65 * 1.4 - 1e-3 && bottom.0 >= sign.0 + 0.65 * 1.4 - 1e-3);
    // A limit has the thing it goes to under it in a display, and not in a line.
    let lim = laid(r"\lim_{x \to 0}", true);
    assert!(at(&lim, "x").1 > at(&lim, "lim").1);
    assert!(at(&laid(r"\lim_{x \to 0}", false), "x").0 > at(&laid(r"\lim_{x \to 0}", false), "lim").0);
}

#[test]
fn a_delimiter_is_the_character_when_it_holds_a_line_and_is_drawn_when_it_holds_more() {
    let small = laid(r"\left( x \right)", false);
    assert!(texts(&small).iter().any(|text| text.0 == "(") && texts(&small).iter().any(|text| text.0 == ")"));
    assert!(lines(&small).is_empty());
    let tall = laid(r"\left( \frac{a}{b} \right)", true);
    assert!(!texts(&tall).iter().any(|text| text.0 == "("), "a tall one is not the character");
    let strokes = lines(&tall);
    assert_eq!(strokes.len(), 2, "one stroke for each side");
    // It is nine tenths of what it holds, as TeX makes it, and is centred on the axis.
    let high = strokes.iter().flatten().map(|point| point.1).fold(f32::MAX, f32::min);
    let low = strokes.iter().flatten().map(|point| point.1).fold(f32::MIN, f32::max);
    assert!(low - high >= 0.9 * (tall.ascent + tall.descent) - 1e-3, "the strokes go from {high} to {low} for a body of {}", tall.ascent + tall.descent);
    close((high + low) / 2.0, -0.25);
    // The two sides are mirrors: the left one opens to the right and the right one to the left.
    let (left, right) = (&strokes[0], &strokes[1]);
    assert!(left[0].0 > left[left.len() / 2].0, "the left one bends out to the left");
    assert!(right[0].0 < right[right.len() / 2].0, "the right one bends out to the right");
}

#[test]
fn a_matrix_has_its_columns_under_each_other_and_a_row_every_line_and_a_fifth() {
    let matrix = laid(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", false);
    let (a, b, c, d) = (at(&matrix, "a"), at(&matrix, "b"), at(&matrix, "c"), at(&matrix, "d"));
    close(a.0, c.0);
    close(b.0, d.0);
    close(c.1 - a.1, 1.2);
    close(d.1 - b.1, 1.2);
    // A quad between the columns, and the delimiters drawn round it.
    close(b.0 - a.0, 0.5 + 1.0);
    assert_eq!(lines(&matrix).len(), 2);
    // The grid is centred on the axis: two rows of a line and a fifth, which is 2.4 em, from 1.45 above the baseline to 0.95 under it.
    close(matrix.ascent, 1.45);
    close(matrix.descent, 0.95);
    // A cell narrower than its column is centred in it.
    let uneven = laid(r"\begin{matrix} a & b \\ \text{cc} & d \end{matrix}", false);
    close(at(&uneven, "a").0, 0.25);
    close(at(&uneven, "cc").0, 0.0);
}

#[test]
fn cases_are_left_aligned_after_a_brace_and_an_aligned_chain_has_its_signs_in_a_line() {
    let cases = laid(r"\begin{cases} a & x > 0 \\ b & \text{otherwise} \end{cases}", false);
    close(at(&cases, "a").0, at(&cases, "b").0);
    close(at(&cases, "x").0, at(&cases, "otherwise").0);
    assert_eq!(lines(&cases).len(), 1, "a brace on the left and nothing on the right");
    let chain = laid(r"\begin{aligned} a &= b + c \\ &= d \end{aligned}", true);
    let signs: Vec<f32> = texts(&chain).into_iter().filter(|text| text.0 == "=").map(|text| text.1).collect();
    assert_eq!(signs.len(), 2);
    close(signs[0], signs[1]);
    assert!(at(&chain, "a").0 < signs[0], "the first cell is at the left of the sign");
}

#[test]
fn an_accent_is_a_bar_a_stroke_or_a_dot_over_or_under_what_it_holds() {
    let over = laid(r"\overline{x}", false);
    let bar = rules(&over)[0];
    assert!(bar.1 < -0.46 && (bar.2 - 0.5).abs() < 1e-3, "{bar:?}");
    let under = laid(r"\underline{x}", false);
    assert!(rules(&under)[0].1 > 0.0 && under.descent > 0.0);
    assert_eq!(lines(&laid(r"\hat{x}", false))[0].len(), 3, "a hat is a point between two feet");
    assert_eq!(lines(&laid(r"\vec{v}", false)).len(), 2, "an arrow is a shaft and a head");
    assert_eq!(lines(&laid(r"\tilde{x}", false))[0].len(), 13);
    assert_eq!(laid(r"\dot{x}", false).items.iter().filter(|item| matches!(item, Item::Dot { .. })).count(), 1);
    assert_eq!(laid(r"\ddot{x}", false).items.iter().filter(|item| matches!(item, Item::Dot { .. })).count(), 2);
    assert_eq!(rules(&laid(r"\bar{x}", false)).len(), 1);
    // The mark is over the letter, not beside it, and the box reaches over it.
    assert!(laid(r"\hat{x}", false).ascent > laid("x", false).ascent);
}

#[test]
fn a_function_name_has_a_thin_space_before_what_it_is_applied_to() {
    let sine = laid(r"\sin x", false);
    close(at(&sine, "x").0, 1.28 + THIN);
    // The space after a name that has a script is after the script.
    let squared = laid(r"\sin^2 x", false);
    assert!(at(&squared, "x").0 > at(&squared, "2").0);
}

#[test]
fn spaces_in_the_source_are_nothing_and_the_spaces_of_tex_are_what_they_say() {
    close(laid("a b", false).width, laid("ab", false).width);
    close(laid(r"a\,b", false).width - laid("ab", false).width, THIN);
    close(laid(r"a\;b", false).width - laid("ab", false).width, THICK);
    close(laid(r"a\quad b", false).width - laid("ab", false).width, 1.0);
    close(laid(r"a\qquad b", false).width - laid("ab", false).width, 2.0);
    // A negative space does not take a formula to the left of its own edge.
    assert!(laid(r"\!a", false).width >= 0.0);
}

#[test]
fn the_width_of_an_inline_formula_is_a_guess_that_a_long_one_fails() {
    assert!(inline_width("x^2").is_some_and(|width| width < 2.0));
    let long = (0..40).map(|n| format!("a_{n}")).collect::<Vec<_>>().join(" + ");
    assert!(inline_width(&long).is_some_and(|width| width > 30.0), "forty terms are wider than thirty ems");
    assert_eq!(inline_width(r"\unknown"), None);
}

#[test]
fn a_group_is_an_ordinary_thing_and_a_fraction_an_inner_one() {
    assert_eq!(Tex::Row(Vec::new()).class(), Class::Ord);
    let fraction = parse(r"\frac{a}{b}").unwrap_or_else(|why| panic!("{why}"));
    let Tex::Row(items) = fraction else { panic!("a row") };
    assert_eq!(items[0].class(), Class::Inner);
    // So `2\frac12` has a thin space between the 2 and the fraction, and `a+\frac12` the medium one of the plus before it.
    let spaced = laid(r"2\frac12", false);
    close(at(&spaced, "2").0, 0.0);
    close(at(&spaced, "1").0, 0.5 + THIN + 0.05);
}

// ---- hostile ---------------------------------------------------------------------------------------------------------------

/// A small generator that gives the same inputs every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[(self.next() % from.len() as u64) as usize]
    }
}

const PIECES: &[&str] = &[
    "x", "y", "a", "1", "23", ".", "+", "-", "=", "<", ",", "(", ")", "[", "]", "|", "'", "{", "}", "^", "_", "&", "\\\\", " ", "\n", "\\frac", "\\sqrt", "\\sqrt[", "]", "\\left", "\\right", "\\left(", "\\right)", "\\left.", "\\right.",
    "\\sum", "\\int", "\\lim", "\\sin", "\\alpha", "\\Gamma", "\\infty", "\\le", "\\to", "\\cdot", "\\text{", "\\text{a b}", "\\mathbb{R}", "\\mathbb{", "\\mathbf{", "\\mathrm{", "\\mathcal{L}", "\\overline{", "\\hat{", "\\vec{", "\\binom{",
    "\\begin{pmatrix}", "\\end{pmatrix}", "\\begin{cases}", "\\end{cases}", "\\begin{aligned}", "\\end{aligned}", "\\begin{matrix}", "\\end{matrix}", "\\unknown", "\\displaystyle", "\\textstyle", "\\limits", "\\nolimits", "\\boxed{", "\\pmod{", "\\textbf{", "\\bmod", "\\", "%", "$", "~", "\u{3b1}", "\u{2264}", "\u{1f600}", "\u{0}", "\u{202e}", "e\u{301}",
];

#[test]
fn ten_thousand_random_inputs_never_panic_and_take_no_time() {
    // On a small stack, so that a depth that is not bounded would show: the bound is what keeps reading from taking the stack.
    let reader = std::thread::Builder::new().stack_size(1024 * 1024).spawn(|| {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
        let (mut understood, mut refused) = (0usize, 0usize);
        let started = std::time::Instant::now();
        let mut slowest = std::time::Duration::ZERO;
        for round in 0..10_000 {
            let pieces = 1 + (dice.next() % 40) as usize;
            let source: String = (0..pieces).map(|_| dice.pick(PIECES)).collect();
            let began = std::time::Instant::now();
            for display in [false, true] {
                match typeset(&source, display, &Table) {
                    Ok(laid) => {
                        assert!(laid.width.is_finite() && laid.ascent.is_finite() && laid.descent.is_finite(), "round {round}: {source:?}");
                        understood += 1;
                    }
                    Err(_) => refused += 1,
                }
            }
            slowest = slowest.max(began.elapsed());
        }
        (understood, refused, started.elapsed(), slowest)
    });
    let (understood, refused, took, slowest) = reader.expect("a thread with a small stack starts").join().expect("no input makes the model panic");
    eprintln!("random inputs: {understood} laid out, {refused} refused, {took:?} in all, the slowest {slowest:?}");
    assert!(understood > 50, "some of the inputs are formulas ({understood})");
    assert!(refused > 200, "and some are not ({refused})");
    assert!(took < std::time::Duration::from_secs(60), "ten thousand inputs took {took:?}");
    assert!(slowest < std::time::Duration::from_secs(1), "one input took {slowest:?}");
}

#[test]
fn inputs_made_to_hurt_are_refused_or_laid_out_at_once() {
    let started = std::time::Instant::now();
    let hostile = [
        "{".repeat(MOST_CHARS),
        "}".repeat(MOST_CHARS),
        "^".repeat(MOST_CHARS),
        "\\sqrt".repeat(MOST_CHARS / 5),
        "\\frac".repeat(MOST_CHARS / 5),
        "\\left(".repeat(MOST_CHARS / 6),
        "\\begin{matrix}".repeat(MOST_CHARS / 14),
        "\\displaystyle ".repeat(MOST_CHARS / 14),
        "\\boxed{".repeat(MOST_CHARS / 7),
        "\\sum\\limits".repeat(MOST_CHARS / 12),
        "x^{".repeat(MOST_CHARS / 3),
        "\\\\".repeat(MOST_CHARS / 2),
        "&".repeat(MOST_CHARS),
        "\\".repeat(MOST_CHARS),
        "\u{1f600}".repeat(MOST_CHARS),
        "\u{0}".repeat(100),
        format!("\\begin{{matrix}} {} \\end{{matrix}}", "a & ".repeat(11) + "a \\\\ "),
        format!("\\begin{{matrix}} {} \\end{{matrix}}", ("a & ".repeat(11) + "a \\\\ ").repeat(10)),
    ];
    for source in hostile {
        for display in [false, true] {
            if let Ok(laid) = typeset(&source, display, &Table) {
                assert!(laid.width.is_finite() && laid.ascent.is_finite());
            }
        }
    }
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(30)), "the hostile inputs took {:?}", started.elapsed());
    // Each of the plain ones above is refused and not guessed at.
    assert!(typeset(&"{".repeat(MOST_CHARS), false, &Table).is_err());
    assert!(typeset(&"\\sqrt".repeat(MOST_CHARS / 5), false, &Table).is_err());
    // A style said again and again is a nesting, and the nesting is bounded like any other.
    assert_eq!(typeset(&"\\displaystyle ".repeat(MOST_CHARS / 14), false, &Table).err(), Some(Refused::TooDeep));
}

// ---- what else a model writes ----------------------------------------------------------------------------------------------

#[test]
fn a_style_command_sets_the_rest_of_its_group_in_that_style() {
    // In a line a fraction is small. After `\displaystyle` it is the fraction of a display, as large and as far from its bar.
    let line = laid(r"\frac{a}{b}", false);
    let styled = laid(r"\displaystyle \frac{a}{b}", false);
    let display = laid(r"\frac{a}{b}", true);
    assert!(styled.ascent > line.ascent);
    close(styled.ascent, display.ascent);
    close(styled.descent, display.descent);
    close(at(&styled, "a").2, 1.0);
    // It holds to the end of the group it is in and no further.
    let grouped = laid(r"{\displaystyle \frac{a}{b}} \frac{c}{d}", false);
    close(at(&grouped, "a").2, 1.0);
    close(at(&grouped, "c").2, 0.7);
    // `\scriptstyle` is the smaller one, and a style with nothing to set it on is no formula.
    close(at(&laid(r"\scriptstyle x", false), "x").2, 0.7);
    assert_eq!(parse(r"\displaystyle"), Err(Refused::Empty));
    // A large operator is as large as in a display and has its limits over and under it.
    let sum = laid(r"\displaystyle \sum_{i=1}^{n} i", false);
    close(at(&sum, "\u{2211}").2, 1.4);
    assert!(at(&sum, "n").1 < at(&sum, "\u{2211}").1);
    // A style as the only thing in a script is not a formula (it has nothing to set).
    assert!(parse(r"x^\displaystyle").is_err());
}

#[test]
fn limits_and_nolimits_say_where_the_scripts_of_an_operator_stand() {
    // In a line `\limits` puts them over and under the sign, where a line would have them at its side.
    let plain = laid(r"\sum_{i=1}^{n}", false);
    let forced = laid(r"\sum\limits_{i=1}^{n}", false);
    let (side, over) = (at(&plain, "n"), at(&forced, "n"));
    assert!(over.0 < side.0, "the top is not at the right of the sign");
    assert!(at(&forced, "i").1 > at(&forced, "\u{2211}").1, "and the bottom is under it");
    close(at(&forced, "\u{2211}").2, 1.0);
    // In a display `\nolimits` keeps them at the side.
    let kept = laid(r"\sum\nolimits_{i=1}^{n}", true);
    let (sum, top) = (at(&kept, "\u{2211}"), at(&kept, "n"));
    assert!(top.0 >= sum.0 + 0.65 * 1.4 - 1e-3, "the top is at the right of the sign");
    // A name of a function has its limits under it too, and with no scripts there is nothing to place.
    assert!(at(&laid(r"\max\limits_{x}", false), "x").1 > at(&laid(r"\max\limits_{x}", false), "max").1);
    assert!(parse(r"\sum\limits x").is_ok());
    // What is not an operator has no limits, and a second word about them is refused.
    for refused in [r"x\limits^2", r"\sum\limits\limits^2", r"\sum\limits\nolimits_1"] {
        assert!(matches!(parse(refused), Err(Refused::Unknown(_))), "{refused:?}");
    }
}

#[test]
fn a_boxed_thing_has_a_frame_a_fifth_of_an_em_from_it() {
    let plain = laid("x", true);
    let boxed = laid(r"\boxed{x}", true);
    close(boxed.width, plain.width + 2.0 * (0.2 + 0.04));
    close(boxed.ascent, plain.ascent + 0.2 + 0.04);
    close(boxed.descent, plain.descent + 0.2 + 0.04);
    assert_eq!(rules(&boxed).len(), 4, "one rule on each side");
    for (x, y, w, h) in rules(&boxed) {
        assert!(x >= -1e-3 && x + w <= boxed.width + 1e-3 && y >= -boxed.ascent - 1e-3 && y + h <= boxed.descent + 1e-3, "({x}, {y}, {w}, {h}) lies in the box");
    }
    close(at(&boxed, "x").0, 0.24);
    // It is a thing like another: it takes scripts and sits in a sum.
    assert!(parse(r"\boxed{x = \frac{1}{2}}^2 + 1").is_ok());
    assert!(matches!(parse(r"\boxed"), Err(Refused::Missing)));
}

#[test]
fn the_other_names_that_a_model_reaches_for_are_there() {
    // The words of a text in a bold and in an italic face, and the two families that the Thread has no face for, set upright.
    assert_eq!(at(&laid(r"\textbf{ab c}", false), "ab c").3, Face::Bold);
    assert_eq!(at(&laid(r"\textit{ab c}", false), "ab c").3, Face::Italic);
    assert_eq!(at(&laid(r"\mathsf{T}", false), "T").3, Face::Roman);
    assert_eq!(at(&laid(r"\mathtt{x}", false), "x").3, Face::Roman);
    // `a \bmod b` is spaced as an operator; `\pmod` has its word and the number in parentheses, a quad after what is before it.
    let modulo = laid(r"a \bmod b", false);
    close(at(&modulo, "mod").0 - (at(&modulo, "a").0 + 0.5), MEDIUM);
    let pmod = laid(r"a \equiv b \pmod{n}", false);
    for word in ["(", "mod", "n", ")"] {
        at(&pmod, word);
    }
    assert!(at(&pmod, "(").0 - (at(&pmod, "b").0 + 0.5) >= 1.0 - 1e-3, "a quad before the parenthesis");
    assert_eq!(math_symbols::lookup("therefore").map(|entry| entry.kind), Some(Kind::Rel));
    assert_eq!(math_symbols::lookup("because").map(|entry| entry.kind), Some(Kind::Rel));
    // The environments of one displayed equation are a grid with nothing round it.
    for environment in ["equation", "equation*", "gather", "gather*", "split"] {
        let source = format!(r"\begin{{{environment}}} a = b \\ c = d \end{{{environment}}}");
        match parse(&source) {
            Ok(Tex::Row(items)) => assert!(matches!(items.as_slice(), [Tex::Grid { open: None, close: None, .. }]), "{environment}: {items:?}"),
            other => panic!("{environment}: {other:?}"),
        }
    }
}
