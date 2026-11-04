//! How a sentence of the window sends a person to the agent's own screen (`build133` t5): by the head's button where the head draws it, by the key of the
//! switch where the person hid the button (the calm set does), and by the palette's line where the key is gone as well. A sentence that names a button that
//! is not there is a fault, and omp's Plan mode is the one sentence of the window's code that names it.

use super::*;

#[test]
fn the_way_follows_the_button_and_then_the_key() {
    assert_eq!(ScreenWay::when(false, "\u{2303}\u{2318}T"), ScreenWay::Button, "the head draws the button: the sentence names it, whatever the key is");
    assert_eq!(ScreenWay::when(false, ""), ScreenWay::Button, "and also where there is no key");
    assert_eq!(ScreenWay::when(true, "\u{2303}\u{2318}T"), ScreenWay::Key("\u{2303}\u{2318}T"), "the button is hidden: the key that does the same");
    assert_eq!(ScreenWay::when(true, ""), ScreenWay::Palette, "the button is hidden and the key is gone: the palette's line");
}

#[test]
fn the_plan_sentence_of_omp_names_the_way_that_there_is() {
    assert_eq!(away_words_by("omp", "plan", true, ScreenWay::Button), "omp's Plan mode is in its own screen: Show Terminal opens it.");
    assert_eq!(away_words_by("omp", "plan", true, ScreenWay::Key("\u{2303}\u{2318}T")), "omp's Plan mode is in its own screen: \u{2303}\u{2318}T opens it.");
    assert_eq!(
        away_words_by("omp", "plan", true, ScreenWay::Palette),
        "omp's Plan mode is in its own screen: Switch omp to Terminal, in the palette, opens it.",
        "the palette's line is called `Switch omp to Terminal`"
    );
    assert_eq!(away_words("omp", "plan", true), away_words_by("omp", "plan", true, ScreenWay::Button), "the old name says what it always said");
}

#[test]
fn the_other_sentences_name_no_button_and_are_the_same_whatever_the_way() {
    for way in [ScreenWay::Button, ScreenWay::Key("\u{2303}\u{2318}T"), ScreenWay::Palette] {
        assert_eq!(away_words_by("Codex", "review", true, way), "/review is a screen of Codex's terminal. Choose it from the / menu to open it.");
        assert_eq!(away_words_by("Codex", "review", false, way), "/review is not available in a Thread with Codex.");
        assert_eq!(away_words_by("", "review", false, way), "/review is not available in a Thread.");
    }
}

#[test]
fn no_sentence_names_the_button_where_it_is_not_there() {
    for way in [ScreenWay::Key("\u{2303}\u{2318}T"), ScreenWay::Palette] {
        for (who, name, terminal) in [("omp", "plan", true), ("Codex", "review", true), ("Codex", "review", false), ("", "review", false)] {
            let words = away_words_by(who, name, terminal, way);
            assert!(!words.contains("Show Terminal") && !words.contains("Show Thread"), "{words}");
        }
    }
}
