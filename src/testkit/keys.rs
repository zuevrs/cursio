//! Tests only: a keystroke as the tests write it. The window runs on macOS only, so every test that reads or writes a keystroke speaks for a Mac
//! (`cmd-`, and `secondary-` is Command). Since gpui-kit 0.8 `Keystroke::parse` takes only words that are fixed in the program, and the words
//! of a table, a loop or a script line are not; `Keystroke::parse_with_os` takes any words, and says whose keyboard they are for.

use gpui_kit::{InvalidKeystrokeError, Keystroke, OperatingSystem};

/// The host that the tests speak for: the one that Cursio's window runs on.
pub const MAC: OperatingSystem = OperatingSystem::Mac;

/// The keystroke that `words` name (`cmd-shift-p`, `shift-a->A`), as `Keystroke::parse` read any words before the kit made it take fixed ones.
pub fn parse(words: &str) -> Result<Keystroke, InvalidKeystrokeError> {
    Keystroke::parse_with_os(words, MAC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_are_not_fixed_are_read_as_a_mac_reads_them() {
        let held = String::from("secondary-shift-p");
        let stroke = parse(&held).unwrap();
        assert!(stroke.modifiers.platform && stroke.modifiers.shift && !stroke.modifiers.control, "{stroke:?}");
        assert_eq!(stroke.unparse(MAC), "cmd-shift-p");
        assert_eq!(parse("shift-a->A").unwrap().key_char.as_deref(), Some("A"));
        // Two keys are no keystroke (a trailing dash is the key with no name, which the kit reads as it always did).
        assert!(parse("cmd-a-b").is_err());
    }
}
