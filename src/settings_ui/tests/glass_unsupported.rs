//! `glass = true` on a computer that cannot show the desktop through a window (`build132_rex_small_parity` t3, b679). The premise of the item was already
//! right in three places, each pinned where it lives (`access::glass_shown`, `style_cards::plan`, `config/interface_style_tests.rs`); this is the chain of
//! them in one test, so that one place says what a person with such a file sees: it loads as Glass, the window is drawn Classic, and the Appearance row has
//! no Glass among its words to choose.

use super::*;
use crate::access;
use crate::config::InterfaceStyle;

#[test]
fn a_file_that_says_glass_on_a_computer_that_cannot_show_it_loads_as_glass_is_drawn_classic_and_has_the_one_line_and_no_glass_to_choose() {
    for text in ["glass = true\n", "interface_style = \"glass\"\n", "glass = true\ninterface_style = \"glass\"\n"] {
        let config = Config::parse(text).unwrap_or_else(|error| panic!("{text:?} is read: {error}"));
        assert_eq!(config.interface_style, InterfaceStyle::Glass, "{text:?}: the file is read as it says, and kept for a computer that can");
        for less in [false, true] {
            assert!(!access::glass_shown(config.interface_style.is_glass(), false, less), "{text:?}: the window is Classic");
            let plan = style_cards::plan(false, less, false);
            assert!(!plan.glass_choice && !plan.overridden, "{text:?}: no Glass to choose, and nothing the system overrides");
            assert_eq!(plan.note, style_cards::NOTE_UNSUPPORTED);
        }
        // The same file where the desktop can show through is Glass, and the row has both words.
        assert!(access::glass_shown(config.interface_style.is_glass(), true, false), "{text:?}");
        assert!(style_cards::plan(true, false, false).glass_choice);
    }
    // A file that says Classic is Classic wherever it is.
    let classic = Config::parse("glass = false\n").unwrap();
    for supported in [false, true] {
        assert!(!access::glass_shown(classic.interface_style.is_glass(), supported, false));
    }
}
