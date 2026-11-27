//! The block `Color schemes` of the Appearance page without a window: which look is lit on the strip of each mode, what a press on a card writes, which mode the window is in
//! and what the heading of a mode says. The three keys (`theme`, `theme_light`, `theme_dark`) are the ones the file always had: nothing is added to them and no press renames one.

use super::*;
use crate::settings_ui::theme_carousel::{cards, label, mode_words};
use crate::settings_ui::theme_pair::{Wears, mode_of, worn_in};
use crate::theme::{Appearance, schemes};

fn wears(theme: &str, light: &str, dark: &str) -> Wears {
    Wears { theme: ThemeChoice::from_word(theme), light: ThemeChoice::from_word(light), dark: ThemeChoice::from_word(dark) }
}

/// The look that the strip of `mode` lights, by its id.
fn lit(mode: Appearance, wears: Wears) -> Option<&'static str> {
    cards(mode, wears).iter().find(|card| card.chosen).map(|card| card.scheme.id)
}

/// What a press on the card of the look called `id` writes, on the strip of `mode`.
fn press(mode: Appearance, id: &str, wears: Wears) -> Pick {
    cards(mode, wears).into_iter().find(|card| card.scheme.id == id).unwrap_or_else(|| panic!("{id} is not on the strip of {mode:?}")).pick
}

#[test]
fn with_auto_each_strip_lights_the_look_its_side_keeps_and_cursios_own_where_the_file_says_none() {
    let said_nothing = wears("auto", "auto", "auto");
    assert_eq!(lit(Appearance::Light, said_nothing), Some("light"));
    assert_eq!(lit(Appearance::Dark, said_nothing), Some("dark"));
    let kept = wears("auto", "gruvbox-light", "nord");
    assert_eq!((lit(Appearance::Light, kept), lit(Appearance::Dark, kept)), (Some("gruvbox-light"), Some("nord")), "each strip is its own side's choice");
    // A look that is gone (its file was deleted) is worn as Cursio's own look of the side is, and the strip lights that.
    let gone = wears("auto", "imported-ghostty-gone-for-good", "auto");
    assert_eq!(lit(Appearance::Light, gone), Some("light"));
    assert_eq!(worn_in(Appearance::Light, gone).id, "light");
}

#[test]
fn a_look_worn_for_good_is_lit_on_the_strip_of_its_kind_and_the_other_strip_keeps_what_its_side_says() {
    for (theme, mode, other, id) in [
        ("nord", Appearance::Dark, Appearance::Light, "nord"),
        ("dark", Appearance::Dark, Appearance::Light, "dark"),
        ("solarized-light", Appearance::Light, Appearance::Dark, "solarized-light"),
        ("light", Appearance::Light, Appearance::Dark, "light"),
    ] {
        let fixed = wears(theme, "gruvbox-light", "dracula");
        assert_eq!(mode_of(fixed.theme), Some(mode), "{theme}");
        assert_eq!(lit(mode, fixed), Some(id), "{theme}: the look worn for good is the one lit on its own strip");
        let kept = if other == Appearance::Light { "gruvbox-light" } else { "dracula" };
        assert_eq!(lit(other, fixed), Some(kept), "{theme}: the other strip lights what its side keeps for when Auto is back");
    }
}

#[test]
fn a_look_of_the_other_kind_kept_for_a_side_lights_nothing_and_the_heading_names_it() {
    // A file that was written by hand: a dark look for the light side.
    let by_hand = wears("auto", "nord", "auto");
    assert_eq!(lit(Appearance::Light, by_hand), None, "no card of the Light strip is the look worn in the light");
    assert_eq!(worn_in(Appearance::Light, by_hand).id, "nord", "but it is the one worn, and the heading says it");
    assert!(mode_words(Appearance::Light, true, by_hand).ends_with("Nord"), "{}", mode_words(Appearance::Light, true, by_hand));
}

#[test]
fn a_press_on_a_card_of_a_mode_that_the_window_does_not_wear_sets_that_modes_side_and_never_the_theme() {
    let auto = wears("auto", "auto", "auto");
    assert_eq!(press(Appearance::Light, "solarized-light", auto), Pick::ThemeLight(ThemeChoice::Scheme("solarized-light")));
    assert_eq!(press(Appearance::Dark, "nord", auto), Pick::ThemeDark(ThemeChoice::Scheme("nord")));
    // Cursio's own look of a side is no word at all: the key is taken out of the file, as the old rows did.
    assert_eq!(press(Appearance::Light, "light", auto), Pick::ThemeLight(ThemeChoice::Auto));
    assert_eq!(press(Appearance::Dark, "dark", auto), Pick::ThemeDark(ThemeChoice::Auto));
    // With a look worn for good, the other mode's strip still sets only its own side: the window stays what it is.
    let nord = wears("nord", "auto", "auto");
    assert_eq!(press(Appearance::Light, "gruvbox-light", nord), Pick::ThemeLight(ThemeChoice::Scheme("gruvbox-light")));
    let light = wears("light", "auto", "auto");
    assert_eq!(press(Appearance::Dark, "dracula", light), Pick::ThemeDark(ThemeChoice::Scheme("dracula")));
}

#[test]
fn a_press_on_a_card_of_the_mode_the_window_wears_for_good_picks_that_look_as_a_card_of_the_theme_does() {
    let nord = wears("nord", "auto", "auto");
    assert_eq!(press(Appearance::Dark, "dracula", nord), Pick::Theme(ThemeChoice::Scheme("dracula")));
    assert_eq!(press(Appearance::Dark, "dark", nord), Pick::Theme(ThemeChoice::Dark), "Cursio's own look is the word `dark`, as the card above says it");
    let light = wears("light", "auto", "auto");
    assert_eq!(press(Appearance::Light, "light", light), Pick::Theme(ThemeChoice::Light));
    assert_eq!(press(Appearance::Light, "solarized-light", light), Pick::Theme(ThemeChoice::Scheme("solarized-light")));
}

#[test]
fn a_card_is_tried_on_by_the_word_of_its_look_whatever_a_press_on_it_writes() {
    let auto = wears("auto", "auto", "auto");
    for mode in [Appearance::Light, Appearance::Dark] {
        for card in cards(mode, auto) {
            assert_eq!(card.try_as, ThemeChoice::from_word(card.scheme.id), "{}", card.scheme.id);
        }
    }
    // A card of the strip of the mode the window is not in, pointed at while Auto is chosen, still shows its own look: the pointer is the preview.
    let nord = cards(Appearance::Dark, auto).into_iter().find(|card| card.scheme.id == "nord").expect("nord is a dark look");
    assert_eq!((nord.try_as, nord.pick), (ThemeChoice::Scheme("nord"), Pick::ThemeDark(ThemeChoice::Scheme("nord"))));
}

#[test]
fn the_heading_of_the_active_mode_says_active_and_the_look_it_wears_and_the_other_says_its_name_only() {
    let kept = wears("auto", "gruvbox-light", "nord");
    assert_eq!(mode_words(Appearance::Light, false, kept), "Light Mode");
    assert_eq!(mode_words(Appearance::Dark, false, kept), "Dark Mode");
    let active = mode_words(Appearance::Dark, true, kept);
    assert!(active.starts_with("Dark Mode \u{2014} Active"), "{active}");
    assert!(active.ends_with(label(schemes::find("nord").expect("nord is a look"))), "{active}");
}
