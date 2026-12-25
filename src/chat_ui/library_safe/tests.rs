//! Texts that make the Markdown library panic, written out, and what is given to it in their place. Each of the first set is the smallest text that was found to make `to_mdast` of version
//! 1.0.0 panic at one of its places (a table with a bullet after it is the one that a file or an answer can hold by chance), and each was read from a person's side: a file, an answer, a plan.

use super::*;
use crate::testkit::mutate::Rng;

/// Texts that panic the library, with what each is.
const HOSTILE: &[(&str, &str)] = &[
    ("a code fence in a bullet, then a numbered item", "- ~~~\n2)"),
    ("a block of HTML that nothing closes in a bullet, then a numbered item", "* <script\n2)"),
    ("the same with the tag closed and a full item after it", "* <script>\n2. next\n"),
    ("a tag of preformatted words in a bullet, then a numbered item", "- <pre\n1) x\n"),
    ("a script tag in a bullet of written steps, then a numbered item", "Steps:\n\n* <script src=\"x\">\n1. do it\n"),
    ("a formula that nothing closes in a numbered item, then a bullet", "0. $$\n+"),
    ("a dash under a dash, a line, a dash", "y\n-\n--\ny\n-"),
    ("the same with a dollar sign", "y\n-\n--\n$\n-"),
    ("the same with a colon", "y\n-\n--\n:\n-"),
    ("the same with an escaped colon", "y\n-\n--\n\\:\n-\n"),
    ("a table, then a bullet of dashes", "a||\n-|-\n* --"),
    ("a table that is written out, then a bullet of dashes", "| a | b |\n|---|---|\n| 1 | 2 |\n* --"),
    ("a table, then a quotation of dashes", "a||\n-|-\n>--"),
    ("a definition, an underline and a link, with a lone carriage return", "[a]:\"\n=\r<a@c>\n-"),
];

/// Texts that the library reads, of every kind of block that an answer has.
const ORDINARY: &[&str] = &[
    "",
    "plain words",
    "words with *marks*, `code` and a [link](https://example.com)\nand a second line\n",
    "- a\n- b\n",
    "1. one\n2. two\n",
    "> quoted\n> more\n",
    "# Title\n\nbody\n",
    "Title\n---\ntext\n",
    "```rust\nfn main() {}\n```\n",
    "| a | b |\n|---|---|\n| 1 | 2 |\n",
    "* item\n  ```\n  code\n  ```\n* next\n",
    "$x$ and $$\ny\n$$\n",
    "<div>x</div>\n\ntext\n",
    "[a]: http://x\n\n[a]\n",
    "- [ ] task\n- [x] done\n",
    "a\r\nb\r\n- c\r\n",
    "\u{65e5}\u{672c}\u{8a9e}\n- \u{9805}\u{76ee}\n",
];

/// Whether the library itself panics on `text`, read as the text view reads it, with nothing of the guard in the way.
fn library_panics(text: &str) -> bool {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    std::panic::catch_unwind(AssertUnwindSafe(|| {
        let _ = to_mdast(text, &options);
    }))
    .is_err()
}

/// What a person reads of `markdown` that holds nothing but plain words: the words, and a line end at each break. Anything else in its tree is a mark that was not set as words.
fn read_back(markdown: &str) -> String {
    fn walk(node: &Node, out: &mut String) {
        match node {
            Node::Text(text) => out.push_str(&text.value),
            Node::Break(_) => out.push('\n'),
            Node::Root(_) | Node::Paragraph(_) => node.children().into_iter().flatten().for_each(|child| walk(child, out)),
            other => panic!("a mark that is not words: {other:?}"),
        }
    }
    let tree = to_mdast(markdown, &ParseOptions::gfm()).expect("the library reads plain words");
    let mut out = String::new();
    walk(&tree, &mut out);
    out
}

/// `text` as the lines that it has, whichever ends they have, and none empty at either end of it.
fn lines_of(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").trim_matches('\n').split('\n').map(str::trim_end).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_text_that_the_library_panics_on_is_set_as_the_lines_it_was_written_in() {
    for (what, text) in HOSTILE {
        let given = instead(text);
        let said = given.as_deref().unwrap_or(text);
        assert!(!library_panics(said), "{what}: {text:?} is given to the library as {said:?}, which it panics on");
        if library_panics(text) {
            let given = given.unwrap_or_else(|| panic!("{what}: {text:?} makes the library panic and was given to it"));
            // Every word and every line is there, each mark as words, and a line that began with spaces begins with spaces that stay.
            assert_eq!(read_back(&given).replace('\u{a0}', " "), lines_of(text), "{what}: {text:?} is shown as it was written");
        }
    }
}

#[test]
fn the_styled_parser_reads_the_blocks_that_still_need_the_guard_in_stock_builds() {
    // Mended for the block fixes. Keep the guard for other texts, and keep checking that the stock build exercises it.
    if cfg!(feature = "kit-styles") {
        for (what, text) in HOSTILE {
            assert!(!library_panics(text), "{what}: {text:?}");
            assert_eq!(instead(text), None, "{what}: the original blocks should reach the view");
        }
        for (text, list) in [("a||\n-|-\n* --", true), ("a||\n-|-\n>--", false)] {
            let tree = to_mdast(text, &ParseOptions::gfm()).unwrap();
            match &tree.children().unwrap()[..] {
                [Node::Table(_), Node::List(_)] if list => {}
                [Node::Table(_), Node::Blockquote(_)] if !list => {}
                _ => panic!("{text:?}: {tree:?}"),
            }
        }
    } else {
        assert!(HOSTILE.iter().any(|(_, text)| library_panics(text)), "the stock library reads every one of the hostile texts now");
    }
}

/// Whether `after` is the same string as `before` for a view that reads a string again when it is another one. A `SharedString` holds a short string inside itself (23 bytes or fewer: it is a `SmolStr`), and
/// such a string has no address of its own, since two that hold the same words are at two places; for it the same words are the same string. A longer one is held by a pointer, and the same string is the
/// same pointer: a copy of its words is another string, and is read again.
fn is_the_same(before: &SharedString, after: &SharedString) -> bool {
    let held_inside = !std::ptr::eq(&**before, &*before.clone());
    before == after && (held_inside || std::ptr::eq(&**before, &**after))
}

#[test]
fn a_text_that_the_library_reads_is_given_to_it_as_it_is() {
    for text in ORDINARY {
        assert_eq!(instead(text), None, "{text:?} is read, and goes as it is");
        let words = SharedString::from(*text);
        let given = shared(words.clone());
        // MENDED to the new fact: a short string is held inside the `SharedString`, so the address of the one that is given back is never the address of the one that was handed in; only a string that is held by a
        // pointer (`is_the_same`) can be told by its address from a copy.
        assert!(is_the_same(&words, &given), "{text:?}: the very string, and not a copy of it");
    }
}

#[test]
fn what_is_set_in_place_of_a_text_is_the_same_string_at_each_frame() {
    for (what, text) in HOSTILE {
        let words = SharedString::from(*text);
        let other = SharedString::from(*text);
        let first = shared(words.clone());
        let second = shared(other.clone());
        // The styled parser reads some of these texts. Keep the original allocation for each one it reads.
        if instead(text).is_none() {
            assert!(is_the_same(&words, &first) && is_the_same(&other, &second), "{what}: both originals pass through");
        } else {
            assert!(is_the_same(&first, &second), "{what}: the replacement keeps its address from one frame to the next");
        }
    }
}

#[test]
fn a_copy_of_the_words_of_a_long_string_is_another_string_and_a_clone_is_the_same() {
    let words = "a line that is longer than a short string can hold inside itself, as words are";
    let (first, copy) = (SharedString::from(words.to_string()), SharedString::from(words.to_string()));
    assert!(is_the_same(&first, &first.clone()), "a clone is the very string");
    assert!(!is_the_same(&first, &copy), "a copy of the same words is another string");
    let (short, other_short) = (SharedString::from("short".to_string()), SharedString::from("short".to_string()));
    assert!(is_the_same(&short, &other_short), "the same short words are the same string");
    assert!(!is_the_same(&short, &SharedString::from("shorter".to_string())), "other words are another one");
}

#[test]
fn only_a_text_with_a_line_that_does_not_begin_with_a_letter_is_read_before_it_is_given() {
    for text in ["", "words", "a line *with* `marks`\nand [a link](x)\n\u{43d}\u{430}\u{431}\u{43e}\u{440} \u{441}\u{43b}\u{43e}\u{432}\n\u{65e5}\u{672c}", "Title\n\nbody", "a\r\nb\rc"] {
        assert!(!may_fail(text), "{text:?} opens no block");
    }
    for text in ["- a", "1. a", " a", "\ta", "> a", "# a", "```", "$$", "a | b", "| a |", "\u{a0}a", "\u{1f600}", "a\n\n-\n", "a\r- b", "a\n1) b"] {
        assert!(may_fail(text), "{text:?} may open one");
    }
}

/// Lines that open the containers and the blocks that the library has failed on, and lines of words.
const LINES: &[&str] = &[
    "- ", "* ", "+ ", "1. ", "2) ", "0. ", "> ", ">", "-", "--", "---", "===", "=", "~~~", "```", "$$", "$", "|", "| a | b |", "|---|---|", "-|-", "a||", ":---:", "[a]: b", "[^1]: c", "<script",
    "<pre", "<div>", "</div>", "<!--", "-->", "text", "word", "\\", ":", "x", "y", "    ", "\t", "# h", "- [ ] t", "$x$", "<a@b.c>", "***",
];

/// A document of a few lines, each of one to three of `LINES`, with the line ends that Markdown reads.
fn document(rng: &mut Rng) -> String {
    let mut text = String::new();
    for _ in 0..1 + rng.below(8) {
        for _ in 0..1 + rng.below(3) {
            text.push_str(LINES[rng.below(LINES.len())]);
        }
        text.push_str(["\n", "\n", "\n\n", "\r\n", "\r"][rng.below(5)]);
    }
    text
}

/// How many put-together texts are given to the guard.
const TEXTS: u64 = 4_000;

#[test]
fn no_text_that_is_put_together_from_the_marks_of_markdown_reaches_the_library_to_panic_it() {
    let mut rng = Rng::new(0x6d61_726b);
    let mut set = 0;
    for n in 0..TEXTS {
        let text = document(&mut rng);
        let given = instead(&text);
        set += usize::from(given.is_some());
        let said = given.as_deref().unwrap_or(&text);
        assert!(!library_panics(said), "text #{n}: {text:?} is given as {said:?}, which the library panics on");
    }
    // Among thousands of texts of these lines there are some that it panics on, and the guard has set them (or the library reads all of them now: the test above says so).
    assert!(set > 0 || !HOSTILE.iter().any(|(_, text)| library_panics(text)), "none of {TEXTS} texts was one that the library panics on");
    // A hostile text with lines of any kind before and after it is one all the same.
    for (what, hostile) in HOSTILE {
        if !library_panics(hostile) {
            continue;
        }
        for n in 0..40 {
            let text = format!("{}{hostile}", document(&mut Rng::new(n)));
            let said = instead(&text);
            let said = said.as_deref().unwrap_or(&text);
            assert!(!library_panics(said), "{what}, after text #{n}: {text:?} is given as {said:?}, which the library panics on");
        }
    }
}
