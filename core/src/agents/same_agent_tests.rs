//! The name that a card had before it was renamed is still the agent's, for what a person saved under it: `acp_agents`, the id of its row and the default agent (Grok became Grok Build, and Cursor Agent
//! counts for it where the two names are one program on this Mac).

use super::*;
use crate::vendors::cursor::kind::forced_twins;

#[test]
fn a_card_and_the_name_it_had_before_are_one_agent_and_no_other_name_is_made_one_by_it() {
    assert!(same_agent("Grok", "Grok Build") && same_agent("grok build", "GROK") && same_agent(" Grok Build ", "grok build"));
    assert!(same_agent("Claude Code", "claude code"), "the same name is the same in any case, as it always was");
    // An agent of the person's own that is called like the card is another agent, and so are a first word, an id and the other card.
    assert!(!same_agent("Grok Test", "Grok Build") && !same_agent("Grok", "Grok Test") && !same_agent("grok-build", "Grok Build"));
    assert!(!same_agent("Claude", "Claude Code") && !same_agent("Cursor Agent", "Grok Build"));
}

#[test]
fn a_lookup_by_the_name_of_the_list_takes_the_old_name_as_it_takes_the_new_one() {
    for name in ["Grok", "grok", " Grok "] {
        assert_eq!(chat_command_of(name), chat_command_of("Grok Build"), "{name}");
        assert_eq!(needs_over_acp(name), needs_over_acp("Grok Build"), "{name}");
    }
    assert_eq!(needs_over_acp("Grok Build"), Some("grok"));
    // Mended to the new fact: the line of a Thread has `--no-leader` between `agent` and `stdio`.
    assert!(chat_command_of("Grok Build").is_some_and(|command| command.contains("agent --no-leader stdio")), "{:?}", chat_command_of("Grok Build"));
    assert_eq!(chat_command_of("Grok Test"), None, "an agent of the person's own that is called like it is another one");
}

#[test]
fn what_was_saved_under_the_old_name_still_says_how_the_agent_opens() {
    let thread = Config::parse("acp_agents = [\"Grok\"]").unwrap();
    assert!(starts_as_chat(&thread, "Grok Build"), "saved as Grok, asked as Grok Build");
    assert!(!starts_as_chat(&Config::default(), "Grok Build"), "nothing saved: its own screen, as it was");
    let own_agent = Config::parse("acp_agents = [\"Grok Test\"]").unwrap();
    assert!(!starts_as_chat(&own_agent, "Grok Build"), "an agent of the person's own that is called like it is another one");
}

#[test]
fn where_cursor_agent_is_grok_build_the_choice_made_for_the_one_that_is_not_offered_is_the_choice_for_the_one_that_is() {
    let asked_cursor = Config::parse("acp_agents = [\"Cursor Agent\"]").unwrap();
    assert!(!starts_as_chat(&asked_cursor, "Grok Build"), "two files, two agents");
    {
        let _one = forced_twins(true);
        assert!(starts_as_chat(&asked_cursor, "Grok Build") && starts_as_chat(&asked_cursor, "Cursor Agent"));
        // What is said of the name itself wins over what is said of its twin, and no other agent has a twin.
        let said_both = Config::parse("acp_agents = [\"Cursor Agent\"]\nown_screen_agents = [\"Grok\"]").unwrap();
        assert!(!starts_as_chat(&said_both, "Grok Build"));
        assert!(!starts_as_chat(&asked_cursor, "Claude Code"));
    }
    assert!(!starts_as_chat(&asked_cursor, "Grok Build"), "the guard is dropped: two files again");
}

#[test]
fn the_renamed_card_keeps_the_id_that_a_person_saved_and_every_name_of_it_finds_it() {
    let entries = crate::catalogue::builtin();
    let grok = entries.iter().find(|entry| entry.name == "Grok Build").expect("the card is named Grok Build");
    assert_eq!(grok.id, "grok", "the order and the hidden agents of the + menu, and the agent used last in a folder, name it so");
    for named in ["Grok", "grok", "Grok Build", "grok build"] {
        assert!(crate::catalogue::is_default(grok, Some(named)), "{named} is the default agent");
    }
    assert!(!crate::catalogue::is_default(grok, Some("Cursor Agent")));
    // No other id moved: it is the slug of the name for each of the others.
    for entry in entries.iter().filter(|entry| entry.name != "Grok Build") {
        assert_eq!(entry.id, crate::catalogue::slug(&entry.name), "{}", entry.name);
    }
    for name in ["Grok Build", "Grok", "grok-build", "grok", "Grok Build (ACP)"] {
        assert_eq!(crate::vendors::by_name(name), Some(crate::vendors::VendorId::Grok), "{name}");
    }
}
