//! The two facts of a card about its tools (build88 h3 and h4): how the agent is given Cursio's tools (`tools_door`), and whether it has a
//! question tool of its own (`lacks_question_tool`). Every card but dsh's says what it always did: a program, and a question tool of its own.
//! A new fact about one agent goes into its card; a card that changes one of these says so here, over the line, and moves only itself.

use super::*;

#[test]
fn only_dsh_takes_its_tools_at_an_address_and_only_dsh_lacks_a_question_tool() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let dsh = vendor == VendorId::Dsh;
        assert_eq!(card.tools_door, if dsh { ToolsDoor::Http } else { ToolsDoor::Stdio }, "{}: how it is given its tools", card.key);
        assert_eq!(card.lacks_question_tool, dsh, "{}: whether Cursio gives it a tool to ask the person", card.key);
    }
}

#[test]
fn the_card_that_lacks_a_question_tool_takes_its_tools_at_an_address() {
    // The question tool is listed by the Thread's own door, the one way in that leads back to the Thread: a card that lacks the tool and takes
    // a program has no way to be given it, so such a card is a mistake of the table, not a choice.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        assert!(!card.lacks_question_tool || card.tools_door == ToolsDoor::Http, "{}", card.key);
    }
}
