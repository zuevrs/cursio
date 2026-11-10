//! A call that a model printed as words (`printed_call`, `Block::Call`): what its markup looks like however it came out, that it is ONE block of
//! its own text and never paragraphs, that it is the same kind of block from its first characters to its last (a call that comes in pieces does
//! not change from words to a block when its tag is whole), and that what only talks about the markup (a fence, a quotation, a list, a span of
//! code, a sentence) is what it was. The drawing of the block is in `window_tests/printed_call.rs`.

use super::*;
use crate::chat_ui::printed_call::{self as spoken, Begun};

/// What a person saw (DeepSeek through omp, 2026-11-10): the tags, one to a line, with the spaces and the bars as they came out.
const AS_SEEN: &str = "I will send it now.\n\n< | DSML | | calls>\n< | DSML | | invoke name=\"bash\">\n< | DSML | | parameter name=\"command\" string=\"true\">cursio agent prompt 11 \"hello\"</ | DSML | | parameter>\n</ | DSML | | invoke>\n</ | DSML | | calls>\n\nIt is sent.";

fn call(text: &str) -> Block {
    Block::Call(text.to_string())
}

fn kinds(parts: &[Block]) -> Vec<&'static str> {
    parts
        .iter()
        .map(|part| match part {
            Block::Prose(_) => "prose",
            Block::Heading(..) => "heading",
            Block::Code { .. } => "code",
            Block::Quote(_) => "quote",
            Block::List(_) => "list",
            Block::Call(_) => "call",
            Block::Rule => "rule",
            Block::Fold { .. } => "fold",
        })
        .collect()
}

#[test]
fn what_a_person_saw_is_one_block_of_its_own_text_between_the_words_around_it() {
    let parts = blocks(AS_SEEN);
    assert_eq!(kinds(&parts), ["prose", "call", "prose"], "{parts:?}");
    assert_eq!(parts[0], Block::Prose("I will send it now.".into()));
    let lines: Vec<&str> = AS_SEEN.lines().collect();
    assert_eq!(parts[1], call(&lines[2..=6].join("\n")), "every line of the call is in it, as it was printed");
    assert_eq!(parts[2], Block::Prose("It is sent.".into()));
}

#[test]
fn the_other_shapes_of_the_markup_are_one_block_too() {
    let cases: [(&str, &str); 6] = [
        ("full-width bars of the DSML mark", "<\u{ff5c}DSML\u{ff5c}function_calls>\n<\u{ff5c}DSML\u{ff5c}invoke name=\"bash\">\n<\u{ff5c}DSML\u{ff5c}parameter name=\"command\">ls</\u{ff5c}DSML\u{ff5c}parameter>\n</\u{ff5c}DSML\u{ff5c}invoke>\n</\u{ff5c}DSML\u{ff5c}function_calls>"),
        ("a call as JSON between tool_call tags", "<tool_call>\n{\"name\": \"bash\", \"arguments\": {\"command\": \"ls\"}}\n</tool_call>"),
        ("a call that stands on one line", "<tool_call>{\"name\": \"bash\"}</tool_call>"),
        ("function_calls with an invoke in it", "<function_calls>\n<invoke name=\"bash\">\n<parameter name=\"command\">ls -la</parameter>\n</invoke>\n</function_calls>"),
        ("tool_use", "<tool_use>\n{\"name\": \"read\"}\n</tool_use>"),
        ("blank lines in the call, as a command with a heredoc has", "<tool_call>\n<parameter name=\"command\">cat <<EOF\n\nfirst\n\nEOF</parameter>\n</tool_call>"),
    ];
    for (name, text) in cases {
        let parts = blocks(text);
        assert_eq!(kinds(&parts), ["call"], "{name}: {parts:?}");
        assert_eq!(parts[0], call(text), "{name}");
        let around = blocks(&format!("Before.\n\n{text}\n\nAfter."));
        assert_eq!(kinds(&around), ["prose", "call", "prose"], "{name}: {around:?}");
    }
}

#[test]
fn two_calls_one_after_the_other_are_two_blocks_and_words_between_them_stay_words() {
    let text = "<tool_call>\n{\"a\": 1}\n</tool_call>\n<tool_call>\n{\"b\": 2}\n</tool_call>\n\nThen I ran it.\n\n<tool_call>{\"c\": 3}</tool_call>";
    assert_eq!(kinds(&blocks(text)), ["call", "call", "prose", "call"], "{:?}", blocks(text));
}

#[test]
fn what_only_talks_about_the_markup_is_what_it_was() {
    // A fence is a block of code, and what is in it is not read for a call (the answer that shows how a call looks).
    let fenced = "The model wrote:\n\n```xml\n<\u{ff5c}DSML\u{ff5c}function_calls>\n<\u{ff5c}DSML\u{ff5c}invoke name=\"bash\">\n</\u{ff5c}DSML\u{ff5c}invoke>\n</\u{ff5c}DSML\u{ff5c}function_calls>\n```\n\nand nothing ran.";
    assert_eq!(kinds(&blocks(fenced)), ["prose", "code", "prose"], "{:?}", blocks(fenced));
    // A tag that is not at the beginning of the line is a word of the sentence it is in.
    for text in [
        "It printed <tool_call> instead of making the call.",
        "Use `<tool_call>` for that.",
        "- <tool_call> is what it printed",
        "> <tool_call>\n> {\"a\": 1}\n> </tool_call>",
        "The tag <invoke name=\"bash\"> opens it.",
        "<tooltip>hint</tooltip>",
        "<table><tr><td>a</td></tr></table>",
        "<calls> is a word in angle brackets, and no call without the mark",
        "<invoke.py> is a file",
        "<div>\nhtml\n</div>",
        // Four spaces in is code in Markdown, whatever it says.
        "    <tool_call>\n    {\"a\": 1}\n    </tool_call>",
        "\t<tool_call>\n\t</tool_call>",
    ] {
        let parts = blocks(text);
        assert!(!kinds(&parts).contains(&"call"), "{text:?} is no call: {parts:?}");
    }
}

#[test]
fn a_call_that_is_never_closed_runs_to_the_end_and_a_huge_one_is_one_block() {
    let open = "<tool_call>\n{\"name\": \"bash\"}\nand then the model stopped";
    assert_eq!(blocks(open), vec![call(open)]);
    let huge = format!("<function_calls>\n{}\n</function_calls>", (0..5_000).map(|n| format!("<parameter name=\"p{n}\">value {n}</parameter>")).collect::<Vec<_>>().join("\n"));
    let parts = blocks(&huge);
    assert_eq!(kinds(&parts), ["call"]);
    assert_eq!(parts[0], call(&huge));
}

// ---- a call that comes in pieces ----------------------------------------------------------------------------------------------

/// The text up to each character, as an answer that is being said is given to the window.
fn prefixes(text: &str) -> impl Iterator<Item = &str> {
    text.char_indices().map(|(at, _)| &text[..at]).chain(std::iter::once(text)).skip(1)
}

#[test]
fn a_call_that_comes_in_pieces_is_never_words_and_never_changes_from_a_block_back_to_words() {
    let start = AS_SEEN.find("< | DSML").expect("the call is in the text");
    let end = AS_SEEN.find("\n\nIt is sent.").expect("and the words after it");
    let mut seen_a_call = false;
    for held in [true, false] {
        for prefix in prefixes(AS_SEEN).filter(|prefix| prefix.len() > start) {
            let parts = blocks_held(prefix, held);
            let words: String = parts.iter().filter_map(|part| if let Block::Prose(words) = part { Some(words.as_str()) } else { None }).collect::<Vec<_>>().join("\n");
            let in_call = prefix.len() < end;
            if in_call {
                // While it is said, none of the markup is ever words: not its first angle bracket, not a bar, not the mark. Where the beginning of a
                // tag is not held back it is words for the three characters in which it is not yet told from a table, and from the fourth it is not.
                let said_so_far = &prefix[start..];
                let (held_words, tag_length) = (held, said_so_far.chars().filter(|ch| !ch.is_whitespace()).count());
                if held_words || tag_length >= 4 {
                    assert!(!words.contains("DSML") && !words.contains('|') && !words.contains("calls>") && !words.ends_with('<'), "markup in the words at {said_so_far:?} (held {held}): {words:?}");
                }
                let last = parts.last().expect("something is said");
                if matches!(last, Block::Call(_)) {
                    seen_a_call = true;
                } else if seen_a_call {
                    panic!("it was a call and is words again at {:?} (held {held}): {parts:?}", &prefix[start..]);
                }
            }
        }
        assert!(seen_a_call, "it became a block while it was said (held {held})");
        seen_a_call = false;
    }
}

#[test]
fn the_beginning_of_a_tag_is_held_back_while_an_answer_is_said_and_drawn_when_it_is_not() {
    // A line that is only `<`, `<|` or `<t` may become a call or a table: while the answer is being said it is not drawn yet.
    for begun in ["<", "< ", "<|", "<\u{ff5c}", "<t", "<to", "<i", "<f", "<\u{ff5c}D"] {
        let said = format!("Here it is.\n\n{begun}");
        assert_eq!(spoken::begun(begun), Begun::Maybe, "{begun:?} may be either");
        assert_eq!(kinds(&blocks_held(&said, true)), ["prose"], "{begun:?} is held back: {:?}", blocks_held(&said, true));
        assert_eq!(blocks_held(&said, true)[0], Block::Prose("Here it is.".into()), "and what came before it is whole");
        // What is done saying it keeps every character: an answer that ends in `<t` ends in `<t`.
        assert_eq!(kinds(&blocks(&said)), ["prose"], "{begun:?} is words when nothing follows it");
        assert_eq!(blocks(&said)[0], Block::Prose(format!("Here it is.\n\n{begun}")));
    }
    // From the fourth character it is a call, so that it does not change when its tag is whole.
    for begun in ["<too", "<tool_", "<\u{ff5c}DS", "<|dsml|func", "<fun", "<inv", "< | DSML | | cal"] {
        assert_eq!(spoken::begun(begun), Begun::Yes, "{begun:?}");
        let said = format!("Here it is.\n\n{begun}");
        assert_eq!(kinds(&blocks_held(&said, true)), ["prose", "call"], "{begun:?}");
        assert_eq!(kinds(&blocks_held(&said, false)), ["prose", "call"], "{begun:?} is a call whether it is held or not");
    }
    // What is not the beginning of a tag of a call is words at once.
    for words in ["<3 you", "<= five", "<p", "<td>", "<tooltip", "<b>bold</b>"] {
        assert_eq!(spoken::begun(words), Begun::No, "{words:?}");
    }
    // A line that goes on is read whole: it is only the last line, with no end yet, that is the beginning of one.
    assert_eq!(kinds(&blocks_held("<to\nand more words", true)), ["prose"]);
}

#[test]
fn what_comes_before_the_tag_and_what_is_said_about_it_are_not_a_call() {
    assert_eq!(spoken::begun("The <tool_ tag"), Begun::No);
    assert_eq!(spoken::begun("`<tool_ca"), Begun::No);
    assert_eq!(spoken::begun("> <tool_call"), Begun::No);
}

// ---- the answer that is being written, and what is hostile ---------------------------------------------------------------------

#[test]
fn the_cache_holds_back_the_beginning_of_a_tag_while_an_answer_is_written_and_gives_it_back_when_it_is_done() {
    let said = "Here it is.\n\n<t";
    let last_words = |cache: &SaidCache| match ensure_said(cache, 0, said).blocks.last() {
        Some(SharedBlock::Prose(words)) => words.to_string(),
        other => panic!("the last block is words: {other:?}"),
    };
    let cache = SaidCache::default();
    assert!(last_words(&cache).ends_with("<t"), "an answer that is done keeps every character: {:?}", last_words(&cache));
    // Written, not paced (motion is off): held back.
    cache.set_writing(Some(0));
    assert_eq!(last_words(&cache), "Here it is.", "the `<t` is not drawn while it may be the beginning of a call");
    // Written and paced: held back as well, and it is the same whichever of the two says so.
    cache.set_writing(None);
    cache.set_cut(Some((0, said.len())));
    assert_eq!(last_words(&cache), "Here it is.");
    // Another item's answer is not held by this one being written.
    cache.set_cut(None);
    cache.set_writing(Some(1));
    assert!(last_words(&cache).ends_with("<t"));
    // Done: the same text, drawn whole, with the same cache (the signature of its key changed, so it is made again).
    cache.set_writing(None);
    assert!(last_words(&cache).ends_with("<t"));
    // A call that begins is a block from the fourth character, written or not, and stays one.
    let begun = "Here it is.\n\n<tool_";
    for writing in [true, false] {
        cache.set_writing(writing.then_some(0));
        let kinds: Vec<bool> = ensure_said(&cache, 0, begun).blocks.iter().map(|block| matches!(block, SharedBlock::Call(_))).collect();
        assert_eq!(kinds, [false, true], "written {writing}");
    }
}

#[test]
fn a_line_of_two_million_letters_and_a_hundred_thousand_tags_are_read_in_one_pass() {
    // Opened and never closed, on one line: one block, whatever follows the tag.
    let wall = format!("<tool_call>{}", "<".repeat(2_000_000));
    assert_eq!(kinds(&blocks(&wall)), ["call"]);
    // Words in angle brackets that are no tag of a call, a megabyte of them on one line, with no end yet (and held, as an answer that is written).
    let many = "<a".repeat(500_000);
    assert!(!kinds(&blocks_held(&many, true)).contains(&"call"));
    let bars = format!("<{}", "| ".repeat(500_000));
    assert!(!kinds(&blocks_held(&bars, true)).contains(&"call"), "bars and spaces after an angle bracket are no call");
    // A hundred thousand lines, each of them a call that is closed on its own line: a hundred thousand blocks, and no pass of the text for each.
    let lines: String = (0..100_000).map(|n| format!("<tool_call>{{\"n\": {n}}}</tool_call>\n")).collect();
    assert_eq!(blocks(&lines).len(), 100_000);
}

#[test]
fn a_call_in_a_list_item_or_after_a_table_is_a_block_of_its_own_and_the_table_is_still_a_table() {
    let text = "| a | b |\n|---|---|\n| 1 | 2 |\n<tool_call>\n{\"x\": \"| not | a | table |\\n|---|---|\"}\n</tool_call>\n- item\n";
    assert_eq!(kinds(&blocks(text)), ["prose", "call", "list"], "{:?}", blocks(text));
    // What is inside the call is as it was printed: no pipe is put at the start of its lines, which a table's rows would be given.
    let with_table = "<tool_call>\nname | what\n--|--\nx | y\n</tool_call>";
    assert_eq!(blocks(with_table), vec![call(with_table)]);
}
