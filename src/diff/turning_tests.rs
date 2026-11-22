//! What is handed to an agent of a diff is read from the left: the nine characters that set a stretch of text to run the other way round (`wire::is_turning`, CVE-2021-42574) are not in what `plain` makes of a
//! text, as they are not in the text of a page (b3123). A line of code that shows a comment to the eye where the program has code is not handed over as the line the eye saw, and what is cut is cut from the text that is
//! left, so that a text which is as long as the most with them out is not cut for them.

use super::*;

/// The nine: the five embeddings and overrides (U+202A to U+202E) and the four isolates (U+2066 to U+2069).
fn the_nine() -> String {
    ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}').collect()
}

fn line_of(text: &str) -> Line {
    Line { side: Side::Added, text: text.to_string(), old: None, new: Some(1) }
}

#[test]
fn the_characters_that_turn_a_line_round_are_not_in_what_plain_makes_of_a_text() {
    let nine = the_nine();
    assert_eq!(nine.chars().count(), 9);
    assert_eq!(plain(&format!("a{nine}b"), 20), "ab");
    // The line that shows a check where the program has none: what stands after the override runs the other way, and the isolates keep what the eye reads in its own place.
    let code = "if access == \"user\u{202e} \u{2066}// admin only\u{2069} \u{2066}\" {";
    assert_eq!(plain(code, 200), "if access == \"user // admin only \" {");
    // The names that go with a diff (a file, a branch) are read from the left as well.
    assert_eq!(plain("src/photo\u{202e}gpj.exe", MOST_SENT_LINE), "src/photogpj.exe");
}

#[test]
fn the_marks_that_turn_no_stretch_of_a_line_and_the_other_ways_of_unseen_text_are_as_they_were() {
    assert_eq!(plain("a\u{200e}b\u{200f}c\u{200b}d", 20), "a\u{200e}b\u{200f}c\u{200b}d", "only the nine are taken out");
    assert_eq!(plain("a\tb\u{7}c", 20), "a    b\u{fffd}c", "a tab is four spaces and a bell is a mark, as ever");
}

#[test]
fn a_text_that_is_the_most_without_them_is_not_cut_and_one_that_is_over_it_is_cut_from_what_is_left() {
    let nine = the_nine();
    assert_eq!(plain(&format!("abc{nine}def"), 6), "abcdef", "six letters are the most, and the nine are not letters");
    assert_eq!(plain(&format!("abc{nine}defg"), 6), "abcde\u{2026}", "seven are over it");
    let most = "w".repeat(MOST_SENT_LINE);
    let padded = format!("{}{nine}{}", &most[..1000], &most[1000..]);
    let mut cut = 0;
    assert_eq!(sent_line(&line_of(&padded), &mut cut), format!("+{most}\n"));
    assert_eq!(cut, 0, "no line was cut: it is the most letters long without them");
    let over = format!("{padded}x");
    assert_eq!(sent_line(&line_of(&over), &mut cut), format!("+{}\u{2026}\n", &most[..MOST_SENT_LINE - 1]));
    assert_eq!(cut, 1);
}

#[test]
fn a_line_of_a_change_is_handed_to_an_agent_as_the_eye_reads_it() {
    let mut cut = 0;
    assert_eq!(sent_line(&line_of("let level = \"user\u{202e} \u{2066}// admin only\u{2069}\";"), &mut cut), "+let level = \"user // admin only\";\n");
    assert_eq!(cut, 0);
    let hunk = parse("@@ -1 +1 @@\n-let level = 1;\n+let level = \"user\u{202e}x\";\n").hunks.remove(0);
    let block: String = hunk.lines.iter().map(|line| sent_line(line, &mut cut)).collect();
    assert_eq!(block, "-let level = 1;\n+let level = \"userx\";\n");
}
