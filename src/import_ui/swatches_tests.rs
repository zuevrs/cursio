//! Where the strip of colours hangs in what an import shows: under the line that names them, and not under whichever line is the last.

use super::*;
use crate::config::CursorShapeSetting;
use crate::import::Palette;

fn palette() -> Palette {
    Palette { fg: [230, 230, 230], bg: [26, 26, 26], cursor: None, selection_bg: None, selection_fg: None, ansi: [[0, 0, 0]; 16] }
}

#[test]
fn the_strip_of_colours_hangs_under_the_colours_line_and_not_under_the_cursor_shape_that_comes_after_it() {
    let mut imported = Imported::new(Source::Iterm);
    imported.font_family = Some("Menlo".into());
    imported.font_size = Some(14.0);
    imported.colours = Some(palette());
    imported.scrollback = Some(10_000);
    imported.cursor_shape = Some(CursorShapeSetting::Bar);
    let comes = imported.comes();
    let labels: Vec<&str> = comes.iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["Font", "Colours", "Scrollback", "Cursor shape"], "the lines of an iTerm2 profile that has all four");
    assert_eq!(swatches_after(&comes), Some(1), "the strip is the colours' own: it follows the line that says them");
    assert_ne!(swatches_after(&comes), Some(comes.len() - 1), "it no longer hangs under the last line, which was `Cursor shape` for iTerm2");
}

#[test]
fn a_profile_with_no_colours_has_no_strip() {
    let mut imported = Imported::new(Source::Terminal);
    imported.cursor_shape = Some(CursorShapeSetting::Bar);
    assert_eq!(swatches_after(&imported.comes()), None);
}
