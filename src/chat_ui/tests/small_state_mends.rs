//! Two small marks of state that outlived what they were about (b4846): the answer of the look at a program's version that came after the start it was for was over, and the
//! marks of hunks that were kept or put back in rows that a rewind cut.

use super::*;
use cards::SilentBad;
use chat_tools::HunkState::{Accepted, Rejected};

fn tool(id: &str) -> Item {
    Item::Tool(chat::Tool {
        id: id.into(),
        title: "Edit a.rs".into(),
        kind: "edit".into(),
        state: chat::ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn note() -> Item {
    Item::Note { text: "a note".into(), bad: false }
}

#[test]
fn the_answer_of_the_look_at_a_programs_version_is_taken_only_while_the_start_that_asked_waits_for_it() {
    // Asked, and answered while it waited: told.
    assert_eq!(SilentBad::Looking.answered(Some("words")), SilentBad::Told(Some("words")));
    assert_eq!(SilentBad::Looking.answered(None), SilentBad::Told(None));
    // The start that asked is over (`Unasked` again): its late answer is nobody's, and the next start asks for itself.
    assert_eq!(SilentBad::Unasked.answered(Some("words")), SilentBad::Unasked);
    // Told already: an answer that comes after another does not change it.
    assert_eq!(SilentBad::Told(None).answered(Some("words")), SilentBad::Told(None));
    assert_eq!(SilentBad::Told(Some("first")).answered(Some("second")), SilentBad::Told(Some("first")));
}

#[test]
fn a_rewind_takes_the_marks_of_the_rows_it_cuts_and_leaves_those_of_the_rows_that_stay() {
    // Rows: 0 a tool with an id, 1 a note, 2 a tool with no id (its mark is kept by its row), 3 a tool with an id, 4 a tool with no id.
    let items = vec![tool("t-0"), note(), tool(""), tool("t-3"), tool("")];
    let marked = || {
        let mut states: HashMap<(String, usize), chat_tools::HunkState> = HashMap::new();
        states.insert(("t-0".to_string(), 0), Accepted);
        states.insert(("t-0".to_string(), 1), Rejected);
        states.insert(("2".to_string(), 0), Rejected);
        states.insert(("t-3".to_string(), 1), Accepted);
        states.insert(("4".to_string(), 0), Accepted);
        states
    };
    let keys = |states: &HashMap<(String, usize), chat_tools::HunkState>| {
        let mut keys: Vec<(String, usize)> = states.keys().cloned().collect();
        keys.sort();
        keys
    };
    // Cut before row 3: the rows 0 to 2 stay, and the marks of the tools of rows 3 and 4 go.
    let mut states = marked();
    view_hunks::marks_before(&mut states, &items, 3);
    assert_eq!(keys(&states), [("2".to_string(), 0), ("t-0".to_string(), 0), ("t-0".to_string(), 1)]);
    assert_eq!(states[&("2".to_string(), 0)], Rejected, "a mark that stays is as it was");
    // Cut before row 4: a tool of no id stands in row 4 no more, and the tool that comes to stand there is not taken for it.
    let mut states = marked();
    view_hunks::marks_before(&mut states, &items, 4);
    assert!(!states.contains_key(&("4".to_string(), 0)));
    assert!(states.contains_key(&("t-3".to_string(), 1)), "the tool of row 3 is cut before row 4 and not before row 3");
    // Cut before row 0: nothing stays. A cut that is past the list leaves every mark of a tool that is in it.
    let mut states = marked();
    view_hunks::marks_before(&mut states, &items, 0);
    assert!(states.is_empty());
    let mut states = marked();
    view_hunks::marks_before(&mut states, &items, 40);
    assert_eq!(states.len(), 5);
}
