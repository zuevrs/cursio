//! What a PC asks of a key that works from any program (`RegisterHotKey`), apart from the calls that ask it (`win32.rs`), so that every rule of it is tried on every system: the number
//! that Windows gives each key that the table names by a Mac's code, the bits that say which keys are held with it, the words of a refusal, and which callback a pressed key is.
//! The system is a stand-in here (`Os`): `win32.rs` is the one that is Windows, and a test below puts a recorder in its place.

use super::{ALT, CMD, CTRL, Hotkey, KEYS, Press, SHIFT, SLOTS, Slot};

/// The bits of `RegisterHotKey` that say which keys are held with the key.
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
/// The Windows key, which the table calls `cmd`.
const MOD_WIN: u32 = 0x0008;
/// A key that is held down is one press, not a stream of them.
const MOD_NOREPEAT: u32 = 0x4000;

/// The error that `RegisterHotKey` ends with when another program holds the same keys (`ERROR_HOTKEY_ALREADY_REGISTERED`).
pub(super) const ALREADY_HELD: u32 = 1409;

/// The key that Windows numbers for the key at this place on a US keyboard (`code`, the number that the table and the config go by), or none where Windows has no key for it.
pub(super) fn virtual_key(code: u32) -> Option<u32> {
    let (name, ..) = KEYS.iter().find(|(_, known, _)| *known == code)?;
    Some(match *name {
        "minus" => 0xBD,
        "=" => 0xBB,
        "[" => 0xDB,
        "]" => 0xDD,
        "'" => 0xDE,
        ";" => 0xBA,
        "\\" => 0xDC,
        "," => 0xBC,
        "/" => 0xBF,
        "." => 0xBE,
        "`" => 0xC0,
        "return" => 0x0D,
        "tab" => 0x09,
        "space" => 0x20,
        "backspace" => 0x08,
        "escape" => 0x1B,
        "home" => 0x24,
        "pageup" => 0x21,
        "delete" => 0x2E,
        "end" => 0x23,
        "pagedown" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                // The letters and the digits are the numbers of their capitals and their figures.
                (Some(key), None) if key.is_ascii_alphanumeric() => u32::from(key.to_ascii_uppercase()),
                // F1 is 0x70, and the others follow it.
                (Some('f'), Some(_)) => 0x70 + other[1..].parse::<u32>().ok()?.checked_sub(1)?,
                _ => return None,
            }
        }
    })
}

/// The bits of the keys that are held with the key, as `RegisterHotKey` is told them: and that a key held down is one press.
pub(super) fn modifier_bits(modifiers: u32) -> u32 {
    [(CTRL, MOD_CONTROL), (ALT, MOD_ALT), (SHIFT, MOD_SHIFT), (CMD, MOD_WIN)]
        .into_iter()
        .filter(|(held, _)| modifiers & held != 0)
        .fold(MOD_NOREPEAT, |bits, (_, bit)| bits | bit)
}

/// Whether a virtual key is one that is held with another or is no key of the keyboard: the buttons of the pointer, Shift, Control and Alt (and the left and the right of each), the
/// Windows keys, and the keys that stay on or off (Caps Lock, Num Lock, Scroll Lock).
fn is_held_with(key: u32) -> bool {
    matches!(key, 0x01..=0x06 | 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0x91 | 0xA0..=0xA5)
}

/// The key press that the virtual keys that are down say, by where the key sits and not by what it made under the layout in use: the one key of the table that is down, and the keys
/// held with it. None when no key is down or more than one is (a press that is over already, or two keys at once: the character is all there is to go by), and for a key that the table does
/// not have (the keypad). `down` is the numbers of the keys that the input state of the thread says are down (`win32::keys_down`).
pub(super) fn press_from(down: &[u32]) -> Option<Press> {
    let any = |keys: &[u32]| down.iter().any(|key| keys.contains(key));
    let (ctrl, alt, shift, cmd) = (any(&[0x11, 0xA2, 0xA3]), any(&[0x12, 0xA4, 0xA5]), any(&[0x10, 0xA0, 0xA1]), any(&[0x5B, 0x5C]));
    let mut keys = down.iter().copied().filter(|key| !is_held_with(*key));
    let key = keys.next()?;
    if keys.next().is_some() {
        return None;
    }
    let code = KEYS.iter().map(|(_, code, _)| *code).find(|code| virtual_key(*code) == Some(key))?;
    Some(Press { code, ctrl, alt, shift, cmd })
}

/// What a person is told when the system refused the keys: the words of a key that another program holds (the one refusal that a person can mend, by choosing other keys), and for any other
/// refusal what the system said, with no number.
pub(super) fn refusal(error: u32) -> String {
    if error == ALREADY_HELD {
        return tr!("another program already uses that shortcut").to_string();
    }
    tr_f!("Windows refused the shortcut ({})", crate::io_words::why(&std::io::Error::from_raw_os_error(error as i32)))
}

/// What is asked of the system, so that a test can say what it answers.
pub(super) trait Os {
    /// `RegisterHotKey` for the key with the number `id`, held with `modifiers`: the number of the error that it ends with when it refuses.
    fn register(&mut self, id: i32, modifiers: u32, key: u32) -> Result<(), u32>;
    /// `UnregisterHotKey`.
    fn unregister(&mut self, id: i32);
}

/// How many numbers the slots take apart: a slot has two numbers to ask the system under, its own and this far above it (see `Keys::register`).
const SPACE: usize = SLOTS.len() + 1;

/// A key that is held, and what to call when it is pressed. `which` tells one registration from the next of the same slot.
#[derive(Clone, Copy)]
struct Held {
    which: u64,
    on_key: fn(bool),
    /// The number that the system was asked under and says when the key is pressed: the slot's own or the one `SPACE` above it.
    id: i32,
    /// The keys that were asked for, as the system is told them: the bits of what is held with the key, and the key.
    chord: (u32, u32),
}

/// The keys that the program holds with the system, one at most for each slot.
pub(super) struct Keys<O: Os> {
    os: O,
    held: [Option<Held>; SPACE],
    made: u64,
}

impl<O: Os> Keys<O> {
    pub(super) fn new(os: O) -> Self {
        Keys { os, held: [None; SPACE], made: 0 }
    }

    /// Asks the system for `hotkey` for `slot`, and has `on_key` called when it is pressed. What comes back is the registration's number, which `release` asks for: the one that was
    /// replaced cannot let go of the one that replaced it.
    ///
    /// The keys that the slot held are let go of only when the new are had: the system refuses keys that are held to any second asker, this program's own number included, and a
    /// slot that was emptied first would stay empty when the new keys are refused (another program has them). So the new keys are asked for under the other of the slot's two
    /// numbers while the old are held, a refusal leaves the slot as it was, and the old keys are let go of after. Keys that are the same as the slot holds are not asked for at all.
    pub(super) fn register(&mut self, slot: Slot, hotkey: Hotkey, on_key: fn(bool)) -> Result<u64, String> {
        let Some(key) = virtual_key(hotkey.code) else {
            return Err(tr!("Windows has no such key").to_string());
        };
        let chord = (modifier_bits(hotkey.modifiers), key);
        let old = self.held[slot as usize];
        if let Some(old) = old.filter(|old| old.chord == chord) {
            self.made += 1;
            self.held[slot as usize] = Some(Held { which: self.made, on_key, ..old });
            return Ok(self.made);
        }
        let own = slot as i32;
        let id = match old {
            Some(old) if old.id == own => own + SPACE as i32,
            _ => own,
        };
        self.os.register(id, chord.0, chord.1).map_err(refusal)?;
        if let Some(old) = old {
            self.os.unregister(old.id);
        }
        self.made += 1;
        self.held[slot as usize] = Some(Held { which: self.made, on_key, id, chord });
        Ok(self.made)
    }

    /// Lets go of the key of `slot`, if it is still the registration `which`.
    pub(super) fn release(&mut self, slot: Slot, which: u64) {
        if let Some(held) = self.held[slot as usize].filter(|held| held.which == which) {
            self.held[slot as usize] = None;
            self.os.unregister(held.id);
        }
    }

    /// The system says that the key with the number `id` was pressed: what was registered for it is called. Whether there was one. A number is the slot's by what it is asked under
    /// now: a press that was posted before the keys were replaced says the number of the old keys, which are no more the slot's.
    pub(super) fn pressed(&self, id: usize) -> bool {
        match self.held.get(id % SPACE).copied().flatten().filter(|held| usize::try_from(held.id).is_ok_and(|asked| asked == id)) {
            Some(held) => {
                (held.on_key)(true);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod keep_tests;

#[cfg(test)]
mod state_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::parse;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The system, as a recorder that refuses what it is told to.
    #[derive(Default)]
    struct Recorder {
        calls: Vec<String>,
        refuse: Option<u32>,
    }

    impl Os for Recorder {
        fn register(&mut self, id: i32, modifiers: u32, key: u32) -> Result<(), u32> {
            self.calls.push(format!("register {id} {modifiers:#x} {key:#x}"));
            self.refuse.map_or(Ok(()), Err)
        }
        fn unregister(&mut self, id: i32) {
            self.calls.push(format!("unregister {id}"));
        }
    }

    static PRESSES: AtomicUsize = AtomicUsize::new(0);
    fn counted(down: bool) {
        if down {
            PRESSES.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn nothing(_: bool) {}

    #[test]
    fn every_key_that_a_shortcut_may_be_has_a_number_of_windows_and_none_has_two() {
        let mut seen: Vec<(u32, &str)> = Vec::new();
        for (name, code, _) in KEYS {
            let key = virtual_key(*code).unwrap_or_else(|| panic!("{name} has no key of Windows"));
            if let Some((_, other)) = seen.iter().find(|(known, _)| *known == key) {
                panic!("{name} and {other} are one key of Windows ({key:#x})");
            }
            seen.push((key, name));
        }
        // The ones that a person checks by eye: a letter and a digit are their capital and their figure, the function keys count from 0x70, and the arrows are the arrows.
        let number = |spec: &str| virtual_key(parse(spec).unwrap().code);
        assert_eq!(number("ctrl-a"), Some(0x41));
        assert_eq!(number("ctrl-z"), Some(0x5A));
        assert_eq!(number("ctrl-0"), Some(0x30));
        assert_eq!(number("f1"), Some(0x70));
        assert_eq!(number("f12"), Some(0x7B));
        assert_eq!(number("f19"), Some(0x82));
        assert_eq!(number("ctrl-return"), Some(0x0D));
        assert_eq!(number("ctrl-left"), Some(0x25));
        assert_eq!(number("ctrl-minus"), Some(0xBD));
        assert_eq!(number("ctrl-`"), Some(0xC0));
        assert_eq!(virtual_key(0x7F), None, "a key that the table does not have is none");
    }

    #[test]
    fn the_keys_held_are_the_bits_of_windows_and_a_key_that_is_held_down_is_one_press() {
        assert_eq!(modifier_bits(CTRL | ALT), MOD_CONTROL | MOD_ALT | MOD_NOREPEAT);
        assert_eq!(modifier_bits(CTRL | SHIFT), MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT);
        assert_eq!(modifier_bits(CMD), MOD_WIN | MOD_NOREPEAT);
        assert_eq!(modifier_bits(0), MOD_NOREPEAT, "a function key goes with nothing, and still is not repeated");
    }

    #[test]
    fn a_key_that_another_program_holds_is_told_in_words_and_nothing_is_kept_of_it() {
        let mut keys = Keys::new(Recorder { refuse: Some(ALREADY_HELD), ..Recorder::default() });
        let told = keys.register(Slot::Window, parse("ctrl-alt-c").unwrap(), counted);
        assert_eq!(told, Err("another program already uses that shortcut".to_string()));
        assert!(!keys.pressed(Slot::Window as usize), "a key that was refused calls nothing");
        // Any other refusal is the system's own words, and never a bare number.
        let other = refusal(5);
        assert!(other.starts_with("Windows refused the shortcut ("), "{other}");
        assert!(!other.contains("os error"), "{other}");
        // A key that Windows has no number for is refused before the system is asked.
        let mut keys = Keys::new(Recorder::default());
        assert_eq!(keys.register(Slot::Window, Hotkey { code: 0x7F, modifiers: CTRL }, nothing), Err("Windows has no such key".to_string()));
        assert!(keys.os.calls.is_empty());
    }

    #[test]
    fn a_key_that_is_pressed_calls_what_was_registered_for_it_and_only_that() {
        let mut keys = Keys::new(Recorder::default());
        keys.register(Slot::Window, parse("ctrl-alt-c").unwrap(), counted).unwrap();
        keys.register(Slot::Rail, parse("ctrl-alt-i").unwrap(), nothing).unwrap();
        assert_eq!(keys.os.calls, ["register 1 0x4003 0x43", "register 3 0x4003 0x49"]);
        let before = PRESSES.load(Ordering::SeqCst);
        assert!(keys.pressed(Slot::Window as usize));
        assert_eq!(PRESSES.load(Ordering::SeqCst), before + 1, "the press of the key of the window is a press");
        assert!(keys.pressed(Slot::Rail as usize));
        assert_eq!(PRESSES.load(Ordering::SeqCst), before + 1, "and the press of another key is not");
        assert!(!keys.pressed(Slot::NextWaiting as usize), "a key that nobody registered is nobody's");
        assert!(!keys.pressed(99), "nor is a number that is not a slot");
    }

    #[test]
    fn a_registration_that_was_replaced_cannot_let_go_of_the_one_that_replaced_it() {
        let mut keys = Keys::new(Recorder::default());
        let first = keys.register(Slot::Window, parse("ctrl-alt-c").unwrap(), nothing).unwrap();
        let second = keys.register(Slot::Window, parse("ctrl-alt-w").unwrap(), nothing).unwrap();
        assert_ne!(first, second);
        // b3117, mended to the new fact (the line said: the key, the same key let go of, the other key, all under one number): the second keys are asked for while the first are held, under
        // the slot's other number (the system refuses held keys to a second asker, this program's too), and the first are let go of once the second are had.
        // Mended to the NEW fact (the quick terminal's slot): the other number is `SPACE` above the slot's and `SPACE` grew by one with the new slot, so the line says the sum and not a 18.
        let other = Slot::Window as usize + SPACE;
        assert_eq!(keys.os.calls, ["register 1 0x4003 0x43".to_string(), format!("register {other} 0x4003 0x57"), "unregister 1".to_string()]);
        // The first registration is dropped late (the shell replaces a field and the old value goes after the new one is made): it leaves the second where it is.
        keys.release(Slot::Window, first);
        assert!(keys.pressed(other), "the number that the keys are held under now is the slot's");
        assert!(!keys.pressed(Slot::Window as usize), "and the number of the keys that were let go of is nobody's");
        assert_eq!(keys.os.calls.len(), 3, "nothing was asked of the system");
        keys.release(Slot::Window, second);
        assert!(!keys.pressed(other), "the key is let go of once its own registration says so");
        assert_eq!(keys.os.calls.last().map(String::as_str), Some(format!("unregister {other}").as_str()));
    }

    #[test]
    fn a_pc_writes_a_key_as_it_names_it_and_a_mac_as_it_draws_it() {
        use crate::hotkey::spec_for;
        use crate::testkit::pc_keys::as_a_pc;
        let key = parse("ctrl-alt-c").unwrap();
        assert_eq!(key.describe(), "\u{2303}\u{2325}C", "the window of a test is a Mac's");
        as_a_pc(|| {
            assert_eq!(key.describe(), "Ctrl+Alt+C");
            assert_eq!(parse("ctrl-shift-space").unwrap().describe(), "Ctrl+Shift+Space");
            assert_eq!(parse("cmd-return").unwrap().describe(), "Win+Enter");
            assert_eq!(parse("f12").unwrap().describe(), "F12");
            assert_eq!(parse("ctrl-pagedown").unwrap().describe(), "Ctrl+Page Down");
            assert_eq!(parse("ctrl-left").unwrap().describe(), "Ctrl+Left");
            // Not one mark of a Mac's keyboard is left in what a PC reads, whichever key it is.
            for (name, code, _) in KEYS {
                let written = Hotkey { code: *code, modifiers: CTRL | ALT | SHIFT | CMD }.describe();
                assert!(written.is_ascii(), "{name}: {written}");
            }
            // The words of a key that would take typing say the key of a PC.
            assert_eq!(spec_for("a", false, false, false, false), Err("Hold Ctrl with the key, so that typing is left alone".to_string()));
        });
        assert!(spec_for("a", false, false, false, false).unwrap_err().contains('\u{2303}'), "and a Mac's say the Mac's");
    }

    // b3117, mended to the new fact (the line and its name said: the old key was let go of, and the new one was not had, so the slot holds nothing): the old key is let go of only
    // when the new one is had, so a refusal leaves the slot with the old key, and the refusal is still told.
    #[test]
    fn a_key_that_failed_to_replace_another_leaves_the_slot_with_the_old_one() {
        let mut keys = Keys::new(Recorder::default());
        keys.register(Slot::Window, parse("ctrl-alt-c").unwrap(), counted).unwrap();
        keys.os.refuse = Some(ALREADY_HELD);
        assert_eq!(keys.register(Slot::Window, parse("ctrl-alt-w").unwrap(), counted), Err("another program already uses that shortcut".to_string()));
        assert!(keys.pressed(Slot::Window as usize), "the old key was not let go of for a key that was not had: the slot holds it still");
        // Mended to the NEW fact (the quick terminal's slot): the other number is `SPACE` above the slot's, and `SPACE` grew by one with the new slot.
        let other = Slot::Window as usize + SPACE;
        assert_eq!(keys.os.calls, ["register 1 0x4003 0x43".to_string(), format!("register {other} 0x4003 0x57")], "and nothing was let go of");
    }
}
