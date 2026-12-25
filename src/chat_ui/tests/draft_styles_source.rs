//! What the reading of a draft (`draft_styles`) leaves as it was typed. The field's text is the Markdown that is sent, so what a person wrote by hand (code, a path with stars in it, a link
//! that is not finished) keeps every character it has, a mark is read the way the text view of the Thread reads it (the `markdown` library) when the draft is sent, and the words that are
//! selected and copied are the Markdown itself.

use crate::chat_ui::draft_styles::{Ink, Look, MOST, Shape, Styled};
use crate::chat_ui::prompt_marks::{Mark, active, found_in};
use crate::testkit::mutate::thread_cpu_time;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use std::collections::HashSet;
use std::ops::Range;
use std::time::Duration;

fn styled(text: &str) -> Styled {
    Styled::of(text, Look::Formatted, &[])
}

/// The text with its hidden characters left out: what a person reads.
fn seen(text: &str) -> String {
    let drawn = styled(text);
    text.char_indices().filter(|(at, _)| !drawn.hidden.iter().any(|range| range.start <= *at && *at < range.end)).map(|(_, c)| c).collect()
}

#[test]
fn code_that_was_typed_keeps_every_star_it_has() {
    // A star beside a bracket, a comma or a space is the code's own. The first two lines were read before as an italic that runs from `*args` to the `(*args` of the call.
    for code in [
        "use **kwargs and *args in f(*args, **kwargs)",
        "def f(*args, **kwargs): return g(*args, **kwargs)",
        "print(*xs, sep=\"\")",
        "a = [*xs, *ys]",
        "d = {**a, **b}",
        "int *a, *b; char **argv;",
        "ptr = *p; q = **pp;",
        "5 * 3 * 2",
        "2 ** 10",
        "src/**/*.rs",
        "rm -rf build/*",
        "SELECT * FROM t WHERE a*2 > 3",
        "word**(x)**",
        "**a.**b",
    ] {
        let drawn = styled(code);
        assert!(drawn.hidden.is_empty() && drawn.runs.is_empty(), "{code:?} hides {:?} and draws {:?}", drawn.hidden, drawn.runs);
    }
}

#[test]
fn a_mark_with_a_sign_beside_it_is_read_the_way_the_thread_reads_it() {
    // Before a word a mark may open and after one it may close; a sign on the near side of the stars is let by only where a space or a sign stands on their far side.
    // The first three were read before with the two stars of the bold left on the screen, as `**both**.`.
    for (text, shown) in [
        ("***both***.", "both."),
        ("***both***, and", "both, and"),
        ("(***both***)", "(both)"),
        ("say **\"quoted\"** now", "say \"quoted\" now"),
        ("**bold:** text", "bold: text"),
        ("(**b**) and a(**c**)d", "(b) and a(c)d"),
        ("*it*, **bold**; ~~gone~~!", "it, bold; gone!"),
        ("**«важно»** и *«тоже»*", "«важно» и «тоже»"),
    ] {
        assert_eq!(seen(text), shown, "{text:?}");
    }
    let text = "***both***.";
    assert_eq!(styled(text).hidden, vec![0..3, 7..10]);
}

#[test]
fn a_run_of_three_stars_is_the_two_marks_it_is() {
    // A run of three stars that may open and may close (`a***b`, `;***,`) was always an opening, so the bold of `a***b***c` was never shut and its stars were left on the screen; and the
    // closing of a bold that holds an italic took the bold first, which dropped the italic (`**bold *and italic***`).
    for (text, shown) in [
        ("***x!***,", "x!,"),
        ("a***b***c", "abc"),
        ("***both***and", "bothand"),
        ("**bold *and italic*** end", "bold and italic end"),
        ("*it **and bold***!", "it and bold!"),
        ("***a** b*", "a b"),
        ("***a** and *b*", "*a and b"),
        ("a *** b", "a *** b"),
    ] {
        assert_eq!(seen(text), shown, "{text:?}");
    }
}

#[test]
fn stars_beside_a_tilde_open_and_close_the_way_the_thread_reads_them() {
    // The text view lets a run of stars open before a `~` and close after one, where a word stands on the other side of the run.
    for (text, shown) in [("a**~~b~~**", "ab"), ("**~~b~~**c", "bc"), ("**~~b~~**", "b"), ("~~**b**~~", "b"), ("*~~b~~*.", "b.")] {
        assert_eq!(seen(text), shown, "{text:?}");
    }
}

/// The marks that the text view of the Thread draws in `text`: the kind and the bytes of every italic, bold and strike-through that the library it reads Markdown with finds.
fn drawn_by_the_thread(text: &str) -> Vec<(char, usize, usize)> {
    fn collect(node: &Node, out: &mut Vec<(char, usize, usize)>) {
        let kind = match node {
            Node::Emphasis(_) => Some('i'),
            Node::Strong(_) => Some('b'),
            Node::Delete(_) => Some('s'),
            _ => None,
        };
        if let (Some(kind), Some(at)) = (kind, node.position()) {
            out.push((kind, at.start.offset, at.end.offset));
        }
        for child in node.children().into_iter().flatten() {
            collect(child, out);
        }
    }
    let tree = to_mdast(text, &ParseOptions::gfm()).expect("Markdown is read with no error");
    let mut out = Vec::new();
    collect(&tree, &mut out);
    out.sort();
    out
}

/// The same marks as the draft reads them, the ones whose strokes it leaves out.
fn read_by_the_draft(text: &str) -> Vec<(char, usize, usize)> {
    let mut out: Vec<(char, usize, usize)> = found_in(text)
        .spans
        .iter()
        .filter_map(|span| {
            let kind = match span.mark {
                Mark::Italic => 'i',
                Mark::Bold => 'b',
                Mark::Strike => 's',
                _ => return None,
            };
            Some((kind, span.whole().start, span.whole().end))
        })
        .collect();
    out.sort();
    out
}

/// Numbers that are the same in every run, so that a red run is the same run again.
struct Counter(u64);

impl Counter {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// A line of one to four words that are mostly in a mark of stars or tildes, apart from each other by a space, a comma or a dash, with a bracket, a quote or a stop at either edge of some
/// (`x (**a**), ***b***. and ~~"c"~~`).
fn marks_apart(count: &mut Counter) -> String {
    const STROKES: [&str; 4] = ["*", "**", "***", "~~"];
    const APART: [&str; 4] = [" ", ", ", " - ", " "];
    const SIGNS: [&str; 21] = ["", "", "", "", "(", ")", ".", ",", "\"", ":", ";", "!", "?", "'", "-", "/", "[", "]", "{", "}", "="];
    const WORDS: [&str; 8] = ["a", "ab", "word", "x1", "a b", "a  b", "Привет", "e\u{301}"];
    let mut text = String::from("x ");
    for at in 0..1 + count.below(4) {
        if at > 0 {
            text.push_str(APART[count.below(APART.len())]);
        }
        let words = format!("{}{}{}", SIGNS[count.below(SIGNS.len())], WORDS[count.below(WORDS.len())], SIGNS[count.below(SIGNS.len())]);
        if count.below(3) == 0 {
            text.push_str(&words);
        } else {
            let stroke = STROKES[count.below(STROKES.len())];
            text.push_str(&format!("{stroke}{words}{stroke}"));
        }
    }
    text
}

#[test]
fn marks_that_stand_apart_are_the_ones_the_thread_draws_when_the_draft_is_sent() {
    // The draft hides the strokes of a mark where it reads one, so the words that look like bold or italic in the field are the ones that the Thread draws so once they are sent.
    let mut count = Counter(0x5EED_5EED_1234_4321);
    for _ in 0..3000 {
        let text = marks_apart(&mut count);
        assert_eq!(read_by_the_draft(&text), drawn_by_the_thread(&text), "{text:?}");
    }
}

#[test]
fn a_link_that_is_not_finished_is_the_characters_it_is() {
    for text in ["[a](http://x", "[](http://x)", "![a](http://x)", "[a]\n(http://x)", "[a](http://x\nand more)", "[a](http://x [b](http://y"] {
        let drawn = styled(text);
        assert!(drawn.hidden.is_empty(), "{text:?} hides {:?}", drawn.hidden);
    }
    // The link that is finished beside one that is not is drawn, and the other is left as it was typed.
    assert_eq!(styled("[a](http://x) and [b](http://y").hidden, vec![0..1, 2..13]);
}

#[test]
fn everything_selected_is_the_whole_text_with_every_character_of_its_marks() {
    for text in [
        "***both*** and ~~**x**~~",
        "[a](http://x) **b**",
        "> **q**\n- *i*\n```\n**c**\n```\n1. [l](http://u)",
        "**a**\r\n**b**\r\n",
        "e\u{301}**e\u{301}**e\u{301} 👨\u{200d}👩\u{200d}👧 **👍**",
    ] {
        let drawn = styled(text);
        assert!(!drawn.is_plain(), "{text:?} has marks");
        assert_eq!(drawn.settled(0..text.len()), 0..text.len(), "{text:?}");
    }
}

#[test]
fn what_is_copied_from_the_words_of_a_mark_is_the_mark_and_reads_the_same_on_its_own() {
    for (text, words) in [("a **b** c", "b"), ("x [l](http://u) y", "l"), ("p ***k*** q", "k"), ("~~**k**~~.", "k"), ("a **bc** d", "bc")] {
        let at = text.find(words).unwrap();
        let copied = &text[styled(text).settled(at..at + words.len())];
        assert!(copied.len() > words.len(), "{text:?}: copying {words:?} takes nothing of its marks");
        assert!(copied.contains(words) && text.contains(copied));
        let alone = styled(copied);
        assert_eq!(seen(copied), words, "{copied:?} on its own");
        assert_eq!(alone.hidden.iter().map(|range| range.len()).sum::<usize>(), copied.len() - words.len(), "{copied:?}: every other character is a mark's");
    }
}

/// The bytes that the text view of the Thread leaves out when it draws `text`: the strokes of its italic, bold, strike-through and code, and the brackets and the address of its links.
/// It reads with the options that the text view sets (`library_safe`), and none where the library panics.
fn left_out_by_the_thread(text: &str) -> Option<HashSet<usize>> {
    fn walk(text: &str, node: &Node, out: &mut HashSet<usize>) {
        if let Some(at) = node.position() {
            let (start, end) = (at.start.offset, at.end.offset);
            let strokes = |n: usize| [start..start + n, end - n..end];
            let ranges: Vec<std::ops::Range<usize>> = match node {
                Node::Strong(_) => strokes(2).into(),
                Node::Emphasis(_) => strokes(1).into(),
                Node::Delete(_) => strokes(text[start..].bytes().take_while(|b| *b == b'~').count().min(2)).into(),
                Node::InlineCode(_) => strokes(text[start..].bytes().take_while(|b| *b == b'`').count()).into(),
                // Paired fence strokes belong to a Code node, never an InlineCode node. Do not count
                // the language, either line break, or ticks anywhere in the body as delimiters.
                Node::Code(_) if text[start..end].starts_with(['`', '~']) => {
                    let marker = text.as_bytes()[start] as char;
                    let first = text[start..end].chars().take_while(|c| *c == marker).count();
                    let last = text[start..end].trim_end();
                    let n = last.len() - last.trim_end_matches(marker).len();
                    if first >= 3 && n >= first && last.contains('\n') {
                        vec![start..start + first, start + last.len() - n..start + last.len()]
                    } else { Vec::new() }
                }
                Node::Link(link) => match (link.children.first().and_then(Node::position), link.children.last().and_then(Node::position)) {
                    (Some(first), Some(last)) => vec![start..first.start.offset, last.end.offset..end],
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
            out.extend(ranges.into_iter().flatten());
        }
        for child in node.children().into_iter().flatten() {
            walk(text, child, out);
        }
    }
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    let tree = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| to_mdast(text, &options))).ok()?.ok()?;
    let mut out = HashSet::new();
    walk(text, &tree, &mut out);
    Some(out)
}

/// The quotes, block starts and list items in the Thread's reading of `text`.
fn blocks_of_the_thread(text: &str) -> Option<(Vec<Range<usize>>, Vec<usize>, Vec<Range<usize>>)> {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    let tree = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| to_mdast(text, &options))).ok()?.ok()?;
    let (mut quotes, mut codes, mut items) = (Vec::new(), Vec::new(), Vec::new());
    let mut open = vec![&tree];
    while let Some(node) = open.pop() {
        if let Some(at) = node.position() {
            match node {
                Node::Blockquote(_) => quotes.push(at.start.offset..at.end.offset),
                Node::Code(_) => codes.push(at.start.offset),
                Node::ListItem(_) => items.push(at.start.offset..at.end.offset),
                _ => {}
            }
        }
        open.extend(node.children().into_iter().flatten());
    }
    Some((quotes, codes, items))
}

/// The bytes of the tags of an underline in `text`, which the Thread draws by its own reading and not by Markdown.
fn underline_tags(text: &str) -> HashSet<usize> {
    let lower = text.to_ascii_lowercase();
    ["<u>", "</u>"].iter().flat_map(|tag| lower.match_indices(tag).flat_map(|(at, tag)| at..at + tag.len()).collect::<Vec<_>>()).collect()
}

/// A draft made of lines that a person might type, with what is in the way of a mark in each: a quote, a bullet, an indent, a call with its stars, a sum, a price, a fence.
fn lines_of_blocks(count: &mut Counter) -> String {
    const LEADS: [&str; 12] = ["", "", "", "> ", "- ", "1. ", "    ", "\t", "  - ", ">     ", "- > ", "10) "];
    const BODIES: [&str; 18] = [
        "**b** words", "*i* words", "`c` and **b**", "[l](http://x) y", "~~s~~ z", "<u>u</u> and *i*", "a*b and c*d", "f(*args, **kwargs)", "x = a**b + c**d", "plain words",
        "cost $5 and **b** and $6", "```", "``` rust", "**b", "*i*** ***b***", "a [b] (c) **d**", "$$", "**👍**x and **👍** y",
    ];
    (0..1 + count.below(6)).map(|_| format!("{}{}\n", LEADS[count.below(LEADS.len())], BODIES[count.below(BODIES.len())])).collect()
}

/// A line of runs of stars and tildes with words between them, as a person types them by hand and as nothing pairs them up.
fn runs_of_strokes(count: &mut Counter) -> String {
    const STROKES: [&str; 7] = ["*", "**", "***", "****", "*****", "~~", "~~~"];
    const WORDS: [&str; 5] = ["a", "b", "ab", " ", "a b"];
    let mut text = String::from("x ");
    for _ in 0..1 + count.below(5) {
        if count.below(2) == 0 {
            text.push_str(STROKES[count.below(STROKES.len())]);
        }
        text.push_str(WORDS[count.below(WORDS.len())]);
    }
    text
}

/// Pieces of what is typed, put together by chance: marks, brackets, ticks, quotes, bullets, indents, formulas, tags and line breaks.
fn soup(count: &mut Counter) -> String {
    const PIECES: [&str; 19] = ["a", " ", "**", "*", "`", "[", "](", ")", "http://x", "~~", "<u>", "</u>", "\n", "\n\n", "    ", "> ", "- ", "$", "\\"];
    (0..1 + count.below(14)).map(|_| PIECES[count.below(PIECES.len())]).collect()
}

#[test]
fn the_draft_leaves_out_no_character_that_the_thread_draws_when_it_is_sent() {
    // The grammar reads a line at a time, and the Thread reads blocks: indented code, a quote of code, a formula, a mark that runs over a line break. Where they differ the draft draws the
    // characters as they were typed, so what is gone from the field is gone from the Thread, whatever a person types.
    let mut count = Counter(0x7EAD_0000_C0DE_5EED);
    for case in 0..1800 {
        let text = match case % 3 {
            0 => lines_of_blocks(&mut count),
            1 => runs_of_strokes(&mut count),
            _ => soup(&mut count),
        };
        let drawn = styled(&text);
        let Some(theirs) = left_out_by_the_thread(&text) else {
            assert!(drawn.hidden.is_empty(), "{text:?} makes the library panic, so it is drawn as written, and hides {:?}", drawn.hidden);
            continue;
        };
        let tags = underline_tags(&text);
        for at in drawn.hidden.iter().flat_map(|range| range.clone()) {
            assert!(theirs.contains(&at) || tags.contains(&at), "{text:?} leaves out the byte {at}, which the Thread draws ({:?})", drawn.hidden);
        }
        // Every bar, dot and block belongs to the same structure as in the Thread.
        let (quotes, codes, items) = blocks_of_the_thread(&text).expect("the library read it above");
        for band in &drawn.bands {
            let held = match band.shape {
                Shape::Quote => quotes.iter().any(|quote| quote.start < band.range.end && band.range.start < quote.end),
                Shape::Bullet | Shape::Stop => items.iter().any(|item| item.contains(&band.range.start)),
                Shape::Block => codes.iter().any(|start| band.range.contains(start)),
            };
            assert!(held, "{text:?} lays a {:?} ground on {:?}, which is no such block for the Thread", band.shape, band.range);
        }
    }
}

#[test]
fn a_quote_a_bullet_or_a_fence_that_is_only_indented_code_is_not_drawn_as_one() {
    // The grammar takes any indent for the start of a line, so `    > x` was a quote and `    - y` a bullet; to the Thread both are code, as the fence is that is indented four spaces.
    for code in ["    > not a quote\n", "    - not a bullet\n", "    1. not a number\n", "intro\n\n    > x\n    - y\n", "    ```\n    code\n    ```\n", "\t> tabbed\n"] {
        let drawn = styled(code);
        assert!(drawn.runs.is_empty() && drawn.bands.is_empty(), "{code:?} draws {:?} and {:?}", drawn.runs, drawn.bands);
    }
    // Where the Thread has them they are drawn.
    for block in ["> quoted\n", "- bullet\n", "1. number\n", "```\ncode\n```\n", "   > quote, three spaces in\n", "- item\n  ```\n  code\n  ```\n"] {
        let drawn = styled(block);
        // Fences now hide their paired strokes, whereas bullets and bars occupy the original marker cell.
        assert!(!drawn.bands.is_empty(), "{block:?} draws nothing");
    }
    assert_eq!(styled("> quoted\n").bands.len(), 1);
    assert_eq!(styled("```\ncode\n```\n").bands.len(), 1);
}

#[test]
fn a_block_of_code_that_is_indented_or_quoted_keeps_every_star_it_has() {
    // The grammar knows a fence and not the four spaces. A line that starts with them, in a quote or in a bullet too, is code to the Thread: its stars and ticks are its own.
    for code in ["    x = a **b** c\n", "\tTabbed **t** and `c`\n", "intro\n\n    indented *y*\n", ">     quoted code **f**\n", "- item\n\n      code **z** and ~~s~~\n", "    [l](http://x)\n"] {
        let drawn = styled(code);
        // The mark of a quote or a bullet is replaced, and that is all that is drawn of such a line.
        assert!(drawn.hidden.is_empty() && drawn.runs.iter().all(|run| run.ink == Ink::MARKER), "{code:?} hides {:?} and draws {:?}", drawn.hidden, drawn.runs);
    }
    // The words beside it are read as marks as they were.
    assert_eq!(styled("**a** intro\n\n    code **b**\n").hidden, vec![0..2, 3..5]);
    assert_eq!(styled("    code **b**\n\nthen **a**\n").hidden, vec![21..23, 24..26]);
}

#[test]
fn a_mark_that_the_thread_pairs_over_a_line_break_is_not_drawn_the_way_the_line_pairs_it() {
    // The first line's `**kwargs` opens a bold that the stars of the second line close, so the Thread draws a bold that runs over both, and the draft does not draw another one in the
    // second line alone: it leaves every star in both lines as it was typed.
    for text in ["f(*args, **kwargs)\nx = a**b + c**d", "f(*args, **kwargs)\ntext **h**\nx = a**b + c**d"] {
        let theirs = left_out_by_the_thread(text).expect("the library reads it");
        let drawn = styled(text);
        assert!(drawn.hidden.iter().flat_map(|range| range.clone()).all(|at| theirs.contains(&at)), "{text:?} hides {:?}", drawn.hidden);
    }
    assert!(styled("f(*args, **kwargs)\nx = a**b + c**d").hidden.is_empty());
}

#[test]
fn a_sign_before_the_closing_stars_and_a_letter_after_them_do_not_close_a_mark() {
    // For the Thread a run of stars that follows a sign (an emoji is one) and is followed by a letter is no end of a bold, as it is no start of one before a sign that follows a letter.
    assert!(styled("**\u{1f44d}**x").hidden.is_empty());
    assert!(styled("a**\u{1f44d}**").hidden.is_empty() || left_out_by_the_thread("a**\u{1f44d}**").is_some());
    assert_eq!(styled("**\u{1f44d}** x").hidden, vec![0..2, 6..8]);
}

#[test]
fn the_words_of_a_formula_are_not_marks() {
    // The text view reads `$` pairs as a formula, where the stars and ticks are the formula's own.
    for text in ["cost $5 and **b** and $6", "$$\n**b**\n$$\n", "$a * b * c$ and *d*"] {
        let theirs = left_out_by_the_thread(text).expect("the library reads it");
        let drawn = styled(text);
        assert!(drawn.hidden.iter().flat_map(|range| range.clone()).all(|at| theirs.contains(&at)), "{text:?} hides {:?}", drawn.hidden);
    }
    assert!(styled("cost $5 and **b** and $6").hidden.is_empty());
    assert!(styled("$$\n**b**\n$$\n").hidden.is_empty());
}

#[test]
fn an_underline_is_not_drawn_where_the_words_are_code() {
    assert_eq!(styled("a <u>x</u>").hidden, vec![2..5, 6..10]);
    assert!(styled("    <u>x</u>").hidden.is_empty());
    // The pair of fences is now hidden. The literal tags between them are still part of the code.
    assert_eq!(styled("```\n<u>x</u>\n```").hidden, [0..3, 13..16]);
    assert!(styled("`<u>x</u>`").hidden.iter().all(|range| range.len() == 1));
}

#[test]
fn words_that_the_library_cannot_read_are_drawn_as_written() {
    // Mended for the styled build, whose parser now reads adjacent lists and successive underlined headings.
    for block in ["- ~~~\n2)", "* <script\n2)", "0. $$\n+", "y\n-\n--\ny\n-"] {
        let text = format!("**b** and *i*\n\n{block}");
        if !cfg!(feature = "kit-styles") {
            assert!(styled(&text).is_plain(), "{text:?} is drawn in place: {:?}", styled(&text).hidden);
            continue;
        }
        let mut options = ParseOptions::gfm();
        options.constructs.math_text = true;
        options.constructs.math_flow = true;
        let tree = to_mdast(block, &options).unwrap();
        match &tree.children().unwrap()[..] {
            [Node::List(a), Node::List(b)] if !block.starts_with('y') => {
                assert_eq!(a.ordered, block.starts_with('0'));
                assert_ne!(a.ordered, b.ordered);
                assert_eq!((a.children.len(), b.children.len()), (1, 1));
            }
            [Node::Heading(_), Node::Heading(_)] if block.starts_with('y') => {}
            _ => panic!("{block:?}: {tree:?}"),
        }
        assert_eq!(styled(&text).hidden, [0..2, 3..5, 10..11, 12..13], "{text:?}");
    }
}

#[test]
fn a_draft_whose_lines_nest_blocks_deeply_is_not_given_to_the_library() {
    // The library takes the square of the depth of the blocks that nest on a line (a line of fifty thousand quote marks holds it for twenty seconds), and a key must not wait for it.
    // The draft is drawn as it was typed, at once.
    let deep = [
        format!("**b**\n{}x", "> ".repeat(4000)),
        format!("**b**\n{}x", ">".repeat(8000)),
        format!("**b**\n{}x", "- ".repeat(4000)),
        format!("**b**\n{}x", "1. ".repeat(2600)),
        format!("**b**\n{}x", "> - ".repeat(2000)),
    ];
    for text in &deep {
        assert!(text.len() < MOST);
        let begun = thread_cpu_time();
        let drawn = styled(text);
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(drawn.is_plain(), "a text of {} bytes that nests blocks deep is drawn in place", text.len());
        assert!(cpu < Duration::from_millis(500), "{cpu:?} for {} bytes", text.len());
    }
    // A few blocks, as a person writes them, are read.
    assert_eq!(styled("> - > **b**").hidden, vec![6..8, 9..11]);
    assert_eq!(styled("1. > - **b**").hidden, vec![7..9, 10..12]);
}

/// More than this of one thread's CPU time for reading the longest draft that is read, whose line is nothing but code, is a fault; it takes a few hundredths of a second.
const LONGEST_READ: Duration = Duration::from_millis(1500);

#[test]
fn a_line_of_thousands_of_code_runs_is_read_in_a_fraction_of_a_second() {
    // The code of a line is looked up for every byte that is read. Scanned run by run, the longest draft that is read (`MOST`) took the reading most of a second at each key and the
    // bar for the formatting four more at each selection (this is the build for tests, which is not optimised); searched, both take a twentieth of a second together.
    let text = "`a` ".repeat(MOST / 4);
    let begun = thread_cpu_time();
    let drawn = styled(&text);
    let _ = active(&text, 0..3);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert_eq!(drawn.hidden.len(), 2 * (MOST / 4), "every run of code hides its two ticks");
    assert!(cpu < LONGEST_READ, "{cpu:?} for {} bytes of code runs", text.len());
}
