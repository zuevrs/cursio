//! An answer that is being written stops inside a mark (b2042; MonoCode's `streaming_tests.rs` is the pattern). The reader is the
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
    for text in [
        "src/*.rs and a*b",
        "5 * 3 = 15",
        "snake_case_name and _config.yml",
        "a \\*literal",
        "`a ** b` code",
        "* a bullet",
        "***",
        "x ~ y",
        "2 ** 3",
        // The underscore is a letter of names before it is a mark (b2112): inside a word, at the start of a name that has a dot, a slash or another underscore in it, alone, or in a rule.
        "__init__.py and a_b_c and x _ y",
        "see _private/mod.rs and my_var_ and snake_",
        "___",
        "a ___ b",
    ] {
        assert_eq!(mend(text), None, "{text:?} has nothing open");
    }
}

/// The same sentence as `SENTENCE` with the other mark of emphasis, the underscore: it opens where a word begins with it and closes where a word ends with it (b2112).
const UNDERSCORED: &str = "Read _the italic part_ and __the strong part__ to end it.";

#[test]
fn an_underscore_that_begins_a_word_is_closed_like_a_star_and_a_name_is_not_taken_for_one() {
    assert_eq!(mend("Read _the ital").as_deref(), Some("Read _the ital_"));
    assert_eq!(mend("then __the stro").as_deref(), Some("then __the stro__"));
    assert_eq!(mend("some _italic and __bold").as_deref(), Some("some _italic and __bold___"));
    assert_eq!(mend("Read __the bold part_").as_deref(), Some("Read __the bold part__"), "half of the closing mark is not shown twice");
    assert_eq!(mend("Read _").as_deref(), Some("Read "), "a mark that was just typed has nothing after it: it is not shown");
    assert_eq!(mend("Read _the italic part_ and"), None, "a mark that closed is closed");
    assert_eq!(mend("a **bold and _italic").as_deref(), Some("a **bold and _italic_**"), "the marks of the two kinds close in the order that they opened, the last first");
    assert_eq!(mend("the _config.yml and snake_case"), None, "a name with a dot in it is a name");
    assert_eq!(mend("(_a quote"), Some("(_a quote_".to_string()), "a bracket opens a mark as a space does");
}

#[test]
fn at_every_cut_of_a_sentence_with_underscores_the_mended_view_reads_no_raw_underscore_and_the_unmended_one_did() {
    let mut raw = 0;
    for end in (0..=UNDERSCORED.len()).filter(|end| UNDERSCORED.is_char_boundary(*end)) {
        let shown = &UNDERSCORED[..end];
        let view = mended(shown);
        let seen = read(&view);
        assert!(!seen.contains('_'), "a raw underscore is read at the cut {end} ({shown:?} is shown as {view:?}): {seen:?}");
        if read(shown).contains('_') {
            raw += 1;
        }
    }
    assert!(raw >= 20, "the sentence showed a raw underscore at {raw} of its cuts before it was mended: the fault is real");
    assert_eq!(mend(UNDERSCORED), None, "an answer that is whole has nothing open: it is not touched");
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

#[test]
fn an_address_that_is_not_whole_is_waited_for_with_its_title_and_in_angle_brackets() {
    assert_eq!(mend("see [the docs](https://example.com/a \"the ti").as_deref(), Some("see the docs"), "a title is waited for with the address");
    assert_eq!(mend("see [the docs](<https://example.com/a b").as_deref(), Some("see the docs"), "an address in angle brackets may have a space in it");
    assert_eq!(mend("see [the docs](https://example.com) and **more").as_deref(), Some("see [the docs](https://example.com) and **more**"), "a bracket that comes closes it");
}

#[test]
fn words_that_go_on_after_an_open_address_are_words_and_nothing_is_left_out_of_view_for_them() {
    let words = "see [the docs](https://exam and then forty lines of words come that never have a closing bracket in them at all";
    assert_eq!(mend(words), None, "an address has no white space in it: all of the words are in view");
    assert_eq!(mend("see [the docs](https://exam\nLine 1 of the answer\nLine 2 of the answer"), None, "an address has no line break in it");
    let long = format!("see [the docs](https://exam{}", "x".repeat(500));
    assert_eq!(mend(&long), None, "an address that is longer than an address is is words");
}
