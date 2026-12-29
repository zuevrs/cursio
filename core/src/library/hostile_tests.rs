//! Text that is not ASCII, put through what describes a thing of the library by its first line (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_a_thing_says_is_a_hundred_letters_at_most() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("# {text}\n{text}"), text.repeat(60)] {
            let out = first_line(&said);
            assert!(out.chars().count() <= 100 && !out.contains('\n'), "{} letters", out.chars().count());
            let line = said.lines().map(|line| line.trim().trim_start_matches('#').trim()).find(|line| !line.is_empty()).unwrap_or_default();
            hostile::assert_cut_whole(line, 100, &out);
        }
    });
}

#[test]
fn a_front_matter_with_words_in_any_script_is_read_and_its_parts_are_parts_of_the_text() {
    hostile::each_splice("---\nname: demo\ndescription: \"Does a thing\"\ntags: [a, b]\n---\nBody text\n", |text| {
        if let Some((head, body)) = split_matter(text) {
            assert!(text.contains(head) && text.ends_with(body), "{text:?}");
            let _ = matter_fields(head);
        }
    });
    hostile::each_cut(0, |text, _| {
        for doc in [text.to_string(), format!("---\n{text}\n---\n{text}"), format!("---\nname: {text}\ndescription: '{text}'\n---")] {
            if let Some((head, _)) = split_matter(&doc) {
                let _ = matter_fields(head);
            }
        }
    });
}
