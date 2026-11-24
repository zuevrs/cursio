//! Bold and italic that are drawn by hand for a family that has no face of its own for them (`font.force_styles`). The text system gives a family the nearest face it
//! has: asked for bold, a family with a regular only answers with the regular, and the text is as it was. A bold is made here by laying the text twice, a little
//! apart; an italic by leaning it. The toolkit has no way to skew a glyph, so the row is drawn in bands of its height, each moved to the right a little more than the
//! one under it, which is the nearest to a slant that it allows: the lean is in steps, finer where the bands are thinner.

use gpui_kit::{StrikethroughStyle, TextRun, UnderlineStyle, transparent_black};

/// Which of a run's two styles are drawn by hand because the family has no face for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub bold: bool,
    pub italic: bool,
}

/// What each of the four kinds of run needs by hand (0 plain, 1 bold, 2 italic, 3 bold and italic), given what the text system answered for each kind (`ids`: the face it
/// gave, anything that tells two faces apart). A kind that got the face of the kind that has one style less than it has not that style of its own: bold when it got the face
/// of the kind without bold, italic when it got the face of the kind without italic. Where the base face of the pane is bold already (a weight of 700 or more) the bold is
/// the face's own, and where it already leans (`font.style`) the italic is: neither is made by hand a second time.
pub fn made_by<Id: PartialEq>(ids: [Id; 4], base_bold: bool, base_italic: bool) -> [Made; 4] {
    let (heavy, lean) = (|missing: bool| missing && !base_bold, |missing: bool| missing && !base_italic);
    [
        Made::default(),
        Made { bold: heavy(ids[1] == ids[0]), italic: false },
        Made { bold: false, italic: lean(ids[2] == ids[0]) },
        Made { bold: heavy(ids[3] == ids[2]), italic: lean(ids[3] == ids[1]) },
    ]
}

/// How far a second stroke of a bold made by hand lies to the right of the first, as a share of the font size: about the difference between the stems of a regular and of
/// a bold face.
const BOLD_SHARE: f32 = 0.05;

/// How far the second stroke of a made bold lies from the first, in points: `BOLD_SHARE` of the size, in whole device pixels and at least one, so that the two strokes never
/// fall within a pixel of each other and make a blur.
pub fn bold_offset(font_size: f32, scale: f32) -> f32 {
    if !(font_size.is_finite() && scale.is_finite()) || scale <= 0.0 {
        return 0.0;
    }
    (font_size.max(0.0) * BOLD_SHARE * scale).round().max(1.0) / scale
}

/// How far a made italic leans: the sideways move for each point of height above the baseline (the tangent of about 11 degrees, the lean that a font's own italic has).
pub const LEAN: f32 = 0.2;

/// How high a band of a leaning row is at most, in points.
pub const BAND: f32 = 2.5;

/// One band of a row that is drawn leaning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Where it starts, below the top of the row, and how high it is.
    pub top: f32,
    pub height: f32,
    /// How far it is moved to the right: the letters lean forward above the baseline and back below it, so under it this is below zero.
    pub shift: f32,
}

/// The bands that a row of `height` points is cut in to be drawn leaning round `baseline` (its distance from the top of the row): no band is higher than `band`, they
/// meet with no gap, and the shift of each is the height of its middle above the baseline times `LEAN`. Nothing for a row that has no height, or a number that is none.
pub fn lean_bands(height: f32, baseline: f32, band: f32) -> Vec<Band> {
    if !(height.is_finite() && baseline.is_finite() && band.is_finite()) || height <= 0.0 || band <= 0.0 {
        return Vec::new();
    }
    let count = (height / band).ceil().max(1.0) as usize;
    let each = height / count as f32;
    (0..count)
        .map(|at| {
            let top = at as f32 * each;
            Band { top, height: each, shift: (baseline - (top + each / 2.0)) * LEAN }
        })
        .collect()
}

/// How much room a leaning row needs at each side beyond the cells it stands in: the top of a letter moves out by this much.
pub fn lean_room(baseline: f32) -> f32 {
    baseline.max(0.0) * LEAN + 1.0
}

/// The runs of a line that draws only some of its runs, the made ones: the glyphs of the runs that `keep` says yes to are in their colour and the others are clear, and none
/// has an underline or a strike, which the row's own line draws once and level.
pub fn only(runs: &[TextRun], keep: impl Fn(usize) -> bool) -> Vec<TextRun> {
    runs.iter()
        .enumerate()
        .map(|(at, run)| TextRun {
            color: if keep(at) { run.color } else { transparent_black() },
            background_color: None,
            underline: None,
            strikethrough: None,
            ..run.clone()
        })
        .collect()
}

/// The runs of the row's own line when some of its runs are drawn leaning by another line: the glyphs of the runs that `hidden` says yes to are clear, so that they are not
/// drawn upright as well, and keep their underline and strike, which stay level and are drawn in the colour the run had.
pub fn without(runs: &[TextRun], hidden: impl Fn(usize) -> bool) -> Vec<TextRun> {
    runs.iter()
        .enumerate()
        .map(|(at, run)| {
            if !hidden(at) {
                return run.clone();
            }
            TextRun {
                color: transparent_black(),
                underline: run.underline.clone().map(|line| UnderlineStyle { color: line.color.or(Some(run.color)), ..line }),
                strikethrough: run.strikethrough.clone().map(|line| StrikethroughStyle { color: line.color.or(Some(run.color)), ..line }),
                ..run.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Hsla, font, hsla, px};

    #[test]
    fn a_family_with_all_four_faces_needs_nothing_by_hand_and_one_that_lacks_a_face_makes_exactly_that() {
        let made = |bold: bool, italic: bool| Made { bold, italic };
        // Every kind got a face of its own: plain, bold, italic, bold italic.
        assert_eq!(made_by([1, 2, 3, 4], false, false), [Made::default(); 4]);
        // One face only: every kind got it.
        assert_eq!(made_by([1, 1, 1, 1], false, false), [Made::default(), made(true, false), made(false, true), made(true, true)]);
        // A plain and a bold: the italic kinds got the plain or the bold face, so they lean by hand, and bold italic has its bold.
        assert_eq!(made_by([1, 2, 1, 2], false, false), [Made::default(), Made::default(), made(false, true), made(false, true)]);
        // A plain and an italic: the bold kinds got the plain or the italic face, so they are made bold.
        assert_eq!(made_by([1, 1, 2, 2], false, false), [Made::default(), made(true, false), Made::default(), made(true, false)]);
        // A plain, a bold and an italic but no bold italic: the kind that has both got the italic face, and so it is made bold.
        assert_eq!(made_by([1, 2, 3, 3], false, false), [Made::default(), Made::default(), Made::default(), made(true, false)]);
    }

    #[test]
    fn where_the_base_face_already_leans_the_italic_is_the_faces_own_and_never_made_by_hand() {
        // The family has a plain and a bold, and the pane's face is the leaning one (`font.style = "Italic"`), which it answers for with the same face: all four kinds got one of two.
        let made = made_by([1, 2, 1, 2], false, true);
        assert!(made.iter().all(|made| !made.italic), "{made:?}");
        // The bold is still made where the family has no bold of its own.
        let made = made_by([1, 1, 1, 1], false, true);
        assert_eq!(made.map(|made| (made.bold, made.italic)), [(false, false), (true, false), (false, false), (true, false)]);
    }

    #[test]
    fn where_the_base_face_is_bold_already_the_bold_is_the_faces_own_and_never_struck_twice() {
        // A pane whose text is set at a weight of 700 or more: its bold kinds get the same face as its plain ones, and that is no lack of a bold.
        let made = made_by([1, 1, 1, 1], true, false);
        assert_eq!(made.map(|made| (made.bold, made.italic)), [(false, false), (false, false), (false, true), (false, true)]);
    }

    #[test]
    fn the_second_stroke_of_a_made_bold_is_a_whole_number_of_device_pixels_and_grows_with_the_size() {
        for scale in [1.0, 2.0, 3.0] {
            for size in [8.0, 11.0, 13.0, 16.0, 24.0, 48.0] {
                let device = bold_offset(size, scale) * scale;
                assert!(device >= 1.0 - 1e-4 && (device - device.round()).abs() < 1e-4, "{size} pt at {scale}x: {device} device pixels");
            }
        }
        assert!(bold_offset(48.0, 2.0) > bold_offset(13.0, 2.0), "a larger text is thickened more");
        for none in [f32::NAN, f32::INFINITY, -1.0] {
            assert_eq!(bold_offset(none, 2.0), if none.is_nan() || none.is_infinite() { 0.0 } else { bold_offset(0.0, 2.0) });
        }
        assert_eq!(bold_offset(13.0, 0.0), 0.0);
    }

    #[test]
    fn the_bands_of_a_leaning_row_meet_with_no_gap_are_no_higher_than_asked_and_lean_forward_above_the_baseline_and_back_below_it() {
        for (height, baseline) in [(17.0, 13.0), (16.0, 12.5), (21.0, 16.0), (9.0, 7.0)] {
            let bands = lean_bands(height, baseline, BAND);
            assert!(!bands.is_empty());
            assert!((bands.iter().map(|band| band.height).sum::<f32>() - height).abs() < 1e-3, "the bands are the row: {bands:?}");
            assert_eq!(bands[0].top, 0.0);
            for pair in bands.windows(2) {
                assert!((pair[0].top + pair[0].height - pair[1].top).abs() < 1e-3, "no gap: {pair:?}");
                assert!(pair[0].shift > pair[1].shift, "the upper the band the further it leans: {pair:?}");
            }
            assert!(bands.iter().all(|band| band.height <= BAND + 1e-3), "{bands:?}");
            assert!(bands[0].shift > 0.0 && bands[bands.len() - 1].shift < 0.0, "forward at the top and back at the foot: {bands:?}");
            // The band that holds the baseline is moved the least; the top one by about the lean of the height above the baseline.
            let at_baseline = bands.iter().find(|band| band.top <= baseline && baseline < band.top + band.height).unwrap();
            assert!(at_baseline.shift.abs() <= BAND * LEAN / 2.0 + 1e-3, "{at_baseline:?}");
            assert!((bands[0].shift - (baseline - BAND / 2.0) * LEAN).abs() < BAND * LEAN, "{:?}", bands[0]);
        }
        for (height, baseline, band) in [(0.0, 5.0, 2.5), (-3.0, 5.0, 2.5), (17.0, f32::NAN, 2.5), (f32::INFINITY, 5.0, 2.5), (17.0, 13.0, 0.0), (17.0, 13.0, f32::NAN)] {
            assert!(lean_bands(height, baseline, band).is_empty(), "{height} {baseline} {band}");
        }
        assert_eq!(lean_bands(1.0, 0.5, 2.5).len(), 1, "a row lower than a band is one band");
    }

    #[test]
    fn the_room_a_leaning_row_needs_at_its_sides_covers_the_move_of_its_highest_band() {
        for (height, baseline) in [(17.0, 13.0), (21.0, 16.0)] {
            let widest = lean_bands(height, baseline, BAND).iter().map(|band| band.shift.abs()).fold(0.0, f32::max);
            assert!(lean_room(baseline) >= widest, "{height} {baseline}");
        }
    }

    fn run(len: usize, color: Hsla, line: bool, strike: bool) -> TextRun {
        TextRun {
            len,
            font: font("Test Mono"),
            color,
            background_color: Some(color),
            underline: line.then(|| UnderlineStyle { thickness: px(1.0), color: None, wavy: false }),
            strikethrough: strike.then(|| StrikethroughStyle { thickness: px(1.0), color: Some(color) }),
        }
    }

    #[test]
    fn a_line_that_draws_the_made_runs_has_the_glyphs_of_those_runs_only_and_no_lines_of_its_own() {
        let (red, blue) = (hsla(0.0, 1.0, 0.5, 1.0), hsla(0.6, 1.0, 0.5, 1.0));
        let runs = [run(3, red, true, false), run(2, blue, false, true), run(4, red, true, true)];
        let kept = only(&runs, |at| at == 1);
        assert_eq!(kept.iter().map(|run| run.len).collect::<Vec<_>>(), [3, 2, 4], "the lengths are the row's, so the glyphs stand where they stood");
        assert_eq!(kept[1].color, blue);
        assert_eq!((kept[0].color.a, kept[2].color.a), (0.0, 0.0), "the other runs are clear");
        assert!(kept.iter().all(|run| run.underline.is_none() && run.strikethrough.is_none() && run.background_color.is_none()), "the row's own line draws those, once");
        assert_eq!(kept.iter().map(|run| run.font.clone()).collect::<Vec<_>>(), runs.iter().map(|run| run.font.clone()).collect::<Vec<_>>(), "the faces are the row's too");
    }

    #[test]
    fn the_rows_own_line_hides_the_glyphs_of_the_runs_that_lean_and_keeps_their_lines_level_in_their_colour() {
        let (red, blue) = (hsla(0.0, 1.0, 0.5, 1.0), hsla(0.6, 1.0, 0.5, 1.0));
        let runs = [run(3, red, true, false), run(2, blue, true, true), run(4, red, false, false)];
        let own = without(&runs, |at| at == 1);
        assert_eq!(own[0].color, red);
        assert_eq!(own[2].color, red);
        assert_eq!(own[1].color.a, 0.0, "the glyphs of the run that leans are not drawn upright");
        assert_eq!(own[1].underline.as_ref().and_then(|line| line.color), Some(blue), "its underline is still drawn, in the colour of the run");
        assert_eq!(own[1].strikethrough.as_ref().and_then(|line| line.color), Some(blue));
        assert_eq!(own[0].underline.as_ref().map(|line| line.color), Some(None), "a run that is not hidden is as it was");
        assert_eq!(own.iter().map(|run| run.len).collect::<Vec<_>>(), [3, 2, 4]);
    }
}
