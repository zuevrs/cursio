//! The card of a search says the places that the row of the search says (b4024). `rich::search_places::places_of` reads what a search of meanings prints (`src/a.rs:12-30`, `src/a.rs:12 words`,
//! the head of a block of code); the card that opens over a shut row listed what `chat_tools::hits` reads and nothing else, so a place the row had was a line of words, or a path with its numbers
//! in its name, in the card.

use super::*;

fn search(lines: &[&str]) -> Tool {
    Tool {
        id: "c1".into(),
        title: "semantic: layout".into(),
        kind: "search".into(),
        state: ToolState::Done,
        details: lines.iter().map(|line| Detail::Output((*line).to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

#[test]
fn the_card_of_a_search_lists_the_places_that_the_reader_of_places_gives_and_a_search_with_no_place_keeps_its_words() {
    let lines = ["src/chat_ui/rich.rs:1291-1334", "src/chat.rs:2751 the ask that was answered is told again", "```12:30:src/lib.rs", "fn main() {}", "```", "the words of a line that has no place"];
    let tool = search(&lines);
    let (printed, _) = tools::printed(rows::lines_of(&tool.details));
    let (places, _) = rich::search_places::places_of(&printed);
    assert_eq!(places.len(), 3, "the reader of places finds the three: {places:?}");
    let Some(Said::Found { rows, more }) = said(&tool, ToolState::Done) else { panic!("the card lists places: {:?}", said(&tool, ToolState::Done)) };
    assert_eq!(more, 0);
    assert_eq!(
        rows.iter().map(Row::label).collect::<Vec<_>>(),
        places.iter().map(|hit| file_row(hit).label()).collect::<Vec<_>>(),
        "the card shows the places that the function gives, each as a file and its first line"
    );

    // What has no place in it is still said in the card's words, the first three lines.
    let words = search(&["the list is measured by its rows", "a row is made once", "the scroller keeps the end", "a fourth line"]);
    assert_eq!(
        said(&words, ToolState::Done),
        Some(Said::Nothing(vec!["the list is measured by its rows".to_string(), "a row is made once".to_string(), "the scroller keeps the end".to_string()]))
    );
}
