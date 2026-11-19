//! How a sentence of the window sends a person to the agent's own screen (`build133` t5): by the head's button where the head draws it, by the key of the
//! switch where the person hid the button (the calm set does), and by the palette's line where the key is gone as well. A sentence that names a button that
//! is not there is a fault, and omp's Plan mode and the words for a command of the screen (b2393: the row to pick, and the way) are the sentences of the
//! window's code that name it.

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
fn a_command_of_the_screen_says_what_to_type_and_which_row_to_pick_and_names_the_way_that_there_is() {
    assert_eq!(
        away_words_by("Codex", "review", true, ScreenWay::Button),
        "/review is a screen of Codex's terminal: type /review and pick Open in Terminal, or use Show Terminal."
    );
    assert_eq!(
        away_words_by("Codex", "review", true, ScreenWay::Key("\u{2303}\u{2318}T")),
        "/review is a screen of Codex's terminal: type /review and pick Open in Terminal, or use \u{2303}\u{2318}T."
    );
    assert_eq!(
        away_words_by("Codex", "review", true, ScreenWay::Palette),
        "/review is a screen of Codex's terminal: type /review and pick Open in Terminal, or use Switch Codex to Terminal, in the palette."
    );
    // omp's row is called what it opens (b298), and the sentence calls the row so.
    assert_eq!(
        away_words_by("omp", SAMPLE, true, ScreenWay::Button),
        format!("/{SAMPLE} is a screen of omp's terminal: type /{SAMPLE} and pick Open omp's Terminal, or use Show Terminal.")
    );
    // The way is the one that the Plan sentence of the same agent names, in each of the three.
    for (way, named) in [
        (ScreenWay::Button, "Show Terminal"),
        (ScreenWay::Key("\u{2303}\u{2318}T"), "\u{2303}\u{2318}T"),
        (ScreenWay::Palette, "Switch omp to Terminal, in the palette"),
    ] {
        assert!(away_words_by("omp", "plan", true, way).contains(named), "the Plan sentence names {named}");
        assert!(away_words_by("omp", SAMPLE, true, way).ends_with(&format!(", or use {named}.")), "so does the sentence of a command: {named}");
    }
}

#[test]
fn a_command_with_no_screen_to_go_to_says_so_whatever_the_way() {
    for way in [ScreenWay::Button, ScreenWay::Key("\u{2303}\u{2318}T"), ScreenWay::Palette] {
        assert_eq!(away_words_by("Codex", "review", false, way), "/review is not available in a Thread with Codex.");
        assert_eq!(away_words_by("", "review", false, way), "/review is not available in a Thread.");
        // dsh where its screen is not on this computer has none to name: its words stay as they were (b2393).
        assert_eq!(away_words_by("dsh", "settings", false, way), "/settings is not available in a Thread with dsh.");
    }
}

#[test]
fn no_sentence_names_the_button_where_it_is_not_there() {
    for way in [ScreenWay::Key("\u{2303}\u{2318}T"), ScreenWay::Palette] {
        for (who, name, terminal) in [("omp", "plan", true), ("omp", SAMPLE, true), ("Codex", "review", true), ("Codex", "review", false), ("", "review", false)] {
            let words = away_words_by(who, name, terminal, way);
            assert!(!words.contains("Show Terminal") && !words.contains("Show Thread"), "{words}");
        }
    }
}

/// The command of omp's own screen that the sentences above are about (b2590): a name that omp's card lists, so that a sentence is read for a command that is only in omp's screen. It was
/// `btw`, which became the window's own side question and which omp's card leaves out for that (`vendors::omp`), so a sentence about it said what nothing sends a person to. The guard below
/// is what stops the next of them from becoming the window's own the same way.
const SAMPLE: &str = "collab";

#[test]
fn the_sample_of_these_sentences_is_a_command_of_omps_screen_and_no_command_of_the_windows_own() {
    assert!(Product::Omp.spec().screen_only.contains(&SAMPLE), "/{SAMPLE} is not on omp's card");
    assert!(Builtin::named(SAMPLE).is_none(), "/{SAMPLE} is a command of the window's own: the window answers it first and omp's screen is never the way to it");
}
