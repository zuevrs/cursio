//! Tests only: the chord that a window test presses, said by what it means and not by the key that one system makes of it.
//!
//! The shortcuts of a text field (copy, paste, undo, the clear of a word or a line) are the kit's, and they take the main modifier of the system: Command on a
//! Mac, Control on Windows and Linux (`secondary-` of the kit's parser). What a test presses goes through that parser as it is written, and the parser reads
//! `cmd` as the key of the system itself (the Windows key, the Super key), so a test that presses `cmd-v` pastes on a Mac and presses the Windows key and V
//! anywhere else, where nothing is pasted. A test says the shortcut it means here, and a Mac presses what it always pressed.
//!
//! Control and C is two things, and a test says which it wants: the copy (`secondary("c")`, which is `ctrl-c` where the main modifier is Control) or the stop of
//! the answer of a side card (`stop_of_a_side`), which is a chord of its own only where the copy is another one.
//!
//! A chord that the program binds itself to the Command key, the same on every system (the paste of the words as they are, `cmd-shift-v`, in `app.rs`; the delete
//! of a look in the picker, `palette.rs`), is not the main modifier of a system: a test presses it as it is bound, which is the Windows key where there is no Command.

/// The systems that the program is built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Windows,
    Linux,
}

impl System {
    /// The system this test program is built for.
    pub const HERE: System = if cfg!(target_os = "macos") {
        System::Mac
    } else if cfg!(windows) {
        System::Windows
    } else {
        System::Linux
    };

    /// The kit's name for this system: `Keystroke::unparse` writes the words of that system's keys and `Keystroke::parse_with_os` resolves `secondary-`
    /// for it.
    pub const fn os(self) -> gpui_kit::OperatingSystem {
        match self {
            System::Mac => gpui_kit::OperatingSystem::Mac,
            System::Windows => gpui_kit::OperatingSystem::Windows,
            System::Linux => gpui_kit::OperatingSystem::Linux,
        }
    }

    /// The main modifier of the shortcuts of this system, as a test says it to `press`.
    pub const fn secondary(self) -> &'static str {
        match self {
            System::Mac => "cmd",
            System::Windows | System::Linux => "ctrl",
        }
    }
}

/// The chord of the shortcut that `keys` is with the main modifier of this system: `secondary("v")` is `cmd-v` on a Mac and `ctrl-v` on Windows and
/// Linux, and `secondary("shift-v")` is `cmd-shift-v` and `ctrl-shift-v`.
pub fn secondary(keys: &str) -> String {
    secondary_on(System::HERE, keys)
}

/// `secondary` for a system that is named, which is how the test of this file says all three.
pub fn secondary_on(system: System, keys: &str) -> String {
    format!("{}-{keys}", system.secondary())
}

/// A chord as `Keystroke::unparse` wrote it, said with the word `cmd` for the key of the system itself. `unparse` spells that key as the system does (`cmd` on a Mac,
/// `win` on Windows, `super` on Linux), while the tables of the program, the files that pin them and the lines that the tests of the keymap set beside them are written
/// with `cmd` on every system: a test that reads the bindings back says each stroke through this before it compares it with those words.
pub fn with_cmd(unparsed: &str) -> String {
    with_cmd_on(System::HERE, unparsed)
}

/// `with_cmd` for a system that is named, which is how the test of this file says all three.
pub fn with_cmd_on(system: System, unparsed: &str) -> String {
    let own = match system {
        System::Mac => return unparsed.to_string(),
        System::Windows => "win",
        System::Linux => "super",
    };
    let mut out = String::new();
    let mut rest = unparsed;
    // The modifiers come first, each followed by a dash. What is left is the key, which may be a dash itself (`cmd--`).
    while let Some((word, after)) = rest.split_once('-') {
        if word == own {
            out.push_str("cmd-");
        } else if matches!(word, "fn" | "ctrl" | "alt" | "shift") {
            out.push_str(word);
            out.push('-');
        } else {
            break;
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The chord that stops the answer of a side card (`chat_ui/side/card.rs`): Control and C. On a Mac, where the copy is Command and C, it is the stop alone. On Windows and Linux Control and C
/// is the copy (`secondary("c")`) too: the card asks before its field does and, with nothing selected, it is the stop (b4310), so the stop has the chord there as well, and a test that
/// presses it has nothing selected. Always some chord; the `Option` is what the older test reads it as.
pub fn stop_of_a_side() -> Option<&'static str> {
    stop_of_a_side_on(System::HERE)
}

/// `stop_of_a_side` for a system that is named.
pub fn stop_of_a_side_on(system: System) -> Option<&'static str> {
    match system {
        System::Mac | System::Windows | System::Linux => Some("ctrl-c"),
    }
}

/// Runs `body` as the window of the system that runs the test: on a Mac as it is (a window of a test reads its keys as a Mac's), and on Windows and Linux as a PC's (`as_a_pc`). Where Control is the main
/// modifier the kit binds Control and C to the copy of a field and of a pane whatever the window says it is, and the copy takes the key before the card of a side or a pane hears it as the stop or the
/// interrupt, which they ask of the copy only for a window that reads its keys as a PC's: a press of Control and C that means the stop or the interrupt is made inside this, and the window is opened inside it
/// where the pane is to hear the key.
pub fn as_the_system<R>(body: impl FnOnce() -> R) -> R {
    if System::HERE == System::Mac { body() } else { crate::keymap::windows::as_a_pc(body) }
}

/// The Redo that a text field has of its own, as the kit binds it: Command, Shift and Z on a Mac, Control and Y on Windows and Linux. The Redo of an archive in the list of sessions is a chord of the table
/// that a window test binds the Mac's way on every system (`cmd-shift-z`), which on Windows and Linux is the key of the system itself with Shift and Z: the field has no Redo on that, so a test that
/// wants the field's presses this.
pub fn field_redo() -> &'static str {
    field_redo_on(System::HERE)
}

/// `field_redo` for a system that is named.
pub fn field_redo_on(system: System) -> &'static str {
    match system {
        System::Mac => "cmd-shift-z",
        System::Windows | System::Linux => "ctrl-y",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_redo_of_a_field_is_shift_command_z_on_a_mac_and_control_y_on_windows_and_linux() {
        assert_eq!(field_redo_on(System::Mac), secondary_on(System::Mac, "shift-z"));
        assert_eq!(field_redo_on(System::Windows), "ctrl-y");
        assert_eq!(field_redo_on(System::Linux), "ctrl-y");
        assert_eq!(field_redo(), field_redo_on(System::HERE));
    }

    #[test]
    fn a_shortcut_takes_command_on_a_mac_and_control_on_windows_and_linux() {
        for (system, copy, paste_words, undo, delete) in [
            (System::Mac, "cmd-c", "cmd-shift-v", "cmd-z", "cmd-backspace"),
            (System::Windows, "ctrl-c", "ctrl-shift-v", "ctrl-z", "ctrl-backspace"),
            (System::Linux, "ctrl-c", "ctrl-shift-v", "ctrl-z", "ctrl-backspace"),
        ] {
            assert_eq!(secondary_on(system, "c"), copy, "{system:?}");
            assert_eq!(secondary_on(system, "shift-v"), paste_words, "{system:?}");
            assert_eq!(secondary_on(system, "z"), undo, "{system:?}");
            assert_eq!(secondary_on(system, "backspace"), delete, "{system:?}");
        }
    }

    /// MENDED to the new fact (b4310), and renamed: it said that a side is stopped by Control and C on a Mac only, for on the other two the key is the copy and the field takes it first. The card now
    /// asks before the field, and with nothing selected the copy key is the stop, so the chord stops a side on every system and is the copy too where Control is the key of the copy.
    #[test]
    fn control_and_c_stops_a_side_on_every_system_and_is_also_the_copy_where_control_is_the_key_of_the_copy() {
        for system in [System::Mac, System::Windows, System::Linux] {
            assert_eq!(stop_of_a_side_on(system), Some("ctrl-c"), "{system:?}");
        }
        // Where Control and C is the copy, the stop is the same chord: what it does is the card's to say from what is selected.
        assert_eq!(secondary_on(System::Windows, "c"), "ctrl-c");
        assert_eq!(secondary_on(System::Linux, "c"), "ctrl-c");
        assert_ne!(secondary_on(System::Mac, "c"), stop_of_a_side_on(System::Mac).unwrap(), "on a Mac they are two chords");
    }

    #[test]
    fn a_chord_that_unparse_wrote_is_said_with_cmd_for_the_key_of_the_system_whichever_system_wrote_it() {
        for (system, written) in [(System::Mac, "alt-cmd-j"), (System::Windows, "alt-win-j"), (System::Linux, "alt-super-j")] {
            assert_eq!(with_cmd_on(system, written), "alt-cmd-j", "{system:?}");
        }
        assert_eq!(with_cmd_on(System::Windows, "ctrl-win-t"), "ctrl-cmd-t");
        assert_eq!(with_cmd_on(System::Windows, "win--"), "cmd--", "the minus key is a key and not a modifier");
        assert_eq!(with_cmd_on(System::Windows, "win-shift-\\"), "cmd-shift-\\");
        assert_eq!(with_cmd_on(System::Windows, "ctrl-c"), "ctrl-c", "a chord with no key of the system in it is as it was");
        assert_eq!(with_cmd_on(System::Windows, "f10"), "f10");
        assert_eq!(with_cmd_on(System::Linux, "win-x"), "win-x", "the word of another system is not the key of this one");
    }

    #[test]
    fn what_unparse_writes_on_this_system_is_said_back_as_it_was_parsed() {
        for text in ["cmd-shift-p", "alt-cmd-j", "ctrl-cmd-t", "cmd--", "cmd-shift-\\", "cmd-l", "ctrl-c", "f10"] {
            let unparsed = gpui_kit::Keystroke::parse(text).expect("a keystroke").unparse(System::HERE.os());
            assert_eq!(with_cmd(&unparsed), text, "{unparsed}");
        }
    }

    #[test]
    fn this_system_is_the_one_that_the_program_was_built_for_and_its_chord_is_what_the_parser_reads_as_secondary() {
        assert_eq!(System::HERE == System::Mac, cfg!(target_os = "macos"));
        assert_eq!(System::HERE == System::Windows, cfg!(windows));
        // The kit's parser says `secondary-` is Command on a Mac and Control elsewhere: the chord of this file is that, said out.
        for keys in ["c", "v", "z", "shift-v", "backspace"] {
            let said = gpui_kit::Keystroke::parse_with_os(&secondary(keys), System::HERE.os()).expect("a keystroke");
            let read = gpui_kit::Keystroke::parse_with_os(&format!("secondary-{keys}"), System::HERE.os()).expect("a keystroke");
            assert_eq!(said.modifiers, read.modifiers, "{keys}");
            assert_eq!(said.key, read.key, "{keys}");
        }
    }
}
