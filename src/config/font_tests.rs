//! The size of the text in the config file. TOML has `nan` and `inf`, and `clamp` hands a NaN on as it is, so a size that was no number
//! reached the window as one: the line height beside it was put right (`font.line_height = nan` is the old line) and the size was not.

use super::*;

fn size_of(text: &str) -> f32 {
    Config::parse(&format!("[font]\nsize = {text}")).unwrap().font.size
}

#[test]
fn a_font_size_that_is_not_a_number_is_the_usual_one_and_one_out_of_its_range_is_held_in_it() {
    let usual = Config::default().font.size;
    assert!(usual.is_finite() && (6.0..=72.0).contains(&usual), "the usual size is a size: {usual}");
    for text in ["nan", "+nan", "-nan"] {
        assert_eq!(size_of(text), usual, "size = {text}");
    }
    assert_eq!(size_of("inf"), 72.0);
    assert_eq!(size_of("-inf"), 6.0);
    assert_eq!(size_of("0"), 6.0);
    assert_eq!(size_of("-5"), 6.0);
    assert_eq!(size_of("1e30"), 72.0);
    assert_eq!(size_of("13"), 13.0);
    assert_eq!(size_of("13.5"), 13.5);
}

fn line_height_of(text: &str) -> f32 {
    Config::parse(&format!("[font]\nline_height = {text}")).unwrap().font.line_height
}

#[test]
fn the_line_height_runs_from_three_quarters_to_twice_the_usual_line_and_is_held_in_it() {
    // Rex Beta's field takes minus 25 to plus 100 per cent of the cell (pack_zone_s04, S4-TM05). Ours is a multiple of the line the panes have always
    // had, so the same ends are 0.75 and 2, where the range was 0.9 to 1.6.
    assert_eq!(LINE_HEIGHTS, (0.75, 2.0));
    for (text, read) in [("0.75", 0.75), ("0.9", 0.9), ("1.0", 1.0), ("1.6", 1.6), ("1.75", 1.75), ("2", 2.0), ("2.0", 2.0)] {
        assert_eq!(line_height_of(text), read, "line_height = {text}");
    }
    for (text, held) in [("0.7", 0.75), ("0.1", 0.75), ("2.01", 2.0), ("9", 2.0), ("-1", 0.75)] {
        assert_eq!(line_height_of(text), held, "line_height = {text}");
    }
    assert_eq!(line_height_of("nan"), 1.0, "a thing that is no number is the old line");
}
