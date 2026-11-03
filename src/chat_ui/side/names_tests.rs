//! A side is called what its Thread is called (`fix176_thread_across_agents`, t6). The line that starts a side keeps the `--name` of the Thread's own
//! line, so its engine says the same name in its first words and every label that the window shows for the side (the card's head, its notes) is the
//! label of the Thread. Before this the side's line had no name, and an engine that has none says what its adapter says of itself, with a version:
//! `Ask on the side` said `Codex 0.121.0` where the Thread said `Codex`.

use super::line::{start_line, tokens};
use crate::vendors::{VendorId, VendorSpec};

/// The command that a Thread of this card is started with: the window gives it the card's name.
fn command_of(card: &VendorSpec) -> String {
    let agent = card.default_acp_command.unwrap_or(card.tui_binary);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {agent}", card.display_name)
}

/// The name that a line of `cursio acp` gives its agent, without the quotes round it.
fn name_of(line: &str) -> Option<String> {
    let words = tokens(line);
    let at = words.iter().position(|word| word == "--name")?;
    words.get(at + 1).map(|name| name.trim_matches('"').to_string())
}

#[test]
fn the_line_of_a_side_names_its_agent_as_the_line_of_the_thread_does_for_every_card() {
    let mut seen = 0;
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        let thread = command_of(card);
        let line = start_line(Some(&thread), "s1", &way, card).expect("a line");
        assert_eq!(name_of(&line).as_deref(), Some(card.display_name), "{}: the side is called by the card's name: {line}", card.key);
        assert_eq!(name_of(&line), name_of(&thread), "{}: and by the name of its Thread", card.key);
        seen += 1;
    }
    assert!(seen >= 3, "the cards that have a side were looked at ({seen})");
}

#[test]
fn a_name_with_spaces_or_quotes_in_it_is_carried_whole_and_a_name_with_no_value_makes_no_line() {
    let card = VendorId::Claude.spec();
    let way = card.side.unwrap();
    let spaced = "\"$CURSIO_BIN\" acp --name \"My own Claude\" -- claude-agent-acp";
    assert_eq!(name_of(&start_line(Some(spaced), "s1", &way, card).unwrap()).as_deref(), Some("My own Claude"));
    let none = "\"$CURSIO_BIN\" acp --name -- claude-agent-acp";
    assert_eq!(start_line(Some(none), "s1", &way, card), None, "a name with nothing after it is a line that is not made");
}
