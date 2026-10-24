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
