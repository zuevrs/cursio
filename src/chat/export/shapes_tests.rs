//! The fences of a Thread that is written as a document: a line of ticks that has ticks after it is a span of code and opens nothing, so no closing fence is put after words that were never in one.

use super::*;

#[test]
fn a_span_of_code_that_begins_a_line_is_no_fence_to_be_shut() {
    // Read as a fence it was shut by a line of its own, and every heading of the document after it was inside a block of code.
    assert_eq!(closed("```inline``` and more"), "```inline``` and more");
    assert_eq!(closed("see\n```const x = 1``` here\nthen"), "see\n```const x = 1``` here\nthen");
    // A fence that names its language, and one of tildes, which may have ticks in what it names, are still shut.
    assert_eq!(closed("```sh\nls"), "```sh\nls\n```");
    assert_eq!(closed("~~~a`b\ncode"), "~~~a`b\ncode\n~~~");
}

#[test]
fn a_thread_with_a_span_of_code_at_the_start_of_a_line_keeps_the_words_of_the_next_turn_out_of_a_block_of_code() {
    let items = vec![Item::Said("```fn main()``` is the start".into()), Item::User { text: "and then?".into(), queued: false, files: Vec::new() }];
    assert_eq!(thread_markdown("Codex", &items), "# Thread with Codex\n\n## Codex\n\n```fn main()``` is the start\n\n## You\n\nand then?\n");
}
