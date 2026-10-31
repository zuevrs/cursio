//! Settings, Appearance: the rows `Light` and `Dark` under Auto grow with their chips (`fix157` t1, the mend of the rows of `build104` t1).
//! A row is as tall as its chips need, from one line to as many as the looks are, and the one stands over the other with the room a row has
//! of its own: no box of the Light row meets a box of the Dark row, each row's own box holds every chip of it, the `All` of a row is the last
//! of its own chips, and the words of a row (`Light` and what it says under it) never go under the chips. `build104` drew a row one line
//! high whatever its chips came to (the control's box was the title's line, 22 points), so the chips of the Light row, which go on to a
//! second line, stood on the first line of the Dark row. This is read at five window widths, at Interface size 100 and 140 per cent (the
//! most the app offers: a 150 that is asked for is read as 140, `UiScale::snapped`) and in both of Cursio's looks. The hostile rows (a look
//! of a person's own with a name of three hundred letters, thirty of them) are in `theme_pair_hostile.rs` and call `the_rows_hold` too.

use super::welcome_settings::narrow;
use super::*;
use crate::config::{Density, UiScale};
use crate::theme::Appearance;

/// The window widths in points. The two narrowest are windows that nobody can open (the app's least is 560, `window_min_size`); they stay
/// because a row that holds there holds in every window the app has.
pub(super) const WIDTHS: [f32; 5] = [350.0, 410.0, 520.0, 700.0, 900.0];

/// Interface size, in per cent: the whole and the most the app has (`UiScale::MOST`, 140).
pub(super) const SCALES: [u32; 2] = [100, UiScale::MOST];

/// What a chip has between its edge and its words (`widgets::chip`): the probe of a button lies inside that, in its content.
const CHIP_PAD: f32 = 10.0;

/// The room above and under what a row holds, as a row draws it (`row_pad`, 9) less a point or two that the layout rounds away.
const ROW_PAD: f32 = 9.0;

type Chips = Vec<(String, Spot)>;

/// The window drawn at this Interface size and in this one of Cursio's looks, from the next frame on.
pub(super) fn dressed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, percent: u32, appearance: Appearance) {
    crate::scale::set(UiScale(percent), Density::Comfortable);
    cx.update_window(handle, |_, window, cx| {
        crate::scale::apply(window);
        view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
    })
    .expect("the window is open");
}

/// Interface size is a number of this thread, so a test that changed it puts it back.
pub(super) fn whole_again() {
    crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
}

/// Where the chips of one row stand as the eye sees them: every probe `theme-SIDE-*` (Cursio's own, the looks, `All`). The probe of a chip
/// (a button) lies inside the chip's padding, so it is put back out; `All` is a plain box and is its own.
pub(super) fn chips_of(boxes: &Drawn, side: &str) -> Chips {
    let prefix = format!("theme-{side}-");
    let pad = crate::scale::lens(CHIP_PAD);
    boxes
        .0
        .iter()
        .filter(|(name, _)| name.starts_with(&prefix))
        .map(|(name, spot)| {
            let seen = if name.ends_with("-all") { *spot } else { Spot { x: spot.x - pad, w: spot.w + 2.0 * pad, ..*spot } };
            (name.clone(), seen)
        })
        .collect()
}

/// Whether two boxes have some of the page in common (the probes are whole points, so a point of touching is no meeting).
pub(super) fn meet(a: Spot, b: Spot) -> bool {
    a.x < b.right() - 1.0 && b.x < a.right() - 1.0 && a.y < b.bottom() - 1.0 && b.y < a.bottom() - 1.0
}

/// The box that holds all of these: its top, the lowest edge, and the sides.
fn hull(chips: &[(String, Spot)]) -> Spot {
    let left = chips.iter().map(|(_, spot)| spot.x).fold(f32::MAX, f32::min);
    let top = chips.iter().map(|(_, spot)| spot.y).fold(f32::MAX, f32::min);
    let right = chips.iter().map(|(_, spot)| spot.right()).fold(f32::MIN, f32::max);
    let bottom = chips.iter().map(|(_, spot)| spot.bottom()).fold(f32::MIN, f32::max);
    Spot { x: left, y: top, w: right - left, h: bottom - top }
}

/// What the chips must be, read from the probes that a row has always had (the chips and the title): no chip of the Light row meets a chip of
/// the Dark row, no two chips of a row meet, and the words of a row (the title's box) are under no chip. These come first, and for every
/// window before any other check, so that a row one line high says what it did (the chips of the one drawn on the chips of the other) and not
/// that a probe it never had is missing.
pub(super) fn the_chips_stand_apart(boxes: &Drawn, at: &str) {
    let (light, dark) = (chips_of(boxes, "light"), chips_of(boxes, "dark"));
    assert!(!light.is_empty() && !dark.is_empty(), "{at}: both rows have chips: {light:?} {dark:?}");
    for (a, a_box) in &light {
        for (b, b_box) in &dark {
            assert!(!meet(*a_box, *b_box), "{at}: {a} {a_box:?} of the Light row meets {b} {b_box:?} of the Dark row");
        }
    }
    for (side, chips) in [("light", &light), ("dark", &dark)] {
        for (i, (a, a_box)) in chips.iter().enumerate() {
            for (b, b_box) in &chips[i + 1..] {
                assert!(!meet(*a_box, *b_box), "{at}: {a} {a_box:?} meets {b} {b_box:?} in the {side} row");
            }
        }
        // The words stand in a column of their own: no chip of either row is in the title's box (which is the words' column).
        let title = boxes.at(&format!("settings-row-{side}"));
        for (name, chip) in light.iter().chain(&dark) {
            assert!(!meet(title, *chip), "{at}: the words of the {side} row {title:?} go under {name} {chip:?}");
        }
    }
}

/// What the two rows must be besides: each has a box of its own (`settings-line-light`, `settings-line-dark`) that holds all its chips and
/// grows with them, the one stands over the other with nothing between but a hairline, the title is in its row, and `All` is the last chip.
pub(super) fn the_rows_hold_their_chips(boxes: &Drawn, at: &str) {
    let (light, dark) = (chips_of(boxes, "light"), chips_of(boxes, "dark"));
    let pad = crate::scale::lens(ROW_PAD);
    let (light_row, dark_row) = (boxes.at("settings-line-light"), boxes.at("settings-line-dark"));
    // One over the other, and nothing between them but a hairline: a row that keeps its own room for what it holds.
    assert!(light_row.bottom() <= dark_row.y + 1.0 && dark_row.y - light_row.bottom() <= 2.0, "{at}: the Dark row {dark_row:?} follows the Light row {light_row:?}");
    assert!(!meet(light_row, dark_row), "{at}: the rows {light_row:?} {dark_row:?} meet");
    for (side, row, chips) in [("light", light_row, &light), ("dark", dark_row, &dark)] {
        let title = boxes.at(&format!("settings-row-{side}"));
        let held = hull(chips);
        for (name, chip) in chips {
            assert!(chip.x >= row.x - 1.0 && chip.right() <= row.right() + 1.0, "{at}: {name} {chip:?} is beyond the sides of the {side} row {row:?}");
            assert!(chip.y >= row.y + pad - 2.0 && chip.bottom() <= row.bottom() - pad + 2.0, "{at}: {name} {chip:?} is not inside the {side} row {row:?}, which keeps {pad} above and under");
        }
        // The row grows with its chips: it is as tall as they are with its room round them, and no taller than its chips and its words come to
        // with the one stood on the other (a narrow window puts the control under the words): the title and four lines of what it says.
        assert!(row.h + 1.0 >= held.h + 2.0 * pad, "{at}: the {side} row {row:?} is lower than its chips {held:?} need");
        let words = title.h + crate::scale::lens(2.0) + 4.0 * crate::scale::lens(17.0);
        assert!(
            row.h <= held.h + words + 2.0 * pad + crate::scale::lens(8.0) + 1.0,
            "{at}: the {side} row {row:?} is much higher than its chips {held:?} and its words {words} need"
        );
        assert!(title.y >= row.y - 1.0 && title.bottom() <= row.bottom() + 1.0, "{at}: the title {title:?} is not in the {side} row {row:?}");
        // `All` is the last of its row: after every chip, on the last line or at the end of it.
        if let Some((_, all)) = chips.iter().find(|(name, _)| name.ends_with("-all")) {
            for (name, chip) in chips.iter().filter(|(name, _)| !name.ends_with("-all")) {
                assert!(chip.y + 1.0 < all.y || (same(chip.y, all.y) && chip.x < all.x), "{at}: All {all:?} of the {side} row is not after {name} {chip:?}");
            }
        }
    }
}

/// Both, for one window: the chips first.
pub(super) fn the_rows_hold(boxes: &Drawn, at: &str) {
    the_chips_stand_apart(boxes, at);
    the_rows_hold_their_chips(boxes, at);
}

#[gpui_kit::test]
fn the_two_rows_stand_one_over_the_other_with_every_chip_in_its_own_row_in_five_widths_two_sizes_and_both_looks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for percent in SCALES {
        // The windows of one Interface size are drawn first and read after, so that the chips are looked at in all of them before any row's box
        // is: a tree that draws the chips of one row on the other is red for that, in the first window where it does, and not for a box that its
        // rows never had. They are read at the size they were drawn at, because `lens` (what the checks add to a box) is the size of this thread.
        let mut seen: Vec<(String, Drawn)> = Vec::new();
        for appearance in [Appearance::Dark, Appearance::Light] {
            dressed(cx, handle, &view, percent, appearance);
            for width in WIDTHS {
                seen.push((format!("{width} pt wide, interface {percent}%, {appearance:?}"), narrow(cx, handle, width, 900.0)));
            }
        }
        for (at, boxes) in &seen {
            the_chips_stand_apart(boxes, at);
        }
        for (at, boxes) in &seen {
            the_rows_hold_their_chips(boxes, at);
        }
    }
    whole_again();
}

// The two pictures that `build104` drew of these rows had the chips of the Light row on the chips of the Dark row (its rows were one line high,
// the chips went on to the next line). Each is a controls file as the window wrote it. These two tests give the check those boxes and want it to
// say so by naming the chips: the check sees the fault that was drawn, and a tree that draws it again is red in the sweep above for that same reason.
/// The probes of the two rows in `build104`'s app, in the window as its scene opened it (`controls-theme-pair-own.txt` of its pictures).
const BUILD104_OWN: &str = "\
settings-row-dark: 482 821 120 22\n\
settings-row-light: 482 762 190 22\n\
theme-dark-all: 1003 867 31 26\n\
theme-dark-ayu-mirage: 952 835 72 26\n\
theme-dark-catppuccin-mocha: 815 803 122 26\n\
theme-dark-dracula: 636 803 50 26\n\
theme-dark-everforest-dark: 733 835 101 26\n\
theme-dark-gruvbox-dark: 877 771 89 26\n\
theme-dark-kanagawa: 860 835 66 26\n\
theme-dark-nord: 992 771 32 26\n\
theme-dark-one-dark: 963 803 61 26\n\
theme-dark-own: 655 771 76 26\n\
theme-dark-rose-pine: 643 835 64 26\n\
theme-dark-solarized-dark: 757 771 94 26\n\
theme-dark-tokyo-night: 712 803 77 26\n\
theme-light-all: 1003 776 31 26\n\
theme-light-catppuccin-latte: 876 776 111 26\n\
theme-light-gruvbox-light: 933 744 91 26\n\
theme-light-own: 706 744 78 26\n\
theme-light-solarized-light: 810 744 97 26\n\
";

/// The same in a window of 700 x 720 (its `controls-theme-pair-narrow.txt`).
const BUILD104_NARROW: &str = "\
settings-row-dark: 57 526 154 22\n\
settings-row-light: 57 467 224 22\n\
theme-dark-all: 612 572 31 26\n\
theme-dark-ayu-mirage: 561 540 72 26\n\
theme-dark-catppuccin-mocha: 424 508 122 26\n\
theme-dark-dracula: 245 508 50 26\n\
theme-dark-everforest-dark: 342 540 101 26\n\
theme-dark-gruvbox-dark: 486 476 89 26\n\
theme-dark-kanagawa: 469 540 66 26\n\
theme-dark-nord: 601 476 32 26\n\
theme-dark-one-dark: 572 508 61 26\n\
theme-dark-own: 264 476 76 26\n\
theme-dark-rose-pine: 252 540 64 26\n\
theme-dark-solarized-dark: 366 476 94 26\n\
theme-dark-tokyo-night: 321 508 77 26\n\
theme-light-all: 612 481 31 26\n\
theme-light-catppuccin-latte: 485 481 111 26\n\
theme-light-gruvbox-light: 542 449 91 26\n\
theme-light-own: 315 449 78 26\n\
theme-light-solarized-light: 419 449 97 26\n\
";

/// A controls file as the window wrote it, a line for each control: `name: x y width height`.
fn recorded(text: &str) -> Drawn {
    Drawn(
        text.lines()
            .filter_map(|line| {
                let (name, at) = line.split_once(": ")?;
                let at: Vec<f32> = at.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                (at.len() == 4).then(|| (name.to_string(), Spot { x: at[0], y: at[1], w: at[2], h: at[3] }))
            })
            .collect(),
    )
}

#[test]
#[should_panic(expected = "of the Light row meets")]
fn the_check_names_the_chips_that_build104_drew_on_each_other_in_the_window_as_its_scene_opened_it() {
    the_rows_hold(&recorded(BUILD104_OWN), "build104, as its scene opened the window");
}

#[test]
#[should_panic(expected = "of the Light row meets")]
fn the_check_names_the_chips_that_build104_drew_on_each_other_in_a_window_700_wide() {
    the_rows_hold(&recorded(BUILD104_NARROW), "build104, a window 700 wide");
}
