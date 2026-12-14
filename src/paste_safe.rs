//! What a paste is made of when it is typed into a program: ONE rule (`hidden`) says which characters of a paste a person cannot see for what they are, and `make_safe` leaves out the ones that
//! a terminal takes for keys (`^C` interrupts, `^D` ends the input, `^Z` stops the program, ESC begins a key or ends the brackets of a paste), with brackets or without. The card of a paste
//! that waits writes the same characters, and the marks that turn the direction of the text (U+202E makes what follows run backwards, so that a line reads other than it is), by their code
//! (`view.rs`, which asks `hidden` too). The marks are typed as they are: a text in Hebrew or Arabic holds them for good reason, and a terminal does not turn a line round.

use std::borrow::Cow;

/// What a hidden character is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hidden {
    /// A control character that a terminal takes for a key: every one of the first thirty-two and the delete, but the tab and the two line breaks.
    Control,
    /// A mark that turns the direction of the text, or says it (the marks of the left and the right, the embeddings, overrides and isolates).
    Direction,
}

/// What `ch` is, where a person cannot see it for what it is in a paste, and none for every other character.
pub(crate) fn hidden(ch: char) -> Option<Hidden> {
    match ch {
        '\t' | '\n' | '\r' => None,
        _ if ch.is_ascii_control() => Some(Hidden::Control),
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => Some(Hidden::Direction),
        _ => None,
    }
}

/// The text of a paste as it is typed into a program: the control characters are left out and all the rest, direction marks too, is as it was. A text that has none is returned as it is,
/// with no copy of it.
pub(crate) fn make_safe(text: &str) -> Cow<'_, str> {
    let is_control = |ch: char| hidden(ch) == Some(Hidden::Control);
    if !text.chars().any(is_control) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.chars().filter(|&ch| !is_control(ch)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> String {
        make_safe(text).into_owned()
    }

    #[test]
    fn what_is_typed_has_no_control_character_but_the_tab_and_the_line_breaks() {
        // The keys of a terminal: interrupt, end of input, stop, quit, escape, backspace, bell, the null byte and the delete.
        assert_eq!(typed("a\x03b\x04c\x1ad\x1ce\x1bf\x08g\x07h\0i\x7fj"), "abcdefghij");
        // The tab and both line breaks are text.
        assert_eq!(typed("a\tb\nc\r\nd\re"), "a\tb\nc\r\nd\re");
        // A key that arrives as a whole sequence is left without its first byte, and what follows it is words.
        assert_eq!(typed("\x1b[31mred\x1b[0m"), "[31mred[0m");
        assert_eq!(typed(""), "");
    }

    #[test]
    fn what_is_typed_is_every_other_text_as_it_was() {
        for text in ["", " ", "The quick brown fox", "Привет, мир", "Ё ё", "日本語", "👨\u{200d}👩\u{200d}👧", "e\u{301}", "1.5 ./ [];',.", "a\u{85}b\u{2028}c\u{2029}d", "\u{feff}\u{200b}x"] {
            assert_eq!(typed(text), text, "{text:?}");
            assert!(matches!(make_safe(text), Cow::Borrowed(_)), "{text:?} is not copied");
        }
        // The marks of a text that runs from the right are typed: a person who writes Hebrew puts them there.
        let marked = "abc\u{202e}def\u{202c}ghi\u{200f}\u{200e}jkl\u{2067}mno\u{2069}";
        assert_eq!(typed(marked), marked);
    }

    #[test]
    fn a_character_is_hidden_as_a_control_or_a_direction_and_the_rest_are_not() {
        for ch in ['\0', '\x03', '\x04', '\x07', '\x08', '\x0b', '\x0c', '\x1a', '\x1b', '\x1f', '\x7f'] {
            assert_eq!(hidden(ch), Some(Hidden::Control), "{ch:?}");
        }
        for ch in ['\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'] {
            assert_eq!(hidden(ch), Some(Hidden::Direction), "{ch:?}");
        }
        for ch in ['\t', '\n', '\r', ' ', 'a', 'Z', '0', '/', 'ё', 'Я', 'ש', 'م', '日', '\u{85}', '\u{a0}', '\u{200b}', '\u{200d}', '\u{2028}', '\u{2029}', '\u{203d}', '\u{2065}', '\u{206a}', '\u{feff}'] {
            assert_eq!(hidden(ch), None, "{ch:?}");
        }
    }
}
