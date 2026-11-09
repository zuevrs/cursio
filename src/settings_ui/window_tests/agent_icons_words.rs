//! The row `Agent icons` of Settings, Appearance names the two looks and says what each is, in one quiet line, and is found by the words a person would look it up by
//! (`t2` of `build201_tabs_calm`, A667: «не понял как сделать чтобы карточки стекались? не нашел настройки. я думал это по умолчанию должно быть»; A681 of 2026-11-09: two
//! looks, Plain and Colour, and the stack of cards in both). There is no switch for the stack, and the row that holds the looks has to be found by the word that was looked for.

use super::*;
use crate::config::AgentIcons;
use crate::settings_ui::terminal_page::{AGENT_ICONS_ABOUT, AGENT_ICON_LOOKS};

/// The words that a person looked for the stack by: the stack itself and what it is made of, the pile of a tab, and what is said of it in a line; and the old words of the looks.
const WORDS: [&str; 13] = ["stack", "stacked", "pile", "cards", "card", "tabs", "icons", "tile", "panes", "more", "brand", "colour", "plain"];

/// The row shows two looks, Plain and Colour, in that order, each with the word of the file that it stands for; the old words `brand`, `tile` and `cards` are read as `colour`
/// by the file (`config.rs`, `the_old_words_of_the_agent_icons_are_read_as_colour_and_the_two_looks_keep_their_own_words`), so the row does not name them.
#[test]
fn the_row_names_the_two_looks_and_the_line_under_it_says_what_each_is() {
    let shown: Vec<&str> = AGENT_ICON_LOOKS.iter().map(|(label, _)| *label).collect();
    assert_eq!(shown, ["Plain", "Colour"], "the row names the two looks");
    assert_eq!(AGENT_ICON_LOOKS.map(|(_, look)| look.word()), ["plain", "colour"], "what the file says does not change");
    assert_eq!(AGENT_ICON_LOOKS[1].1, AgentIcons::Colour);
    assert!(AGENT_ICONS_ABOUT.contains("Plain") && AGENT_ICONS_ABOUT.contains("Colour"), "the line names the looks as the row does: {AGENT_ICONS_ABOUT:?}");
    for gone in ["Brand", "Tile", "Cards"] {
        assert!(!AGENT_ICONS_ABOUT.contains(gone), "{gone} is no look of the row any more: {AGENT_ICONS_ABOUT:?}");
    }
}

#[gpui_kit::test]
fn the_row_of_the_agent_icons_is_found_by_each_word_a_person_looks_for_the_stack_by(cx: &mut TestAppContext) {
    // What the row says under its title: the one sentence of the page, which says what each look is.
    assert!(AGENT_ICONS_ABOUT.chars().count() <= 72 && !AGENT_ICONS_ABOUT.ends_with('.'), "a sentence that does not wrap in the page: {AGENT_ICONS_ABOUT:?}");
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
