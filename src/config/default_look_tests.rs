//! What a person's own window has until the file says (`TabsLayout::UNTIL_SAID`, `InterfaceStyle::UNTIL_SAID` and the older `ChromeWhenListAway::UNTIL_SAID`; the owner's A979c and A979e,
//! after A960): the list of tabs down the left side, the Glass look, and the window's buttons under the pointer while the list is away. The old words stay where a script drives the window
//! and in a unit test, and stay for a person whose file says them; the template and the reference name the same words. Every test here says which window it is with an `OwnWindow`: the
//! environment is the whole process's, tests run side by side, and a unit test is not a person's own window (`persons_own_window`).

use super::*;
use crate::config_edit::{Pick, apply};
use crate::testkit::scratch::Scratch;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The three words of a file's text as a window reads them: where the tabs are, which look, and what the buttons do while the list is away (read now, for the window that is held).
fn read(text: &str) -> (TabsLayout, InterfaceStyle, bool, ChromeWhenListAway) {
    let config = Config::parse(text).unwrap();
    (config.tabs, config.interface_style, config.glass, config.chrome_when_list_away())
}

/// The word of the file for a layout.
fn word_of(layout: TabsLayout) -> String {
    format!("{layout:?}").to_lowercase()
}

// His words of 2026-11-17 (A979e, «по умолчанию … вертикальная»; A979c, «стиль интерфейса по умолчанию глас»), and A960's for the third. The lines that set them are the three constants;
// these pins are the other half, so that a change of one word is a deliberate edit of this line too and not a quiet one that the template and the reference follow.
#[test]
fn the_words_that_a_persons_own_window_has_until_the_file_says_are_these_three() {
    assert_eq!(TabsLayout::UNTIL_SAID, TabsLayout::Vertical, "the list down the left side");
    assert_eq!(InterfaceStyle::UNTIL_SAID, InterfaceStyle::Glass, "the look where the desktop shows through");
    assert_eq!(ChromeWhenListAway::UNTIL_SAID, ChromeWhenListAway::Hover, "the buttons come under the pointer");
    // What each enum is by itself is the old way, which a window that a script drives has.
    assert_eq!((TabsLayout::default(), InterfaceStyle::default(), ChromeWhenListAway::default()), (TabsLayout::Horizontal, InterfaceStyle::Classic, ChromeWhenListAway::Always));
}

#[test]
fn a_file_that_says_nothing_gives_a_persons_own_window_the_list_the_glass_and_the_buttons_under_the_pointer() {
    let _own = OwnWindow::now();
    let new = (TabsLayout::Vertical, InterfaceStyle::Glass, true, ChromeWhenListAway::Hover);
    for text in ["", "theme = \"dark\"\n", "[terminal]\nscrollback = 5000\n", "tabs_hide = \"auto\"\n", TEMPLATE] {
        assert_eq!(read(text), new, "{text:?}");
    }
    let default = Config::default();
    assert_eq!((default.tabs, default.interface_style, default.glass, default.chrome_when_list_away()), new, "the defaults of the window are the same as a file that says nothing");
}

#[test]
fn a_person_with_no_file_or_with_a_file_that_is_not_toml_starts_with_the_same_words() {
    let _own = OwnWindow::now();
    let root = Scratch::new("default-look-files");
    root.create();
    let (config, note) = Config::load_from(&root.join("missing.toml"));
    assert_eq!(note, None, "a file that is not there is normal: the first start of a person");
    assert_eq!((config.tabs, config.interface_style, config.glass), (TabsLayout::Vertical, InterfaceStyle::Glass, true));
    let broken = root.join("broken.toml");
    std::fs::write(&broken, "tabs = [\n").unwrap();
    let (config, note) = Config::load_from(&broken);
    assert!(note.is_some(), "a file that is not TOML is told");
    assert_eq!((config.tabs, config.interface_style, config.glass), (TabsLayout::Vertical, InterfaceStyle::Glass, true), "and the window starts as it does with none");
}

#[test]
fn a_file_that_says_the_old_words_keeps_them_in_a_persons_own_window_and_the_other_keys_take_the_new_ones() {
    let _own = OwnWindow::now();
    let (strip, list) = (TabsLayout::Horizontal, TabsLayout::Vertical);
    let (classic, glass) = (InterfaceStyle::Classic, InterfaceStyle::Glass);
    let (always, hover) = (ChromeWhenListAway::Always, ChromeWhenListAway::Hover);
    assert_eq!(read("tabs = \"horizontal\"\n"), (strip, glass, true, hover), "the strip is kept; the look is the new one");
    assert_eq!(read("tabs = \"vertical\"\n"), (list, glass, true, hover));
    assert_eq!(read("interface_style = \"classic\"\n"), (list, classic, false, hover), "the solid look is kept; the list is the new one");
    assert_eq!(read("glass = false\n"), (list, classic, false, hover), "the older key says the same");
    assert_eq!(read("interface_style = \"classic\"\nglass = false\n"), (list, classic, false, hover));
    assert_eq!(read("interface_style = \"glass\"\nglass = true\n"), (list, glass, true, hover));
    assert_eq!(read("chrome_when_list_away = \"always\"\n"), (list, glass, true, always));
    assert_eq!(read("tabs = \"horizontal\"\ninterface_style = \"classic\"\nchrome_when_list_away = \"always\"\n"), (strip, classic, false, always), "a file that says all three keeps all three");
}

#[test]
fn a_word_that_is_none_of_the_choices_is_left_out_and_reads_as_a_key_that_is_not_there() {
    let _own = OwnWindow::now();
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"diagonal\"\ninterface_style = \"opaque\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.tabs, config.interface_style, config.glass, config.density), (TabsLayout::Vertical, InterfaceStyle::Glass, true, Density::Compact), "the good key is read, the two bad ones are as if not said");
    assert_eq!(left_out.len(), 2, "{left_out:?}");
}

#[test]
fn a_window_that_a_script_drives_and_a_unit_test_keep_the_strip_the_solid_look_and_the_buttons_as_they_always_were() {
    let _script = OwnWindow::scripted();
    let old = (TabsLayout::Horizontal, InterfaceStyle::Classic, false, ChromeWhenListAway::Always);
    for text in ["", "theme = \"dark\"\n", TEMPLATE] {
        assert_eq!(read(text), old, "{text:?}");
    }
    let default = Config::default();
    assert_eq!((default.tabs, default.interface_style, default.glass, default.chrome_when_list_away()), old);
    // Nothing is held back from a file that asks: the new words are read here as anywhere.
    assert_eq!(read("tabs = \"vertical\"\ninterface_style = \"glass\"\nchrome_when_list_away = \"hover\"\n"), (TabsLayout::Vertical, InterfaceStyle::Glass, true, ChromeWhenListAway::Hover));
}

#[test]
fn a_test_that_holds_no_window_gets_the_rule_of_the_set_of_buttons_and_a_held_one_is_put_back_when_it_is_dropped() {
    // The rule is `chrome_buttons::calm_window`: a unit test is not a person's own window unless `CURSIO_CHROME=calm` asks, as the set of buttons has it.
    let calm = std::env::var_os("CURSIO_CHROME").is_some_and(|word| word == "calm");
    let before = persons_own_window();
    assert_eq!((before, crate::chrome_buttons::calm_window()), (calm, calm));
    let (tabs, style) = (Config::parse("").unwrap().tabs, Config::parse("").unwrap().interface_style);
    assert_eq!((tabs, style), if calm { (TabsLayout::Vertical, InterfaceStyle::Glass) } else { (TabsLayout::Horizontal, InterfaceStyle::Classic) });
    {
        let _own = OwnWindow::now();
        assert!(persons_own_window());
        {
            let _script = OwnWindow::scripted();
            assert!(!persons_own_window());
        }
        assert!(persons_own_window(), "the one held before comes back");
    }
    assert_eq!(persons_own_window(), before, "and the rule where none is held");
}

#[test]
fn the_template_names_the_word_a_persons_own_window_has_for_each_of_the_three_keys() {
    let _own = OwnWindow::now();
    let tabs = format!("# tabs = \"{}\"", word_of(TabsLayout::UNTIL_SAID));
    let style = format!("# interface_style = \"{}\"", InterfaceStyle::UNTIL_SAID.word());
    let glass = format!("# glass = {}", InterfaceStyle::UNTIL_SAID.is_glass());
    for line in [&tabs, &style, &glass] {
        assert_eq!(TEMPLATE.lines().filter(|template| template == line).count(), 1, "the template does not say `{line}`");
    }
    for key in ["# tabs = ", "# interface_style = ", "# glass = "] {
        assert_eq!(TEMPLATE.lines().filter(|template| template.starts_with(key)).count(), 1, "one line for the key {key}, not two");
    }
    // What each line says reads back as the key itself, and is the word of the window.
    assert_eq!(Config::parse(&tabs[2..]).unwrap().tabs, TabsLayout::UNTIL_SAID);
    assert_eq!(Config::parse(&style[2..]).unwrap().interface_style, InterfaceStyle::UNTIL_SAID);
    assert!(Config::parse(&glass[2..]).unwrap().glass);
    // The key of the tabs stands in the top of the file, above the one of the drawer that hides the list, and not in a table.
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line {key}"));
    assert!(at("# tabs = ") < at("# tabs_hide") && at("# tabs_hide") < at("# [terminal]"), "the key of the tabs is a key of the top, by the keys of the list");
}

#[test]
fn the_reference_names_the_same_words_and_says_where_each_one_holds() {
    let row = |key: &str| REFERENCE.lines().find(|line| line.starts_with(&format!("| `{key}` |"))).unwrap_or_else(|| panic!("the table has a row for {key}"));
    let (tabs, style, glass) = (row("tabs"), row("interface_style"), row("glass"));
    assert!(tabs.starts_with(&format!("| `tabs` | `\"{}\"` |", word_of(TabsLayout::UNTIL_SAID))), "{}", &tabs[..40]);
    assert!(style.starts_with(&format!("| `interface_style` | `\"{}\"` |", InterfaceStyle::UNTIL_SAID.word())), "{}", &style[..40]);
    assert!(glass.starts_with(&format!("| `glass` | `{}` |", InterfaceStyle::UNTIL_SAID.is_glass())), "{}", &glass[..40]);
    for (key, line) in [("tabs", tabs), ("interface_style", style)] {
        for word in ["window of your own", "`CURSIO_SCRIPT`", "`CURSIO_CHROME=calm`"] {
            assert!(line.contains(word), "the row of {key} does not say {word}");
        }
    }
    assert!(tabs.contains("A file that says `horizontal` keeps the strip"), "the row of tabs says that a person's word holds");
    assert!(style.contains("A file that says `classic` (or `glass = false`) keeps the solid look"), "and so does the row of the style");
    assert!(glass.contains("window of your own"), "{glass}");
}

#[test]
fn what_a_person_picks_is_written_as_a_word_so_that_it_holds_against_the_new_defaults() {
    let _own = OwnWindow::now();
    for start in ["", TEMPLATE, "theme = \"dark\"\n"] {
        let text = apply(start, &Pick::Tabs(TabsLayout::Horizontal).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().tabs, TabsLayout::Horizontal, "{text}");
        assert!(text.contains("tabs = \"horizontal\""), "the strip is written as a word and not left out, for a window of his own would read a missing key as the list: {text}");
        let text = apply(start, &Pick::InterfaceStyle(InterfaceStyle::Classic).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!((config.interface_style, config.glass), (InterfaceStyle::Classic, false), "{text}");
        assert!(text.contains("interface_style = \"classic\"") && text.contains("glass = false"), "both keys are written, as words: {text}");
    }
}
