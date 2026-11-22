//! A number of a colour sequence that has more digits than a number can hold (`ESC [ 99999999999 m`). The terminal that the same bytes go to clamps it (a parameter of the parser
//! stops at its highest) and finds no code in it, so it is let go; the card reads it the same, and does not put everything back as `0` does.

use super::*;

const ESC: &str = "\u{1b}";

fn style_of(sequence: &str) -> Style {
    let mut style = Style::default();
    style.apply(&numbers_of(sequence));
    style
}

#[test]
fn a_number_with_more_digits_than_a_number_holds_is_no_code_and_leaves_the_style_as_it_is() {
    let bold_red = Style { bold: true, fg: Fg::Ansi(1), ..Style::default() };
    for long in ["99999999999", "4294967296", "18446744073709551616", "999999999999999999999999999999"] {
        let mut style = bold_red;
        style.apply(&numbers_of(&format!("{ESC}[{long}m")));
        assert_eq!(style, bold_red, "{long} alone is no reset");
        assert_eq!(style_of(&format!("{ESC}[1;31;{long}m")), bold_red, "{long} after the codes they set");
        assert_eq!(style_of(&format!("{ESC}[{long};1;31m")), bold_red, "{long} before the codes");
        assert_eq!(style_of(&format!("{ESC}[1;31;{long};4m")), Style { underline: true, ..bold_red }, "{long} between the codes");
    }
}

#[test]
fn a_number_of_a_colour_that_is_too_long_is_no_colour() {
    for long in ["99999999999", "4294967296"] {
        assert_eq!(style_of(&format!("{ESC}[38;5;{long}m")).fg, Fg::Plain, "{long} for the palette");
        assert_eq!(style_of(&format!("{ESC}[38;2;{long};0;0m")).fg, Fg::Plain, "{long} for red");
        assert_eq!(style_of(&format!("{ESC}[38;2;0;0;{long}m")).fg, Fg::Plain, "{long} for blue");
        assert_eq!(style_of(&format!("{ESC}[38:5:{long}m")).fg, Fg::Plain, "{long} for the palette, with colons");
        assert_eq!(style_of(&format!("{ESC}[38:2::0:{long}:0m")).fg, Fg::Plain, "{long} for green, with colons");
    }
}

#[test]
fn the_colours_of_a_line_go_on_past_a_number_that_is_too_long() {
    let lines = inked_lines(&format!("{ESC}[1;31mred {ESC}[99999999999mstill red{ESC}[0m plain"));
    assert_eq!(lines.len(), 1);
    let bold_red = Style { bold: true, fg: Fg::Ansi(1), ..Style::default() };
    assert_eq!(lines[0].text, "red still red plain");
    assert_eq!(lines[0].runs, [(0, 4, bold_red), (4, 13, bold_red)], "both words are in the colour, whatever sits between them");
}
