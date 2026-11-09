//! The row `Agent icons` of Settings, Appearance says what the stack of cards is, in one quiet line, and is found by the words a person
//! would look it up by (`t2` of `build201_tabs_calm`, A667: «не понял как сделать чтобы карточки стекались? не нашел настройки. я думал это по умолчанию
//! должно быть»). The look `Tile` is what Cursio has when nothing is chosen, and the stack is a part of it: there is no switch for the stack, and the row
//! that holds it has to be found by the word that was looked for.

use super::*;
use crate::config::AgentIcons;
use crate::settings_ui::terminal_page::{AGENT_ICONS_ABOUT, AGENT_ICON_LOOKS};

/// The words that a person looked for the stack by: the stack itself and what it is made of, the pile of a tab, and what is said of it in a line.
const WORDS: [&str; 10] = ["stack", "stacked", "pile", "cards", "card", "tabs", "icons", "tile", "panes", "more"];

/// The look that the file calls `tile` is shown as `Cards`, the word that the stack was looked for by (A667: `Tile` was no word of his), and the line under the row
/// says so; the file keeps its word, and `cards` is one more spelling of it (`config.rs`, `the_agent_icons_are_raised_tiles_unless_the_config_says_another_word`).
#[test]
fn the_look_that_the_file_calls_tile_is_shown_as_cards_and_the_line_under_the_row_says_so() {
    let shown: Vec<&str> = AGENT_ICON_LOOKS.iter().map(|(label, _)| *label).collect();
    assert_eq!(shown, ["Plain", "Brand", "Colour", "Cards"], "the row names the raised card by what it is");
    assert_eq!(AGENT_ICON_LOOKS[3].1, AgentIcons::Tile, "the last of them is the look that the file calls tile");
    assert_eq!(AgentIcons::Tile.word(), "tile", "what the file says does not change");
    assert!(AGENT_ICONS_ABOUT.starts_with("Cards, the default, is a card for each pane"), "the line names the look as the row does: {AGENT_ICONS_ABOUT:?}");
    assert!(!AGENT_ICONS_ABOUT.contains("Tile"), "{AGENT_ICONS_ABOUT:?}");
}

#[gpui_kit::test]
fn the_row_of_the_agent_icons_is_found_by_each_word_a_person_looks_for_the_stack_by(cx: &mut TestAppContext) {
    // What the row says under its title: the one sentence of the page, which says the stack comes with the look that Cursio has when nothing is chosen.
    assert!(AGENT_ICONS_ABOUT.chars().count() <= 72 && !AGENT_ICONS_ABOUT.ends_with('.'), "a sentence that does not wrap in the page: {AGENT_ICONS_ABOUT:?}");
    assert!(AGENT_ICONS_ABOUT.contains("default") && AGENT_ICONS_ABOUT.contains("stack"), "{AGENT_ICONS_ABOUT:?}");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in WORDS {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::Appearance && hit.title == "Agent icons"),
            "{typed:?} finds the row `Agent icons`; what it finds: {:?}",
            found.iter().map(|hit| hit.title).collect::<Vec<_>>()
        );
    }
}
