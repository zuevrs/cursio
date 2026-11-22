//! What the guide says of the side card is what the card does: the button that it names is the one under a finished answer, by the words that the button wears; the chip that brings the card
//! back is named as the Thread draws it; and Escape is said to put the card out of sight while an answer is on its way. The paragraph is read as it stands, so that the words and the card are
//! looked at together whenever the test runs.

use crate::chat_msgs::Action;

/// The paragraphs of the guide that are about the side: from the line that opens with `*Ask on the side*` to the next heading.
fn about_the_side() -> String {
    let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/GUIDE.md")).unwrap().replace("\r\n", "\n");
    let from = guide.find("*Ask on the side*").expect("the guide says what Ask on the side is");
    let rest = &guide[from..];
    let to = rest.find("\n#").unwrap_or(rest.len());
    rest[..to].to_string()
}

#[test]
fn the_guide_names_the_button_beside_copy_the_chip_that_brings_the_card_back_and_what_escape_does_with_an_answer_on_its_way() {
    let said = about_the_side();
    let button = Action::AddToThread.label();
    assert!(said.contains(&format!("*{button}*")), "the guide does not name the button `{button}`, which stands under a finished answer of the side");
    assert!(said.contains("beside Copy"), "the guide does not say where the button stands: right after Copy");
    assert!(said.contains("*Side answer*"), "the guide does not name the chip over the Thread's field that brings back a card that was put out of sight");
    assert!(said.contains("Escape") && said.contains("out of sight"), "the guide does not say that Escape puts the card out of sight while an answer is on its way");
    assert!(
        !said.contains("Neither the question nor the answer is added to the Thread."),
        "the guide says that nothing of the side is added to the Thread, where the button quotes an answer into its field"
    );
}
