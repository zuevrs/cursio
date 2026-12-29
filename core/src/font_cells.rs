//! What a cell of the terminal is made of, beyond the size of the font: how wide it is drawn (`[font] cell_width`) and how heavy its
//! text is (`[font] thicken`). Plain functions with no window in them, so that the tests need no fonts and can say that a width of
//! 130 percent still leaves a grid that fits its pane.

use crate::config::GridAnchor;

/// The least and the most a cell may be made, as a share (in percent) of the width its font gives it. Outside of these a pane's
/// rows run into each other or leave a gap that is no longer a spacing, and a program that draws boxes with characters falls apart.
pub const CELL_WIDTH_PERCENT: (f32, f32) = (80.0, 130.0);

/// How far a width written in points may lie from the font's own, as the file is read: this only keeps a number such as `1e30` out;
/// what bounds a cell is the share above, which `CellWidth::cell` holds a width in whatever way it was written.
const POINTS_LIMIT: f32 = 12.0;

/// How wide a cell is made: a share of the width its font gives it (`"110%"`, or `110`), or that width with some points more or less
/// (`"+1pt"`, `"-0.5pt"`). Nothing changes at `100%`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellWidth {
    Percent(f32),
    Points(f32),
}

impl Default for CellWidth {
    fn default() -> Self {
        CellWidth::Percent(100.0)
    }
}

/// A number written with digits and at most one point, and no sign: what a share is written as.
fn unsigned(text: &str) -> Option<f32> {
    let text = text.trim();
    if !text.starts_with(|ch: char| ch.is_ascii_digit() || ch == '.') {
        return None;
    }
    text.parse::<f32>().ok().filter(|number| number.is_finite())
}

/// A number with its sign (or none), for points.
fn signed(text: &str) -> Option<f32> {
    let text = text.trim();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    unsigned(digits)?;
    text.parse::<f32>().ok().filter(|number| number.is_finite())
}

/// A number the way a person writes it: no point at the end of a whole one, one digit after it otherwise.
fn plain(number: f32) -> String {
    let text = format!("{number:.1}");
    text.strip_suffix(".0").map_or_else(|| text.clone(), str::to_string)
}

/// A width in points, snapped to whole device pixels (so that the rectangles of neighbouring cells meet exactly), and never less than
/// one pixel. It is the sum the panes have always made of the font's advance; a width that is no number (a font that gave none) is one pixel.
fn snapped(width: f32, scale: f32) -> f32 {
    if !width.is_finite() {
        return 1.0 / scale;
    }
    (width * scale).round().max(1.0) / scale
}

impl CellWidth {
    /// The setting a word names: `110%` or a bare `110` is a share, `+1pt`, `-0.5pt` or `1.5 pt` is points. What is not a setting is
    /// none, and that includes a bare number below 5 (a ratio such as `1.1`, which is not a share and is not guessed at).
    pub fn parse(word: &str) -> Option<CellWidth> {
        let word = word.trim().to_ascii_lowercase();
        if let Some(number) = word.strip_suffix('%') {
            return unsigned(number).map(CellWidth::Percent);
        }
        for unit in ["points", "point", "pt"] {
            if let Some(number) = word.strip_suffix(unit) {
                return signed(number).map(CellWidth::Points);
            }
        }
        unsigned(&word).filter(|share| *share >= 5.0).map(CellWidth::Percent)
    }

    /// The setting put in its range: a share between 80 and 130 percent, or points no further than a dozen from the font's own width.
    pub fn within(self) -> CellWidth {
        match self {
            CellWidth::Percent(share) => CellWidth::Percent(share.clamp(CELL_WIDTH_PERCENT.0, CELL_WIDTH_PERCENT.1)),
            CellWidth::Points(points) => CellWidth::Points(points.clamp(-POINTS_LIMIT, POINTS_LIMIT)),
        }
    }

    /// How the file says it.
    pub fn word(self) -> String {
        match self {
            CellWidth::Percent(share) => format!("{}%", plain(share)),
            CellWidth::Points(points) => {
                let text = plain(points);
                if text.starts_with('-') { format!("{text}pt") } else { format!("+{text}pt") }
            }
        }
    }

    /// Whether the font's own width is kept.
    pub fn is_usual(self) -> bool {
        matches!(self, CellWidth::Percent(share) if share == 100.0) || matches!(self, CellWidth::Points(points) if points == 0.0)
    }

    /// The share of the font's width that this is, as far as it can be said of a font of this size (an advance of about six tenths of
    /// it): what Settings shows for a width the file gave in points.
    pub fn approx_percent(self, font_size: f32) -> f32 {
        match self {
            CellWidth::Percent(share) => share,
            CellWidth::Points(points) => 100.0 + points / (font_size.max(1.0) * 0.6) * 100.0,
        }
    }

    /// The width of a cell in points, for a font whose advance is `advance` points on a screen of `scale` device pixels to a point:
    /// the width in the setting, held between 80 and 130 percent of the advance, and snapped to whole device pixels. The usual setting
    /// gives what the panes have always had, exactly.
    pub fn cell(self, advance: f32, scale: f32) -> f32 {
        if self.is_usual() {
            return snapped(advance, scale);
        }
        let wanted = match self.within() {
            CellWidth::Percent(share) => advance * share / 100.0,
            CellWidth::Points(points) => advance + points,
        };
        let (least, most) = (advance * CELL_WIDTH_PERCENT.0 / 100.0, advance * CELL_WIDTH_PERCENT.1 / 100.0);
        // A font that gave no width (a NaN or none at all) has nothing to hold the setting to.
        let wanted = if least <= most { wanted.clamp(least, most) } else { advance };
        snapped(wanted, scale)
    }
}

/// How the cells of a pane are laid out: the width the font gives a cell (snapped as it always was), the width that is drawn, and how far
/// the text is moved to stand in the middle of the cell it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellBox {
    /// The width of a cell with nothing changed.
    pub base: f32,
    /// The width of a cell as drawn.
    pub width: f32,
    /// How far the text of a row is moved right (or left, below nothing) to be in the middle of its cell: half of what the cell gained.
    pub shift: f32,
}

/// The cell for a font's advance and a setting.
pub fn cell_box(advance: f32, setting: CellWidth, scale: f32) -> CellBox {
    let base = snapped(advance, scale);
    let width = setting.cell(advance, scale);
    CellBox { base, width, shift: (width - base) / 2.0 }
}

/// How many columns fit in `width` points of room when a cell is `cell` points wide: as many whole cells as there are, and never fewer
/// than two (a pane that is narrower than that is held at two, as it always was).
pub fn columns(width: f32, cell: f32) -> usize {
    ((width / cell).floor() as i64).max(2) as usize
}

/// How far the rows of a pane are moved down so that the height they do not fill lies above them, for the anchor the pane has (`terminal.grid_anchor`, b3505): none for `top`, which leaves
/// that height under the last row as it always was; for `bottom`, all of what `rows` rows of `cell` points leave of `height` points, taken down to a whole device pixel (`scale` of them to a
/// point) so that the text of the pane is not laid on half of one.
pub fn anchor_drop(anchor: GridAnchor, height: f32, rows: usize, cell: f32, scale: f32) -> f32 {
    match anchor {
        GridAnchor::Top => 0.0,
        GridAnchor::Bottom => {
            let spare = (height - rows as f32 * cell).max(0.0);
            (spare * scale).floor() / scale
        }
    }
}

/// How heavy the text of a pane is drawn: as the font draws it (`off`), or with a second stroke laid beside the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Thicken {
    #[default]
    Off,
    Light,
    Strong,
}

impl Thicken {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<Thicken> {
        match word.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "no" | "false" => Some(Thicken::Off),
            "light" | "on" | "yes" | "true" => Some(Thicken::Light),
            "strong" => Some(Thicken::Strong),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            Thicken::Off => "off",
            Thicken::Light => "light",
            Thicken::Strong => "strong",
        }
    }

    /// How far, in device pixels, each extra stroke lies to the right of the text: none for `off`. The toolkit places a glyph on a quarter
    /// of a device pixel at the finest, so a quarter and a half are the two steps there are (a stem of a retina screen is a pixel and a
    /// little over, so they make it a fifth and two fifths heavier).
    pub fn strokes(self) -> &'static [f32] {
        match self {
            Thicken::Off => &[],
            Thicken::Light => &[0.25],
            Thicken::Strong => &[0.5],
        }
    }
}

/// How much lighter the text of a pane is drawn than the weight says (`[font] thin`): as the weight says (`off`), or one step (`light`) or two (`strong`) of a hundred on the scale of the text system
/// under it. The lighter face of the family is what is drawn, so a family that has one shows thinner strokes, and one with a single weight shows the same text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Thin {
    #[default]
    Off,
    Light,
    Strong,
}

impl Thin {
    /// The setting a word names, in any case; what is not one is none. `true` and `false` are read as for `thicken`.
    pub fn from_word(word: &str) -> Option<Thin> {
        match word.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "no" | "false" => Some(Thin::Off),
            "light" | "on" | "yes" | "true" => Some(Thin::Light),
            "strong" => Some(Thin::Strong),
            _ => None,
        }
    }

    /// How far the weight goes down, on the scale of 100 to 900 that the text system is asked in: none for `off`.
    pub fn steps(self) -> u16 {
        match self {
            Thin::Off => 0,
            Thin::Light => 100,
            Thin::Strong => 200,
        }
    }
}

/// How thick the strokes of the text of a pane are (`[font] stroke_weight`, his A1163d: `thicken`, `thin` and `weight` were one fact in three rows): as the font draws them (`normal`), one step
/// lighter than that (`thinner`, the lighter face of a family that has one, as `thin = "light"` was) or a second stroke laid beside the first (`thicker`, as `thicken = "light"` was). The
/// older three keys are read as they always were while this one is not in the file, and `from_old` says which word they come to for the row that shows it; a press of that row writes this key
/// alone and takes the three out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeWeight {
    Thinner,
    #[default]
    Normal,
    Thicker,
}

impl StrokeWeight {
    /// The three, in the order the row lists them (the tests walk them; the row names its own words).
    #[cfg(any(test, test_support))]
    pub const ALL: [StrokeWeight; 3] = [StrokeWeight::Thinner, StrokeWeight::Normal, StrokeWeight::Thicker];

    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<StrokeWeight> {
        match word.trim().to_ascii_lowercase().as_str() {
            "thinner" => Some(StrokeWeight::Thinner),
            "normal" => Some(StrokeWeight::Normal),
            "thicker" => Some(StrokeWeight::Thicker),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            StrokeWeight::Thinner => "thinner",
            StrokeWeight::Normal => "normal",
            StrokeWeight::Thicker => "thicker",
        }
    }

    /// How far the weight goes down, on the scale of the text system: the step that `thin = "light"` was.
    pub fn lighter_by(self) -> u16 {
        if self == StrokeWeight::Thinner { Thin::Light.steps() } else { 0 }
    }

    /// The second stroke of the text: the one that `thicken = "light"` was.
    pub fn thicken(self) -> Thicken {
        if self == StrokeWeight::Thicker { Thicken::Light } else { Thicken::Off }
    }

    /// The word that the three older keys come to, for the row that shows it: the direction they push the strokes in. A weight below 400 (light, or a number) and a lighter face (`thin`) push
    /// them thinner, a weight above 400 and a second stroke (`thicken`) thicker, whatever the step; keys that push both ways come to `normal`, and none at all is `normal`.
    pub fn from_old(weight: u16, thicken: Thicken, thin: Thin) -> StrokeWeight {
        let thinner = weight < 400 || thin != Thin::Off;
        let thicker = weight > 400 || thicken != Thicken::Off;
        match (thinner, thicker) {
            (true, false) => StrokeWeight::Thinner,
            (false, true) => StrokeWeight::Thicker,
            _ => StrokeWeight::Normal,
        }
    }
}

/// Which of the bold and italic faces of the font a pane draws a program's bold and italic text in (`[font] bold_italic`): both, which is what a pane always did, only the bold, only the
/// italic, or neither. A face that is not drawn leaves the text in the regular one, which is what a program that makes much of its bold wants held back and what a font with a poor italic needs.
/// `drawn` is both, and the ones that the family has no face for are drawn by hand (his A1163d: `force_styles`, a switch of its own, said it beside this choice): Settings shows three words,
/// the font's own, drawn by hand and regular only, and the file may still say the two that have no word there (`bold`, `italic`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoldItalic {
    #[default]
    Both,
    Bold,
    Italic,
    Neither,
    Drawn,
}

impl BoldItalic {
    /// The five, in the order the setting lists them. Only the tests of the setting walk them, so no other build has it.
    #[cfg(any(test, test_support))]
    pub const ALL: [BoldItalic; 5] = [BoldItalic::Both, BoldItalic::Bold, BoldItalic::Italic, BoldItalic::Neither, BoldItalic::Drawn];

    /// The setting a word names, in any case; what is not one is none. `true` and `false` are read as the switch they were: both faces, and none.
    pub fn from_word(word: &str) -> Option<BoldItalic> {
        match word.trim().to_ascii_lowercase().as_str() {
            "both" | "on" | "yes" | "true" => Some(BoldItalic::Both),
            "bold" => Some(BoldItalic::Bold),
            "italic" => Some(BoldItalic::Italic),
            "neither" | "none" | "off" | "no" | "false" => Some(BoldItalic::Neither),
            "drawn" => Some(BoldItalic::Drawn),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            BoldItalic::Both => "both",
            BoldItalic::Bold => "bold",
            BoldItalic::Italic => "italic",
            BoldItalic::Neither => "neither",
            BoldItalic::Drawn => "drawn",
        }
    }

    /// Whether the bold face is drawn for text that asks for bold.
    pub fn bold(self) -> bool {
        matches!(self, BoldItalic::Both | BoldItalic::Bold | BoldItalic::Drawn)
    }

    /// Whether the italic face is drawn for text that asks for italic.
    pub fn italic(self) -> bool {
        matches!(self, BoldItalic::Both | BoldItalic::Italic | BoldItalic::Drawn)
    }

    /// Whether the faces that the family has no face for are made by hand: this word says so, or the older switch `force_styles` (`forced`, which the file may still say) does, as it always did.
    pub fn made_by_hand(self, forced: bool) -> bool {
        self == BoldItalic::Drawn || forced
    }

    /// The word the row of Settings lights for this choice and the older switch together: the font's own faces, drawn by hand where the family has none, or none; a word of one face only
    /// (`bold`, `italic`) has no word in the row, and nothing is lit for it.
    pub fn shown(self, forced: bool) -> Option<BoldItalic> {
        match self {
            BoldItalic::Both | BoldItalic::Drawn => Some(if self.made_by_hand(forced) { BoldItalic::Drawn } else { BoldItalic::Both }),
            BoldItalic::Neither => Some(BoldItalic::Neither),
            BoldItalic::Bold | BoldItalic::Italic => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the panes did before there was a setting: the advance snapped to whole device pixels.
    fn old_cell(advance: f32, scale: f32) -> f32 {
        (advance * scale).round().max(1.0) / scale
    }

    #[test]
    fn a_width_is_read_as_a_share_or_as_points_and_a_ratio_is_not_guessed_at() {
        assert_eq!(CellWidth::parse("110%"), Some(CellWidth::Percent(110.0)));
        assert_eq!(CellWidth::parse(" 90 % "), Some(CellWidth::Percent(90.0)));
        assert_eq!(CellWidth::parse("110"), Some(CellWidth::Percent(110.0)));
        assert_eq!(CellWidth::parse("107.5"), Some(CellWidth::Percent(107.5)));
        assert_eq!(CellWidth::parse("+1pt"), Some(CellWidth::Points(1.0)));
        assert_eq!(CellWidth::parse("-0.5pt"), Some(CellWidth::Points(-0.5)));
        assert_eq!(CellWidth::parse("1.5 PT"), Some(CellWidth::Points(1.5)));
        assert_eq!(CellWidth::parse("2 points"), Some(CellWidth::Points(2.0)));
        for not in ["", "wide", "1.1", "4", "-10%", "+10%", "nan", "inf", "nan%", "inf%", "NaNpt", "infpt", "1e400pt", "%", "pt", "--1pt", "1..5%"] {
            assert_eq!(CellWidth::parse(not), None, "{not:?} is no width");
        }
    }

    #[test]
    fn the_file_says_a_width_in_the_words_that_are_read_back() {
        for width in [CellWidth::Percent(100.0), CellWidth::Percent(110.0), CellWidth::Percent(87.5), CellWidth::Points(1.0), CellWidth::Points(-0.5), CellWidth::Points(2.5)] {
            assert_eq!(CellWidth::parse(&width.word()), Some(width), "{}", width.word());
        }
        assert_eq!(CellWidth::Percent(110.0).word(), "110%");
        assert_eq!(CellWidth::Points(1.0).word(), "+1pt");
        assert_eq!(CellWidth::Points(-1.0).word(), "-1pt");
        assert_eq!(CellWidth::default().word(), "100%");
    }

    #[test]
    fn a_width_outside_its_range_is_held_in_it() {
        assert_eq!(CellWidth::Percent(50.0).within(), CellWidth::Percent(80.0));
        assert_eq!(CellWidth::Percent(500.0).within(), CellWidth::Percent(130.0));
        assert_eq!(CellWidth::Percent(100.0).within(), CellWidth::Percent(100.0));
        assert_eq!(CellWidth::Points(1e30).within(), CellWidth::Points(12.0));
        assert_eq!(CellWidth::Points(-1e30).within(), CellWidth::Points(-12.0));
        assert!(CellWidth::default().is_usual() && CellWidth::Points(0.0).is_usual() && !CellWidth::Percent(101.0).is_usual());
    }

    #[test]
    fn the_usual_width_is_what_the_panes_have_always_had() {
        for advance in [4.0, 6.0, 7.8, 7.8125, 8.0, 9.43, 12.0, 20.0, 43.2] {
            for scale in [1.0, 1.5, 2.0, 3.0] {
                assert_eq!(CellWidth::default().cell(advance, scale), old_cell(advance, scale), "{advance} at {scale}");
                assert_eq!(CellWidth::Points(0.0).cell(advance, scale), old_cell(advance, scale));
                let one = cell_box(advance, CellWidth::default(), scale);
                assert_eq!((one.base, one.width, one.shift), (old_cell(advance, scale), old_cell(advance, scale), 0.0), "nothing moves at the usual width");
            }
        }
    }

    #[test]
    fn a_cell_is_wider_or_narrower_by_the_share_and_by_the_points_and_is_on_whole_device_pixels() {
        let (advance, scale) = (7.8, 2.0);
        let wide = CellWidth::Percent(120.0).cell(advance, scale);
        assert!((wide - 9.5).abs() < 0.26, "120 percent of 7.8 is about 9.4: {wide}");
        assert_eq!((wide * scale).fract(), 0.0, "whole device pixels");
        let narrow = CellWidth::Percent(90.0).cell(advance, scale);
        assert!((narrow - 7.0).abs() < 0.26, "{narrow}");
        let points = CellWidth::Points(1.0).cell(advance, scale);
        assert!((points - 8.8).abs() < 0.26, "7.8 and a point: {points}");
        let box_ = cell_box(advance, CellWidth::Percent(120.0), scale);
        assert!(box_.width > box_.base && box_.shift > 0.0 && (box_.shift - (box_.width - box_.base) / 2.0).abs() < 1e-6);
        let narrow_box = cell_box(advance, CellWidth::Percent(90.0), scale);
        assert!(narrow_box.shift < 0.0, "a narrower cell moves the text to the left, to stay in the middle of it");
    }

    #[test]
    fn a_width_that_is_written_wide_is_held_to_the_share_that_a_cell_may_have() {
        for scale in [1.0f32, 2.0, 3.0] {
            for advance in [4.0f32, 6.0, 7.8, 9.0, 12.0, 20.0, 43.2] {
                let slack = 1.0 / scale;
                for setting in [CellWidth::Percent(1e9), CellWidth::Percent(0.0), CellWidth::Points(1e9), CellWidth::Points(-1e9), CellWidth::Percent(130.0), CellWidth::Percent(80.0)] {
                    let cell = setting.cell(advance, scale);
                    assert!(cell >= advance * 0.8 - slack && cell <= advance * 1.3 + slack, "{setting:?} on {advance} at {scale}: {cell}");
                    assert!(cell >= 1.0 / scale);
                }
            }
        }
    }

    #[test]
    fn a_font_that_gave_no_width_does_not_make_a_cell_of_nothing_or_of_a_number_that_is_none() {
        for bad in [f32::NAN, 0.0, -3.0, f32::INFINITY] {
            for setting in [CellWidth::default(), CellWidth::Percent(130.0), CellWidth::Points(1.0)] {
                let cell = setting.cell(bad, 2.0);
                assert!(cell.is_finite() && cell > 0.0, "{setting:?} on an advance of {bad}: {cell}");
            }
        }
    }

    /// The grid of a pane of 800 points, at every width a person can ask for: it has as many columns as whole cells fit, never fewer than
    /// two, and the columns are never wider than the room (a pane that gave more columns than room is a pane that draws outside itself).
    #[test]
    fn the_columns_that_fit_in_800_points_are_whole_cells_at_every_width() {
        for scale in [1.0f32, 2.0, 3.0] {
            for advance in [4.0f32, 6.0, 7.8, 8.4, 9.0, 12.0, 20.0, 43.2] {
                let mut widths = vec![CellWidth::default(), CellWidth::Points(2.0), CellWidth::Points(-2.0), CellWidth::Points(12.0)];
                widths.extend((80..=130).map(|share| CellWidth::Percent(share as f32)));
                let mut previous: Option<(f32, usize)> = None;
                for setting in widths.iter().filter(|setting| matches!(setting, CellWidth::Percent(_))) {
                    let cell = setting.cell(advance, scale);
                    if let Some((before, cols_before)) = previous {
                        // A wider cell never gives more columns than a narrower one.
                        if cell >= before {
                            assert!(columns(800.0, cell) <= cols_before, "{setting:?} on {advance} at {scale}");
                        }
                    }
                    previous = Some((cell, columns(800.0, cell)));
                }
                for setting in &widths {
                    let cell = setting.cell(advance, scale);
                    let cols = columns(800.0, cell);
                    assert!(cols >= 2, "{setting:?} on {advance}: {cols}");
                    if advance * 1.3 < 400.0 {
                        assert!(cols as f32 * cell <= 800.0 + 1e-3, "{setting:?} on {advance} at {scale}: {cols} columns of {cell} are over 800");
                        assert!((cols + 1) as f32 * cell > 800.0 - 1e-3, "{setting:?} on {advance} at {scale}: one more column would still fit");
                    }
                }
            }
        }
        // A room too small for two cells still has two, as it always had.
        assert_eq!(columns(5.0, 9.0), 2);
        assert_eq!(columns(0.0, 9.0), 2);
    }

    #[test]
    fn thicker_text_is_off_or_a_second_stroke_of_a_quarter_or_a_half_of_a_device_pixel() {
        assert!(Thicken::Off.strokes().is_empty());
        assert_eq!(Thicken::Light.strokes(), [0.25]);
        assert_eq!(Thicken::Strong.strokes(), [0.5]);
        assert!(Thicken::Strong.strokes()[0] > Thicken::Light.strokes()[0] && Thicken::Strong.strokes()[0] < 1.0, "a stroke is never a whole pixel off: that would be two letters");
        assert_eq!(Thicken::default(), Thicken::Off);
        assert_eq!((Thicken::from_word("Light"), Thicken::from_word(" STRONG "), Thicken::from_word("off")), (Some(Thicken::Light), Some(Thicken::Strong), Some(Thicken::Off)));
        assert_eq!((Thicken::from_word("true"), Thicken::from_word("false")), (Some(Thicken::Light), Some(Thicken::Off)));
        assert_eq!(Thicken::from_word("bold"), None);
        for each in [Thicken::Off, Thicken::Light, Thicken::Strong] {
            assert_eq!(Thicken::from_word(each.word()), Some(each));
        }
    }

    #[test]
    fn the_share_that_settings_shows_for_a_width_in_points_is_near_what_it_draws() {
        assert_eq!(CellWidth::Percent(110.0).approx_percent(13.0), 110.0);
        let shown = CellWidth::Points(1.0).approx_percent(13.0);
        assert!((shown - 112.8).abs() < 0.5, "{shown}");
        assert!(CellWidth::Points(-1.0).approx_percent(13.0) < 100.0);
    }

    /// The numbers a pane lays itself out by (`element.rs`): the width of a cell, and from it the columns of the room it has (the height of a cell is
    /// pinned beside its function, `termfont`). The room, the size of the font and its advance are points, the same on every screen; what a screen
    /// adds is that a cell is snapped to whole device pixels, so a cell is the font's own to within half a device pixel, and the grid that fits a
    /// room is whole cells inside it. Windows has screens at 100, 125, 150 and 200 percent where a Mac has 1 and 2: a number read in device pixels
    /// where points are meant would be a quarter wider at 125.
    #[test]
    fn the_width_of_a_cell_and_the_columns_of_a_room_are_points_at_every_scale_of_windows_and_move_by_no_more_than_half_a_device_pixel() {
        const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
        const ADVANCES: [f32; 7] = [4.0, 6.0, 7.8, 8.4, 9.0, 12.0, 20.0];
        // A cell of `points` has a whole number of device pixels at `scale`, as far as a float can say.
        let whole = |points: f32, scale: f32| (points * scale - (points * scale).round()).abs() < 1e-3;
        // The least and the most of some numbers.
        let spread = |numbers: &[f32]| numbers.iter().fold((f32::MAX, f32::MIN), |(least, most), number| (least.min(*number), most.max(*number)));
        for advance in ADVANCES {
            let cells = SCALES.map(|scale| cell_box(advance, CellWidth::default(), scale));
            for (cell, scale) in cells.iter().zip(SCALES) {
                assert!((cell.width - advance).abs() <= 0.5 / scale + 1e-4, "an advance of {advance} is a cell of {} at {scale}", cell.width);
                assert_eq!(cell.width, cell.base, "the usual width is the font's own, at {scale}");
                assert!(whole(cell.width, scale), "a cell of {} is not whole device pixels at {scale}", cell.width);
            }
            let (least, most) = spread(&cells.map(|cell| cell.width));
            assert!(most - least <= 1.0 + 1e-4, "an advance of {advance} is a cell of {least} on one screen and of {most} on another");
        }
        // The grid that fits a room is whole cells inside it, and one more would not fit, at every scale.
        for room in [320.0f32, 800.0, 1264.5] {
            for advance in ADVANCES {
                for scale in SCALES {
                    let cell = cell_box(advance, CellWidth::default(), scale).width;
                    let cols = columns(room, cell);
                    assert!(cols as f32 * cell <= room + 1e-3, "{cols} cells of {cell} are over a room of {room} at {scale}");
                    assert!((cols + 1) as f32 * cell > room - 1e-3, "one more cell of {cell} would fit a room of {room} at {scale}");
                }
            }
        }
    }
}

// How far the rows of a pane are moved down for the anchor it has (`grid_anchor`, b3505).
#[cfg(test)]
#[path = "font_cells_anchor_tests.rs"]
mod anchor_tests;
