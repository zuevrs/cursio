//! Settings, Appearance: the block `Color schemes` under looks that a person may bring along and nobody planned for (`fix157` t1, hostile). The catalogue is what a Mac says it has
//! (the built-in looks and the person's own imported ones), so each test says its own list (`theme_pair::set_test_looks`): a look with a name of three hundred letters, a name in letters
//! that run from the right, thirty looks of each kind, and a catalogue with no look of the dark kind. Every one is read with the rules of the block (`the_block_holds`: no part of one section
//! meets a part of the other, the strip and the `+ New` are inside their card) at the widths and sizes that `theme_pair_fit` uses, with the odd look worn and not worn. A name that is too long
//! is cut whole by `graphemes` in its card and in the heading that names it, and does not wrap over the next section.

use super::super::theme_carousel::cards;
use super::super::theme_pair::{MODES, Wears, mode_word};
use super::cursor_rows::into_view;
use super::theme_pair_fit::{SCALES, WIDTHS, dressed, the_block_holds, whole_again};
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
    Config { theme_light: ThemeChoice::Scheme(light), theme_dark: ThemeChoice::Scheme(dark), ..Config::default() }
}

/// The window on this list of looks and this file, looked at everywhere that `theme_pair_fit` looks, with the list put back at the end.
fn the_block_holds_for(cx: &mut TestAppContext, looks: &'static [Scheme], what: &str, config: &Config) {
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, config);
    for percent in SCALES {
        for appearance in [Appearance::Dark, Appearance::Light] {
            dressed(cx, handle, &view, percent, appearance);
            for width in WIDTHS {
                let boxes = narrow(cx, handle, width, 900.0);
                the_block_holds(&boxes, &format!("{what}: {width} pt wide, interface {percent}%, {appearance:?}"));
            }
        }
    }
    whole_again();
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_look_with_a_name_of_three_hundred_letters_is_cut_in_its_card_and_in_the_heading_and_never_wraps_over_the_next_section(cx: &mut TestAppContext) {
    // The widest letter, so that the cut name is as wide as a name of that many letters can be.
    let looks = with_looks([("W".repeat(300), Appearance::Light), (format!("Imported: {}", "M".repeat(300)), Appearance::Dark)]);
    the_block_holds_for(cx, looks, "a name of 300 letters, not worn", &Config::default());
    the_block_holds_for(cx, looks, "a name of 300 letters, worn", &wearing("imported-hostile-0", "imported-hostile-1"));
    // The strip of the Light side with the long look worn: its card is as wide as any other and the long look is the one lit.
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &wearing("imported-hostile-0", "imported-hostile-1"));
    let shown = cards(Appearance::Light, Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Scheme("imported-hostile-0"), dark: ThemeChoice::Auto });
    let long = shown.iter().find(|card| card.scheme.id == "imported-hostile-0").expect("the long look is a card of the Light strip");
    assert!(long.chosen && long.label.ends_with('\u{2026}') && long.label.chars().count() <= 17, "{:?}", long.label);
    let boxes = into_view(cx, handle, &view, "theme-carousel-light");
    assert!(boxes.has("theme-carousel-light") && boxes.has("theme-carousel-dark"));
    assert!(said(cx, &view).contains("in use imported-hostile-0"), "{}", said(cx, &view));
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_name_in_letters_that_run_from_the_right_and_one_with_emoji_and_accents_stand_in_their_cards(cx: &mut TestAppContext) {
    let arabic = "\u{646}\u{633}\u{642} \u{627}\u{644}\u{623}\u{644}\u{648}\u{627}\u{646} \u{627}\u{644}\u{62E}\u{627}\u{635} \u{628}\u{64A} \u{628}\u{627}\u{644}\u{63A}\u{629} \u{627}\u{644}\u{637}\u{648}\u{644} \u{62C}\u{62F}\u{627}";
    let hebrew = "\u{5E2}\u{5E8}\u{5DB}\u{5EA} \u{5E6}\u{5D1}\u{5E2}\u{5D9}\u{5DD} \u{5D0}\u{5D9}\u{5E9}\u{5D9}\u{5EA} \u{5D0}\u{5E8}\u{5D5}\u{5DB}\u{5D4} \u{5DE}\u{5D0}\u{5D5}\u{5D3}";
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let looks = with_looks([
        (arabic.to_string(), Appearance::Light),
        (hebrew.to_string(), Appearance::Dark),
        (format!("{}{family}{}", "a".repeat(22), "b".repeat(10)), Appearance::Light),
        (format!("e\u{301}\u{302}\u{303} {}", "x".repeat(40)), Appearance::Dark),
    ]);
    the_block_holds_for(cx, looks, "names that run from the right, emoji and accents, not worn", &Config::default());
    the_block_holds_for(cx, looks, "names that run from the right, worn", &wearing("imported-hostile-0", "imported-hostile-1"));
    the_block_holds_for(cx, looks, "an emoji and accents, worn", &wearing("imported-hostile-2", "imported-hostile-3"));
}

#[gpui_kit::test]
fn thirty_looks_of_each_kind_make_strips_of_many_pages_and_the_sections_do_not_meet(cx: &mut TestAppContext) {
    let looks = with_looks(
        (0..30).map(|at| (format!("Imported look {at}"), Appearance::Light)).chain((0..30).map(|at| (format!("Imported night {at}"), Appearance::Dark))),
    );
    the_block_holds_for(cx, looks, "thirty looks of each kind", &Config::default());
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for mode in MODES {
        let shown = cards(mode, Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Auto, dark: ThemeChoice::Auto });
        assert!(shown.len() >= 30, "{mode:?}: every look of its kind is a card of the strip: {}", shown.len());
        let boxes = into_view(cx, handle, &view, &format!("theme-carousel-{}", mode_word(mode)));
        let pockets = boxes.0.keys().filter(|name| name.starts_with(&format!("theme-pocket-{}-", mode_word(mode)))).count();
        assert!(pockets >= 10, "{mode:?}: a pocket for each page of thirty looks and more: {pockets}");
    }
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn a_catalogue_with_no_look_of_the_dark_kind_gives_the_dark_strip_cursios_own_alone_and_the_sections_hold(cx: &mut TestAppContext) {
    let light_only: Vec<Scheme> = schemes::all().iter().filter(|look| look.family == Appearance::Light).copied().collect();
    let looks: &'static [Scheme] = Box::leak(light_only.into_boxed_slice());
    // The window is closed (its lock is let go) before `the_block_holds_for` opens its own: one window test opens one window at a time.
    {
        super::super::theme_pair::set_test_looks(Some(looks));
        let dark = cards(Appearance::Dark, Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Auto, dark: ThemeChoice::Auto });
        assert_eq!(dark.iter().map(|card| card.scheme.id).collect::<Vec<_>>(), [schemes::default_for(Appearance::Dark).id], "Cursio's own dark look is on the strip whatever the catalogue has, and no look of the other kind is made up for it");
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let boxes = into_view(cx, handle, &view, "theme-carousel-dark");
        assert!(boxes.has("look-cursio-dark"), "the one card of the strip");
        assert!(boxes.has("theme-pocket-dark-0") && !boxes.has("theme-pocket-dark-1"), "and one pocket for its one page");
        assert!(said(cx, &view).contains("theme carousel dark: page 1 of 1, 1 looks"), "{}", said(cx, &view));
        super::super::theme_pair::set_test_looks(None);
    }
    the_block_holds_for(cx, looks, "no look of the dark kind", &Config::default());
}
