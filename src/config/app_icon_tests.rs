//! `[menubar] dock` and the row `Show app icon` (his A1065a, b3176): where Cursio's icon is, the Dock, the menu bar or both. The row is not a key of its own, it is what the two
//! keys of `[menubar]` come to together: `icon` is the menu bar's and has been there since before the row, so a file that only knows it reads as it always did, and `dock` is new and
//! is on unless the file says it is not. The word is picked in Settings (`Pick::AppIcon`), which writes both keys; a file that takes the Dock icon away is `Menu bar only` whatever it
//! says of the other key, because an app with neither icon is found by nobody.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

const WORDS: [ShowAppIcon; 3] = [ShowAppIcon::DockAndMenuBar, ShowAppIcon::DockOnly, ShowAppIcon::MenuBarOnly];

/// How many lines of the text are the key itself, at the start of a line (a commented line of the template is not).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.starts_with(key)).count()
}

#[test]
fn a_file_that_only_knows_the_icon_reads_as_it_always_did_and_the_dock_is_on_unless_it_says_not() {
    assert_eq!(ShowAppIcon::default(), ShowAppIcon::DockAndMenuBar);
    assert_eq!(Config::default().menubar.app_icon(), ShowAppIcon::DockAndMenuBar);
    assert_eq!(Config::parse("").unwrap().menubar.app_icon(), ShowAppIcon::DockAndMenuBar, "an empty file: both, as Cursio has always been");
    assert_eq!(Config::parse("[menubar]\nicon = true\n").unwrap().menubar.app_icon(), ShowAppIcon::DockAndMenuBar);
    assert_eq!(Config::parse("[menubar]\nicon = false\n").unwrap().menubar.app_icon(), ShowAppIcon::DockOnly, "the old key off is the Dock alone, as it was: the Dock icon always stayed");
    let dock_off = Config::parse("[menubar]\ndock = false\n").unwrap();
    assert!(dock_off.menubar.icon, "the key that is not named keeps its default");
    assert_eq!(dock_off.menubar.app_icon(), ShowAppIcon::MenuBarOnly);
    assert!(Config::parse("[menubar]\ndock = true\n").unwrap().menubar.dock);
}

#[test]
fn a_file_that_takes_both_icons_away_is_read_as_the_menu_bar_alone() {
    let neither = Config::parse("[menubar]\nicon = false\ndock = false\n").unwrap();
    assert!(!neither.menubar.icon && !neither.menubar.dock, "the keys are read as they are written");
    assert_eq!(neither.menubar.app_icon(), ShowAppIcon::MenuBarOnly, "an app with no icon at all is found by nobody: the icon in the menu bar is what is left");
}

#[test]
fn each_word_says_its_two_keys_and_they_come_back_to_it_and_none_leaves_no_icon() {
    for word in WORDS {
        let (icon, dock) = word.keys();
        assert!(icon || dock, "{word:?}: Cursio is never left with no icon");
        assert_eq!(MenubarConfig { icon, dock }.app_icon(), word, "{word:?}: its keys read back to it");
    }
    assert_eq!(ShowAppIcon::DockAndMenuBar.keys(), (true, true));
    assert_eq!(ShowAppIcon::DockOnly.keys(), (false, true));
    assert_eq!(ShowAppIcon::MenuBarOnly.keys(), (true, false));
}

#[test]
fn the_words_of_the_dump_for_the_scripts_are_the_ones_the_scripts_and_the_controls_read() {
    // The word is what the Settings dump prints after `app icon:`, and the slug of each label is the name that a script clicks (`app-icon-dock-only`).
    assert_eq!(WORDS.map(ShowAppIcon::word), ["dock-and-menu-bar", "dock-only", "menu-bar-only"]);
}

#[test]
fn the_pick_writes_both_keys_once_and_the_word_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", "", "[menubar]\nicon = false\n", "[menubar]\ndock = false\n"] {
        for word in WORDS {
            let text = apply(start, &Pick::AppIcon(word).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().menubar.app_icon(), word, "{word:?} from {start:?}:\n{text}");
            assert_eq!(lines_of(&text, "icon = "), 1, "one line for the menu bar's key, not a second one:\n{text}");
            assert_eq!(lines_of(&text, "dock = "), 1, "and one for the Dock's:\n{text}");
            // Picked again, and after another word: the same two lines, moved, never more.
            let again = apply(&text, &Pick::AppIcon(ShowAppIcon::DockOnly).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().menubar.app_icon(), ShowAppIcon::DockOnly, "{again}");
            assert_eq!((lines_of(&again, "icon = "), lines_of(&again, "dock = ")), (1, 1), "{again}");
        }
    }
}

#[test]
fn the_pick_leaves_the_rest_of_the_file_as_the_person_wrote_it() {
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true # on\n\n[menubar]\n# the old key\nicon = true\n";
    let text = apply(start, &Pick::AppIcon(ShowAppIcon::MenuBarOnly).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true # on", "# the old key"] {
        assert!(text.contains(kept), "{kept} is gone from\n{text}");
    }
    let read = Config::parse(&text).unwrap();
    assert!(read.notifications.enabled && read.menubar.icon && !read.menubar.dock, "{text}");
}

#[test]
fn the_switch_of_a_pc_still_writes_the_tray_key_alone() {
    // A PC has no Dock: its row is the switch that has always written `icon`, and writes nothing else.
    assert_eq!(Pick::MenuBarIcon(false).changes().len(), 1);
    let text = apply("[menubar]\ndock = false\n", &Pick::MenuBarIcon(false).changes()).unwrap();
    let read = Config::parse(&text).unwrap();
    assert!(!read.menubar.icon && !read.menubar.dock, "the key that the switch does not write is as it was:\n{text}");
}

#[test]
fn the_template_names_the_dock_at_its_default_and_the_reference_says_what_it_does() {
    assert_eq!(lines_of(TEMPLATE, "# dock = "), 1, "one line for the key in the template, commented out");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# dock = ")).unwrap();
    let read = Config::parse(&format!("[menubar]\n{}\n", &line[2..])).unwrap();
    assert!(read.menubar.dock, "the template names it at its default: {line}");
    assert_eq!(Config::parse(TEMPLATE).unwrap().menubar, MenubarConfig::default(), "and nothing is written until the choice is pressed");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[menubar]`")).expect("the reference has a row for [menubar]");
    assert!(row.contains("`icon`") && row.contains("`dock`"), "the reference names both keys: {row}");
}
