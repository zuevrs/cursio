//! The words of a Thread as a view with the plugin of typeset math is given them (`math::inline_typeset`): a formula that is read whole and is short carries the writer's
//! own span in a code span that begins with the mark; every other formula is the code that `inline` makes; money is money; and `\(` with `\)` are the marks of a formula
//! only where it is typeset. Whatever the words are, no mark is left that the plugin cannot take.

use crate::chat_ui::math::{inline, inline_typeset};
use crate::chat_ui::math_draw::MARK;

/// The span as it stands in the words once it is marked.
fn marked(span: &str) -> String {
    format!("`{MARK}{span}`")
}

#[test]
fn a_formula_that_is_read_whole_carries_the_writers_own_span() {
    assert_eq!(inline_typeset(r"The area is $\pi r^2$ here."), format!("The area is {} here.", marked(r"$\pi r^2$")));
    assert_eq!(inline_typeset(r"$x$ and $y_1$"), format!("{} and {}", marked("$x$"), marked("$y_1$")));
    // Two dollar signs round a formula in a line are kept: the writer's span is what a selection copies.
    assert_eq!(inline_typeset(r"so $$a+b$$ it is"), format!("so {} it is", marked("$$a+b$$")));
    assert_eq!(inline_typeset(r"$\frac{a}{b}$"), marked(r"$\frac{a}{b}$"));
}

#[test]
fn a_pair_of_slash_brackets_is_a_formula_where_it_is_typeset() {
    assert_eq!(inline_typeset(r"We have \(x^2\) here."), format!("We have {} here.", marked(r"\(x^2\)")));
    assert_eq!(inline_typeset(r"\( x + y \) and $z$"), format!("{} and {}", marked(r"\( x + y \)"), marked("$z$")));
    // Not read whole: left in the words exactly as it was, so that the library sets it as it always did.
    for words in [r"We have \(\foo\) here.", r"An open \(x here.", r"An empty \(\) one.", r"A tick \(a`b\) there.", r"Alone \( x"] {
        assert_eq!(inline_typeset(words), words, "{words:?} is not changed");
    }
    // The words that `inline` has always given back are the same ones.
    assert_eq!(inline(r"We have \(x^2\) here."), r"We have \(x^2\) here.", "`inline` does not know the pair");
}

#[test]
fn a_formula_that_is_not_read_whole_is_the_code_that_inline_makes() {
    assert_eq!(inline_typeset(r"A command: $\foo{x}$ here."), r"A command: `\foo{x}` here.");
    assert_eq!(inline_typeset(r"Braces: $\frac{a$ and $b}$"), r"Braces: `\frac{a` and `b}`");
    assert_eq!(inline_typeset(r"A matrix $\begin{pmatrix} a$ that is open"), r"A matrix `\begin{pmatrix} a` that is open");
    // One that is read whole beside one that is not: only the first is marked.
    assert_eq!(inline_typeset(r"Both $x$ and $\bar$ now"), format!(r"Both {} and `\bar` now", marked("$x$")));
    for words in [r"A command: $\foo{x}$ here.", r"Braces: $\frac{a$ and $b}$"] {
        assert_eq!(inline_typeset(words), inline(words), "{words:?}: the code that `inline` makes");
    }
}

#[test]
fn money_and_shell_words_are_not_formulas() {
    for words in ["It costs $5 and $10 today.", "Set $HOME and $PATH first.", "Pay $5.", "a $ b $ c", "$$$", "it is 5$ or 6$ here"] {
        assert_eq!(inline_typeset(words), inline(words), "{words:?} is as it always was");
    }
    // A formula next to money is the formula, and the money is money.
    assert_eq!(inline_typeset("It costs $5 and $x$ is a variable."), format!("It costs $5 and {} is a variable.", marked("$x$")));
}

#[test]
fn a_formula_too_wide_for_a_line_is_the_code_that_wraps() {
    let wide = (1..=40).map(|n| format!("x_{{{n}}}")).collect::<Vec<_>>().join(" + ");
    let words = format!("A long one ${wide}$ in a line.");
    assert_eq!(inline_typeset(&words), inline(&words), "it is a code span, which breaks at the end of a line");
    let slash = format!(r"A long one \({wide}\) in a line.");
    assert_eq!(inline_typeset(&slash), slash, "and a pair of slash brackets is left in the words");
}

#[test]
fn what_a_code_span_or_an_address_holds_is_left_alone() {
    for words in ["The `$x$` is code.", "A [link]($x$) there.", "See https://example.com/$x$ now.", "In <https://a.b/$x$> too.", "Inside ``a $x$ b`` here."] {
        assert_eq!(inline_typeset(words), inline(words), "{words:?} is not touched");
    }
    assert_eq!(inline_typeset("Escaped \\$x\\$ here."), inline("Escaped \\$x\\$ here."));
}

#[test]
fn words_with_no_dollar_sign_and_no_slash_bracket_are_the_very_string() {
    let words = "Nothing here, only `code` and a [link](https://example.com).";
    assert!(matches!(inline_typeset(words), std::borrow::Cow::Borrowed(_)), "no allocation, so the library knows the same words again");
}

#[test]
fn a_formula_inside_another_is_left_to_the_one_that_opened_first() {
    // A dollar sign that is open takes the pair of slash brackets in it: the whole is one formula, and not read, so it is the code that it was.
    assert_eq!(inline_typeset(r"$a \(b\) c$"), inline(r"$a \(b\) c$"));
    // A pair of slash brackets that holds a dollar sign takes it: nothing of it opens another.
    assert_eq!(inline_typeset(r"\(a $ b\) and $c$"), format!(r"\(a $ b\) and {}", marked("$c$")));
}

/// A small generator of the same sequence every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

#[test]
fn no_words_make_a_mark_that_the_plugin_cannot_take_and_none_panic() {
    const PIECES: &[&str] = &["$", "$$", "\\(", "\\)", "\\", "\\\\", "`", "``", "x", "x^2", "\\frac{a}{b}", "\\foo", "{", "}", " ", "5", "$5", "a b", "[a](", ")", "<", ">", "https://x.y/", "\n", "é", "😀", "_"];
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..4_000 {
        let words: String = (0..1 + dice.next(24)).map(|_| PIECES[dice.next(PIECES.len())]).collect();
        let set = inline_typeset(&words);
        let old = inline(&words);
        // Every mark follows a tick and is followed by the writer's span: a dollar sign or a slash bracket.
        let chars: Vec<char> = set.chars().collect();
        for (at, ch) in chars.iter().enumerate() {
            if *ch == MARK {
                assert!(at > 0 && chars[at - 1] == '`', "{words:?} -> {set:?}: a mark has a tick before it");
                assert!(chars.get(at + 1).is_some_and(|next| *next == '$' || *next == '\\'), "{words:?} -> {set:?}: and the writer's span after it");
            }
        }
        // With no mark in it, the words are what `inline` gives, unless a pair of slash brackets was passed over.
        if !set.contains(MARK) && !words.contains("\\(") {
            assert_eq!(set, old, "{words:?}");
        }
    }
}
