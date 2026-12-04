//! An agent that starts only the tools of its own list (its card says `ToolsDoor::File`: Devin, which takes the tool servers of a new session with no error and starts none of them) is not told
//! on the Tools page that a Thread gives it Cursio's tools. The line under its row says that they reach it through its own list, and that `Give` is the step that puts them there. What is read is the
//! text of the note for each card, never its look.

use super::tools_page::{rows_of, tools_note};
use super::*;
use crate::vendors::{ToolsDoor, VendorId};
use mcp_setup::Standing;

#[test]
fn the_card_that_takes_only_its_own_list_has_a_note_on_its_row_and_no_other_card_has_that_note() {
    let rows = rows_of(mcp_setup::every_card(), |_| true, |_| Standing::Absent);
    let devin = rows.iter().find(|row| row.agent.id() == VendorId::Devin).expect("a row for Devin").agent;
    let note = tools_note(devin, true).expect("the row of Devin says how Cursio's tools reach it");
    assert!(note.contains("own list") && note.contains("Give"), "{note}");
    assert_eq!(tools_note(devin, false), None, "an agent that is not on this Mac has no note");
    for row in &rows {
        let said = tools_note(row.agent, true) == Some(note);
        assert_eq!(said, row.agent.spec().tools_door == ToolsDoor::File, "{:?}: the line is for the cards of the third door and for no other", row.agent.id());
    }
}
