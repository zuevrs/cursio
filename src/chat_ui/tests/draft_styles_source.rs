//! What the reading of a draft (`draft_styles`) leaves as it was typed. The field's text is the Markdown that is sent, so what a person wrote by hand (code, a path with stars in it, a link
//! that is not finished) keeps every character it has, a mark is read the way the text view of the Thread reads it (the `markdown` library) when the draft is sent, and the words that are
//! selected and copied are the Markdown itself.

use crate::chat_ui::draft_styles::{Look, MOST, Styled};
use crate::chat_ui::prompt_marks::{Mark, active, found_in};
use crate::testkit::mutate::thread_cpu_time;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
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
