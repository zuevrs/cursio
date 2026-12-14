//! What a paste is typed as (`paste_bytes`), for text of every hard kind: Russian, Chinese, an emoji with joiners, a letter apart from its accent, controls, an escape, and a text of megabytes. Whatever the text, it is typed as it is but for its
//! line breaks (returns, as the key of Return makes them) and its control characters (left out, with brackets or without: a program takes them for keys), and in brackets nothing in it can end them.

use super::*;
use crate::testkit::hostile;

/// `text` with its line breaks as the returns that a paste types.
fn with_returns(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r")
}

/// `text` without the control characters that a paste does not type: the first thirty-two and the delete, but the tab and the line breaks.
fn without_controls(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_ascii_control() || matches!(ch, '\t' | '\n' | '\r')).collect()
}

// Mended to the new fact: a paste once typed its control characters as they were when no program had asked for brackets, and the pins below said so.
#[test]
fn a_paste_of_any_text_is_typed_as_it_is_with_returns_for_its_line_breaks_and_without_its_control_characters() {
    for (name, text) in hostile::texts() {
        assert_eq!(paste_bytes(TermMode::empty(), &text), with_returns(&without_controls(&text)).into_bytes(), "{name}");
    }
}

// Mended to the new fact: the brackets once kept out the escape and the interrupt alone, and now they keep out every control character, as an unbracketed paste does.
#[test]
fn a_paste_in_brackets_holds_the_text_and_no_control_character() {
    for (name, text) in hostile::texts() {
        let sent = paste_bytes(TermMode::BRACKETED_PASTE, &text);
        let inside = sent
            .strip_prefix(b"\x1b[200~")
            .and_then(|rest| rest.strip_suffix(b"\x1b[201~"))
            .unwrap_or_else(|| panic!("{name}: not between the brackets: {sent:?}"));
        assert!(!inside.contains(&0x1b) && !inside.contains(&0x03), "{name}: the end of the brackets or an interrupt is in what was pasted");
        assert!(inside.iter().all(|byte| !byte.is_ascii_control() || matches!(byte, b'\t' | b'\r')), "{name}: a control character is in what was pasted");
        let kept = with_returns(&without_controls(&text));
        assert_eq!(inside, kept.as_bytes(), "{name}: nothing is lost but the control characters");
    }
}

#[test]
fn a_paste_of_megabytes_is_typed_whole_with_and_without_brackets() {
    let lines = 40_000;
    let text = "слово word 日本語 👨\u{200d}👩\u{200d}👧\u{200d}👦 \x1b[201~ \x03\r\n".repeat(lines);
    assert!(text.len() > 2 << 20, "{} bytes", text.len());
    // Each line loses its escape and its interrupt, and a line break of two bytes is one return (mended to the new fact: the escape and the interrupt were typed when the program had not asked for brackets).
    assert_eq!(paste_bytes(TermMode::empty(), &text).len(), text.len() - 3 * lines);
    // In brackets it is the same, and the two marks of six bytes stand round all of it.
    assert_eq!(paste_bytes(TermMode::BRACKETED_PASTE, &text).len(), text.len() - 3 * lines + 12);
}
