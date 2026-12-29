//! What each card has typed to start its agent's own screen: the program alone when there is no session yet, the words that take the id of a session when
//! there is one, and nothing at all for a word that is no id. The words are written out here for all thirteen cards, so that a card that changes one is read
//! in this table (`workspace/switch_matrix_tests.rs` has the same words for the switch from a Thread, with the whole round trip).

use super::*;

const ID: &str = "7c1b9e0a-5d3f-4a62-8b14-2e6f90a3d517";

/// For each card: the line of a screen with no session to go back to, and the words that go back to one (the id is typed after them).
const LINES: [(Product, &str, &str); 13] = [
    (Product::Claude, "claude", "claude --resume"),
    (Product::Codex, "codex", "codex resume"),
    (Product::Omp, "omp", "omp --resume"),
    (Product::Pi, "pi", "pi --session"),
    (Product::Cursor, "cursor-agent", "cursor-agent --resume"),
    (Product::OpenCode, "opencode", "opencode --session"),
    (Product::Gemini, "gemini", "gemini --resume"),
    // dsh's screen is a profile of its own, which the line carries both ways.
    (Product::Dsh, "dsh --profile tui", "dsh --profile tui --resume"),
    (Product::Droid, "droid", "droid --resume"),
    (Product::Devin, "devin", "devin --resume"),
    (Product::Grok, "grok", "grok --resume"),
    (Product::Antigravity, "agy", "agy --conversation"),
    (Product::Hermes, "hermes", "hermes --resume"),
];

#[test]
fn every_card_starts_its_screen_with_its_program_and_goes_back_to_an_id_with_the_words_of_its_card() {
    let listed: Vec<Product> = LINES.iter().map(|(product, _, _)| *product).collect();
    let missing: Vec<&str> = Product::all().iter().filter(|product| !listed.contains(product)).map(|product| product.name()).collect();
    assert!(missing.is_empty(), "these agents have a card and no line written out here: {missing:?}");
    assert_eq!(LINES.len(), Product::all().len());
    for (product, start, back) in LINES {
        let name = product.name();
        assert_eq!(product.terminal(None).as_deref(), Some(start), "{name}: a screen with no session yet");
        // The shapes of the ids that agents write: a uuid, a name with an underscore, a short word, one that begins with a digit.
        for id in [ID, "ses_2f8a41c0", "session-1", "20261210", "A_b-C"] {
            let line = format!("{back} {id}");
            assert_eq!(product.resume(id).as_deref(), Some(line.as_str()), "{name}: the words that go back to {id}");
            assert_eq!(product.terminal(Some(id)).as_deref(), Some(line.as_str()), "{name}: the screen that a Thread is switched to, at {id}");
            // The screen is there (dsh's is a folder that a person makes, which is looked for on the disk).
            assert_eq!(product.resume_pane_with(id, false, |_| true), Some((line, id.to_string())), "{name}: a pane that goes back to {id} is told its session");
        }
    }
}

#[test]
fn a_word_that_is_no_id_is_never_typed_after_the_words_that_take_one() {
    for &product in Product::all() {
        let name = product.name();
        // An option of the agent, a command of the shell, a path, a blank, a line break and what is not a letter of an id: none of them is an id, and the line that
        // would carry it is none.
        for word in ["", "-p", "--dangerously-skip-permissions", "a b", "a;rm", "a&b", "$(date)", "`x`", "a\nb", "a/b", "..", "é", "a\"b"] {
            assert_eq!(product.resume(word), None, "{name}: {word:?}");
            assert_eq!(product.terminal(Some(word)), None, "{name}: {word:?}");
            assert_eq!(product.resume_pane(word, false, true), None, "{name}: {word:?}");
            assert_eq!(product.resume_pane(word, true, true), None, "{name}: {word:?} as a Thread");
        }
    }
}

#[test]
fn a_pane_on_another_computer_goes_back_to_the_screen_of_every_agent_but_dsh_and_dsh_goes_back_as_a_thread() {
    for (product, _, back) in LINES {
        let (typed, session) = product.resume_pane(ID, false, false).unwrap_or_else(|| panic!("{}: no line", product.name()));
        assert_eq!(session, ID, "{}", product.name());
        if product == Product::Dsh {
            // Its profile cannot be looked for from here, and a Thread is what is always safe to open there.
            assert!(typed.contains(" acp ") && typed.contains("--resume"), "{typed}");
            assert!(!typed.starts_with("dsh --profile tui"), "{typed}");
        } else {
            assert_eq!(typed, format!("{back} {ID}"), "{}", product.name());
        }
    }
}
