//! The shapes that an answer is written in, each asked of Copy and of Find (the words that the window shows, and what the clipboard and the bar make of the Markdown that wrote them): bold and code,
//! a link, a table with a bar in a cell, a heading with a hash in it, a block of code under an item of a list, a family of emoji, a word that is written right to left. What Copy gives is the words
//! that the window shows, and the bar finds those and no mark of the Markdown.

use super::*;
use crate::find_kit::{Matcher, Options};

/// The shape, how it is written, what Copy gives for it, a word that is seen in it, and a mark of its Markdown that is no word of it (none where it has none).
const SHAPES: &[(&str, &str, &str, &str, &str)] = &[
    ("plain words", "Just some words.", "Just some words.", "some words", ""),
    ("bold, slanted and struck", "a **bold** and *slanted* and ~~gone~~ word", "a bold and slanted and gone word", "slanted", "**"),
    ("code in a line", "run `cargo test -q` now", "run cargo test -q now", "cargo test -q", "`"),
    ("link", "see [the docs](https://example.com/a) first", "see the docs (https://example.com/a) first", "the docs", "]("),
    ("image", "![a chart](https://example.com/c.png)", "a chart (https://example.com/c.png)", "a chart", "!["),
    ("heading with a hash in it", "## Using C#", "Using C#", "using c#", "##"),
    ("heading shut with hashes", "## Done ##", "Done", "done", "##"),
    ("list", "- one\n  - two\n1. three", "- one\n  - two\n1. three", "two", ""),
    ("quotation", "> a *quoted* line\n> and more", "a quoted line\nand more", "quoted line", ">"),
    ("table with a bar and a row of dashes in it", "| name | note |\n|---|:-:|\n| `ls \\| wc` | count |\n| - | - |", "name\tnote\nls | wc\tcount\n-\t-", "ls | wc", "---"),
    ("block of code", "```rust\nfn main() {}\n```", "fn main() {}", "fn main", "```"),
    ("diagram", "```mermaid\ngraph TD\n  A-->B\n```", "graph TD\n  A-->B", "A-->B", "```"),
    ("formula", "Area is $x^2 + y^2$ here", "Area is $x^2 + y^2$ here", "x^2", ""),
    ("family of emoji", "family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} **ok**", "family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ok", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "**"),
    // Copy keeps the letter and its mark as they were written; Find holds both forms of the letter for one (b4368), and `cafe` is not the first four letters of it.
    ("letter with its mark apart", "cafe\u{301} **bold**", "cafe\u{301} bold", "caf\u{e9}", "**"),
    (
        "right to left",
        "\u{645}\u{631}\u{62d}\u{628}\u{627} **\u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}**",
        "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        "\u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        "**",
    ),
    ("tab and wide characters", "a\tb \u{65e5}\u{672c}\u{8a9e} **c**", "a\tb \u{65e5}\u{672c}\u{8a9e} c", "\u{65e5}\u{672c}\u{8a9e}", "**"),
];

#[test]
fn each_shape_an_answer_is_written_in_is_copied_and_found_as_the_words_it_shows() {
    for &(shape, markdown, copied, seen, mark) in SHAPES {
        assert_eq!(crate::chat_msgs::copy_text(&Item::Said(markdown.to_string())).as_deref(), Some(copied), "{shape}: what Copy gives");
        let found = |words: &str| {
            let matcher = Matcher::new(words, Options::default());
            blocks(markdown).into_iter().map(SharedBlock::from_block).any(|block| block.says(&matcher))
        };
        assert!(found(seen), "{shape}: Find finds `{seen}`");
        assert!(mark.is_empty() || !found(mark), "{shape}: Find does not find the mark `{mark}`");
    }
}

fn code_of(markdown: &str) -> Vec<(String, String)> {
    blocks(markdown)
        .into_iter()
        .filter_map(|block| match block {
            Block::Code { lang, code } => Some((lang, code)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_block_of_code_under_an_item_of_a_list_is_the_code_as_written_without_the_way_in_of_the_item() {
    let numbered = "1. Make the file:\n\n   ```python\n   def f():\n       return 1\n   ```\n2. Run it";
    assert_eq!(code_of(numbered), vec![("python".to_string(), "def f():\n    return 1".to_string())]);
    let dashed = "- Run:\n  ```sh\n  ls -l\n  ```";
    assert_eq!(code_of(dashed), vec![("sh".to_string(), "ls -l".to_string())]);
    // A line that stands further out than its fence loses only the room that it has, and one that stands further in keeps the rest of its way in.
    assert_eq!(code_of("   ```\n  a\n b\n      c\n   ```"), vec![(String::new(), "a\nb\n   c".to_string())]);
    // A fence at the margin takes nothing off.
    assert_eq!(code_of("```\n  keep\n```"), vec![(String::new(), "  keep".to_string())]);
}

#[test]
fn a_hash_stuck_to_a_word_stays_in_the_heading_and_a_run_of_hashes_that_shuts_it_goes() {
    assert_eq!(heading_of("## Using C#"), Some((2, "Using C#".to_string())));
    assert_eq!(heading_of("# F#"), Some((1, "F#".to_string())));
    assert_eq!(heading_of("## Done ##"), Some((2, "Done".to_string())));
    assert_eq!(heading_of("### Done   ###  "), Some((3, "Done".to_string())));
    assert_eq!(blocks("## Using C#\ntext"), vec![Block::Heading(2, "Using C#".into()), Block::Prose("text".into())]);
}
