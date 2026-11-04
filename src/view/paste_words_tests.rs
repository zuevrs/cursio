//! The words of the card that asks before a paste that would run (`build134_rex_small_words`, row 9 of Rex's 40 small things): the card says in one
//! sentence what is wrong, and the button that goes on says that it goes on despite it. The sentence is pinned against the rule that shows the
//! card, since a line that says "bracketed paste is off" where it is on, or "each line" for one line, would be false.

use super::*;

#[test]
fn the_card_names_the_danger_in_one_sentence_and_the_button_goes_on_despite_it() {
    assert!(PASTE_DANGER.starts_with("Bracketed paste is off") && PASTE_DANGER.contains("each line will run"), "{PASTE_DANGER}");
    assert_eq!(PASTE_DANGER.matches('.').count(), 1, "one sentence: {PASTE_DANGER}");
    assert!(!PASTE_DANGER.contains('!') && !PASTE_ANYWAY.contains('!'));
    assert_eq!(PASTE_ANYWAY, "Paste anyway");
    // The sentence is true whenever the card is shown: it asks only with bracketed paste off, the switch on and two lines or more.
    assert_eq!(needs_paste_confirm("echo one\necho two\n", false, true), Some(2));
    assert_eq!(needs_paste_confirm("echo one\necho two\n", true, true), None, "with bracketed paste on the sentence would be false");
    assert_eq!(needs_paste_confirm("echo one\n", false, true), None, "one line has no `each line` to run before a look");
    assert_eq!(needs_paste_confirm("echo one\necho two\n", false, false), None, "and the person's switch off asks nothing");
    // Nothing, 5,000 characters, emoji and a trailing space on one line never make the card: it is for lines.
    let huge = "x".repeat(5_000);
    for text in ["", " ", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ", huge.as_str()] {
        assert_eq!(needs_paste_confirm(text, false, true), None, "{:?}", text.chars().take(8).collect::<String>());
    }
}
