//! An answer that is being written stops inside a mark (b2042, the study `research105a`, R27; MonoCode's `streaming_tests.rs` is the pattern). The reader is the
//! text view's own parser (`parse_markdown`), so what is pinned is what a person would read: a raw `**`, a backtick or half an address in the middle of a
//! sentence is read before the mend and is not read after it. What is stored is never changed (`mend` takes the shown part and makes another text), and an
//! answer that is whole is not touched.

use crate::chat_ui::code_blocks::{SaidCache, SharedBlock, ensure_said};
use crate::chat_ui::mend_stream::mend;
use gpui_kit::base::text::editor_host::{BlockNode, parse_markdown};

/// A sentence of an agent's, with each mark that it uses: bold, code, a link and an emphasis.
const SENTENCE: &str = "Read **the bold part**, then `a code span` and [the docs](https://example.com/docs) and *italics* to end it.";

/// What a person reads of `source` as the text view parses it: the text of every run of every paragraph and heading, the marks that were read taken out.
fn read(source: &str) -> String {
    fn walk(node: &BlockNode, out: &mut String) {
        match node {
            BlockNode::Root { children, .. } | BlockNode::Blockquote { children, .. } | BlockNode::List { children, .. } | BlockNode::ListItem { children, .. } => {
                children.iter().for_each(|child| walk(child, out));
            }
            BlockNode::Paragraph(paragraph) | BlockNode::Heading { children: paragraph, .. } => {
                paragraph.children().iter().for_each(|run| out.push_str(run.text()));
                out.push('\n');
            }
            _ => {}
        }
    }
    let mut out = String::new();
    for block in parse_markdown(source, Default::default()).expect("the text parses") {
        walk(&block, &mut out);
    }
    out
}

fn shows_a_raw_mark(read: &str) -> bool {
    read.contains('*') || read.contains('`') || read.contains("](")
}

/// What the view is given of an answer that is being said: the mended text where there is one.
fn mended(shown: &str) -> String {
    mend(shown).unwrap_or_else(|| shown.to_string())
}

#[test]
fn at_every_cut_of_a_sentence_the_mended_view_reads_no_raw_mark_and_the_unmended_one_did() {
    let mut raw = 0;
    let mut mended_at = 0;
    for end in (0..=SENTENCE.len()).filter(|end| SENTENCE.is_char_boundary(*end)) {
        let shown = &SENTENCE[..end];
        let view = mended(shown);
        let seen = read(&view);
        assert!(!shows_a_raw_mark(&seen), "a raw mark is read at the cut {end} ({shown:?} is shown as {view:?}): {seen:?}");
        if shows_a_raw_mark(&read(shown)) {
            raw += 1;
        }
        if view != shown {
            mended_at += 1;
        }
    }
    // The scene, as numbers: of the cuts of this sentence, so many were drawn with a raw mark before the mend, and the mend changed what is shown at least at those.
    assert!(raw >= 25, "the sentence showed a raw mark at {raw} of its cuts before it was mended: the fault is real");
    assert!(mended_at >= raw, "and the mend was made at every one of them: {mended_at} against {raw}");
    assert_eq!(mend(SENTENCE), None, "an answer that is whole has nothing open: it is not touched");
}

#[test]
fn the_mend_closes_a_mark_after_the_words_of_the_cut_and_never_changes_the_words_before_them() {
    assert_eq!(mend("Read **the bol").as_deref(), Some("Read **the bol**"));
    assert_eq!(mend("then `a code").as_deref(), Some("then `a code`"));
    assert_eq!(mend("some *italic and **bold").as_deref(), Some("some *italic and **bold***"));
    assert_eq!(mend("Read **the bold part*").as_deref(), Some("Read **the bold part**"), "half of the closing mark is not shown twice");
    assert_eq!(mend("Read **").as_deref(), Some("Read "), "a mark that was just typed has nothing after it: it is not shown");
    assert_eq!(mend("then `").as_deref(), Some("then "));
    assert_eq!(mend("a **bold ").as_deref(), Some("a **bold** "), "a mark that closes has no space in front of it");
    assert_eq!(mend("~~gone").as_deref(), Some("~~gone~~"));
    assert_eq!(mend("``a `b").as_deref(), Some("``a `b``"), "a code span that opened with two backticks is closed by two");
}

#[test]
fn an_address_that_is_not_whole_is_not_shown_and_the_words_of_the_link_are() {
    assert_eq!(mend("see [the docs](https://exa").as_deref(), Some("see the docs"));
    assert_eq!(mend("see [the docs](").as_deref(), Some("see the docs"));
    assert_eq!(mend("see ![a picture](https://exa").as_deref(), Some("see "), "a picture that is not whole is not a row of its sign");
    assert_eq!(mend("see [the docs](https://example.com) and **more").as_deref(), Some("see [the docs](https://example.com) and **more**"), "a link that is whole is left");
    assert_eq!(read(&mended("see [the docs](https://exa")), "see the docs\n");
}

#[test]
fn only_the_last_paragraph_is_open_and_a_code_fence_that_is_not_closed_is_left_to_the_block_that_shows_it_as_its_source() {
    assert_eq!(mend("one **two\n\nthree"), None, "an earlier paragraph that never closed is what the agent wrote, and stays");
    assert_eq!(mend("one\n\nthree **fo").as_deref(), Some("one\n\nthree **fo**"));
    assert_eq!(mend("Intro\n\n```rust\nlet a = **b;"), None, "inside a fence a mark is code");
    assert_eq!(mend("```\nx\n```\nthen **bo").as_deref(), Some("```\nx\n```\nthen **bo**"), "after a fence that is closed the paragraph is prose again");
    assert_eq!(mend("- one **bold\n- two"), None, "a mark does not reach into the next item of a list");
    assert_eq!(mend("- one\n- two **bo").as_deref(), Some("- one\n- two **bo**"));
}

#[test]
fn what_is_not_a_mark_is_not_closed() {
    for text in ["src/*.rs and a*b", "5 * 3 = 15", "snake_case_name and _config.yml", "a \\*literal", "`a ** b` code", "* a bullet", "***", "x ~ y", "2 ** 3"] {
        assert_eq!(mend(text), None, "{text:?} has nothing open");
    }
}

#[test]
fn an_answer_that_is_being_said_is_given_the_mended_text_and_one_that_is_not_is_given_what_was_said() {
    let said = "Read **the bol";
    let cache = SaidCache::default();
    cache.set_writing(Some(0));
    let writing = ensure_said(&cache, 0, said);
    assert!(matches!(&writing.blocks[0], SharedBlock::Prose(text) if &**text == "Read **the bol**"), "while it is said the view has the bold closed");
    cache.set_writing(None);
    let over = ensure_said(&cache, 0, said);
    assert!(matches!(&over.blocks[0], SharedBlock::Prose(text) if &**text == said), "when it is said what the agent said is all there is: nothing is mended");
}
