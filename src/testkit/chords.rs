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

/// The chord that stops the answer of a side card (`chat_ui/side/card.rs`): Control and C on a Mac, where the copy is Command and C. On Windows and Linux
/// Control and C is the copy (`secondary("c")`), which the field in the card takes before the card is asked, so the stop has no chord of its own there and
/// a test that is about it has nothing to press: None.
pub fn stop_of_a_side() -> Option<&'static str> {
    stop_of_a_side_on(System::HERE)
}

/// `stop_of_a_side` for a system that is named.
pub fn stop_of_a_side_on(system: System) -> Option<&'static str> {
    match system {
        System::Mac => Some("ctrl-c"),
        System::Windows | System::Linux => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn control_and_c_stops_a_side_on_a_mac_only_for_it_is_the_copy_on_the_other_two() {
        assert_eq!(stop_of_a_side_on(System::Mac), Some("ctrl-c"));
        assert_eq!(stop_of_a_side_on(System::Windows), None);
        assert_eq!(stop_of_a_side_on(System::Linux), None);
        // Where there is no stop of its own, Control and C is what the copy is.
        assert_eq!(secondary_on(System::Windows, "c"), "ctrl-c");
        assert_eq!(secondary_on(System::Linux, "c"), "ctrl-c");
        assert_ne!(secondary_on(System::Mac, "c"), stop_of_a_side_on(System::Mac).unwrap(), "on a Mac they are two chords");
    }

    #[test]
    fn this_system_is_the_one_that_the_program_was_built_for_and_its_chord_is_what_the_parser_reads_as_secondary() {
        assert_eq!(System::HERE == System::Mac, cfg!(target_os = "macos"));
        assert_eq!(System::HERE == System::Windows, cfg!(windows));
        // The kit's parser says `secondary-` is Command on a Mac and Control elsewhere: the chord of this file is that, said out.
        for keys in ["c", "v", "z", "shift-v", "backspace"] {
            let said = gpui_kit::Keystroke::parse(&secondary(keys)).expect("a keystroke");
            let read = gpui_kit::Keystroke::parse(&format!("secondary-{keys}")).expect("a keystroke");
            assert_eq!(said.modifiers, read.modifiers, "{keys}");
            assert_eq!(said.key, read.key, "{keys}");
        }
    }
}
