//! A letter typed while the keyboard is on the words of a Thread (`build35_letter_on_words`, his lift of 2026-10-25 for exactly this: "a letter
//! typed while the keyboard is on the words of a Thread goes to the Thread's field and the keyboard moves there"). A click or a drag on the words
//! puts the keyboard on a stop of the message (`msg-row-N`), which takes no letters, so a person who selected a sentence and began to type saw
//! nothing happen until Escape. The letter now does what Escape does for the keyboard (`step_back_to_field`), lets go of the selection and its bar,
//! and goes into the field the way the input method's text does (`type_text`), so the draft, the caret and the undo stack are the field's own.
//!
//! What is NOT taken, so that nothing is lost that was not lost before: a key with Command, Control, Option or Fn (Command-C, Command-L, Option
//! and the dead keys that need Option stay the words' and the window's; the AltGr key of a PC keyboard is no such key, it says Control and Alt to type a
//! character, `@` or `{` or `ł`, and that character is taken: `field_keys::altgr_types`), every key that has no printable character (Return, Tab, Escape, the arrows,
//! Home, End, the page keys, Delete), a dead key or a mark that is no letter (a spacing accent starts a composition and `a` after it must make an `á`),
//! the first key of an input method that composes (Japanese, Chinese, Korean: the platform's own question, `ime_in_use`), and any stop that is not the
//! words (a button, a row that opens, a field of its own: the keyboard is not on `msg-row-N` there, and its letters are its own).

use super::*;
use gpui_kit::Keystroke;

/// The printable punctuation that is never a dead key on a layout; the rest of it (`^ ~ ' "` and the accents, which are dead on the layouts that
/// have an accent key) is left alone, as a composition may begin with it.
const PLAIN_PUNCTUATION: &str = ".,;:!?()[]{}-_=+/\\|@#$%&*<>";

/// The text that a key puts in the field when the keyboard is on the words: the one character of a letter, a digit, a space or a plain mark, with
/// Shift or without. None for everything else (see the top of the file). A keystroke that names one character and carries none (what a script's
/// `key q` sends; the keyboard of a Mac always gives a letter its character) is that character, so that a script can walk the same road.
pub(super) fn letter_of(keys: &Keystroke) -> Option<String> {
    let modifiers = keys.modifiers;
    // The AltGr key of a PC keyboard types a character (`@`, `{`, `ł`), and says Control and Alt to do it: that is text, and no chord of the window's.
    let altgr = super::field_keys::altgr_types(crate::keymap::windows::windows_keys(), keys);
    if !altgr && (modifiers.control || modifiers.platform || modifiers.alt || modifiers.function) {
        return None;
    }
    let text = match keys.key_char.as_deref() {
        Some(text) => text,
        None if keys.key == "space" => " ",
        None if !modifiers.shift && keys.key.chars().count() == 1 => keys.key.as_str(),
        None => return None,
    };
    let mut chars = text.chars();
    let (first, rest) = (chars.next()?, chars.next());
    let plain = first == ' ' || first.is_alphanumeric() || PLAIN_PUNCTUATION.contains(first);
    (rest.is_none() && plain).then(|| text.to_string())
}

/// Whether the keyboard's input source is one that composes (an input mode that is not a plain Roman layout: Kotoeri, Pinyin, Hangul): the first
/// key of a composition cannot be told from a letter at the key, and the words have no input handler to hold the mark, so the key is left to the
/// platform. The same question gpui's own key path asks (`is_ime_input_source_active`). Never asked in a test: the Text Input Sources calls
/// belong to the main thread, and a test runs on another.
#[cfg(all(target_os = "macos", not(test)))]
pub(super) fn ime_in_use() -> bool {
    use std::ffi::c_void;
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn TISCopyCurrentKeyboardInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(source: *const c_void, key: *const c_void) -> *const c_void;
        static kTISPropertyInputSourceType: *const c_void;
        static kTISTypeKeyboardInputMode: *const c_void;
        static kTISPropertyInputSourceIsASCIICapable: *const c_void;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFEqual(a: *const c_void, b: *const c_void) -> u8;
        fn CFBooleanGetValue(value: *const c_void) -> u8;
        fn CFRelease(value: *const c_void);
    }
    // SAFETY: the calls are the ones gpui makes for the same answer; the source is owned by this function (a Copy) and released once, and the
    // property values are borrowed from it and read before the release.
    unsafe {
        let source = TISCopyCurrentKeyboardInputSource();
        if source.is_null() {
            return false;
        }
        let kind = TISGetInputSourceProperty(source, kTISPropertyInputSourceType);
        let is_mode = !kind.is_null() && CFEqual(kind, kTISTypeKeyboardInputMode) != 0;
        let ascii = TISGetInputSourceProperty(source, kTISPropertyInputSourceIsASCIICapable);
        let is_ascii = !ascii.is_null() && CFBooleanGetValue(ascii) != 0;
        CFRelease(source);
        is_mode && !is_ascii
    }
}

#[cfg(not(all(target_os = "macos", not(test))))]
pub(super) fn ime_in_use() -> bool {
    false
}

impl ChatView {
    /// Whether the Thread has a field that a letter can go into now: the program is up (or is coming back, or is on its way and what is written
    /// waits for it, `held`), no sheet is over the Thread, the find is not open and the box that edits an earlier message is not (those take the
    /// keyboard for themselves).
    fn field_takes_letters(&self, cx: &App) -> bool {
        let usable = self.takes_words(cx);
        usable && self.omp_sheet.is_none() && self.picker_sheet.is_none() && !self.find.is_open() && self.editing.is_none()
    }

    /// The keyboard is on the words of message `ix`: on its stop, or on the text that a press on the words focused inside it (`TextView`), and on
    /// nothing else inside it (a field or a button of its own, a card that opens, has a handle that is not the text's).
    pub(super) fn keyboard_on_words(&self, window: &Window, cx: &App) -> Option<usize> {
        let name = crate::controls::stop_here(window)?;
        let ix = name.strip_prefix("msg-row-")?.parse::<usize>().ok()?;
        if !self.stop_handle(&name, cx).contains_focused(window, cx) {
            return None;
        }
        let stack = window.context_stack();
        let at = stack.iter().rposition(|context| context.get("stop").is_some())?;
        stack[at + 1..].iter().all(|context| context.contains("TextView")).then_some(ix)
    }

    /// A letter of the keyboard's, while it is on the words: true when it was taken (the caller stops the key). See the top of the file for what
    /// is left alone. A second letter that comes before the frame has been drawn finds the keyboard already in the field, whose input handler the
    /// platform has not been given yet (it is given by the draw), and is taken in the same way: none is lost and none is typed twice.
    pub(super) fn letter_on_words(&mut self, keys: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(text) = letter_of(keys) else {
            return false;
        };
        let ix = self.keyboard_on_words(window, cx);
        let before_the_draw = self.letters_by_hand && self.focus.is_focused(window);
        if (ix.is_none() && !before_the_draw) || !self.field_takes_letters(cx) {
            return false;
        }
        // Space on a row that folds and opens (a long message of his) opens it, as it did; it is the row's key, not a letter.
        if text == " " && ix.is_some_and(|ix| crate::probe::drawn_of(&format!("msg-fold-{ix}")).is_some()) {
            return false;
        }
        if ime_in_use() {
            return false;
        }
        self.let_go_of_selection(window, cx);
        window.focus(&self.focus, cx);
        self.type_text(&text, window, cx);
        self.letters_by_hand = true;
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Keystroke {
        let mut keys = crate::testkit::keys::parse(if text == " " { "space" } else { text }).expect("a key");
        keys.key_char = Some(text.to_string());
        keys
    }

    #[test]
    fn letters_digits_space_and_plain_marks_are_taken_with_shift_or_without() {
        for text in ["a", "Z", "ы", "Ж", "7", " ", "/", "@", "#", "?", "-"] {
            assert_eq!(letter_of(&key(text)).as_deref(), Some(text), "{text:?}");
        }
        let mut shifted = key("A");
        shifted.modifiers.shift = true;
        assert_eq!(letter_of(&shifted).as_deref(), Some("A"));
    }

    #[test]
    fn a_keystroke_that_names_one_character_and_carries_none_is_that_character_unless_it_is_shifted() {
        assert_eq!(letter_of(&Keystroke::parse("q").unwrap()).as_deref(), Some("q"));
        assert_eq!(letter_of(&Keystroke::parse("space").unwrap()).as_deref(), Some(" "));
        assert_eq!(letter_of(&Keystroke::parse("shift-q").unwrap()), None);
        assert_eq!(letter_of(&Keystroke::parse("cmd-q").unwrap()), None);
        assert_eq!(letter_of(&Keystroke::parse("enter").unwrap()), None);
    }

    #[test]
    fn a_key_with_command_control_option_or_fn_is_not_a_letter() {
        for which in 0..4 {
            let mut keys = key("c");
            match which {
                0 => keys.modifiers.platform = true,
                1 => keys.modifiers.control = true,
                2 => keys.modifiers.alt = true,
                _ => keys.modifiers.function = true,
            }
            assert_eq!(letter_of(&keys), None, "modifier {which}");
        }
    }

    #[test]
    fn keys_without_a_printable_character_are_not_letters() {
        for name in ["escape", "up", "down", "left", "right", "home", "end", "pageup", "pagedown", "backspace", "delete", "f5"] {
            assert_eq!(letter_of(&Keystroke::parse(name).expect("a key")), None, "{name}");
        }
        for text in ["\n", "\t", "\u{1b}", "\u{7f}"] {
            assert_eq!(letter_of(&key(text)), None, "{text:?}");
        }
    }

    #[test]
    fn a_mark_that_may_begin_a_composition_is_left_alone() {
        for text in ["´", "`", "^", "~", "¨", "'", "\"", "\u{301}", "ab", ""] {
            assert_eq!(letter_of(&key(text)), None, "{text:?}");
        }
    }
}
