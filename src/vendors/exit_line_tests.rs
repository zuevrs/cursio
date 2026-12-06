//! The line that ends each agent's own screen (`VendorSpec::exit_line`): one row for each card with the word that the agent's documented list of commands gives, and what a line may never be.
//! The window types it at an idle agent's prompt to let the agent sleep (`workspace::asleep_watch`), so a wrong word is a message to the model and a billed turn: a card with no documented
//! exit has none, and such an agent is never let go of.

use super::*;

/// One row for each agent: the line its card types, or none. A fact about a new agent is a row here and a line in its card; a row that no longer matches its card is a decision to look at.
const TABLE: [(VendorId, Option<&str>); 13] = [
    (VendorId::Claude, Some("/exit")),
    (VendorId::Codex, Some("/quit")),
    (VendorId::Omp, Some("/exit")),
    // The one word its screen lists for leaving is `/quit`, and a real pi 1.7.0 did not end on it.
    (VendorId::Pi, None),
    (VendorId::Cursor, Some("/quit")),
    (VendorId::OpenCode, Some("/exit")),
    (VendorId::Gemini, Some("/quit")),
    (VendorId::Grok, Some("/quit")),
    // Nothing of what was read of its screen ends it.
    (VendorId::Dsh, None),
    (VendorId::Droid, Some("/quit")),
    (VendorId::Hermes, Some("/quit")),
    (VendorId::Antigravity, Some("/exit")),
    (VendorId::Devin, Some("/exit")),
];

#[test]
fn each_agents_card_says_its_exit_line_and_the_table_names_every_agent_once() {
    for (id, wanted) in TABLE {
        assert_eq!(id.spec().exit_line, wanted, "{}: the card and this table must say the same", id.spec().display_name);
    }
    for id in VendorId::ALL {
        assert_eq!(TABLE.iter().filter(|(row, _)| *row == id).count(), 1, "{id:?} has one row");
    }
}

#[test]
fn a_line_is_one_command_of_the_agents_own_list_and_never_a_key_a_prompt_or_a_flag() {
    for id in VendorId::ALL {
        let card = id.spec();
        let Some(line) = card.exit_line else { continue };
        let word = line.strip_prefix('/').unwrap_or_else(|| panic!("{}: {line:?} is a command of the screen, with its slash", card.display_name));
        assert!(!word.is_empty() && word.len() <= 12, "{}: {line:?}", card.display_name);
        assert!(word.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{}: {line:?} is one word and no key, no flag, no sentence", card.display_name);
        assert!(!line.contains(char::is_whitespace) && !line.chars().any(char::is_control), "{}: {line:?} has no space and no control character", card.display_name);
        assert!(card.screen_only.contains(&word), "{}: {line:?} is a word of the agent's own list of commands (`screen_only`)", card.display_name);
        // The words that end a session AND take something with them are not an exit.
        for harmful in ["delete", "clear", "reset", "new", "logout", "uninstall"] {
            assert!(!word.contains(harmful), "{}: {line:?}", card.display_name);
        }
    }
}

#[test]
fn an_agent_with_no_documented_exit_has_none_and_is_never_let_go_of() {
    let none: Vec<VendorId> = VendorId::ALL.into_iter().filter(|id| id.spec().exit_line.is_none()).collect();
    assert_eq!(none, [VendorId::Pi, VendorId::Dsh]);
    // dsh's list of commands has no word that leaves; pi's has `quit`, which was tried and did not end it, so it is not offered as a guess.
    assert!(!VendorId::Dsh.spec().screen_only.iter().any(|word| matches!(*word, "exit" | "quit")));
    assert!(VendorId::Pi.spec().screen_only.contains(&"quit"));
}

#[test]
fn an_agent_that_has_an_exit_line_has_the_line_that_brings_it_back() {
    // What a sleep records first is the line that a restart types (`Product::resume_with_args`): an agent with an exit and no way back would be ended and left in a shell.
    for id in VendorId::ALL {
        if id.spec().exit_line.is_none() {
            continue;
        }
        let product = crate::sessions::Product::named(id.spec().display_name).unwrap_or_else(|| panic!("{} is a product", id.spec().display_name));
        let words: [&str; 0] = [];
        assert!(product.resume_with_args("0e9b53a1-7c2d-4f3a-9a0e-1d2c3b4a5f60", &words).is_some(), "{}", id.spec().display_name);
    }
}
