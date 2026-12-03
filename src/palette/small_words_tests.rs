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

#[test]
fn the_commands_that_name_both_verbs_in_one_title_are_these_three_and_each_has_its_reason() {
    // Row 37 of Rex's 40 small things: a command that flips a setting says the verb of the state it goes TO, so that a person needs no mark to read
    // what a press does. `state_titles_tests` pins the eight that do (`Enable x`, then `Disable x`). A title that says both verbs at once is for a
    // command with no one state to read, or one whose title is also the key's and a script's, and a new one is added HERE with its reason:
    //  - `ToggleAppearance` says `Switch light or dark` where there is no window; the window reads the look and says `Switch to light` or `Switch to
    //    dark` (`workspace/palette.rs`, `command_entry`).
    //  - `Files` is the title of the key `toggle-files` too (`keymap/table.rs`) and `files_gui.sh` and `focus_palette_gui.sh` type it; the window reads
    //    that the panel is open and the row says `On`.
    //  - `FoldLongOutput` folds the blocks of one pane, each its own: there is no one state for the palette to read.
    let both = ["Show or hide", "Fold or unfold", "Enable or disable", "Turn on or off", "Open or close", "Lock or unlock", "Pin or unpin", "Mute or unmute"];
    let mut found: Vec<&str> = Command::ALL.iter().map(|command| command.title()).filter(|title| both.iter().any(|pair| title.contains(pair))).collect();
    found.sort_unstable();
    assert_eq!(found, ["Fold or unfold long output", "Show or hide files"], "a title that says both verbs of a switch is one of the two, or the command is added to the list above");
    assert_eq!(Command::ToggleAppearance.title(), "Switch light or dark");
    for command in Command::ALL {
        assert!(command.title_while_on().is_none_or(|on| on != command.title()), "{command:?} says the same in both states");
    }
}

/// fix417 (his A852: "I did not understand Subscriptions"): the command that opens the page of the plans' limits is named for what the page shows, and the old word is still
/// one a person can type to find it. (The pin of the command's title was taken out when it became `Open usage and limits`, the one shape of the rows that open a page: a word of
/// the window is not pinned.)
#[test]
fn the_command_that_opens_the_plans_limits_is_still_found_by_the_old_word() {
    let words = Command::OpenSubscriptions.keywords();
    for word in ["subscriptions", "subscription", "plan", "limits", "usage"] {
        assert!(words.split_whitespace().any(|known| known == word), "{word} finds it: {words}");
    }
}
