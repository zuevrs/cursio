//! Settings, Appearance: the rows `Light` and `Dark` under looks that a person may bring along and nobody planned for (`fix157` t1, hostile).
//! The catalogue is what a Mac says it has (the built-in looks and the person's own imported ones), so each test says its own list
//! (`theme_pair::set_test_looks`): a look with a name of three hundred letters, a name in letters that run from the right, thirty looks
//! of one kind, and a row with nothing behind its `All`. Every one is read with the same rules as the ordinary rows (`the_rows_hold`:
//! no chip of one row meets a chip of the other, each row holds its own chips, the words keep their column) at the widths and sizes that
//! `theme_pair_fit` uses, and a name that is too long is cut whole by `graphemes` and does not wrap over the next row.

use super::theme_pair_fit::{SCALES, WIDTHS, chips_of, dressed, the_rows_hold, whole_again};
use super::welcome_settings::narrow;
use super::*;
use crate::theme::{Appearance, Scheme, schemes};

/// The built-in looks and these more, each of the person's own: the name and the kind it is of.
fn with_looks(more: impl IntoIterator<Item = (String, Appearance)>) -> &'static [Scheme] {
    let mut all: Vec<Scheme> = schemes::all().to_vec();
    for (at, (name, family)) in more.into_iter().enumerate() {
        let mut look = *schemes::default_for(family);
        look.id = Box::leak(format!("imported-hostile-{at}").into_boxed_str());
        look.name = Box::leak(name.into_boxed_str());
        look.family = family;
        all.push(look);
    }
    Box::leak(all.into_boxed_slice())
}

/// The window on this list of looks, looked at everywhere that `theme_pair_fit` looks, with the list put back at the end.
fn the_rows_hold_for(cx: &mut TestAppContext, looks: &'static [Scheme], what: &str) {
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for percent in SCALES {
        for appearance in [Appearance::Dark, Appearance::Light] {
            dressed(cx, handle, &view, percent, appearance);
            for width in WIDTHS {
                let boxes = narrow(cx, handle, width, 900.0);
                the_rows_hold(&boxes, &format!("{what}: {width} pt wide, interface {percent}%, {appearance:?}"));
            }
        }
    }
    whole_again();
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_look_with_a_name_of_three_hundred_letters_is_cut_in_its_chip_and_never_wraps_over_the_next_row(cx: &mut TestAppContext) {
    // The widest letter, so that the cut name is as wide as a name of that many letters can be.
    let looks = with_looks([("W".repeat(300), Appearance::Light), (format!("Imported: {}", "M".repeat(300)), Appearance::Dark)]);
    the_rows_hold_for(cx, looks, "a name of 300 letters");
    // The chips say the cut name, not the whole one: the label ends in an ellipsis after 24 letters.
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = narrow(cx, handle, 900.0, 900.0);
    let long = chips_of(&boxes, "light").into_iter().find(|(name, _)| name == "theme-light-imported-hostile-0").expect("the long look is a chip").1;
    let ordinary = chips_of(&boxes, "light").into_iter().find(|(name, _)| name == "theme-light-solarized-light").expect("an ordinary look is a chip").1;
    assert!(long.w <= crate::scale::lens(24.0 * 13.0 + 40.0), "the cut name {long:?} is at most 24 wide letters and an ellipsis");
    assert!(long.w > ordinary.w, "the long name {long:?} is a wide chip all the same: {ordinary:?}");
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_name_in_letters_that_run_from_the_right_and_one_with_emoji_and_accents_stand_in_their_rows(cx: &mut TestAppContext) {
    let arabic = "\u{646}\u{633}\u{642} \u{627}\u{644}\u{623}\u{644}\u{648}\u{627}\u{646} \u{627}\u{644}\u{62E}\u{627}\u{635} \u{628}\u{64A} \u{628}\u{627}\u{644}\u{63A}\u{629} \u{627}\u{644}\u{637}\u{648}\u{644} \u{62C}\u{62F}\u{627}";
    let hebrew = "\u{5E2}\u{5E8}\u{5DB}\u{5EA} \u{5E6}\u{5D1}\u{5E2}\u{5D9}\u{5DD} \u{5D0}\u{5D9}\u{5E9}\u{5D9}\u{5EA} \u{5D0}\u{5E8}\u{5D5}\u{5DB}\u{5D4} \u{5DE}\u{5D0}\u{5D5}\u{5D3}";
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let looks = with_looks([
        (arabic.to_string(), Appearance::Light),
        (hebrew.to_string(), Appearance::Dark),
        (format!("{}{family}{}", "a".repeat(22), "b".repeat(10)), Appearance::Light),
        (format!("e\u{301}\u{302}\u{303} {}", "x".repeat(40)), Appearance::Dark),
    ]);
    the_rows_hold_for(cx, looks, "names that run from the right, emoji and accents");
}

#[gpui_kit::test]
fn thirty_looks_in_one_row_make_it_as_many_lines_as_they_need_and_the_rows_do_not_meet(cx: &mut TestAppContext) {
    let looks = with_looks(
        (0..30).map(|at| (format!("Imported look {at}"), Appearance::Light)).chain((0..30).map(|at| (format!("Imported night {at}"), Appearance::Dark))),
    );
    the_rows_hold_for(cx, looks, "thirty looks of each kind");
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = narrow(cx, handle, 900.0, 900.0);
    let lines = |side: &str| {
        let mut tops: Vec<f32> = chips_of(&boxes, side).iter().map(|(_, spot)| spot.y).collect();
        tops.sort_by(f32::total_cmp);
        tops.dedup_by(|a, b| (*a - *b).abs() <= 2.0);
        tops.len()
    };
    assert!(lines("light") >= 4 && lines("dark") >= 4, "thirty looks cannot stand in two lines: light {} dark {}", lines("light"), lines("dark"));
    // The row is as tall as its lines: the Light row is as many chip lines as it says and the Dark row starts under it.
    let (light, dark) = (boxes.at("settings-line-light"), boxes.at("settings-line-dark"));
    assert!(dark.y >= light.bottom() - 1.0, "{dark:?} under {light:?}");
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_row_with_nothing_behind_its_all_has_no_all_and_the_rows_still_hold(cx: &mut TestAppContext) {
    // No dark look of any kind in the list: the Light row has nothing to open, the Dark row has Cursio's own and the light ones behind All.
    let light_only: Vec<Scheme> = schemes::all().iter().filter(|look| look.family == Appearance::Light).copied().collect();
    let looks: &'static [Scheme] = Box::leak(light_only.into_boxed_slice());
    // The window is closed (its lock is let go) before `the_rows_hold_for` opens its own: one window test opens one window at a time.
    {
        super::super::theme_pair::set_test_looks(Some(looks));
        let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
        let boxes = narrow(cx, handle, 900.0, 900.0);
        assert!(!boxes.has("theme-light-all"), "nothing is behind All of the Light row: {:?}", chips_of(&boxes, "light"));
        assert!(boxes.has("theme-dark-all"), "the Dark row has the light looks behind its All");
    }
    the_rows_hold_for(cx, looks, "no look of the dark kind");
}
