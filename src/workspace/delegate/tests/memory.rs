//! What the card of a handed-over task says of memory (`chat_ui/delegate.rs`, `assistant_grants/packet.rs`): none goes along, and the first message that the other agent is given has none, though what was written
//! down for the Project holds a rule and a note that a switch of agent would carry. The keeper is a stand-in that the test holds, on the field that a switch asks, and the agent that does the work is the stand-in
//! of these tests, which writes down what it was asked.

use super::*;
use crate::chat_ui::ChatView;
use crate::handoff::recall::{Ask, Keeper, Kind, Reach, Record, Unread};
use std::sync::Arc;

/// What was written down for the Project, whatever it is asked.
struct Written(Vec<Record>);

impl Keeper for Written {
    fn read(&self, _: &Ask) -> Result<Vec<Record>, Unread> {
        Ok(self.0.clone())
    }
}

fn written(id: &str, kind: Kind, text: &str) -> Record {
    Record { id: id.into(), revision: 1, kind, text: text.into(), reach: Reach::default(), origin: None }
}

#[gpui_kit::test]
fn the_card_says_that_no_memory_goes_along_and_the_first_message_of_the_agent_has_none(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-memory");
    open_mira(cx, &world);
    let kept = Written(vec![written("rule-parser", Kind::Constraint, "Never reformat the parser DELM-RULE."), written("note-parser", Kind::Memory, "The parser is written by hand DELM-NOTE.")]);
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.assistants.keeper = Arc::new(kept)));
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);

    // The words under the head of the card say it, where the person decides.
    let chat = chat_of(cx, &world, MINE);
    let said = cx.update(|cx| chat.read(cx).delegate_said(cx)).expect("the card stands over the field");
    assert!(said.contains(&ChatView::delegate_memory_sentence()), "the card says that no memory goes along: {said:?}");
    let offer = card(cx, &world).expect("the card stands");
    let on_the_card: Vec<&String> = said.iter().chain(&offer.statement).chain(offer.pieces.iter().flat_map(|piece| &piece.lines)).collect();
    assert!(on_the_card.iter().all(|line| !line.contains("DELM-")), "nothing that was written down for the Project is on the card: {on_the_card:?}");

    // The list of what goes along has its row for it too, where the person asks what the agent will get.
    assert!(!drawn(cx, &world).iter().any(|one| one == "chat-delegate-part-memory"), "the parts are shown only where they are asked for");
    click(cx, world.handle, "chat-delegate", "chat-delegate-details");
    let seen = drawn(cx, &world);
    assert!(seen.iter().any(|one| one == "chat-delegate-part-memory"), "the row for memory is drawn with the parts: {seen:?}");

    // What the agent is given is the packet that the card was made from: the task, the passage and the file, and none of what was written down.
    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start");
    let first = &begun[0].first_message;
    assert!(first.contains("Run the parser on the odd inputs") && first.contains("unexpected token at line 4") && first.contains("src/parser.rs"), "the task goes along: {first}");
    for memory in ["DELM-RULE", "DELM-NOTE", "Rules that must be kept", "Decisions that were written down", "## Decisions"] {
        assert!(!first.contains(memory), "no memory goes along, as the card said: {first}");
    }
}
