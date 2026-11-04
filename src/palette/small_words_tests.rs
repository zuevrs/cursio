//! The small words of Rex that the palette says now (`build134_rex_small_words`): the second line of a command that has a price, and the verb of
//! a command that flips a setting. Each test says the words themselves.
use super::*;

#[test]
fn the_command_that_takes_the_dock_icon_away_says_it_does_so_at_once() {
    // `Shell::set_over_fullscreen` changes the kind of the app in the same call (`set_activation_policy`), and the pill says the Dock icon is
    // gone as it says it; the file's `over_fullscreen` is the one that waits for the next start (`shell::for_next_time`).
    assert_eq!(
        Command::RailOverFullScreen.detail(),
        Some("Takes away Cursio's Dock icon at once: it lives in the menu bar. Again to bring it back")
    );
}
