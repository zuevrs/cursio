//! Lines of code and the blank lines between them, as a drag over them is copied: the lines that were picked come back as they were written, with the way in of each, the tab, the line that holds only blanks and
//! the break of a Windows file, and nothing round them but what the bar takes off (the blank lines above, the blanks at the end). The answers come from `by_lines`, which reads the source a line at a time and shares
//! nothing with the trim of the bar or with the pick.

use super::*;

/// A message of his with a block of code in it: a fence, a blank line, a line that holds only blanks, a tab, and prose before and after.
const SOURCE: &str = "Fix this:\n\n```rust\nfn main() {\n    let x = 1;\n\n    \n\tif x > 0 {\n\t\treturn;\n\t}\n}\n```\n\nand then the tests.\n";

fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
    HisPick::new(0, text.to_string().into(), anchor, cursor, false)
}

/// Where each line of `text` begins and where its words end (before its break, `\n` or `\r\n`), and where its break ends.
fn lines_of(text: &str) -> Vec<(usize, usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let end = text[start..].find('\n').map_or(text.len(), |at| start + at + 1);
        let words_end = text[start..end].trim_end_matches(['\n', '\r']).len() + start;
        lines.push((start, words_end, end));
        start = end;
    }
    lines
}

/// What the bar is to give for the lines `first` to `last` of `text` that were picked from the start of the first to the end of the last: the lines as they were, less the blank lines at the top, less the blanks
/// at the end; and where only one line has words, those words alone, without the way in that they stood in.
fn by_lines(text: &str, first: usize, last: usize) -> Option<String> {
    let lines = lines_of(text);
    let chosen = &lines[first..=last];
    let has_words = |line: &(usize, usize, usize)| !text[line.0..line.1].trim().is_empty();
    let top = chosen.iter().position(has_words)?;
    let bottom = chosen.iter().rposition(has_words)?;
    let kept = &text[chosen[top].0..chosen[bottom].1];
    Some(if top == bottom { kept.trim().to_string() } else { kept.trim_end().to_string() })
}

/// The same source with the breaks of a Windows file.
fn windows() -> String {
    SOURCE.replace('\n', "\r\n")
}

#[test]
fn lines_that_were_picked_whole_come_back_as_they_were_written_whatever_the_lines_and_whichever_end_the_pick_began_at() {
    for (name, text) in [("unix", SOURCE.to_string()), ("windows", windows())] {
        let lines = lines_of(&text);
        let mut compared = 0;
        for first in 0..lines.len() {
            for last in first..lines.len() {
                let want = by_lines(&text, first, last);
                // From the start of the first line to the end of the last, with its break and without it, and the same drag the other way.
                for end in [lines[last].1, lines[last].2] {
                    let start = lines[first].0;
                    for (anchor, cursor) in [(start, end), (end, start)] {
                        let held = pick(&text, anchor, cursor);
                        assert_eq!(held.words(), &text[start..end], "{name}: the pick of lines {first} to {last} is the source's own bytes");
                        assert_eq!(words(held.words()), want, "{name}: the bar over lines {first} to {last} (picked from {anchor} to {cursor})");
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 400, "{name}: a good many ranges of lines were compared: {compared}");
    }
}

#[test]
fn a_drag_that_began_inside_the_way_in_of_a_line_has_the_part_of_it_that_was_picked() {
    // The pointer let go of the press two places into the four blanks of `    let x = 1;`: what is copied is what was picked, two blanks and the lines under, with their own way in.
    let at = SOURCE.find("    let x").unwrap() + 2;
    let end = SOURCE.find("\t}\n}").unwrap() + 3;
    assert_eq!(words(pick(SOURCE, at, end).words()).as_deref(), Some("  let x = 1;\n\n    \n\tif x > 0 {\n\t\treturn;\n\t}"));
}

#[test]
fn a_blank_line_inside_the_lines_is_kept_to_the_byte_and_the_ones_round_them_are_not() {
    let selected = "\n\n  \n\ta();\n\n  \n\t\n\tb();\n\n\n";
    assert_eq!(words(selected).as_deref(), Some("\ta();\n\n  \n\t\n\tb();"), "a line of two blanks and a line of one tab stay between the lines of code");
    assert_eq!(words("a();\n\n\n\nb();").as_deref(), Some("a();\n\n\n\nb();"), "four breaks are three blank lines");
    assert_eq!(words("a();\r\n\r\n\r\nb();\r\n").as_deref(), Some("a();\r\n\r\n\r\nb();"), "and a Windows file keeps its breaks");
}

#[test]
fn lines_that_are_all_blank_give_no_bar() {
    for selected in ["\n", "\n\n\n", "  \n\t\n  ", "\r\n\r\n", "\u{2003}\n\u{3000}\n"] {
        assert_eq!(words(selected), None, "{selected:?}");
    }
}

#[test]
fn the_fence_of_a_block_is_text_like_any_other_when_it_is_picked() {
    let fenced = "```rust\nfn main() {}\n```";
    assert_eq!(words(fenced).as_deref(), Some(fenced));
    assert_eq!(words(&format!("\n{fenced}\n\n")).as_deref(), Some(fenced));
    // A pick that ends inside the closing fence is what was picked of it: the bar does not finish the fence.
    let inside = SOURCE.find("```\n\nand").unwrap() + 2;
    let from = SOURCE.find("}\n```").unwrap();
    assert_eq!(words(pick(SOURCE, from, inside).words()).as_deref(), Some("}\n``"));
}

#[test]
fn what_the_bar_gives_is_what_it_gives_again_when_it_is_asked_of_its_own_words() {
    // The words of a pick are trimmed for every frame that the bar is up, and a Quote or a Copy asks again of what it holds: a second trim takes nothing more off.
    let mut texts: Vec<String> = vec![SOURCE.to_string(), windows(), "\n\n   one phrase  \n".to_string(), "  \t\n  a\n    b\n\n".to_string(), " \u{301}x\ny ".to_string()];
    texts.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text));
    for text in texts {
        if let Some(once) = words(&text) {
            assert_eq!(words(&once).as_deref(), Some(once.as_str()), "{text:?}");
        }
    }
}

#[test]
fn prose_and_a_short_phrase_are_copied_as_they_always_were() {
    assert_eq!(words("and then the tests.\n").as_deref(), Some("and then the tests."));
    assert_eq!(words("  and then the tests.  ").as_deref(), Some("and then the tests."), "a phrase is its words alone");
    assert_eq!(words("Fix this:\n\n```rust").as_deref(), Some("Fix this:\n\n```rust"), "a blank line between two lines of words is one of them");
}
