//! Settings, Appearance: the block `Color schemes` (a heading and a strip for each mode) holds in the windows the app has. What must hold is short: the words of a heading and its `+ New` do not meet,
//! `+ New` is inside the card under its heading, the strip is inside that card, no part of the block meets a part of the other mode's, and `Dark Mode` stands under the strip of `Light Mode`. This is read at
//! five window widths, at Interface size 100 and 140 per cent (the most the app offers: a 150 that is asked for is read as 140, `UiScale::snapped`) and in both of Cursio's looks. The hostile
//! catalogues (a look of a person's own with a name of three hundred letters, thirty of them) are in `theme_modes_hostile.rs` and call `the_block_holds` too.

use super::*;
use crate::config::{Density, UiScale};
use crate::theme::Appearance;
use super::super::theme_pair::{MODES, mode_word};
use super::welcome_settings::narrow;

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

/// What the block must be in one window. The words of a heading are `settings-header-SIDE-mode`, its link `new-look-SIDE`, the card under it `theme-modes-card-SIDE` and the strip in it `theme-carousel-SIDE`.
pub(super) fn the_block_holds(boxes: &Drawn, at: &str) {
    let body = boxes.at("settings-body");
    let sides = MODES.map(|mode| {
        let side = mode_word(mode);
        (side, boxes.at(&format!("settings-header-{side}-mode")), boxes.at(&format!("new-look-{side}")), boxes.at(&format!("theme-modes-card-{side}")), boxes.at(&format!("theme-carousel-{side}")))
    });
    for (side, words, new, card, strip) in sides {
        assert!(card.x >= body.x - 1.0 && card.right() <= body.right() + 1.0, "{at}: the {side} card {card:?} is beyond the sides of the page {body:?}");
        assert!(strip.x >= card.x - 1.0 && strip.right() <= card.right() + 1.0, "{at}: the {side} strip {strip:?} is beyond the sides of its card {card:?}");
        assert!(strip.y >= card.y - 1.0 && strip.bottom() <= card.bottom() + 1.0, "{at}: the {side} strip {strip:?} is beyond the top or the foot of its card {card:?}");
        assert!(new.right() <= card.right() + 1.0 && new.x >= card.x - 1.0, "{at}: `+ New` of the {side} heading {new:?} is beyond the sides of the card {card:?} under it");
        assert!(!meet(words, new), "{at}: the words of the {side} heading {words:?} meet its `+ New` {new:?}");
        assert!(words.bottom() <= card.y + 1.0 && new.bottom() <= card.y + 1.0, "{at}: the {side} heading {words:?} {new:?} is over its card {card:?}");
    }
    // One section over the other: the Dark heading starts under the Light card, and nothing of one meets anything of the other.
    let ((_, light_words, light_new, light_card, light_strip), (_, dark_words, dark_new, dark_card, dark_strip)) = (sides[0], sides[1]);
    assert!(dark_words.y >= light_card.bottom() - 1.0 && dark_new.y >= light_card.bottom() - 1.0, "{at}: the Dark heading {dark_words:?} is not under the Light card {light_card:?}");
    let (first, second) = ([light_words, light_new, light_card, light_strip], [dark_words, dark_new, dark_card, dark_strip]);
    for a in first {
        for b in second {
            assert!(!meet(a, b), "{at}: a part of the Light section {a:?} meets a part of the Dark one {b:?}");
        }
    }
}

#[gpui_kit::test]
fn the_two_sections_stand_one_over_the_other_inside_their_cards_in_five_widths_two_sizes_and_both_looks(cx: &mut TestAppContext) {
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
            the_block_holds(boxes, at);
        }
    }
    whole_again();
}
