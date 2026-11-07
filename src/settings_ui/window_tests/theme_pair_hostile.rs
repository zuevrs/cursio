//! Settings, Appearance: the rows `Light` and `Dark` under looks that a person may bring along and nobody planned for (`fix157` t1, hostile; ONE select for each
//! row since `build170_settings_pages_calm` p1). The catalogue is what a Mac says it has (the built-in looks and the person's own imported ones), so each
//! test says its own list (`theme_pair::set_test_looks`): a look with a name of three hundred letters, a name in letters that run from the right, thirty
//! looks of each kind, and a catalogue with no look of the dark kind. Every one is read with the rules of the ordinary rows (`the_rows_hold`: no chip or
//! title of one row meets another, a chip is inside its card and is as wide as a select with a swatch may be) at the widths and sizes that `theme_pair_fit`
//! uses, with the odd look worn and not worn, and its list is read open: no wider than a list may be, no row beyond its sides, no taller than eight rows.
//! A name that is too long is cut whole by `graphemes` and does not wrap over the next row.

use super::keyboard_page::touch;
use super::theme_pair_fit::{SCALES, WIDTHS, dressed, the_rows_hold, whole_again};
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

/// A file that wears the look `light` on the Light side and the look `dark` on the Dark side.
fn wearing(light: &'static str, dark: &'static str) -> Config {
    let mut config = Config::default();
    config.theme_light = ThemeChoice::Scheme(light);
    config.theme_dark = ThemeChoice::Scheme(dark);
    config
}

/// The window on this list of looks and this file, looked at everywhere that `theme_pair_fit` looks, with the list put back at the end.
fn the_rows_hold_for(cx: &mut TestAppContext, looks: &'static [Scheme], what: &str, config: &Config) {
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, config);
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

/// The list that stands open under `select`: the rows it holds (not their swatches) and the card of the list. The widest a list is, in points: 300.
fn the_open_list(boxes: &Drawn, select: &str) -> (Spot, Vec<(String, Spot)>) {
    let list = boxes.at(&format!("select-{select}-list"));
    let prefix = format!("{select}-");
    let rows = boxes.0.iter().filter(|(name, _)| name.starts_with(&prefix) && !name.ends_with("-lead")).map(|(name, spot)| (name.clone(), *spot)).collect();
    (list, rows)
}

#[gpui_kit::test]
fn a_look_with_a_name_of_three_hundred_letters_is_cut_in_its_chip_and_in_its_list_and_never_wraps_over_the_next_row(cx: &mut TestAppContext) {
    // The widest letter, so that the cut name is as wide as a name of that many letters can be.
    let looks = with_looks([("W".repeat(300), Appearance::Light), (format!("Imported: {}", "M".repeat(300)), Appearance::Dark)]);
    the_rows_hold_for(cx, looks, "a name of 300 letters, not worn", &Config::default());
    the_rows_hold_for(cx, looks, "a name of 300 letters, worn", &wearing("imported-hostile-0", "imported-hostile-1"));
    // The list of the Light side, open with the long look chosen: no wider than a list may be, every row inside it, and the tick of the chosen row is
    // inside it too (a name that was not cut would push it out).
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &wearing("imported-hostile-0", "imported-hostile-1"));
    touch(cx, handle, &view, "select-scheme-light");
    let boxes = drawn(cx, handle);
    let (list, rows) = the_open_list(&boxes, "scheme-light");
    assert!(list.w <= crate::scale::lens(300.0) + 2.0, "the list {list:?} is wider than a list may be");
    assert!(rows.len() > 20, "the looks are rows of the list: {}", rows.len());
    for (name, row) in &rows {
        assert!(row.x >= list.x - 1.0 && row.right() <= list.right() + 1.0, "{name} {row:?} is beyond the sides of its list {list:?}");
    }
    let tick = boxes.at("select-scheme-light-tick");
    assert!(tick.right() <= list.right() + 1.0 && tick.x >= list.x, "the tick {tick:?} of the chosen long look is inside the list {list:?}");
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
    the_rows_hold_for(cx, looks, "names that run from the right, emoji and accents, not worn", &Config::default());
    the_rows_hold_for(cx, looks, "names that run from the right, worn", &wearing("imported-hostile-0", "imported-hostile-1"));
    the_rows_hold_for(cx, looks, "an emoji and accents, worn", &wearing("imported-hostile-2", "imported-hostile-3"));
}

#[gpui_kit::test]
fn thirty_looks_of_each_kind_make_a_list_that_scrolls_at_eight_rows_and_the_rows_do_not_meet(cx: &mut TestAppContext) {
    let looks = with_looks(
        (0..30).map(|at| (format!("Imported look {at}"), Appearance::Light)).chain((0..30).map(|at| (format!("Imported night {at}"), Appearance::Dark))),
    );
    the_rows_hold_for(cx, looks, "thirty looks of each kind", &Config::default());
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    touch(cx, handle, &view, "select-scheme-light");
    let boxes = drawn(cx, handle);
    let (list, rows) = the_open_list(&boxes, "scheme-light");
    assert!(rows.len() >= 60, "all the looks are rows of the list: {}", rows.len());
    // The list is eight rows (32 points each, 6 round them) and no taller, whatever it holds: the rest is under the wheel.
    assert!(list.h <= crate::scale::lens(8.0 * 32.0 + 12.0) + 4.0, "sixty looks make a list taller than eight rows: {list:?}");
    assert!(list.h >= crate::scale::lens(3.0 * 32.0), "and it is not a sliver: {list:?}");
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_catalogue_with_no_look_of_the_dark_kind_gives_the_dark_row_cursios_own_and_the_light_ones_and_the_rows_hold(cx: &mut TestAppContext) {
    let light_only: Vec<Scheme> = schemes::all().iter().filter(|look| look.family == Appearance::Light).copied().collect();
    let looks: &'static [Scheme] = Box::leak(light_only.into_boxed_slice());
    // The window is closed (its lock is let go) before `the_rows_hold_for` opens its own: one window test opens one window at a time.
    {
        super::super::theme_pair::set_test_looks(Some(looks));
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        touch(cx, handle, &view, "select-scheme-dark");
        let boxes = drawn(cx, handle);
        assert!(boxes.has("scheme-dark-cursio-dark"), "Cursio's own dark look is in the list whatever the catalogue has");
        assert!(boxes.has("scheme-dark-solarized-light"), "and the light looks of the catalogue follow it");
        assert!(!boxes.has("scheme-dark-nord"), "no dark look is made up");
        super::super::theme_pair::set_test_looks(None);
    }
    the_rows_hold_for(cx, looks, "no look of the dark kind", &Config::default());
}
