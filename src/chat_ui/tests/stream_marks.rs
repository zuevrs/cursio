//! What is drawn of an answer that is being said only grows at its end (`pack_thread_no_flicker_measured_1203`, the owner's A1223c). The answer comes into view a word at a time and each
//! cut is cut into blocks (`blocks_held` of the text that `mend` leaves); the blocks of one cut and of the cut after it must be the same blocks but for the last one, which
//! may be longer: a block that is drawn with a line that the next cut takes out of it (the `1.` that is a paragraph of its own for a frame and then the first item of a list), or a
//! header of a table that is a line of text until its second line comes, is a row of the Thread that goes up and comes down again by a line.

use crate::chat_ui::code_blocks::{Block, Bullet, blocks_held};
use crate::chat_ui::mend_stream::mend;
use gpui_kit::base::text::editor_host::{BlockNode, parse_markdown};

/// An answer as a model gives one: a heading, words with bold, code and a link, a numbered list, a bulleted list with a nested item, a quotation, a block of code, a table and a last line.
const ANSWER: &str = "## What the list does\n\nThe list keeps **every row** where it was and only grows at the end. It builds a row when it comes near, with an overdraw of `400` points, \
and the notes are in [the notes of the list](https://example.com/notes), which a person reads once.\n\n1. The rows are built when they come near the box.\n2. A row that is built keeps its \
place until its text changes.\n3. The room under the last row is held while the turn is at work.\n\n- one bullet with `inline code` in it\n- one bullet with **bold words** and a second \
sentence\n  - a nested item\n- a last bullet\n\n> A quotation of one line that says what the rule is.\n\n```rust\nfn row_at(ix: usize) -> Row {\n    plain_row(ix)\n}\n```\n\n\
| Row | Kind | Parts |\n|-----|------|-------|\n| 0 | user | 1 |\n| 1 | answer | 3 |\n\n### A heading of the third level\n\nAnd the last words of the answer, which end the message.";

/// The cuts of `text` that the pace makes: the ends of its words (what a cut may be, `reveal::cut::snap_place`), and the whole text.
fn word_ends(text: &str) -> Vec<usize> {
    let mut ends: Vec<usize> = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if !ch.is_whitespace() && chars.peek().is_none_or(|(_, next)| next.is_whitespace()) {
            ends.push(at + ch.len_utf8());
        }
    }
    ends
}

/// What the view is given of the answer at a cut, as `ensure_said` makes it while the answer is being said.
fn drawn(shown: &str) -> Vec<Block> {
    let mended = mend(shown);
    blocks_held(mended.as_deref().unwrap_or(shown), true)
}

/// What a person reads of `markdown` as the text view parses it: the text of every paragraph and heading with the marks that were read taken out (the closers that `mend` puts at the end
/// of what is shown are marks and are not words).
fn plain(markdown: &str) -> String {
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
    for block in parse_markdown(markdown, Default::default()).expect("the text parses") {
        walk(&block, &mut out);
    }
    out.trim_end().to_string()
}

/// The words that a block holds, as one string, with its kind in front.
fn said(block: &Block) -> (&'static str, String) {
    match block {
        Block::Prose(text) => ("prose", plain(text)),
        Block::Heading(level, text) => (if *level < 3 { "heading" } else { "subheading" }, plain(text)),
        Block::Code { code, .. } => ("code", code.clone()),
        Block::Quote(text) => ("quote", plain(text)),
        Block::List(items) => ("list", items.iter().map(|Bullet { depth, marker, text }| format!("{depth}{marker} {}", plain(text))).collect::<Vec<_>>().join("\n")),
        Block::Call(text) => ("call", text.clone()),
        Block::Rule => ("rule", String::new()),
        Block::Fold { summary, .. } => ("fold", summary.clone()),
    }
}

/// Where `after` is not what `before` was with more at its end: none where it is. Every block of `before` but the last stands as it stood; the last is the same kind of block and its words begin with the words it had.
fn went_back(before: &[Block], after: &[Block]) -> Option<String> {
    if before.is_empty() {
        return None;
    }
    if after.len() < before.len() {
        return Some(format!("{} blocks became {}", before.len(), after.len()));
    }
    for (at, block) in before.iter().enumerate() {
        let (was, now) = (said(block), said(&after[at]));
        let last = at + 1 == before.len();
        if was.0 != now.0 {
            return Some(format!("block {at} was {} and is {}", was.0, now.0));
        }
        let held = if last { now.1.starts_with(&was.1) } else { now.1 == was.1 };
        if !held {
            return Some(format!("block {at} ({}) was {:?} and is {:?}", was.0, was.1, now.1));
        }
    }
    None
}

#[test]
fn at_every_cut_of_a_long_answer_what_is_drawn_is_what_was_drawn_with_more_at_its_end() {
    let ends = word_ends(ANSWER);
    assert!(ends.len() > 150, "the answer is a long one: {} words", ends.len());
    let mut before: Vec<Block> = Vec::new();
    let mut faults = Vec::new();
    for end in ends {
        let after = drawn(&ANSWER[..end]);
        if let Some(why) = went_back(&before, &after) {
            faults.push(format!("{:?}: {why}", &ANSWER[end.saturating_sub(24)..end]));
        }
        before = after;
    }
    assert!(faults.is_empty(), "{} cuts took back what the cut before had drawn:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_line_that_is_only_the_mark_of_a_block_is_not_shown_until_its_first_word_comes() {
    assert_eq!(mend("Intro.\n\n1.").as_deref(), Some("Intro.\n\n"));
    assert_eq!(mend("Intro.\n\n3)").as_deref(), Some("Intro.\n\n"));
    assert_eq!(mend("Intro.\n\n12").as_deref(), Some("Intro.\n\n"), "the digits are the start of the number of an item and wait with it");
    assert_eq!(mend("Intro.\n\n12 apples"), None, "digits with a word after them are a line of words");
    assert_eq!(mend("Intro.\n\n12\n"), None, "a number that ends its line is no mark of a block");
    assert_eq!(mend("- one\n- two\n-").as_deref(), Some("- one\n- two\n"));
    assert_eq!(mend("* one\n*").as_deref(), Some("* one\n"));
    assert_eq!(mend("text\n\n##").as_deref(), Some("text\n\n"));
    assert_eq!(mend("## ").as_deref(), Some(""));
    assert_eq!(mend("> ").as_deref(), Some(""));
    assert_eq!(mend("Intro.\n\n1. The"), None, "a mark with its first word is a block");
    assert_eq!(mend("Intro, and it ends with 1."), None, "a line with words before the number is a line of words");
    assert_eq!(mend("---"), None, "a rule is a whole block");
    assert_eq!(mend("#tag and #more"), None, "a hash that has letters after it is a word");
    assert_eq!(mend("1.5 times"), None, "a number with a point in it is a number");
}

#[test]
fn the_header_of_a_table_is_not_shown_until_the_line_under_it_says_it_is_a_table() {
    assert_eq!(mend("Intro.\n\n| Row | Kind |").as_deref(), Some("Intro.\n\n"));
    assert_eq!(mend("| Row | Kind |\n").as_deref(), Some(""));
    assert_eq!(mend("| Row | Kind |\n|--").as_deref(), Some(""));
    assert_eq!(mend("| Row | Kind |\n|-----|").as_deref(), Some(""), "one cell of the delimiter of two is not a delimiter yet");
    assert_eq!(mend("| Row | Kind |\n|-----|------|"), None, "a whole delimiter makes it a table");
    assert_eq!(mend("| Row | Kind |\n|-----|------|\n| 0 | us"), None, "a table that is written grows");
    assert_eq!(mend("| a line of a quotation that has a bar\nand a second line"), None, "a second line that is no delimiter shows both");
}

#[test]
fn the_words_of_a_link_that_has_no_address_yet_are_not_shown() {
    assert_eq!(mend("see [the notes of the").as_deref(), Some("see "));
    assert_eq!(mend("see [the notes of the list]").as_deref(), Some("see "), "the bracket that closes may be the first half of the address");
    assert_eq!(mend("see [the notes of the list](https://exa").as_deref(), Some("see the notes of the list"), "with the address begun the words are shown, as words");
    assert_eq!(mend("see [the notes of the list](https://example.com/notes), which"), None, "a link that is whole is left");
    assert_eq!(mend("see [the notes of the list] and").as_deref(), None, "words after the bracket say that it is no link: all of it is shown");
    assert_eq!(mend("- [ ] a task that is not done"), None, "the box of a task is not a link");
    assert_eq!(mend("an array a[0] and b[i] are not links"), None);
    assert_eq!(mend("the range [0, 10) is half open and the words go on for a good while after it, so that it is no link"), None, "a bracket far back is a character of the text");
    assert_eq!(mend("a **bold [word").as_deref(), Some("a **bold** "), "the mark that is open is closed after the words that stay");
}
