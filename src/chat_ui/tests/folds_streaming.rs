//! What the cut of an answer into folds (`chat_ui/folds.rs`) asks for and keeps while the answer is still being said. The Thread cuts all the words it has again for each piece that comes, so the
//! work is counted in what it asks of the allocator (`testkit::alloc`, the same on every machine) and not in time, and what it keeps is checked at every place that an answer may be cut at,
//! and on text that is not well formed at all: the words of an answer are all still there, in words or in a fold, whatever tag is half said or stands where it should not.

use crate::chat_ui::folds::{Part, may_hold, parts};
use crate::testkit::alloc::{asked_in, peak_of};

/// What `parts` makes of `text`, as words that can be compared: `w` and the words that are words, `f` and the summary, whether it is open, and the words of the body.
fn shape(text: &str) -> Vec<String> {
    parts(text)
        .into_iter()
        .map(|part| match part {
            Part::Words(range) => format!("w {:?}", &text[range]),
            Part::Fold { summary, open, body } => format!("f {summary:?} {} {:?}", if open { "open" } else { "shut" }, &text[body]),
        })
        .collect()
}

/// Whether `cut`, what `parts` made of `text`, keeps all of it: the words run on from where the part before ended and are never empty, each fold is whole markup (up to three spaces, the tag
/// with its attributes, a summary that is whole or none, the body, the closing tag), every place is the start of a character, and the parts end where the text does.
fn kept(text: &str, cut: &[Part]) -> Result<(), String> {
    const CLOSING: &str = "</details>";
    let like = |at: usize, word: &str| text.as_bytes().get(at..at + word.len()).is_some_and(|bytes| bytes.eq_ignore_ascii_case(word.as_bytes()));
    let mut at = 0;
    for (n, part) in cut.iter().enumerate() {
        match part {
            Part::Words(range) => {
                let whole = range.start == at && range.start < range.end && range.end <= text.len();
                if !whole || !text.is_char_boundary(range.start) || !text.is_char_boundary(range.end) {
                    return Err(format!("words {range:?} after {at}"));
                }
                at = range.end;
            }
            Part::Fold { body, .. } => {
                // Where the fold ends is where the words after it begin, and its closing tag is the last ten bytes of it.
                let end = match cut.get(n + 1) {
                    Some(Part::Words(range)) => range.start,
                    _ => body.end + CLOSING.len(),
                };
                if body.start < at || body.start > body.end || end > text.len() || body.end + CLOSING.len() != end || !text.is_char_boundary(body.start) || !text.is_char_boundary(body.end) {
                    return Err(format!("fold body {body:?} in {at}..{end}"));
                }
                if !like(body.end, CLOSING) {
                    return Err(format!("the fold does not end with its tag: {:?}", &text[body.end..end]));
                }
                let head = &text[at..body.start];
                let tag = head.trim_start_matches(' ');
                if head.len() - tag.len() > 3 || !like(at + head.len() - tag.len(), "<details") {
                    return Err(format!("the fold does not begin with its tag: {head:?}"));
                }
                let Some(tag_end) = tag.find('>') else { return Err(format!("the tag has no end: {head:?}")) };
                // What stands between the tag and the body is nothing, or a whole summary.
                let summary = tag[tag_end + 1..].trim_start();
                let whole = summary.len() >= "<summary></summary>".len() && like(body.start - summary.len(), "<summary") && like(body.start - "</summary>".len(), "</summary>");
                if !summary.is_empty() && !whole {
                    return Err(format!("between the tag and the body there is no summary: {summary:?}"));
                }
                at = end;
            }
        }
    }
    if at != text.len() {
        return Err(format!("the parts end at {at} of {}", text.len()));
    }
    Ok(())
}

#[test]
fn a_tag_in_a_span_of_code_after_the_tag_that_closes_a_fold_is_still_there_as_words() {
    let text = "<details>\n<summary>S</summary>\nbody\n</details> then `</details>` again";
    assert_eq!(shape(text), [r#"f "S" shut "\nbody\n""#, r#"w " then `</details>` again""#]);
}

#[test]
fn a_second_closing_tag_on_the_line_that_closes_a_fold_closes_nothing_and_is_words() {
    assert_eq!(
        shape("<details>\n<summary>S</summary>\nbody\n</details> stray </details> after"),
        [r#"f "S" shut "\nbody\n""#, r#"w " stray </details> after""#]
    );
    // A second `<details>` that does not begin its line is no fold, so the first fold ends at its own tag and the rest of the line is words.
    assert_eq!(
        shape("<details><summary>A</summary>a</details> <details><summary>B</summary>b</details>"),
        [r#"f "A" shut "a""#, r#"w " <details><summary>B</summary>b</details>""#]
    );
}

#[test]
fn two_folds_that_end_on_one_line_each_end_at_a_tag_of_their_own() {
    let text = "<details>\n<summary>O</summary>\n<details>\n<summary>I</summary>\nx </details> y </details> z";
    let outer = parts(text);
    let [Part::Fold { summary, body, .. }, Part::Words(after)] = &outer[..] else { panic!("a fold and its words: {outer:?}") };
    assert_eq!((summary.as_str(), &text[after.clone()]), ("O", " z"));
    assert_eq!(&text[body.clone()], "\n<details>\n<summary>I</summary>\nx </details> y ");
    assert_eq!(shape(&text[body.clone()]), [r#"w "\n""#, r#"f "I" shut "\nx ""#, r#"w " y ""#]);
}

#[test]
fn an_answer_that_says_no_details_is_looked_at_for_folds_without_a_request_to_the_allocator() {
    let text = "A line with Vec<Option<String>> and <your-key> in it, and a < b and a <detail> too.\n".repeat(20_000);
    let (said, asked) = asked_in(|| may_hold(&text));
    assert!(!said);
    assert_eq!(asked.requests, 0, "{asked:?}");
}

/// An answer of `lines` short lines that has `folds` closed folds in it, and a `<details>` in a fence so that it is looked at.
fn answer(lines: usize, folds: usize) -> String {
    let mut out = String::from("```html\n<details>\n```\n\n");
    let every = (lines / folds.max(1)).max(1);
    for n in 0..lines {
        if n % every == 0 && n / every < folds {
            out.push_str("<details>\n<summary>Fold</summary>\nin\n</details>\n");
        }
        out.push_str("a b c\n");
    }
    out
}

#[test]
fn what_is_held_while_the_folds_of_an_answer_are_found_does_not_grow_with_its_lines() {
    let (few, many) = (answer(2_000, 20), answer(60_000, 20));
    let (few_parts, small) = peak_of(|| parts(&few).len());
    let (many_parts, large) = peak_of(|| parts(&many).len());
    assert_eq!((few_parts, many_parts), (41, 41), "the same twenty folds, and the words round them");
    // A record of each line of the answer was held while its folds were found: twenty-four bytes for each of the fifty-eight thousand more.
    assert!(large < small + 64 * 1024, "held at most: {small} bytes for 2,000 lines, {large} for 60,000");
}

#[test]
fn a_fence_asks_the_allocator_for_nothing_however_many_an_answer_has() {
    let text = "```html\n<details>\n<summary>S</summary>\n</details>\n```\n\nwords\n\n".repeat(3_000);
    let (cut, asked) = asked_in(|| parts(&text));
    assert_eq!(cut, [Part::Words(0..text.len())], "what a fence holds is no fold");
    assert!(asked.requests <= 8, "a request for each fence would be nine thousand: {asked:?}");
}

/// Answers that say folds and do other things round them, to be cut at every place and checked: a fold in a fold, a tag in a fence, and words that are not ASCII at the ends of lines.
const ANSWERS: [&str; 7] = [
    "Intro.\n\n<details open>\n<summary>Why it fails</summary>\n\nThe body has `code`.\n\n</details>\n\nAfter.",
    "<details>\n<summary>Outer</summary>\nbefore\n<details>\n<summary>Inner</summary>\ninner\n</details>\nafter\n</details>\nEnd.",
    "```html\n<details>\n<summary>S</summary>\n</details>\n```\n<details><summary>T</summary>b</details>\n",
    "Ünï 😀\n<details open>\n<summary>Tïtle 日本 👨‍👩‍👧</summary>\n\nBody e\u{301} 日本語\u{2028}end\n\n</details> after é\n",
    "a\r\n<details>\r\n<summary>S</summary>\r\nbody\r\n</details>\r\nz",
    "<details>\n<summary>S</summary>\nbody\n</details> then `</details>` and </details> more",
    "  <DETAILS>\u{a0}\n<SUMMARY>\u{85}x</SUMMARY>\u{2029}\n日本\n </DETAILS>é\n<details",
];

#[test]
fn every_start_of_an_answer_that_is_being_said_keeps_all_of_its_words() {
    for answer in ANSWERS {
        for cut in (0..=answer.len()).filter(|&at| answer.is_char_boundary(at)) {
            let start = &answer[..cut];
            if let Err(why) = kept(start, &parts(start)) {
                panic!("{why}: the first {cut} bytes of {answer:?}");
            }
        }
    }
}

#[test]
fn text_that_is_not_well_formed_is_kept_whole_in_words_and_folds() {
    // The pieces that a person or an agent may put together in any order: tags that are whole, half said or shut by nothing, fences, spans of code, and the ends of lines of every kind.
    const PIECES: [&str; 32] = [
        "<details>", "<details open>", "<DETAILS OPEN=\"\">", "<details", "</details>", "</DETAILS>", "<summary>", "</summary>", "<summary>Title</summary>", "\n", "\n", "\n", "\r\n", "\r", " ",
        "    ", "text ", "words and `code` ", "`", "``", "`</details>`", "```\n", "```html\n", "~~~\n", "<b>", "é", "日本語", "😀", "e\u{301}", "\u{a0}", "\u{2028}", "<",
    ];
    let mut state = 0x5eed_u64;
    let mut next = move |most: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 33) as usize) % most
    };
    for _ in 0..2_000 {
        let pieces = 5 + next(60);
        let text: String = (0..pieces).map(|_| PIECES[next(PIECES.len())]).collect();
        if let Err(why) = kept(&text, &parts(&text)) {
            panic!("{why}: {text:?}");
        }
    }
}

#[test]
fn the_places_that_a_fold_is_cut_at_are_whole_characters_at_the_ends_of_lines() {
    // A line that begins with a letter is no opener, whatever it says after it.
    let text = "é<details>\n<summary>ü</summary>\n日本語\n</details>😀\nz";
    assert_eq!(parts(text), [Part::Words(0..text.len())]);
    // The line separators that are not `\n` are letters of the line, and are in the body or in the words after the fold as they stood.
    let text = "<details>\u{2028}\n<summary>S</summary>\u{85}\nb\u{a0}\n</details>\u{2029}\nz";
    let cut = parts(text);
    let [Part::Fold { summary, open, body }, Part::Words(after)] = &cut[..] else { panic!("a fold and its words: {cut:?}") };
    assert_eq!((summary.as_str(), *open), ("S", false));
    assert_eq!((&text[body.clone()], &text[after.clone()]), ("\u{85}\nb\u{a0}\n", "\u{2029}\nz"));
    // A line that ends in two characters leaves them in the words round the fold.
    let text = "a\r\n<details>\r\n<summary>日本</summary>\r\n😀\r\n</details>\r\nz";
    let cut = parts(text);
    let [Part::Words(before), Part::Fold { summary, body, .. }, Part::Words(after)] = &cut[..] else { panic!("words, a fold and words: {cut:?}") };
    assert_eq!((&text[before.clone()], summary.as_str(), &text[body.clone()], &text[after.clone()]), ("a\r\n", "日本", "\r\n😀\r\n", "\r\nz"));
}
