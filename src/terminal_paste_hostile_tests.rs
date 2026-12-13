//! What a paste is typed as (`paste_bytes`), for text of every hard kind: Russian, Chinese, an emoji with joiners, a letter apart from its accent, controls, an escape, and a text of megabytes. Whatever the text, it is typed as it is but for its
//! line breaks (returns, as the key of Return makes them), and in brackets nothing in it can end them or interrupt what reads them.

use super::*;
use crate::testkit::hostile;

/// `text` with its line breaks as the returns that a paste types.
fn with_returns(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r")
}

#[test]
fn a_paste_of_any_text_is_typed_as_it_is_with_returns_for_its_line_breaks() {
    for (name, text) in hostile::texts() {
        assert_eq!(paste_bytes(TermMode::empty(), &text), with_returns(&text).into_bytes(), "{name}");
    }
}

#[test]
fn a_paste_in_brackets_holds_the_text_and_neither_an_escape_nor_an_interrupt() {
    for (name, text) in hostile::texts() {
        let sent = paste_bytes(TermMode::BRACKETED_PASTE, &text);
        let inside = sent
            .strip_prefix(b"\x1b[200~")
            .and_then(|rest| rest.strip_suffix(b"\x1b[201~"))
            .unwrap_or_else(|| panic!("{name}: not between the brackets: {sent:?}"));
        assert!(!inside.contains(&0x1b) && !inside.contains(&0x03), "{name}: the end of the brackets or an interrupt is in what was pasted");
        let kept: String = with_returns(&text).chars().filter(|ch| !matches!(ch, '\x1b' | '\x03')).collect();
        assert_eq!(inside, kept.as_bytes(), "{name}: nothing is lost but those two");
    }
}

#[test]
fn a_paste_of_megabytes_is_typed_whole_with_and_without_brackets() {
    let lines = 40_000;
    let text = "слово word 日本語 👨\u{200d}👩\u{200d}👧\u{200d}👦 \x1b[201~ \x03\r\n".repeat(lines);
    assert!(text.len() > 2 << 20, "{} bytes", text.len());
    // A line break of two bytes is one return.
    assert_eq!(paste_bytes(TermMode::empty(), &text).len(), text.len() - lines);
    // In brackets each line loses its escape and its interrupt as well, and the two marks of six bytes stand round all of it.
    assert_eq!(paste_bytes(TermMode::BRACKETED_PASTE, &text).len(), text.len() - 3 * lines + 12);
}
