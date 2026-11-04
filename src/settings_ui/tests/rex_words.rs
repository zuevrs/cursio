//! The small words that Rex says at the place of a control and Cursio now says too (`build134_rex_small_words`, his form of 2026-11-04 17:2x,
//! the 40 small things of `research22`): when a change takes effect, which switch turns a row on, what a field takes. Each test says the
//! sentence itself, so that a later edit of the words has to be said here, and says where the sentence must NOT be, since a line that tells
//! what the code does not do is worse than none.

use super::*;
use catalogue_page::rows;

#[test]
fn the_note_and_set_up_say_that_a_change_reaches_new_sessions_and_the_caps_do_not() {
    // The note is said by the hook when a session starts; a change is told to the sessions that start after it.
    assert_eq!(
        teach_page::TELL_AGENTS_ABOUT,
        "Tells the agent where it is and what it can do. The skill stays when this is off. Changes apply to new sessions"
    );
    assert_eq!(
        rows::SET_UP_TIP,
        "Lets the agent tell Cursio when it works or waits, and teaches it about Cursio. Applies to new sessions"
    );
    // The caps are `[orchestration]`, which the server reads each time an agent starts another (the module doc of `teach_page`), so they are
    // in force at once: what they say of themselves must not send a person to wait for a new session. (The master switch is not pinned here:
    // it also decides which tools a NEW Thread is given, so a line about sessions might be right for it one day.)
    for on in [true, false] {
        assert!(!teach_page::caps_words(on, 2, 6).contains("session"), "the caps say nothing of sessions");
    }
}

#[test]
fn the_option_row_says_which_terminals_it_covers() {
    // `Shell::apply_config` hands the choice to every computer's panes and `add_pane` to each new one: the key is turned into bytes in this window.
    assert_eq!(
        terminal_page::OPTION_KEY.0,
        "Alt sends Escape before the key; Special types the layout\u{2019}s characters. Applies to every Terminal, also on another computer"
    );
}

#[test]
fn a_faded_column_names_the_switch_that_brings_it_back_by_the_titles_of_its_row_and_its_column() {
    use crate::config::grid::Way;
    let said = notify_grid::faded_columns_words;
    assert_eq!(said(false, false), None, "no column is faded, so the page says nothing more than it did");
    let (banner, badge, both) = (said(true, false).unwrap(), said(false, true).unwrap(), said(true, true).unwrap());
    assert_eq!(banner, "Turn on Banners above to use the Banner column");
    assert_eq!(badge, "Turn on Dock badge above to use the Badge column");
    assert_eq!(both, "Turn on Banners and Dock badge above to use the Banner and Badge columns");
    // The columns are said by the names that the head of the grid gives them, so a renamed column carries its sentence along.
    assert!(banner.contains(Way::Banner.title()) && !banner.contains(Way::Badge.title()), "{banner}");
    assert!(badge.contains(Way::Badge.title()) && !badge.contains(Way::Banner.title()), "{badge}");
    assert!(both.contains(Way::Banner.title()) && both.contains(Way::Badge.title()), "{both}");
    // Mark and Sound have no switch above them, and no sentence is about them.
    for words in [banner, badge, both] {
        assert!(!words.contains(Way::Mark.title()) && !words.contains(Way::Sound.title()), "{words}");
        assert!(!words.ends_with('.') && !words.contains('!'), "{words}");
    }
}

#[test]
fn the_border_animation_row_says_what_reduce_motion_does_to_it_and_the_search_finds_it_by_that() {
    let (words, search) = pane_rows::BORDER_ANIMATION;
    for choice in ["Fade", "Glide", "None"] {
        assert!(words.contains(choice), "the three choices are still said: {words}");
    }
    assert!(words.ends_with("and so does Reduce motion in System Settings"), "{words}");
    assert!(search.contains("reduce motion"), "{search}");
    // The sentence belongs to the row of the movement only: the row of the line's strength beside it says nothing of motion.
    assert!(!pane_rows::BORDER_STRENGTH.0.contains("Reduce motion"));
}
