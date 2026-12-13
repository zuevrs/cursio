//! A picture that a call of omp printed (a page that it read, a chart that a cell drew) is in what the call says when the Thread goes back to the session and omp's own messages tell the call
//! again, as it is where the call ran (`tool_content`). The messages are made by the test from the shape of omp's own: a result whose content is a list of blocks, `text` and `image`.

use super::*;
use crate::acp::omp_rpc::{message_updates, tool_content};

#[test]
fn a_picture_that_a_call_printed_is_there_when_the_call_is_told_again_from_the_session() {
    let blocks = json!([{"type": "text", "text": "drawn"}, {"type": "image", "data": "aGk=", "mimeType": "image/png"}]);
    let told = message_updates(&json!({"role": "toolResult", "toolCallId": "t1", "toolName": "eval", "isError": false, "content": blocks}));
    assert_eq!(
        told[0]["content"],
        json!([
            {"type": "content", "content": {"type": "text", "text": "drawn"}},
            {"type": "content", "content": {"type": "image", "data": "aGk=", "mimeType": "image/png"}},
        ])
    );
    // The same blocks where the call ran: one telling, two places.
    assert_eq!(told[0]["content"], json!(tool_content(&json!({"content": blocks}))));
}

#[test]
fn a_picture_with_no_data_and_a_block_of_another_kind_add_nothing() {
    let blocks = json!([{"type": "text", "text": "kept"}, {"type": "image", "mimeType": "image/png"}, {"type": "audio", "data": "aGk="}]);
    let told = message_updates(&json!({"role": "toolResult", "toolCallId": "t1", "toolName": "read", "isError": false, "content": blocks}));
    assert_eq!(told[0]["content"], json!([{"type": "content", "content": {"type": "text", "text": "kept"}}]));
}
