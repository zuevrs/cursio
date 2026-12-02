//! The block of code in an answer that is being said never gets shorter (b4776). The closing fence is typed one mark at a time: while it has fewer marks than the fence that opened the block it is
//! no fence yet, and as the last line of the answer it was a line of code, so the block grew by a line of backticks for two cuts and lost it at the third. It is held back as the beginning of a
//! table or of a call is (`blocks_held`), and an answer that is done keeps every character it has.

use super::*;
use crate::chat_ui::mend_stream::mend;

/// What the view is given of an answer that is being said, as `ensure_said` makes it: the text mended where it stops inside a mark, cut into blocks with the end of it held back.
fn drawn(shown: &str) -> Vec<Block> {
    let mended = mend(shown);
    blocks_held(mended.as_deref().unwrap_or(shown), true)
}

/// The code of the blocks of code among `blocks`, one string for each.
fn code_of(blocks: &[Block]) -> Vec<String> {
    blocks.iter().filter_map(|block| if let Block::Code { code, .. } = block { Some(code.clone()) } else { None }).collect()
}

/// The text up to each character, as an answer that is being said is given to the window.
fn prefixes(text: &str) -> impl Iterator<Item = &str> {
    text.char_indices().map(|(at, _)| &text[..at]).chain(std::iter::once(text)).skip(1)
}

#[test]
fn a_block_of_code_that_is_being_said_never_gets_shorter_while_its_closing_fence_is_typed() {
    // The two marks of a fence, and a block that opened with four and has a line of three in it, which is a line of code and not the end of the block.
    let answers = [
        "Here it is:\n\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\nThat prints it.",
        "Here it is:\n\n~~~sh\nls -la\ncd ..\n~~~\n\nThat lists it.",
        "Here it is:\n\n````md\nuse a fence:\n```\nlike this\n```\n````\n\nThat shows it.",
    ];
    for said in answers {
        let mut longest = 0;
        for shown in prefixes(said) {
            let code = code_of(&drawn(shown));
            let size = code.first().map_or(0, String::len);
            assert!(size >= longest, "the block of code got shorter, from {longest} bytes to {size}, at {shown:?}: {code:?}");
            longest = size;
        }
        // What the last cut draws is what the whole answer is: the block has no line of marks in it.
        assert_eq!(code_of(&drawn(said)), code_of(&blocks(said)), "{said:?}");
    }
}

#[test]
fn the_beginning_of_a_closing_fence_is_held_back_and_a_line_of_code_that_only_looks_like_one_is_not_lost() {
    let open = "Run:\n\n```sh\nls\n";
    // One mark and two are no line of the block yet; the block is what it will be when the fence is whole.
    for half in ["`", "``", "  `", "``  "] {
        assert_eq!(code_of(&drawn(&format!("{open}{half}"))), ["ls"], "{half:?} is the beginning of the fence");
    }
    // A mark that is followed by anything else, and a line that has an end, are code.
    assert_eq!(code_of(&drawn(&format!("{open}`x"))), ["ls\n`x"]);
    assert_eq!(code_of(&drawn(&format!("{open}``\n"))), ["ls\n``"], "a line of two marks with an end is a line of code");
    // Words that are not in a block of code have no fence to close: the marks at the end of them are held back by no rule of this, and a closed block is not open.
    for words in ["Words\n\n``", "Words\n\n`", "```\ncode\n```\n``"] {
        assert_eq!(blocks_held(words, true), blocks_held(words, false), "{words:?}");
    }
    // An answer that is done keeps every character of a block that it never closed.
    for done in ["```\ncode\n``", "```\ncode\n`", "~~~\ncode\n~~", "````\ncode\n```"] {
        let expected = done.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default();
        assert_eq!(code_of(&blocks_held(done, false)), [expected], "{done:?} is whole when it is done");
    }
}
