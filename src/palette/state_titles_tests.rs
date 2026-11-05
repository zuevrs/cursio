//! The titles of the commands that turn a setting on or off say the state they go to (build104, t2): `Enable translucent window`, then
//! `Disable translucent window`, and no title starts with `Toggle`. What was picked under an old title is still the pick of the same command, and
//! the words of the old titles still find the rows (a person types them by habit; `scale_gui.sh` of the e2e suite types `toggle compact`).
use super::*;

#[test]
fn no_title_of_a_command_starts_with_toggle_in_either_state() {
    for command in Command::ALL {
        assert!(!command.title().starts_with("Toggle"), "{command:?}: {}", command.title());
        if let Some(on) = command.title_while_on() {
            assert!(!on.starts_with("Toggle"), "{command:?}: {on}");
        }
    }
}

#[test]
fn a_switch_names_the_state_it_goes_to_in_each_state() {
    for (command, off, on) in [
        (Command::ToggleGlass, "Enable translucent window", "Disable translucent window"),
        (Command::TogglePromptBar, "Enable prompt bar", "Disable prompt bar"),
        (Command::ToggleSecureKeyboardEntry, "Enable secure keyboard entry", "Disable secure keyboard entry"),
        (Command::ToggleDensity, "Use compact rows", "Use comfortable rows"),
        (Command::TogglePaneStyle, "Use compact pane heads", "Use comfortable pane heads"),
        (Command::ToggleFileIcons, "Use colour file icons", "Use calm file icons"),
        (Command::ToggleExtendedPalette, "Enable extended palette", "Disable extended palette"),
        (Command::ToggleActivityIdle, "Enable idle processes in activity", "Disable idle processes in activity"),
        (Command::ToggleEachProcess, "Enable each process in tabs", "Disable each process in tabs"),
    ] {
        assert_eq!(command.title(), off, "{command:?}: the title is what a press does while the setting is off");
        assert_eq!(command.title_while_on(), Some(on), "{command:?}");
    }
    // A command that has no on and off has one title. The look is told from the window's own (it is a pair of looks, and the window knows which
    // is worn), and `Change theme...` opens a list.
    for command in [Command::ChangeTheme, Command::ToggleAppearance, Command::NewTab, Command::Changes, Command::ChangeKeybinding] {
        assert_eq!(command.title_while_on(), None, "{command:?}");
    }
}

#[test]
fn the_titles_of_both_states_are_all_different() {
    let mut seen = std::collections::HashSet::new();
    for command in Command::ALL {
        assert!(seen.insert(command.title()), "{} is the title of two commands", command.title());
        if let Some(on) = command.title_while_on() {
            assert!(seen.insert(on), "{on} is the title of two commands");
        }
    }
}

#[test]
fn a_pick_under_an_old_toggle_title_is_the_pick_of_the_command_that_has_the_new_one() {
    let titles: Vec<&str> = Command::ALL.iter().map(|command| command.title()).collect();
    let saved: Vec<String> =
        ["cmd:Toggle translucent window", "cmd:Toggle compact rows", "cmd:Toggle prompt bar", "cmd:Toggle secure keyboard entry"].map(String::from).to_vec();
    assert_eq!(
        goto::Recent::new(&saved, &titles).list(),
        ["cmd:Enable translucent window", "cmd:Use compact rows", "cmd:Enable prompt bar", "cmd:Enable secure keyboard entry"],
        "the order of what was picked is kept"
    );
    // The key a pick is kept by is the title of the command, not the one its row wears while the setting is on.
    assert_eq!(Choice::Command(Command::ToggleGlass).key(), Some("cmd:Enable translucent window".to_string()));
}

#[test]
fn the_words_of_the_old_titles_and_of_the_new_ones_find_the_rows() {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    let first = |query: &str| rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone());
    // The old two words, as `scale_gui.sh` types them.
    assert_eq!(first("toggle compact"), Some(Choice::Command(Command::ToggleDensity)));
    for (query, command) in [
        ("enable translucent", Command::ToggleGlass),
        ("enable prompt bar", Command::TogglePromptBar),
        ("enable secure keyboard", Command::ToggleSecureKeyboardEntry),
        ("use compact", Command::ToggleDensity),
        ("compact rows", Command::ToggleDensity),
    ] {
        assert_eq!(first(query), Some(Choice::Command(command)), "{query}");
    }
    // The look's row wears the look it goes to, and the three words of the old title still find it.
    let worn = Entry { title: "Switch to light".to_string(), ..Entry::command(Command::ToggleAppearance) };
    assert_eq!(rank(std::slice::from_ref(&worn), "light or dark").len(), 1, "typed as it was");
    assert_eq!(rank(std::slice::from_ref(&worn), "switch to light").len(), 1);
    // `toggle` alone still finds the four.
    let found: Vec<Choice> = rank(&entries, "toggle").iter().map(|hit| entries[hit.entry].choice.clone()).collect();
    for command in [Command::ToggleGlass, Command::ToggleDensity, Command::TogglePaneStyle, Command::TogglePromptBar, Command::ToggleSecureKeyboardEntry] {
        assert!(found.contains(&Choice::Command(command)), "{command:?}");
    }
}

#[test]
fn the_command_that_changes_a_keybinding_opens_a_list_and_has_no_keys_of_its_own() {
    assert_eq!(Command::ChangeKeybinding.title(), "Change keybinding...");
    assert!(Command::ChangeKeybinding.opens_a_list());
    assert_eq!(Command::ChangeKeybinding.shortcut(), None);
    for word in ["keybinding", "shortcut", "rebind", "record"] {
        assert!(Command::ChangeKeybinding.keywords().split(' ').any(|keyword| keyword == word), "{word}");
    }
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    for query in ["change keybinding", "keybinding", "rebind"] {
        let hits = rank(&entries, query);
        assert_eq!(entries[hits[0].entry].choice, Choice::Command(Command::ChangeKeybinding), "{query}");
    }
}
