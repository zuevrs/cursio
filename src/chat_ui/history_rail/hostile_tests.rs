//! Text that is not ASCII, put through what makes a row of the strip of messages, and the numbers of its window put through every count (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_words_of_a_row_of_the_strip_are_two_lines_on_one_line_in_so_many_letters() {
    hostile::each_cut(0, |text, _| {
        // A long line is four cuts of letters and has more words than the cut keeps, however many blanks the text is made of (a text of blanks has no words at all).
        let long = hostile::long_of(text, WORDS * 4);
        assert!(text.trim().is_empty() || long.split_whitespace().collect::<Vec<_>>().join(" ").chars().count() > WORDS, "{text:?} made a line that is not longer than the cut");
        for said in [text.to_string(), format!("{text}\n\n{text}\n{text}"), long] {
            let out = two_lines(&said);
            assert!(out.chars().count() <= WORDS && !out.contains('\n'), "{} letters", out.chars().count());
            // One line of words is the start of the text and is cut where a cluster ends (two lines have a dot of ours between them).
            if !said.contains('\n') {
                hostile::assert_cut_whole(&said, WORDS, &out);
            }
        }
    });
}

#[test]
fn the_window_of_the_strip_is_inside_the_messages_whatever_the_numbers_are() {
    for count in 0..40 {
        for fit in 0..14 {
            let size = window::size(count, fit);
            assert!(size <= count && size <= fit, "{count} messages, room for {fit}: {size}");
            for start in 0..count + 3 {
                for anchor in 0..count + 3 {
                    let at = window::follow(start, size, count, anchor);
                    assert!(at + size <= count.max(size), "{count} messages, {size} ticks, from {start}, to {anchor}: begins at {at}");
                    if count > 0 && size > 0 {
                        let anchor = anchor.min(count - 1);
                        assert!((at..at + size).contains(&anchor), "the message that is followed is a tick: {at}+{size} of {count}, {anchor}");
                    }
                }
                for ticks in [isize::MIN, -1000, -1, 0, 1, 1000, isize::MAX] {
                    assert!(window::moved(start, size, count, ticks) + size <= count.max(size));
                }
            }
        }
    }
    for height in [f32::NAN, f32::NEG_INFINITY, -50.0, 0.0, 0.5, 1e9, f32::INFINITY] {
        let _ = fit_most(height);
    }
    for by in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30] {
        let (ticks, left) = window::wheel_ticks(3.0, by);
        assert!(left.is_finite() || ticks == 0, "{by}");
    }
}

/// What a message is made of, in the shapes that a row reads its words from: the one list that the length and the cluster at the cut are both
/// asked of.
fn markdown_shapes(text: &str) -> Vec<String> {
    vec![
        text.to_string(),
        format!("# {text}\n\n{text}"),
        format!("```\n{text}\n```\n{text}"),
        format!("{text}\n\n```rust\n{text}"),
        format!("- {text}\n- {text}"),
        format!("12. {text}\n13) {text}"),
        format!("> {text}"),
        format!("**{text}** and _{text}_ and `{text}`"),
        format!("[{text}]({text}) ![{text}]({text})"),
        format!("| {text} | {text} |\n|---|---|\n| {text} | {text} |"),
        // As long as two reads (`READ` letters of an answer are read), not two hundred copies of a text that is a thousand letters.
        hostile::long_of(text, READ * 2),
    ]
}

#[test]
fn what_the_row_of_a_message_says_is_one_line_in_so_many_letters_whatever_the_markdown_is_made_of() {
    hostile::each_cut(0, |text, _| {
        for markdown in markdown_shapes(text) {
            for out in [answer_words(&markdown), your_words(&markdown, &[])] {
                assert!(out.chars().count() <= WORDS && !out.contains('\n'), "{} letters in {out:?}", out.chars().count());
            }
        }
        let files = [format!("/tmp/{text}.png"), format!("/tmp/{text}.txt")];
        assert!(your_words("", &files).chars().count() <= WORDS);
    });
    assert_eq!(your_words("", &["/tmp/снимок.png".to_string()]), "Image");
}

/// The length and the single line above are what a cut by letters keeps as well; this is what only a cut between whole clusters does. A flag,
/// a family, an accent apart from its letter or a key cap is at the cut of `WORDS`, and whatever the markdown is made of (its marks are not
/// words and are not counted) the row ends where the cluster ends: the words of the line that came before it, or those and the whole cluster.
#[test]
fn what_the_row_of_a_message_says_ends_where_a_whole_cluster_ends_whatever_the_markdown_is_made_of() {
    hostile::each_cluster_at_the_cut(WORDS, "tail", |what, line, kept| {
        for markdown in markdown_shapes(line) {
            let out = answer_words(&markdown);
            assert_eq!(out, kept, "{what} at the cut of the answer {:?}", &markdown[..markdown.len().min(40)]);
        }
        assert_eq!(your_words(line, &[]), kept, "{what} at the cut of the message");
    });
}
