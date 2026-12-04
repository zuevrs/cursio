//! What the words of a look in the settings (`theme`, `theme_light`, `theme_dark`) come to once the window reads them: the scheme that the system's appearance wears, a side that is
//! not said, a look that is gone and a look of the other kind. The words and their file are the engine's (`config`); the schemes and what wears them are the window's.

use crate::config::{SCHEME_IDS, ThemeChoice, ThemePair};
use crate::theme::{Appearance, SchemeIn, SchemeOf, schemes};

fn pair(light: &str, dark: &str) -> ThemePair {
    let side = |id: &str| ThemeChoice::from_word(id);
    ThemePair { light: side(light), dark: side(dark) }
}

#[test]
fn auto_wears_the_side_of_the_system_and_a_side_that_is_not_said_is_cursios_own() {
    let both = pair("solarized-light", "nord");
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Light, both).id, "solarized-light");
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Dark, both).id, "nord");
    let only_dark = pair("auto", "nord");
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Light, only_dark).id, schemes::default_for(Appearance::Light).id);
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Dark, only_dark).id, "nord");
    let none = ThemePair::default();
    for system in [Appearance::Light, Appearance::Dark] {
        assert_eq!(ThemeChoice::Auto.scheme_in(system, none).id, schemes::default_for(system).id, "no pair is today's auto");
    }
}

#[test]
fn a_named_theme_is_fixed_whatever_the_pair_and_the_system_say() {
    let both = pair("solarized-light", "nord");
    for system in [Appearance::Light, Appearance::Dark] {
        assert_eq!(ThemeChoice::from_word("dracula").scheme_in(system, both).id, "dracula");
        assert_eq!(ThemeChoice::Dark.scheme_in(system, both).id, schemes::default_for(Appearance::Dark).id);
        assert_eq!(ThemeChoice::Light.scheme_in(system, both).id, schemes::default_for(Appearance::Light).id);
    }
}

#[test]
fn a_side_that_names_a_look_that_is_gone_is_cursios_own_for_it() {
    let gone = ThemePair { light: ThemeChoice::Scheme("imported-ghostty-gone-for-good"), dark: ThemeChoice::Auto };
    assert!(schemes::find("imported-ghostty-gone-for-good").is_none());
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Light, gone).id, schemes::default_for(Appearance::Light).id);
}

#[test]
fn a_side_may_wear_a_look_of_the_other_kind() {
    let odd = pair("nord", "solarized-light");
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Light, odd).id, "nord", "the person's word is the person's word");
    assert_eq!(ThemeChoice::Auto.scheme_in(Appearance::Dark, odd).id, "solarized-light");
}

#[cfg(feature = "gui")]
#[test]
fn the_ids_the_file_is_read_against_are_those_of_the_catalog_and_choices_give_its_looks() {
    let catalog: Vec<&str> = schemes::all().iter().map(|scheme| scheme.id).collect();
    assert_eq!(catalog, SCHEME_IDS, "the list in config.rs has fallen out of step with theme::schemes");
    assert_eq!(ThemeChoice::Auto.scheme(Appearance::Dark).id, "dark");
    assert_eq!(ThemeChoice::Auto.scheme(Appearance::Light).id, "light");
    assert_eq!(ThemeChoice::Scheme("nord").scheme(Appearance::Light).id, "nord");
    for scheme in schemes::all() {
        assert_eq!(ThemeChoice::from_word(scheme.id).scheme(Appearance::Dark).id, scheme.id, "{}", scheme.name);
    }
}
