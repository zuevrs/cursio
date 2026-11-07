//! Settings, Appearance: the rows `Light` and `Dark` under Auto are ONE select each (`build170_settings_pages_calm` p1). Until then each look was a chip of its own and
//! a row grew with them (`fix157` t1 mended the rows of `build104` t1, which drew the chips of the Light row on the Dark row). A row is now its words and one chip with
//! the swatch of the look at its head, so what must hold is short: the chip is between the least and the most of a select that has a swatch, no chip meets the other
//! chip or the words of either row, the Dark row stands under the Light row, and both chips are inside their card. This is read at five window widths, at Interface
//! size 100 and 140 per cent (the most the app offers: a 150 that is asked for is read as 140, `UiScale::snapped`) and in both of Cursio's looks. The hostile
//! rows (a look of a person's own with a name of three hundred letters, thirty of them) are in `theme_pair_hostile.rs` and call `the_rows_hold` too.

use super::welcome_settings::narrow;
use super::*;
use crate::config::{Density, UiScale};
use crate::theme::Appearance;

/// The window widths in points. The two narrowest are windows that nobody can open (the app's least is 560, `window_min_size`); they stay
/// because a row that holds there holds in every window the app has.
pub(super) const WIDTHS: [f32; 5] = [350.0, 410.0, 520.0, 700.0, 900.0];

/// Interface size, in per cent: the whole and the most the app has (`UiScale::MOST`, 140).
pub(super) const SCALES: [u32; 2] = [100, UiScale::MOST];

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

/// Whether two boxes have some of the page in common (the probes are whole points, so a point of touching is no meeting).
pub(super) fn meet(a: Spot, b: Spot) -> bool {
    a.x < b.right() - 1.0 && b.x < a.right() - 1.0 && a.y < b.bottom() - 1.0 && b.y < a.bottom() - 1.0
}

/// The card of the page that holds this box.
fn card_of(boxes: &Drawn, inside: Spot, at: &str) -> Spot {
    (0..)
        .map_while(|n| boxes.0.get(&format!("settings-card-{n}")).copied())
        .find(|card| card.x <= inside.x + 1.0 && inside.right() <= card.right() + 1.0 && card.y <= inside.y + 1.0 && inside.bottom() <= card.bottom() + 1.0)
        .unwrap_or_else(|| panic!("{at}: no card of the page holds {inside:?}"))
}

/// What the two rows must be in one window. The select of a row is the chip `select-scheme-SIDE` and the words of a row are its title's box `settings-row-SIDE`.
pub(super) fn the_rows_hold(boxes: &Drawn, at: &str) {
    let least = crate::scale::lens(controls::SELECT_LEAST);
    let most = crate::scale::lens(controls::SELECT_MOST + controls::SELECT_LEAD + controls::SM);
    let (light, dark) = (boxes.at("select-scheme-light"), boxes.at("select-scheme-dark"));
    let (light_words, dark_words) = (boxes.at("settings-row-light"), boxes.at("settings-row-dark"));
    for (side, chip) in [("light", light), ("dark", dark)] {
        assert!(chip.w + 1.0 >= least && chip.w <= most + 1.0, "{at}: the {side} select {chip:?} is not between {least} and {most} wide");
        let card = card_of(boxes, chip, at);
        assert!(chip.x >= card.x && chip.right() <= card.right() + 1.0, "{at}: the {side} select {chip:?} is beyond the sides of its card {card:?}");
    }
    // Nothing meets anything: two chips, two titles, and the title of a row against the chip of the other and its own.
    let parts = [("the Light select", light), ("the Dark select", dark), ("the Light words", light_words), ("the Dark words", dark_words)];
    for (i, (a, a_box)) in parts.iter().enumerate() {
        for (b, b_box) in &parts[i + 1..] {
            assert!(!meet(*a_box, *b_box), "{at}: {a} {a_box:?} meets {b} {b_box:?}");
        }
    }
    // One row over the other: the Dark row starts under the Light row's chip and under its words.
    assert!(dark_words.y >= light_words.bottom() - 1.0 && dark_words.y >= light.bottom() - 1.0, "{at}: the Dark row {dark_words:?} is not under the Light row {light_words:?} {light:?}");
    assert!(dark.y >= light.bottom() - 1.0, "{at}: the Dark select {dark:?} is not under the Light select {light:?}");
}

#[gpui_kit::test]
fn the_two_rows_stand_one_over_the_other_with_one_select_each_in_five_widths_two_sizes_and_both_looks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for percent in SCALES {
        // The windows of one Interface size are drawn first and read after: they are read at the size they were drawn at, because `lens` is the size of this thread.
        let mut seen: Vec<(String, Drawn)> = Vec::new();
        for appearance in [Appearance::Dark, Appearance::Light] {
            dressed(cx, handle, &view, percent, appearance);
            for width in WIDTHS {
                seen.push((format!("{width} pt wide, interface {percent}%, {appearance:?}"), narrow(cx, handle, width, 900.0)));
            }
        }
        for (at, boxes) in &seen {
            the_rows_hold(boxes, at);
        }
    }
    whole_again();
}
