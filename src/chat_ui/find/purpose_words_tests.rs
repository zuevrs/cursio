//! What a command is for (`Tool::purpose`: the agent's own words that the row of the command says in the place of the command line, `Ran Build the
//! pages`) is found by the Thread's find as the title of the call is. A person looks for the words that are on the screen, and these are.
use super::*;
use crate::chat::{Tool, ToolState};

fn message(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A command whose row says `purpose` where it has one: the command line is its title, and nothing it printed has the words of the purpose.
fn command(purpose: Option<&str>) -> Tool {
    Tool {
        id: "t".into(),
        title: "Run cargo build --release".into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: vec![Detail::Output("Finished release in 4.2s".into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: purpose.map(str::to_string),
    }
}

#[test]
fn the_words_a_command_is_for_are_looked_for_as_its_title_is_and_found_when_they_come_late() {
    let mut items = vec![message("go"), Item::Tool(command(None))];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "pages");
    assert!(find.matches.is_empty(), "the call has no words for what it is for yet: {:?}", find.matches);
    // The agent says what the call is for while it runs (`Event::Assigned`): the same search finds the row by those words, though nothing else of the row changed.
    items[1] = Item::Tool(command(Some("Build the pages")));
    find.refresh(&items);
    assert_eq!(find.matches, [1], "the row says `Ran Build the pages`, and the find reads what the row says");
    // A new question finds it as well, a question of two lines does (the words of the item are read in the order of its card: the row, then the command that the card
    // opens with), and the purpose is no hidden line: it is on the row at rest, so a match in it is not one that waits for the card to be opened.
    find.ask(&items, "build the");
    assert_eq!(find.matches, [1]);
    find.ask(&items, "Build the pages\nRun cargo build --release");
    assert_eq!(find.matches, [1], "the purpose and the command are lines of the same item");
    find.ask(&items, "pages");
    let Item::Tool(tool) = &items[1] else { unreachable!() };
    assert!(!find.is_deep(1, tool, 0), "the purpose is shown at rest");
}
