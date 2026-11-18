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
    // Mended to the new fact (b2425): the sample was `/btw`, a word of the side card now, which has one line for every agent and names no way (`side_words_tests`); `/queue` is another
    // name of omp's screen.
    assert_eq!(
        away_words_by("omp", "queue", true, ScreenWay::Button),
        "/queue is a screen of omp's terminal: type /queue and pick Open omp's Terminal, or use Show Terminal."
    );
    // The way is the one that the Plan sentence of the same agent names, in each of the three.
    for (way, named) in [
        (ScreenWay::Button, "Show Terminal"),
        (ScreenWay::Key("\u{2303}\u{2318}T"), "\u{2303}\u{2318}T"),
        (ScreenWay::Palette, "Switch omp to Terminal, in the palette"),
    ] {
        assert!(away_words_by("omp", "plan", true, way).contains(named), "the Plan sentence names {named}");
        assert!(away_words_by("omp", "queue", true, way).ends_with(&format!(", or use {named}.")), "so does the sentence of a command: {named}");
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
        // `btw` is the line of the side card (b2425), which names no way at all, and `queue` is a command of omp's screen that names the way that there is.
        for (who, name, terminal) in
            [("omp", "plan", true), ("omp", "queue", true), ("omp", "btw", true), ("Codex", "review", true), ("Codex", "review", false), ("", "review", false)]
        {
            let words = away_words_by(who, name, terminal, way);
            assert!(!words.contains("Show Terminal") && !words.contains("Show Thread"), "{words}");
        }
    }
}
