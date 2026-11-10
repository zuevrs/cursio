//! Math in an answer (`build227`, L1): `$x$` and `$$ ... $$` printed as the source they were written in. A formula is now set as code: display math is the
//! card that a fence of `math` makes, inline math is inline code, and a line of money, of a shell variable or of a price is left as it is. The table is the
//! hostile text of twenty lines that a rule of "a dollar and a dollar" has to get right; what the rule is is in `chat_ui/math.rs`.

use super::*;
use crate::chat_ui::math::{MOST_DISPLAY, display, inline};
use std::borrow::Cow;

/// Each line of text that a hostile or an ordinary answer may hold, and what the window sets of it: a formula is code in ticks, and a dollar sign that is money, a
/// variable of a shell, a process number or the end of an address is left as it was written.
const LINES: &[(&str, &str)] = &[
    // What is math.
    (r"The area is $\pi r^2$ here.", r"The area is `\pi r^2` here."),
    ("Between $a$ and $b$.", "Between `a` and `b`."),
    ("A formula $5$ of one mark.", "A formula `5` of one mark."),
    ("- the value $x_i$ in a list", "- the value `x_i` in a list"),
    ("ünïcode $α+β$ ✓", "ünïcode `α+β` ✓"),
    ("The pid is `$$` and $x$ is math", "The pid is `$$` and `x` is math"),
    ("$$x^2$$ in a line of words", "`x^2` in a line of words"),
    ("[the $x$ here](https://example.com/$y$)", "[the `x` here](https://example.com/$y$)"),
    ("<span title=\"$a$ b\">x</span> $y$", "<span title=\"$a$ b\">x</span> `y`"),
    // What is money.
    ("It costs $5 and $10 in all.", "It costs $5 and $10 in all."),
    ("Pay $5.00 or $10.00.", "Pay $5.00 or $10.00."),
    ("from $1,000 to $2,000 a year", "from $1,000 to $2,000 a year"),
    ("a $ b $ c", "a $ b $ c"),
    // What is a variable of a shell, a process number or text in code.
    ("echo $HOME and $PATH", "echo $HOME and $PATH"),
    ("echo \"$HOME\"/bin and \"$PATH\"", "echo \"$HOME\"/bin and \"$PATH\""),
    ("Use `$x$` as it stands and `$$`", "Use `$x$` as it stands and `$$`"),
    // What is an address, a tag, a mark that is escaped, or a mark with nothing to close it.
    ("see https://example.com/$a$b for it", "see https://example.com/$a$b for it"),
    ("see <https://example.com/$a$> for it", "see <https://example.com/$a$> for it"),
    (r"An escaped \$x$ is money", r"An escaped \$x$ is money"),
    ("$x with no end", "$x with no end"),
    ("$$$x$$$ is no formula", "$$$x$$$ is no formula"),
    ("$x$$y$ is two runs", "$x$$y$ is two runs"),
];

#[test]
fn a_formula_is_code_and_money_a_variable_and_an_address_are_left_as_written() {
    for (said, set) in LINES {
        assert_eq!(&*inline(said), *set, "{said:?}");
    }
    assert!(LINES.len() >= 20, "the table is the twenty lines of text that the rule is held to");
}

#[test]
fn words_with_no_formula_are_the_very_words_that_were_given() {
    for words in ["no dollar here", "echo $HOME", "It costs $5 and $10", "a `$x$` b"] {
        assert!(matches!(inline(words), Cow::Borrowed(_)), "{words:?}");
    }
}

#[test]
fn code_of_every_kind_keeps_its_dollar_signs() {
    let fenced = "Words.\n\n```\n$x$ and $y$\n```\n\nAfter $z$.";
    assert_eq!(inline(fenced), "Words.\n\n```\n$x$ and $y$\n```\n\nAfter `z`.");
    let tilde = "~~~sh\necho $a$b\n~~~\n$c$";
    assert_eq!(inline(tilde), "~~~sh\necho $a$b\n~~~\n`c`");
    let indented = "A paragraph.\n\n    $x$ is a block of code\n\nand $y$";
    assert_eq!(inline(indented), "A paragraph.\n\n    $x$ is a block of code\n\nand `y`");
    let html = "<div>\n$x$\n</div>\n\n$y$ here";
    assert_eq!(inline(html), "<div>\n$x$\n</div>\n\n`y` here");
    // A span of code that runs over the end of a line holds its dollar signs too.
    let spanned = "a `code $x\nstill $y$ code` and $z$";
    assert_eq!(inline(spanned), "a `code $x\nstill $y$ code` and `z`");
}

#[test]
fn a_formula_does_not_run_over_the_end_of_a_line() {
    assert_eq!(inline("one $x\ny$ two"), "one $x\ny$ two");
    assert_eq!(inline("$a$\n$b$"), "`a`\n`b`");
}

/// `display` over the lines that follow the one asked about.
fn shown(text: &str) -> Option<(String, usize)> {
    let mut lines = text.lines().peekable();
    let first = lines.next()?;
    display(first, &lines)
}

#[test]
fn display_math_is_the_lines_between_two_double_dollars_or_a_line_that_is_all_of_it() {
    assert_eq!(shown("$$\nx^2 + y^2\n$$\nafter"), Some(("x^2 + y^2".to_string(), 2)));
    assert_eq!(shown("$$ x^2 $$"), Some(("x^2".to_string(), 0)));
    assert_eq!(shown("  $$x^2$$  "), Some(("x^2".to_string(), 0)));
    assert_eq!(shown("$$x^2\n+ y$$\nafter"), Some(("x^2\n+ y".to_string(), 1)));
    assert_eq!(shown("$$\n\\begin{aligned}\na &= b \\\\\nc &= d\n\\end{aligned}\n$$"), Some(("\\begin{aligned}\na &= b \\\\\nc &= d\n\\end{aligned}".to_string(), 5)));
}

#[test]
fn display_math_that_is_never_closed_or_is_broken_by_a_blank_line_is_words() {
    assert_eq!(shown("$$\nx^2\n\nmore words\n$$"), None);
    assert_eq!(shown("$$\nx^2\nand no end"), None);
    assert_eq!(shown("    $$\nx\n$$"), None, "four spaces make a block of code of it");
    assert_eq!(shown("$$ a $$ and $$ b $$"), None);
    assert_eq!(shown("$$$$"), None, "nothing between them");
    assert_eq!(shown("not $$ at the start\n$$"), None);
    let long: String = std::iter::once("$$".to_string()).chain((0..200).map(|n| format!("line {n}"))).collect::<Vec<_>>().join("\n");
    assert_eq!(shown(&long), None, "a `$$` that nothing closes within {MOST_DISPLAY} lines does not take the rest of the answer");
}

#[test]
fn display_math_in_an_answer_is_a_card_of_its_own_between_the_words() {
    let parts = blocks("Words before.\n\n$$\nx^2 + y^2\n$$\n\nWords after.");
    assert_eq!(parts.len(), 3, "{parts:?}");
    assert!(matches!(&parts[0], Block::Prose(words) if words == "Words before."), "{parts:?}");
    assert!(matches!(&parts[1], Block::Code { lang, code } if lang == "math" && code == "x^2 + y^2"), "{parts:?}");
    assert!(matches!(&parts[2], Block::Prose(words) if words == "Words after."), "{parts:?}");
    // The same lines inside a fence are code that says what it says, and money over two lines is words.
    let fenced = blocks("```\n$$\nx\n$$\n```");
    assert!(matches!(&fenced[..], [Block::Code { lang, code }] if lang.is_empty() && code == "$$\nx\n$$"), "{fenced:?}");
    let money = blocks("It costs $$5\nor $$6.");
    assert!(matches!(&money[..], [Block::Prose(_)]), "{money:?}");
}
