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
