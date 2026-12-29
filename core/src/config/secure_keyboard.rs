//! How far Secure Keyboard Entry goes, as the ONE choice that the Terminal page draws for two keys: `secure_keyboard_entry` (on for as long as the window is in front) and
//! `auto_secure_input` (on while a password is asked for). The keys stay two in the file and in the palette; only the page puts them in one row.

/// Never, only while a password is asked for, or for as long as the window is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecureKeyboard {
    Off,
    AtPrompts,
    Always,
}

impl SecureKeyboard {
    /// Every choice, in the order the row lists them.
    pub const ALL: [SecureKeyboard; 3] = [SecureKeyboard::Off, SecureKeyboard::AtPrompts, SecureKeyboard::Always];

    /// What two keys come to: the lock that is on for good wins over the one that waits for a prompt, whatever the second says.
    pub fn of(always: bool, at_prompts: bool) -> Self {
        match (always, at_prompts) {
            (true, _) => SecureKeyboard::Always,
            (false, true) => SecureKeyboard::AtPrompts,
            (false, false) => SecureKeyboard::Off,
        }
    }

    /// What a press writes, as `(secure_keyboard_entry, auto_secure_input)`: the second is left as the file has it for `Always`, so that a person who goes back to `Passwords` finds that
    /// choice as it was and not as a guess of ours.
    pub fn keys(self) -> (bool, Option<bool>) {
        match self {
            SecureKeyboard::Off => (false, Some(false)),
            SecureKeyboard::AtPrompts => (false, Some(true)),
            SecureKeyboard::Always => (true, None),
        }
    }

    /// The word the row shows for it.
    pub fn label(self) -> &'static str {
        match self {
            SecureKeyboard::Off => tr_const!("Off"),
            SecureKeyboard::AtPrompts => tr_const!("Passwords"),
            SecureKeyboard::Always => tr_const!("Always"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair of the two keys is read as one choice, and the choice a press writes is read back as itself, from any file that was there before.
    #[test]
    fn the_two_keys_are_one_choice_and_a_press_is_read_back_as_the_same_choice() {
        assert_eq!(SecureKeyboard::of(false, true), SecureKeyboard::AtPrompts, "the file that says nothing: at a password prompt");
        assert_eq!(SecureKeyboard::of(false, false), SecureKeyboard::Off);
        assert_eq!(SecureKeyboard::of(true, true), SecureKeyboard::Always);
        assert_eq!(SecureKeyboard::of(true, false), SecureKeyboard::Always, "the lock that is on for good is on whatever the prompt key says");
        for before in [(false, false), (false, true), (true, false), (true, true)] {
            for choice in SecureKeyboard::ALL {
                let (always, prompts) = choice.keys();
                let now = SecureKeyboard::of(always, prompts.unwrap_or(before.1));
                assert_eq!(now, choice, "{choice:?} pressed over {before:?}");
            }
        }
    }
}
