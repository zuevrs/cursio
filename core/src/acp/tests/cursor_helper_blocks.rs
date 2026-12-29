//! The two blocks that the unified Cursor Agent writes after a helper's answer for its model, `<subagent_meta>` (the helper's id and numbers) and `<subagent_result>` (how to go on with it), are left out of the
//! card of the call, and only where the program wrote them: at the end of the text. A block that stands in the middle of the helper's own words is part of them, as is a second block of the same kind that the
//! helper quoted just before the program's own.
//!
//! The shape of the end is what the recorded runs show (`cursor_unified_background_helper`): the answer, a blank line, the meta block, a blank line, the result block.

use super::*;
use crate::vendors::VendorAcpQuirks;

/// What the card of the call shows of the text of a helper's answer: the text with the program's own blocks taken out, or `None` where the card leaves the frame as it was.
fn shown(text: &str) -> Option<String> {
    let frame = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t", "content": [{"type": "content", "content": {"type": "text", "text": text}}]});
    crate::vendors::cursor::QUIRKS.result_without_marks(&frame).map(|cleaned| cleaned["content"][0]["content"]["text"].as_str().expect("text").to_string())
}

const META: &str = "<subagent_meta>id=h1, tool_calls=0, turns=1, duration_ms=2660</subagent_meta>";
const RESULT: &str = "<subagent_result>\nsubagent_id: h1\nTo continue this subagent's conversation, use resume_from=\"h1\".\n</subagent_result>";

#[test]
fn the_blocks_that_end_the_text_go_in_the_order_the_program_writes_them_and_in_the_other() {
    assert_eq!(shown(&format!("42\n\n{META}\n\n{RESULT}")).as_deref(), Some("42"));
    assert_eq!(shown(&format!("42\n\n{RESULT}\n\n{META}")).as_deref(), Some("42"));
    assert_eq!(shown(&format!("42\n\n{META}")).as_deref(), Some("42"));
    assert_eq!(shown(&format!("42\n\n{RESULT}\n")).as_deref(), Some("42"));
}

/// A block in the middle of the words is the helper's own (a helper that was asked what the program writes after it quotes it), and so is every block that is followed by words.
#[test]
fn a_block_in_the_middle_of_the_words_is_kept_and_only_the_blocks_at_the_end_go() {
    let middle = "The program ends an answer like this:\n<subagent_result>\nsubagent_id: x\n</subagent_result>\nand like this:\n<subagent_meta>id=x</subagent_meta>\nThat is all it writes.";
    assert_eq!(shown(middle), None, "nothing of the text is the program's: {:?}", shown(middle));
    let with_the_programs_own = format!("{middle}\n\n{META}\n\n{RESULT}");
    assert_eq!(shown(&with_the_programs_own).as_deref(), Some(middle), "the blocks of the program go, the words of the helper stay whole");
}

/// The program writes one block of each kind. A second block of a kind that stands just before them is the end of the helper's own words.
#[test]
fn a_block_that_the_helper_quoted_at_the_end_of_its_words_stays_when_the_program_has_written_its_own() {
    let quoted = "Reply with the marker:\n<subagent_meta>mine</subagent_meta>";
    assert_eq!(shown(&format!("{quoted}\n\n{META}\n\n{RESULT}")).as_deref(), Some(quoted));
    assert_eq!(shown(quoted).as_deref(), Some("Reply with the marker:"), "with none of the program's own, the one that ends the text is taken for it");
}

/// A block is a block of its own lines: the open tag at the start of a line, and no closing tag inside it.
#[test]
fn what_only_looks_like_the_end_of_a_block_is_the_words_of_the_helper() {
    for text in [
        "Write it as <subagent_meta>id</subagent_meta>",
        "The tag </subagent_meta> closes the block that <subagent_meta> opens, and ends it </subagent_meta>",
        "first\n<subagent_result>\nnot closed",
        "<subagent_meta>a</subagent_meta> and then </subagent_meta>",
    ] {
        assert_eq!(shown(text), None, "{text:?}");
    }
}
