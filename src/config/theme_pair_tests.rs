//! `theme_light` and `theme_dark` (`build104` t1): with `theme = "auto"` the window moves between the look of each side of the system.
//! The keys are not said unless the file says them, an id that is no scheme is Cursio's own for that side (and the file is still read), a
//! look of the person's own is allowed, and the setting writes one key and `auto` takes it out again.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn neither_side_is_said_unless_the_file_says_it() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("theme = \"auto\"\n").unwrap()] {
        assert_eq!((config.theme_light, config.theme_dark), (ThemeChoice::Auto, ThemeChoice::Auto));
        // A line of fix157 t2 over the message: it used to say that plain auto stays the system's look when Cursio opens; no side said is still no side said
        // (`is_set` is false), and the window now follows the system in Cursio's own two looks (`workspace::theme_pair_tests`).
        assert!(!config.theme_pair().is_set(), "no side said: plain auto, which follows the system in Cursio's own two looks");
    }
}

#[test]
fn a_side_that_names_a_scheme_is_said_and_the_other_is_left_alone() {
    let config = Config::parse("theme_dark = \"nord\"\n").unwrap();
    assert_eq!(config.theme_dark, ThemeChoice::Scheme("nord"));
    assert_eq!(config.theme_light, ThemeChoice::Auto, "a side not said is Cursio's own");
    assert!(config.theme_pair().is_set(), "one side is enough");
    let both = Config::parse("theme_light = \"Solarized-Light\"\ntheme_dark = \" tokyo-night \"\n").unwrap();
    assert_eq!(both.theme_pair(), ThemePair { light: ThemeChoice::Scheme("solarized-light"), dark: ThemeChoice::Scheme("tokyo-night") }, "any case, spaces round it");
    assert_eq!(Config::parse("theme_light = \"light\"\n").unwrap().theme_light, ThemeChoice::Light, "Cursio's own, said in words");
}

#[test]
fn an_id_that_is_no_scheme_is_cursios_own_for_that_side_and_the_rest_of_the_file_is_read() {
    let hostile = [
        "nonesuch".to_string(),
        String::new(),
        "   ".to_string(),
        "auto".to_string(),
        "\u{1F1F7}\u{1F1FA} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} caf\u{e9}".to_string(),
        "\u{5e0}\u{5d5}\u{5e8}\u{5d3} \u{62a}\u{62c}\u{631}\u{628}\u{629}".to_string(),
        "x".repeat(2_000_000),
        "imported-".to_string(),
        "imported-UPPER space".to_string(),
    ];
    for word in hostile {
        let text = format!("theme_light = \"{word}\"\ntheme_dark = \"{word}\"\nglass = true\n");
        let config = Config::parse(&text).unwrap_or_else(|error| panic!("{:?} is told, not refused: {error}", &word[..word.len().min(20)]));
        assert_eq!(config.theme_pair(), ThemePair::default(), "{:?}", &word[..word.len().min(20)]);
        assert!(config.glass, "the key after them is read");
        assert!(!config.theme_pair().is_set());
    }
}

#[test]
fn a_look_of_the_persons_own_is_allowed_by_its_id() {
    let config = Config::parse("theme_light = \"imported-ghostty-paper\"\ntheme_dark = \"imported-iterm2-night-2\"\n").unwrap();
    assert_eq!(config.theme_light, ThemeChoice::Scheme("imported-ghostty-paper"));
    assert_eq!(config.theme_dark, ThemeChoice::Scheme("imported-iterm2-night-2"));
    assert!(config.theme_pair().is_set());
}

#[test]
fn a_value_that_is_not_a_word_is_left_out_by_the_window_and_told_by_the_strict_reader() {
    assert!(Config::parse("theme_light = 3\n").is_err(), "the strict reader tells");
    let (config, left_out) = Config::parse_keeping_the_good_keys("theme_light = 3\ntheme_dark = \"nord\"\nglass = true\n").unwrap();
    assert_eq!(left_out.len(), 1, "one line is told: {left_out:?}");
    assert_eq!((config.theme_light, config.theme_dark, config.glass), (ThemeChoice::Auto, ThemeChoice::Scheme("nord"), true));
}

#[test]
fn a_named_theme_does_not_read_the_pair() {
    let config = Config::parse("theme = \"dracula\"\ntheme_light = \"nord\"\ntheme_dark = \"nord\"\n").unwrap();
    assert_eq!(config.theme, ThemeChoice::Scheme("dracula"));
    assert!(config.theme_pair().is_set(), "the keys are kept: they are read again when the theme goes back to auto");
}

#[test]
fn the_template_says_both_keys_at_their_defaults_in_lines_that_are_read_apart_from_the_tables_before_them() {
    for key in ["theme_light", "theme_dark"] {
        let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} "))).collect();
        assert_eq!(lines.len(), 1, "{key} is in the template once");
        let said = format!("{}\n", &lines[0][2..]);
        assert!(Config::parse(&said).unwrap().theme_pair().is_set(), "the commented line is a line that works: {said}");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(&format!("{key} "))), "nothing is written until a choice is made");
    }
    assert!(!Config::parse(TEMPLATE).unwrap().theme_pair().is_set(), "the template is documentation until something is changed");
}

#[test]
fn a_pick_writes_its_one_key_keeps_the_words_around_it_and_auto_takes_it_out_again() {
    let mine = "# my look\ntheme = \"auto\"  # follows the Mac\n\n[font]\nsize = 14\n";
    let after = apply(mine, &Pick::ThemeLight(ThemeChoice::Scheme("gruvbox-light")).changes()).unwrap();
    assert!(after.starts_with("# my look\n") && after.contains("theme = \"auto\"  # follows the Mac"), "{after}");
    assert!(after.contains("theme_light = \"gruvbox-light\""), "{after}");
    assert!(after.find("theme_light").unwrap() < after.find("[font]").unwrap(), "the new key is above the tables: {after}");
    let both = apply(&after, &Pick::ThemeDark(ThemeChoice::Scheme("nord")).changes()).unwrap();
    let config = Config::parse(&both).unwrap();
    assert_eq!((config.theme_light, config.theme_dark), (ThemeChoice::Scheme("gruvbox-light"), ThemeChoice::Scheme("nord")));
    let light_gone = apply(&both, &Pick::ThemeLight(ThemeChoice::Auto).changes()).unwrap();
    assert!(!light_gone.contains("theme_light"), "auto is the key taken out, which is Cursio's own: {light_gone}");
    let config = Config::parse(&light_gone).unwrap();
    assert_eq!((config.theme_light, config.theme_dark), (ThemeChoice::Auto, ThemeChoice::Scheme("nord")));
    assert!(light_gone.contains("# my look") && light_gone.contains("[font]\nsize = 14"), "{light_gone}");
}

#[test]
fn the_reference_has_the_row_and_says_what_each_case_does() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `theme_light`, `theme_dark` |")).expect("REFERENCE.md has the row");
    for word in ["not set", "`theme = \"auto\"`", "follows the system", "no restart", "Cursio's own", "`imported-`", "named `theme`"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}

#[cfg(feature = "gui")]
mod worn {
    use super::*;
    use crate::theme::{Appearance, SchemeIn, schemes};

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
}
