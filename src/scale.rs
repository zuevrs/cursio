//! How big the interface is, and how roomy its lists are.
//!
//! The chrome (the bars, the rows, the panels, the menus, the settings) is written in points as `px(14.0)`, some 1,800 of
//! them. Rather than a second spelling of each, a file of the chrome takes `px` from here in place of GPUI's
//! (`use crate::scale::px`): it is GPUI's `px` times the scale the person chose (`ui_scale`), so every length that is
//! written as a literal follows it, and so does every named length that goes through it (`controls::SM`, `BAR_HEIGHT`).
//!
//! So inside the chrome a length is in design points, the points of an interface at 100 per cent. What comes in from the
//! window (its size, where the pointer is, the bounds something was drawn in) is real points and is turned into design
//! points first (`viewport`, `design`); what goes out is real again when it is drawn. Layout arithmetic (how wide the
//! panels are, how many rows fit) is done in design points and needs no knowing of the scale.
//!
//! GPUI's rem size is set to the same factor (`apply`), so what the component library draws in rems (the height of its
//! buttons, its text) follows as well.
//!
//! What does not follow: the text of the panes (`element.rs` and `view.rs` keep GPUI's own `px`: the terminal has its own
//! size), what the system draws (the traffic lights, the menus of the menu bar, notifications), and the files that have not
//! taken `px` from here (the chat, `chat_ui.rs` and `chat_states.rs`, and the welcome).
//!
//! Density is the second choice here: comfortable or compact rows. Each list asks `row_height` for its row, which is one
//! table with the two numbers of each.

use crate::config::{Density, UiScale};
use gpui_kit::{Pixels, Size, Window, size};
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[cfg(not(test))]
static PERCENT: AtomicU32 = AtomicU32::new(UiScale::WHOLE);
#[cfg(not(test))]
static COMPACT: AtomicBool = AtomicBool::new(false);
/// How many device pixels a point is on the screen of the window that drew last (GPUI's scale factor, as the bits of an `f32`): 2.0 to begin with, as on a Retina screen.
#[cfg(not(test))]
static DEVICE: AtomicU32 = AtomicU32::new(0x4000_0000);

// In the test binary the scale is the test's own, as its window is (the same reason as `SESSION_DRAFT_CLAIMS`: the tests are threads of
// one process). A test that asks for 140 per cent (`panel_foot_tests`) changed what the window tests beside it measured: `usage_tests`
// failed in a gate with a left edge of 8 (6 times 1.4) and a switch of 31 (22 times 1.4).
#[cfg(test)]
thread_local! {
    static PERCENT: std::cell::Cell<u32> = const { std::cell::Cell::new(UiScale::WHOLE) };
    static COMPACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DEVICE: std::cell::Cell<f32> = const { std::cell::Cell::new(2.0) };
}

/// What the interface is drawn at from now on, in every window. The caller asks for a new frame.
pub fn set(scale: UiScale, density: Density) {
    let (percent, compact) = (UiScale::snapped(i64::from(scale.0)).0, density == Density::Compact);
    #[cfg(not(test))]
    {
        PERCENT.store(percent, Ordering::Relaxed);
        COMPACT.store(compact, Ordering::Relaxed);
    }
    #[cfg(test)]
    {
        PERCENT.set(percent);
        COMPACT.set(compact);
    }
}

/// The scale in per cent.
pub fn percent() -> u32 {
    #[cfg(not(test))]
    {
        PERCENT.load(Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        PERCENT.get()
    }
}

/// What every length is multiplied by.
pub fn factor() -> f32 {
    percent() as f32 / 100.0
}

/// How roomy the lists are now.
pub fn density() -> Density {
    #[cfg(not(test))]
    let compact = COMPACT.load(Ordering::Relaxed);
    #[cfg(test)]
    let compact = COMPACT.get();
    if compact { Density::Compact } else { Density::Comfortable }
}

/// A line of this many points or fewer is a hair (a rule, a ring): it is not made thicker, which would only blur it.
const HAIR_LINE: f32 = 1.5;

/// `points` of design, as many points as they are at this factor, to the half point: a whole device pixel on the screens
/// that have two to the point, so that edges stay sharp. A hair is left as it is, and so is everything at 100 per cent.
fn scaled(points: f32, factor: f32) -> f32 {
    if (factor - 1.0).abs() < f32::EPSILON || points.abs() <= HAIR_LINE {
        return points;
    }
    (points * factor * 2.0).round() / 2.0
}

/// A length of design, in the real points it is drawn at now. For arithmetic that is compared with what the window says.
pub fn lens(points: f32) -> f32 {
    scaled(points, factor())
}

/// `lens` for a scale that is not the one that is set yet: the window that is about to open is told where its three buttons go, in real points, before the interface has been
/// given its scale (`Shell::new` sets it when the window is made), so the first placing asks for the scale that the config names (`app.rs`, b1010).
pub fn lens_for(points: f32, scale: UiScale) -> f32 {
    scaled(points, UiScale::snapped(i64::from(scale.0)).0 as f32 / 100.0)
}

/// GPUI's `px` for a length of the chrome: the scale follows it.
pub fn px(points: f32) -> Pixels {
    gpui_kit::px(lens(points))
}

/// A length that is already real: where something is in the window, what the system decided. It does not scale.
pub fn raw(points: f32) -> Pixels {
    gpui_kit::px(points)
}

/// Real points, as design points: how wide the window is, in the units the chrome lays itself out in.
pub fn design(real: f32) -> f32 {
    real / factor()
}

/// The window that draws says how many device pixels a point is on its screen (GPUI's scale factor), so that a length counted here is the one that the screen holds (`on_device`).
pub fn note_device(factor: f32) {
    let factor = if factor.is_finite() && factor >= 0.5 { factor } else { 2.0 };
    #[cfg(not(test))]
    DEVICE.store(factor.to_bits(), Ordering::Relaxed);
    #[cfg(test)]
    DEVICE.set(factor);
}

fn device() -> f32 {
    #[cfg(not(test))]
    {
        f32::from_bits(DEVICE.load(Ordering::Relaxed))
    }
    #[cfg(test)]
    {
        DEVICE.get()
    }
}

/// A length of real points as the screen holds one that a file wrote down: GPUI keeps every size it is given to a whole device pixel, and a half goes toward zero, so 31.5 points are 31 on a
/// screen of one pixel to the point and stay 31.5 on a screen of two.
pub fn on_device(real: f32) -> f32 {
    let scale = device();
    let pixels = real * scale;
    (pixels.abs() - 0.5).ceil().copysign(pixels) / scale
}

/// A length of design as a layout has it once the screen has held it, back in design points. A list that is counted (where its row in front is, how long it is) counts each length so:
/// a sum of the design lengths is where nothing is, for each length is held to the half point and then to the device pixel by itself.
pub fn laid(points: f32) -> f32 {
    design(on_device(lens(points)))
}

/// The window's size in design points.
pub fn viewport(window: &Window) -> Size<Pixels> {
    let real = window.viewport_size();
    size(raw(design(f32::from(real.width))), raw(design(f32::from(real.height))))
}

/// Gives the window the rem size that goes with the scale, which the component library draws by.
pub fn apply(window: &mut Window) {
    window.set_rem_size(gpui_kit::px(16.0 * factor()));
}

/// A list whose rows density changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A session in the panel at the left.
    Session,
    /// A changed file in the panel at the right.
    Change,
    /// A line of the files.
    File,
    /// A tab of the sidebar that has one line.
    Tab,
    /// A row of two lines whose second is a quiet line of facts (a tab of a list that was asked to say them, `tab_facts`).
    Two,
    /// A tab of the list of what goes on (the eye): its name, under it how its agent stands at 11 points, and the age at the end of that
    /// line. Rex's row of the same list is 44.
    Agent,
    /// A row of the palette.
    Palette,
    /// A setting in a page, and a line of a list that grows (the computers, the programs).
    Setting,
    Listed,
}

/// What the compact density takes off a row of a list, in design points.
const COMPACT_CUT: f32 = 4.0;

/// How tall a tab of the list is, and the row of the list of what goes on with the line under its name: 30 and 44, the heights that Rex's own code gives its list (the 46 that
/// stood here was read from the frames of its video). The compact density takes four off a tab and six off the other, the 13 per cent that a row of another height loses (four off
/// the 44 would be 9).
const TAB_ROW: f32 = 30.0;
/// The row of a tab of the list, which holds the cards of its panes (22 across, `sidebar::fan`) with air round them: 35, compact 31 (a row of a tab is 35 where a
/// session's is 30). A session's row stays the 30 of `TAB_ROW`, and a tab with a line of facts under its name is `LIST_ROW_TWO` (6 more than a tab, as it was).
const LIST_ROW: f32 = 35.0;
const LIST_ROW_TWO: f32 = 41.0;
const AGENT_ROW: f32 = 44.0;
const AGENT_CUT: f32 = 6.0;

/// How tall a line of the panel at the right is, a file of the tree and a changed file, and what the compact density takes off it. The study
/// of that panel (design65, his A949j: «весь правый сайдбар … ужасный по дизайну»; the table is over `HEAD_EDGE` in `workspace/card.rs`) read
/// 22 in the explorer that Cursor carries and 28 in the tree of its Glass; the middle, 26, was taken first, and the line is now the 28 of the Glass tree, which is the pitch that the
/// tree is set against, while 24 compact is still the least a row may be (a hit area). A row of 28 has the corner of a control, which is what `Form::of_height` says of its height.
const PANEL_ROW: f32 = 28.0;
const PANEL_CUT: f32 = 4.0;

/// The comfortable height of each row and its compact one, in design points. A row of one line of a list or a menu is `controls::ROW` (32, compact 28) and a row of two lines
/// `controls::ROW_TWO` (36, compact 32); the exceptions are the session of the sidebar's list (`TAB_ROW`, 30, compact 26), the tab in the same list, which holds the cards of its panes (`LIST_ROW`, 35, compact 31; with a line of facts `LIST_ROW_TWO`, 41, compact 37), the row of the list of what goes on, which has room for a
/// name and a state at 11 points and an age (`AGENT_ROW`, 44, compact 38), and the two rows of the panel at the right (`PANEL_ROW`, 28, compact 24). A page's own rows (`Setting`,
/// `Listed`) are as tall as their words and the room round them make them, and these are the least they are.
const ROWS: [(Row, f32, f32); 9] = [
    (Row::Session, TAB_ROW, TAB_ROW - COMPACT_CUT),
    (Row::Change, PANEL_ROW, PANEL_ROW - PANEL_CUT),
    (Row::File, PANEL_ROW, PANEL_ROW - PANEL_CUT),
    (Row::Tab, LIST_ROW, LIST_ROW - COMPACT_CUT),
    (Row::Two, LIST_ROW_TWO, LIST_ROW_TWO - COMPACT_CUT),
    (Row::Agent, AGENT_ROW, AGENT_ROW - AGENT_CUT),
    (Row::Palette, crate::controls::ROW, crate::controls::ROW - COMPACT_CUT),
    (Row::Setting, 52.0, 44.0),
    (Row::Listed, 44.0, 37.0),
];

/// The room above and below the words of the rows that have some, comfortable and compact: a row whose words are two lines
/// is as tall as they and this make it, whatever its least height says.
const PADS: [(Row, f32, f32); 3] = [(Row::Setting, 9.0, 6.0), (Row::Change, 3.0, 2.0), (Row::Listed, 8.0, 5.0)];

/// What the density the file asks for makes of the rows of the lists: the file's word is the engine's (`config::Density`), the sizes are the window's.
pub trait DensityRows: Copy {
    /// How tall a row of this list is, in design points.
    fn row_height(self, row: Row) -> f32;

    /// The room above and below the words of a row of this list, in design points.
    fn row_pad(self, row: Row) -> f32;
}

impl DensityRows for Density {
    fn row_height(self, row: Row) -> f32 {
        let (_, comfortable, compact) = ROWS.iter().find(|(known, ..)| *known == row).copied().unwrap_or((row, 32.0, 28.0));
        if self == Density::Compact { compact } else { comfortable }
    }

    fn row_pad(self, row: Row) -> f32 {
        let (_, comfortable, compact) = PADS.iter().find(|(known, ..)| *known == row).copied().unwrap_or((row, 4.0, 3.0));
        if self == Density::Compact { compact } else { comfortable }
    }
}

/// How tall a row of this list is now, in design points.
pub fn row_height(row: Row) -> f32 {
    density().row_height(row)
}

/// The room above and below the words of a row of this list now.
pub fn row_pad(row: Row) -> f32 {
    density().row_pad(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_multiplied_and_kept_to_the_half_point() {
        assert_eq!(scaled(28.0, 1.0), 28.0);
        assert_eq!(scaled(28.0, 1.4), 39.0);
        assert_eq!(scaled(28.0, 0.85), 24.0);
        // 13.5 at 85 per cent is 11.475: the nearest half point.
        assert_eq!(scaled(13.5, 0.85), 11.5);
        for percent in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
            for points in [4.0_f32, 8.0, 12.0, 13.5, 24.0, 38.0, 244.0] {
                let made = scaled(points, percent as f32 / 100.0);
                assert!((made * 2.0 - (made * 2.0).round()).abs() < 1e-4, "{points} at {percent}: {made}");
                assert!((made - points * percent as f32 / 100.0).abs() <= 0.25 + 1e-4, "{points} at {percent}: {made}");
            }
        }
    }

    #[test]
    fn a_length_is_held_to_the_device_pixel_as_gpui_holds_a_size_that_is_written_down() {
        // A screen of one pixel to the point: a half goes toward zero; a screen of two keeps the half point.
        note_device(1.0);
        assert_eq!(on_device(31.5), 31.0);
        assert_eq!(on_device(32.5), 32.0);
        assert_eq!(on_device(26.5), 26.0);
        assert_eq!(on_device(26.0), 26.0);
        note_device(2.0);
        assert_eq!(on_device(31.5), 31.5);
        assert_eq!(on_device(26.5), 26.5);
        // A screen of 1.25 pixels to the point: 30 points are 37.5 pixels and are held to 37, which are 29.6 points.
        note_device(1.25);
        assert!((on_device(30.0) - 29.6).abs() < 1e-4, "{}", on_device(30.0));
        note_device(2.0);
    }

    #[test]
    fn the_sum_of_lengths_that_are_laid_is_the_sum_of_what_the_screen_holds_at_every_scale_of_the_interface_and_of_the_screen() {
        let lengths = [25.0_f32, 30.0, 30.0, 44.0, 25.0, 30.0, 28.0, 32.0, 30.0, 46.0];
        for device in [1.0_f32, 1.25, 1.5, 2.0] {
            for percent in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
                set(UiScale(percent), Density::Comfortable);
                note_device(device);
                let held: f32 = lengths.iter().map(|&points| on_device(lens(points))).sum();
                // What a layout that counts by `laid` puts a row at, as GPUI then places it: the sum, in points, held to the device pixel.
                let counted = on_device(lens(lengths.iter().map(|&points| laid(points)).sum()));
                assert!((counted - held).abs() < 1e-2, "at {percent} per cent on a screen of {device}: counted {counted}, held {held}");
            }
        }
        set(UiScale(UiScale::WHOLE), Density::Comfortable);
        note_device(2.0);
    }

    #[test]
    fn a_hair_keeps_its_thickness_at_any_scale() {
        for factor in [0.85, 1.0, 1.4] {
            assert_eq!(scaled(1.0, factor), 1.0);
            assert_eq!(scaled(0.5, factor), 0.5);
            assert_eq!(scaled(0.0, factor), 0.0);
        }
        // What is just over a hair is a length like another.
        assert_eq!(scaled(2.0, 1.4), 3.0);
    }

    #[test]
    fn something_that_is_twice_as_long_stays_twice_as_long() {
        // The proportions of the chrome hold at the extremes, within the half point that edges are kept to.
        for factor in [0.85_f32, 1.15, 1.4] {
            for points in [8.0_f32, 14.0, 22.0, 38.0, 100.0] {
                let (short, long) = (scaled(points, factor), scaled(points * 2.0, factor));
                assert!((long - 2.0 * short).abs() <= 0.5 + 1e-4, "{points} at {factor}: {short} {long}");
            }
        }
    }

    #[test]
    fn a_row_is_a_little_lower_when_compact_and_never_a_row_that_cannot_be_hit() {
        for (row, comfortable, compact) in ROWS {
            assert_eq!(Density::Comfortable.row_height(row), comfortable);
            assert_eq!(Density::Compact.row_height(row), compact);
            let cut = 1.0 - compact / comfortable;
            // Every row keeps the 10 to 18 per cent it always had, the two rows of the panel at the right too since they are 28 and take 4 off.
            assert!((0.10..=0.18).contains(&cut), "{row:?} loses {:.0}%", cut * 100.0);
            assert!(compact >= 24.0, "{row:?} is {compact}: a row is a hit area of 24 points at the least");
        }
        // A row is told once: the table has no row twice.
        for (ix, (row, ..)) in ROWS.iter().enumerate() {
            assert!(!ROWS[ix + 1..].iter().any(|(other, ..)| other == row), "{row:?}");
        }
    }

    #[test]
    fn a_row_of_one_line_is_32_points_and_one_of_two_lines_36_and_compact_takes_4_off_both_in_both_densities() {
        let row = Row::Palette;
        assert_eq!((Density::Comfortable.row_height(row), Density::Compact.row_height(row)), (32.0, 28.0), "{row:?} has one line");
        // Mended to the new fact (the tab of the list holds a card of 22 with air round it, 35, while a session keeps its 30): a tab's row is taller than a session's, by the same five in both
        // densities, and the compact density takes the same four off each.
        for density in [Density::Comfortable, Density::Compact] {
            assert_eq!(density.row_height(Row::Tab) - density.row_height(Row::Session), 5.0, "{density:?}: a tab is five taller than a session");
        }
        // The panel at the right has one height for its two lists, the files and the changed files, in both densities.
        for density in [Density::Comfortable, Density::Compact] {
            assert_eq!(density.row_height(Row::Change), density.row_height(Row::File), "the files and the changed files are one height");
        }
        // Mended to the new fact: a tab with a line of facts is six taller than a tab of one line, as it was (36 over 30), in both densities.
        for density in [Density::Comfortable, Density::Compact] {
            assert_eq!(density.row_height(Row::Two) - density.row_height(Row::Tab), 6.0, "{density:?}: two lines");
        }
        // The one height is the library's pitch of a menu as well, so that no list or menu is paced by itself.
        assert_eq!(Density::Comfortable.row_height(Row::Palette), crate::controls::ROW);
        assert_eq!(crate::controls::ROW, crate::controls::MENU_PITCH);
    }

    /// The sources that were written after the scale and the density were made, and that draw icons.
    const DRAWN_AFTER: [(&str, &str); 13] = [
        ("workspace/card/ship_view.rs", include_str!("workspace/card/ship_view.rs")),
        ("workspace/card/session_rows.rs", include_str!("workspace/card/session_rows.rs")),
        ("workspace/card/preview.rs", include_str!("workspace/card/preview.rs")),
        ("workspace/card/session_marks.rs", include_str!("workspace/card/session_marks.rs")),
        ("workspace/peek.rs", include_str!("workspace/peek.rs")),
        ("workspace/peek/kit.rs", include_str!("workspace/peek/kit.rs")),
        ("workspace/tab_facts.rs", include_str!("workspace/tab_facts.rs")),
        ("workspace/bar.rs", include_str!("workspace/bar.rs")),
        ("settings_ui.rs", include_str!("settings_ui.rs")),
        ("settings_ui/computers.rs", include_str!("settings_ui/computers.rs")),
        ("chat_msgs.rs", include_str!("chat_msgs.rs")),
        ("welcome_ui.rs", include_str!("welcome_ui.rs")),
        ("view.rs", include_str!("view.rs")),
    ];

    /// The calls of `glyph(` in `source` whose size, the second argument, is a number written out: the line, and the call as far
    /// as the size.
    fn icons_of_a_number(source: &str) -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for (at, _) in source.match_indices("glyph(") {
            let before = &source[..at];
            // The definition of a function of that name, and a method or a longer name that ends so, are no calls.
            if before.trim_end().ends_with("fn") || before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let args = &source[at + "glyph(".len()..];
            let (mut depth, mut commas, mut end) = (0, Vec::new(), args.len());
            for (ix, c) in args.char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' if depth == 0 => {
                        end = ix;
                        break;
                    }
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 0 => commas.push(ix),
                    _ => {}
                }
            }
            let Some(&first) = commas.first() else { continue };
            let to = commas.get(1).copied().unwrap_or(end);
            if args[first + 1..to].trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                let line = before.matches('\n').count() + 1;
                found.push((line, format!("glyph({}", args[..to].split_whitespace().collect::<Vec<_>>().join(" "))));
            }
        }
        found
    }

    #[test]
    fn an_icon_in_the_files_that_came_after_the_scale_is_the_size_of_a_control_and_not_a_number_of_its_own() {
        // What is looked for is found, and what is not looked for is let be.
        let sample = "fn glyph(path: &str, size: f32) {}\nglyph(assets::A, 9.0, c)\nglyph(assets::B, controls::ICON, c)\n\
                      x.glyph(a, 5.0, c)\nglyph(if open { assets::C } else { assets::D }, 12.0, c)\nglyph(\n    assets::E,\n    14.0,\n    c)";
        let calls: Vec<_> = icons_of_a_number(sample).into_iter().map(|(line, call)| format!("{line}: {call}")).collect();
        assert_eq!(
            calls,
            ["2: glyph(assets::A, 9.0", "5: glyph(if open { assets::C } else { assets::D }, 12.0", "6: glyph(assets::E, 14.0"]
        );
        // None of the files has one: a picture over its words (the page of a file that cannot be shown) is `ICON_LARGE`.
        let mut left = Vec::new();
        for (file, source) in DRAWN_AFTER {
            for (line, call) in icons_of_a_number(source) {
                left.push(format!("src/{file}:{line}: {call}"));
            }
        }
        assert!(left.is_empty(), "an icon has a size of `controls` (ICON_SMALL, ICON, ICON_LARGE), not a number: {left:#?}");
    }
}
